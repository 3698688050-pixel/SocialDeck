use serde::{Deserialize, Serialize};
use std::{
    fs, io,
    path::{Path, PathBuf},
    sync::Mutex,
};

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    #[default]
    System,
    Light,
    Dark,
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct Preferences {
    pub theme: Theme,
}

impl Preferences {
    pub fn try_load(root: &Path) -> io::Result<Self> {
        match fs::read_to_string(root.join("settings.json")) {
            Ok(text) => Ok(serde_json::from_str(&text).unwrap_or_default()),
            Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(Self::default()),
            Err(err) => Err(err),
        }
    }

    /// Missing or malformed local preferences fall back to defaults without rewriting the file.
    #[cfg(any(test, feature = "smoke"))]
    pub fn load(root: &Path) -> Self {
        Self::try_load(root).unwrap_or_default()
    }

    pub fn save(self, root: &Path) -> io::Result<()> {
        let temp = root.join("settings.json.tmp");
        fs::write(
            &temp,
            serde_json::to_vec_pretty(&self).map_err(io::Error::other)?,
        )?;
        fs::rename(temp, root.join("settings.json"))
    }
}

pub struct SettingsStore {
    root: PathBuf,
    current: Mutex<Result<Preferences, &'static str>>,
}

impl SettingsStore {
    fn load_state(root: &Path) -> Result<Preferences, &'static str> {
        Preferences::try_load(root).map_err(|_| "load_failed")
    }

    pub fn new(root: PathBuf) -> Self {
        let current = Self::load_state(&root);
        Self {
            root,
            current: Mutex::new(current),
        }
    }

    pub fn current(&self) -> Result<Preferences, &'static str> {
        self.current
            .lock()
            .map_err(|_| "preferences_unavailable")
            .and_then(|value| *value)
    }

    /// Re-read from disk so retry after fixing permissions or locks observes the file.
    pub fn reload(&self) -> Result<Preferences, &'static str> {
        let mut current = self.current.lock().map_err(|_| "preferences_unavailable")?;
        let fresh = Self::load_state(&self.root);
        *current = fresh;
        fresh
    }

    /// Only publish a new cached value after the file has been saved successfully.
    pub fn update(&self, next: Preferences) -> Result<Preferences, &'static str> {
        let mut current = self.current.lock().map_err(|_| "preferences_unavailable")?;
        next.save(&self.root).map_err(|_| "save_failed")?;
        *current = Ok(next);
        Ok(next)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        process,
        sync::atomic::{AtomicU64, Ordering},
        time::{SystemTime, UNIX_EPOCH},
    };

    static COUNTER: AtomicU64 = AtomicU64::new(0);

    struct TestRoot(PathBuf);
    impl TestRoot {
        fn new(name: &str) -> Self {
            let id = COUNTER.fetch_add(1, Ordering::Relaxed);
            let unique = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos();
            let path = std::env::temp_dir().join(format!(
                "SocialDeck-settings-{}-{name}-{unique}-{id}",
                process::id()
            ));
            fs::create_dir_all(&path).unwrap();
            Self(path)
        }
    }
    impl Drop for TestRoot {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn missing_file_uses_system_theme() {
        let root = TestRoot::new("missing");
        assert_eq!(
            Preferences::load(&root.0),
            Preferences {
                theme: Theme::System
            }
        );
        assert!(!root.0.join("settings.json").exists());
    }

    #[test]
    fn all_themes_roundtrip_atomically() {
        let root = TestRoot::new("roundtrip");
        for theme in [Theme::Dark, Theme::Light, Theme::System] {
            let wanted = Preferences { theme };
            let store = SettingsStore::new(root.0.clone());
            assert_eq!(store.update(wanted).unwrap(), wanted);
            assert_eq!(Preferences::load(&root.0), wanted);
            assert!(!root.0.join("settings.json.tmp").exists());
        }
        let text = fs::read_to_string(root.0.join("settings.json")).unwrap();
        let value: serde_json::Value = serde_json::from_str(&text).unwrap();
        assert_eq!(value["theme"], "system");
    }

    #[test]
    fn malformed_and_unknown_values_fall_back_safely() {
        let root = TestRoot::new("invalid");
        for bad in ["{", r#"{"theme":"neon"}"#, "[]", ""] {
            fs::write(root.0.join("settings.json"), bad).unwrap();
            assert_eq!(Preferences::load(&root.0), Preferences::default());
        }
        fs::write(
            root.0.join("settings.json"),
            r#"{"theme":"dark","future_field":true}"#,
        )
        .unwrap();
        assert_eq!(Preferences::load(&root.0).theme, Theme::Dark);
    }

    #[test]
    fn failed_save_keeps_previous_value() {
        let root = TestRoot::new("failure");
        let store = SettingsStore::new(root.0.clone());
        store.update(Preferences { theme: Theme::Dark }).unwrap();
        fs::remove_dir_all(&root.0).unwrap();
        assert_eq!(
            store.update(Preferences {
                theme: Theme::Light
            }),
            Err("save_failed")
        );
        assert_eq!(store.current().unwrap().theme, Theme::Dark);
    }

    #[test]
    fn directory_at_settings_path_reports_load_error_and_recovers() {
        let root = TestRoot::new("dir");
        let path = root.0.join("settings.json");
        fs::create_dir(&path).unwrap();
        assert!(Preferences::try_load(&root.0).is_err());

        let store = SettingsStore::new(root.0.clone());
        assert_eq!(store.current(), Err("load_failed"));
        assert_eq!(store.reload(), Err("load_failed"));

        fs::remove_dir(&path).unwrap();
        Preferences {
            theme: Theme::Light,
        }
        .save(&root.0)
        .unwrap();
        assert_eq!(
            store.reload(),
            Ok(Preferences {
                theme: Theme::Light
            })
        );
        assert_eq!(
            store.current(),
            Ok(Preferences {
                theme: Theme::Light
            })
        );
    }

    #[cfg(windows)]
    #[test]
    fn locked_settings_file_reports_load_error_until_released() {
        use std::os::windows::fs::OpenOptionsExt;

        let root = TestRoot::new("locked");
        let path = root.0.join("settings.json");
        Preferences { theme: Theme::Dark }.save(&root.0).unwrap();

        let lock = fs::OpenOptions::new()
            .read(true)
            .write(true)
            .share_mode(0)
            .open(&path)
            .unwrap();
        let store = SettingsStore::new(root.0.clone());
        assert_eq!(store.current(), Err("load_failed"));
        assert_eq!(store.reload(), Err("load_failed"));

        drop(lock);
        assert_eq!(store.reload(), Ok(Preferences { theme: Theme::Dark }));
    }
}
