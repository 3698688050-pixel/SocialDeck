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
#[serde(rename_all = "camelCase")]
pub enum UiLanguage {
    #[default]
    System,
    ZhHans,
    ZhHant,
    En,
}
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum WebLanguage {
    #[default]
    Interface,
    SiteDefault,
    ZhHans,
    ZhHant,
    En,
}
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct Languages {
    pub ui: UiLanguage,
    pub web: WebLanguage,
}
impl Languages {
    pub fn header(self, exception: Option<WebLanguage>) -> Option<&'static str> {
        let lang = match exception.unwrap_or(self.web) {
            WebLanguage::SiteDefault => return None,
            WebLanguage::Interface => self.ui,
            WebLanguage::ZhHans => UiLanguage::ZhHans,
            WebLanguage::ZhHant => UiLanguage::ZhHant,
            WebLanguage::En => UiLanguage::En,
        };
        Some(match lang {
            UiLanguage::ZhHans => "zh-CN,zh;q=0.9",
            UiLanguage::ZhHant => "zh-TW,zh;q=0.9",
            UiLanguage::En => "en-US,en;q=0.9",
            UiLanguage::System => {
                match unsafe { windows_sys::Win32::Globalization::GetUserDefaultUILanguage() } {
                    0x0404 | 0x0c04 | 0x1404 => "zh-TW,zh;q=0.9",
                    0x0804 | 0x1004 => "zh-CN,zh;q=0.9",
                    _ => "en-US,en;q=0.9",
                }
            }
        })
    }
}
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct Preferences {
    pub theme: Theme,
    pub languages: Languages,
}

impl Preferences {
    fn parse(text: &str) -> Self {
        let Ok(mut value) = serde_json::from_str::<Self>(text) else {
            return Self::default();
        };
        if serde_json::from_str::<serde_json::Value>(text)
            .is_ok_and(|v| v.get("theme").is_some() && v.get("languages").is_none())
        {
            value.languages.ui = UiLanguage::ZhHans;
        }
        value
    }

    fn has_saved_languages_text(text: &str) -> bool {
        serde_json::from_str::<serde_json::Value>(text)
            .ok()
            .and_then(|value| value.get("languages").cloned())
            .is_some_and(|languages| serde_json::from_value::<Languages>(languages).is_ok())
    }

    #[cfg(any(test, feature = "smoke"))]
    pub fn try_load(root: &Path) -> io::Result<Self> {
        match fs::read_to_string(root.join("settings.json")) {
            Ok(text) => Ok(Self::parse(&text)),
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
        crate::storage::replace(
            &root.join("settings.json"),
            &serde_json::to_vec_pretty(&self).map_err(io::Error::other)?,
        )
    }
}

pub struct SettingsStore {
    root: PathBuf,
    legacy: bool,
    current: Mutex<Result<Preferences, &'static str>>,
}

impl SettingsStore {
    fn load_state(root: &Path, legacy: bool) -> Result<Preferences, &'static str> {
        // One read, one parse pass: read the file once and reuse the text for
        // both the preferences and the legacy saved-languages check.
        let text = match fs::read_to_string(root.join("settings.json")) {
            Ok(text) => Some(text),
            Err(err) if err.kind() == io::ErrorKind::NotFound => None,
            Err(_) => return Err("load_failed"),
        };
        let mut value = match &text {
            Some(text) => Preferences::parse(text),
            None => Preferences::default(),
        };
        // Only an explicitly saved, valid `languages` object replaces the legacy
        // Simplified-Chinese interface; a missing, empty, or damaged old file does not.
        if legacy && !text.as_deref().is_some_and(Preferences::has_saved_languages_text) {
            value.languages.ui = UiLanguage::ZhHans;
        }
        Ok(value)
    }

