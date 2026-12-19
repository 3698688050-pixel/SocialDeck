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
    /// Missing or malformed local preferences fall back to defaults without rewriting the file.
    pub fn load(root: &Path) -> Self {
        fs::read_to_string(root.join("settings.json"))
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default()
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
    current: Mutex<Preferences>,
}

impl SettingsStore {
    pub fn new(root: PathBuf) -> Self {
        let current = Preferences::load(&root);
        Self {
            root,
            current: Mutex::new(current),
        }
    }

    pub fn current(&self) -> Result<Preferences, &'static str> {
        self.current
            .lock()
            .map(|value| *value)
            .map_err(|_| "preferences_unavailable")
    }

    /// Only publish a new cached value after the file has been saved successfully.
    pub fn update(&self, next: Preferences) -> Result<Preferences, &'static str> {
        let mut current = self.current.lock().map_err(|_| "preferences_unavailable")?;
        next.save(&self.root).map_err(|_| "save_failed")?;
        *current = next;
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
}