    #[cfg(test)]
    pub fn new(root: PathBuf) -> Self {
        Self::open(root, false)
    }
    pub fn open(root: PathBuf, legacy: bool) -> Self {
        let current = Self::load_state(&root, legacy);
        Self {
            legacy,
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
        let fresh = Self::load_state(&self.root, self.legacy);
        *current = fresh;
        fresh
    }

    /// Only publish a new cached value after the file has been saved successfully.
    #[cfg(test)]
    pub fn update(&self, next: Preferences) -> Result<Preferences, &'static str> {
        self.change(|value| *value = next)
    }
    pub fn change(&self, edit: impl FnOnce(&mut Preferences)) -> Result<Preferences, &'static str> {
        let mut current = self.current.lock().map_err(|_| "preferences_unavailable")?;
        let mut next = (*current)?;
        edit(&mut next);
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
    fn language_defaults_exceptions_and_theme_only_saves() {
        let root = TestRoot::new("languages");
        let fresh = SettingsStore::new(root.0.clone());
        assert_eq!(fresh.current().unwrap().languages.ui, UiLanguage::System);
        let old = SettingsStore::open(root.0.clone(), true);
        assert_eq!(old.current().unwrap().languages.ui, UiLanguage::ZhHans);
        fs::write(root.0.join("settings.json"), r#"{"theme":"dark"}"#).unwrap();
        let languages = old.reload().unwrap().languages;
        assert_eq!(languages.header(None), Some("zh-CN,zh;q=0.9"));
        assert_eq!(languages.header(Some(WebLanguage::SiteDefault)), None);
        old.change(|p| p.languages.web = WebLanguage::En).unwrap();
        old.change(|p| p.theme = Theme::Light).unwrap();
        let saved = old.reload().unwrap();
        assert_eq!(saved.theme, Theme::Light);
        assert_eq!(saved.languages.web, WebLanguage::En);
        assert_eq!(
            saved.languages.header(Some(WebLanguage::Interface)),
            languages.header(None)
        );
    }

    #[test]
    fn legacy_fallback_survives_damaged_or_empty_preferences_but_respects_saved_languages() {
        let root = TestRoot::new("legacy-damaged");
        for text in ["{", "{}", r#"{"theme":"neon"}"#] {
            fs::write(root.0.join("settings.json"), text).unwrap();
            let legacy = SettingsStore::open(root.0.clone(), true);
            assert_eq!(
                legacy.current().unwrap().languages.ui,
                UiLanguage::ZhHans,
                "{text}"
            );
            assert_eq!(
                SettingsStore::new(root.0.clone())
                    .current()
                    .unwrap()
                    .languages
                    .ui,
                UiLanguage::System,
                "{text}"
            );
        }
        fs::write(
            root.0.join("settings.json"),
            r#"{"theme":"dark","languages":{"ui":"en","web":"en"}}"#,
        )
        .unwrap();
        let legacy = SettingsStore::open(root.0.clone(), true);
        assert_eq!(legacy.current().unwrap().languages.ui, UiLanguage::En);
        assert_eq!(legacy.current().unwrap().theme, Theme::Dark);
    }

    #[test]
    fn missing_file_uses_system_theme() {
        let root = TestRoot::new("missing");
        assert_eq!(
            Preferences::load(&root.0),
            Preferences {
                theme: Theme::System,
                ..Default::default()
            }
        );
        assert!(!root.0.join("settings.json").exists());
    }

    #[test]
    fn all_themes_roundtrip_atomically() {
        let root = TestRoot::new("roundtrip");
        for theme in [Theme::Dark, Theme::Light, Theme::System] {
            let wanted = Preferences {
                theme,
                ..Default::default()
            };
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
        store
            .update(Preferences {
                theme: Theme::Dark,
                ..Default::default()
            })
            .unwrap();
        fs::remove_dir_all(&root.0).unwrap();
        assert_eq!(
            store.update(Preferences {
                theme: Theme::Light,
                ..Default::default()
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
            ..Default::default()
        }
        .save(&root.0)
        .unwrap();
        assert_eq!(
            store.reload(),
            Ok(Preferences {
                theme: Theme::Light,
                ..Default::default()
            })
        );
        assert_eq!(
            store.current(),
            Ok(Preferences {
                theme: Theme::Light,
                ..Default::default()
            })
        );
    }

    #[cfg(windows)]
    #[test]
    fn locked_settings_file_reports_load_error_until_released() {
        use std::os::windows::fs::OpenOptionsExt;

        let root = TestRoot::new("locked");
        let path = root.0.join("settings.json");
        Preferences {
            theme: Theme::Dark,
            ..Default::default()
        }
        .save(&root.0)
        .unwrap();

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
        assert_eq!(
            store.reload(),
            Ok(Preferences {
                theme: Theme::Dark,
                ..Default::default()
            })
        );
    }
}
