use crate::{
    model::Site,
    settings::{Languages, WebLanguage},
    storage,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashSet,
    fs, io,
    path::{Path, PathBuf},
};
use uuid::Uuid;

const INDEX: &str = "workspaces.json";
const BACKUP: &str = "workspaces.previous.json";
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct WorkspaceId(String);
impl WorkspaceId {
    pub(crate) fn as_str(&self) -> &str {
        &self.0
    }
    pub(crate) fn personal() -> Self {
        Self("default".into())
    }
    pub fn is_default(&self) -> bool {
        self.0 == "default"
    }
    fn valid(&self) -> bool {
        self.is_default() || Uuid::parse_str(&self.0).is_ok_and(|id| id.to_string() == self.0)
    }
    pub fn base(&self, root: &Path) -> PathBuf {
        // Only called on an ID from the validated index, never a command argument.
        if self.is_default() {
            root.into()
        } else {
            root.join("workspaces").join(&self.0)
        }
    }
}
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Pane {
    Left,
    Right,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Workspace {
    pub id: WorkspaceId,
    pub name: String,
    pub archived: bool,
    pub last_site: Site,
    pub split: bool,
    pub left: Site,
    pub right: Site,
    pub focus: Pane,
    pub ratio_percent: u8,
    #[serde(default)]
    pub auto_release: bool,
    pub overrides: [Option<WebLanguage>; Site::COUNT],
}

impl Workspace {
    fn new(id: WorkspaceId, name: String, last_site: Site) -> Self {
        let right = if last_site == Site::Instagram {
            Site::Whatsapp
        } else {
            Site::Instagram
        };
        Self {
            id,
            name,
            last_site,
            archived: false,
            split: false,
            left: last_site,
            right,
            focus: Pane::Left,
            ratio_percent: 50,
            auto_release: false,
            overrides: [None; Site::COUNT],
        }
    }
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Index {
    version: u32,
    pub active: WorkspaceId,
    pub spaces: Vec<Workspace>,
    pub legacy: bool,
}
#[derive(Debug, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Action {
    List,
    AutoRelease {
        id: WorkspaceId,
        enabled: bool,
    },
    ReleaseBackground {
        id: WorkspaceId,
    },
    Create {
        name: String,
    },
    Rename {
        id: WorkspaceId,
        name: String,
    },
    Archive {
        id: WorkspaceId,
    },
    Restore {
        id: WorkspaceId,
    },
    Switch {
        id: WorkspaceId,
        from: WorkspaceId,
        confirmed: bool,
    },
    Languages {
        languages: Languages,
        apply: Apply,
    },
    Override {
        id: WorkspaceId,
        site: Site,
        value: Option<WebLanguage>,
        apply: Apply,
    },
}
#[derive(Debug, Clone, Copy, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Apply {
    Preview,
    NextStart,
    ReloadNow,
}
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct State {
    pub index: Index,
    pub languages: Languages,
    pub affected: Vec<Site>,
    pub pending: Vec<Site>,
    pub reload_failed: Vec<Site>,
    pub released: Vec<Site>,
    pub retained: Vec<Site>,
}
fn name_ok(s: &str) -> bool {
    !s.trim().is_empty() && s.chars().count() <= 64 && !s.chars().any(char::is_control)
}
fn invalid() -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        "workspace index requires recovery",
    )
}
impl Index {
    pub fn current(&self) -> &Workspace {
        self.spaces
            .iter()
            .find(|s| s.id == self.active)
            .expect("validated active space")
    }
    pub fn find_mut(&mut self, id: &WorkspaceId) -> Result<&mut Workspace, &'static str> {
        self.spaces
            .iter_mut()
            .find(|s| &s.id == id)
            .ok_or("unknown_workspace")
    }
    pub fn edit(&mut self, action: Action) -> Result<(), &'static str> {
        match action {
            Action::Create { name } if name_ok(&name) => self.spaces.push(Workspace::new(
                WorkspaceId(Uuid::new_v4().to_string()),
                name.trim().into(),
                Site::Whatsapp,
            )),
            Action::Rename { id, name } if name_ok(&name) => {
                self.find_mut(&id)?.name = name.trim().into()
            }
            Action::Archive { id } if !id.is_default() && id != self.active => {
                self.find_mut(&id)?.archived = true
            }
            Action::Restore { id } => self.find_mut(&id)?.archived = false,
            Action::Switch {
                id,
                from,
                confirmed,
            } => {
                if from != self.active {
                    return Err("stale_workspace");
                }
                if !confirmed {
                    return Err("confirm_unsaved_changes");
                }
                if self.find_mut(&id)?.archived {
                    return Err("archived");
                }
                self.active = id;
            }
            _ => return Err("invalid_workspace_action"),
        }
        Ok(())
    }
    fn validate(&self) -> io::Result<()> {
        let mut seen = HashSet::new();
        if self.version != 1
            || !self.spaces.iter().any(|s| s.id.is_default() && !s.archived)
            || !self
                .spaces
                .iter()
                .any(|s| s.id == self.active && !s.archived)
            || self.spaces.iter().any(|s| {
                !s.id.valid()
                    || !seen.insert(&s.id)
                    || !name_ok(&s.name)
                    || s.left == s.right
                    || !(1..100).contains(&s.ratio_percent)
            })
        {
            return Err(invalid());
        }
        Ok(())
    }
    fn decode(data: &[u8]) -> io::Result<Self> {
        #[derive(Deserialize)]
        struct Version {
            version: u64,
        }
        if serde_json::from_slice::<Version>(data).is_ok_and(|v| v.version > 1) {
            return Err(io::Error::new(
                io::ErrorKind::Unsupported,
                "newer workspace index",
            ));
        }
        let mut stored: serde_json::Value = serde_json::from_slice(data).map_err(|_| invalid())?;
        for space in stored
            .get_mut("spaces")
            .and_then(serde_json::Value::as_array_mut)
            .ok_or_else(invalid)?
        {
            let fields = space.as_object_mut().ok_or_else(invalid)?;
            let muse = fields.remove("muse").unwrap_or_default();
            let overrides = fields
                .get_mut("overrides")
                .and_then(serde_json::Value::as_array_mut)
                .ok_or_else(invalid)?;
            if overrides.len() == Site::SOCIAL.len() {
                overrides.push(muse["language"].clone());
            }
            for key in ["lastSite", "left", "right"] {
                if muse[key] == true {
                    fields.insert(key.into(), Site::Muse.label().into());
                }
            }
        }
        let index: Self = serde_json::from_value(stored).map_err(|_| invalid())?;
        index.validate()?;
        Ok(index)
    }
    pub fn open(root: &Path, legacy: bool) -> io::Result<Self> {
        match fs::read(root.join(INDEX)) {
            Ok(data) => Self::decode(&data),
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                if root.join(BACKUP).try_exists()? || root.join("workspaces").try_exists()? {
                    return Err(invalid());
                }
                let active = WorkspaceId::personal();
                let index = Self {
                    version: 1,
                    active: active.clone(),
                    legacy,
                    spaces: vec![Workspace::new(active, "个人".into(), Site::restore(root))],
                };
                index.write(root)?;
                Ok(index)
            }
            Err(e) => Err(e),
        }
    }
    fn write(&self, root: &Path) -> io::Result<()> {
        self.validate()?;
        // Keep the v1.7.3 fields readable on downgrade. Older clients ignore the
        // optional Muse metadata and show a distinct supported site in its place.
        let mut stored = serde_json::to_value(self).map_err(io::Error::other)?;
        for (space, row) in self
            .spaces
            .iter()
            .zip(stored["spaces"].as_array_mut().ok_or_else(invalid)?)
        {
            let fallback = Site::SOCIAL
                .into_iter()
                .find(|site| *site != space.left && *site != space.right)
                .ok_or_else(invalid)?;
            for key in ["lastSite", "left", "right"] {
                if row[key] == Site::Muse.label() {
                    row["muse"][key] = true.into();
                    row[key] = fallback.label().into();
                }
            }
            row["overrides"]
                .as_array_mut()
                .ok_or_else(invalid)?
                .truncate(Site::SOCIAL.len());
            if let Some(language) = space.overrides[Site::Muse as usize] {
                row["muse"]["language"] =
                    serde_json::to_value(language).map_err(io::Error::other)?;
            }
        }
        storage::replace(
            &root.join(INDEX),
            &serde_json::to_vec_pretty(&stored).map_err(io::Error::other)?,
        )
    }
    pub fn save(&self, root: &Path) -> io::Result<()> {
        self.validate()?;
        let data = fs::read(root.join(INDEX))?;
        let previous = Self::decode(&data)?;
        if previous == *self {
            return Ok(());
        }
        storage::replace(&root.join(BACKUP), &data)?;
        self.write(root)
    }
    pub fn recover(root: &Path, confirm: impl FnOnce() -> bool) -> io::Result<Self> {
        let index = Self::decode(&fs::read(root.join(BACKUP))?)?;
        if !confirm() {
            return Err(invalid());
        }
        if root.join(INDEX).try_exists()? {
            storage::replace(
                &root.join(format!("workspaces.damaged-{}.json", Uuid::new_v4())),
                &fs::read(root.join(INDEX))?,
            )?;
        }
        index.write(root)?;
        Ok(index)
    }
    pub fn persist_selection(&mut self, root: &Path, site: Site, deck: crate::deck::Deck) -> bool {
        let mut next = self.clone();
        let active = &self.active;
        deck.store(next.find_mut(active).unwrap());
        if next != *self && next.save(root).is_err() {
            return false;
        }
        *self = next;
        !self.active.is_default()
            || (root.join("last-site").exists() && Site::restore(root) == site)
            || site.save(root).is_ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn temp() -> PathBuf {
        let p = std::env::temp_dir().join(format!("SocialDeck-index-{}", Uuid::new_v4()));
        fs::create_dir(&p).unwrap();
        p
    }
    #[test]
    fn muse_round_trips_without_breaking_v1_workspace_fields() {
        let root = temp();
        let mut index = Index::open(&root, true).unwrap();
        let mut stored: serde_json::Value =
            serde_json::from_slice(&fs::read(root.join(INDEX)).unwrap()).unwrap();
        stored["spaces"][0]["overrides"] = serde_json::json!([null, "en", null, "zhHant"]);
        let decode = |data: &serde_json::Value| Index::decode(&serde_json::to_vec(data).unwrap());
        let legacy = decode(&stored).unwrap();
        assert_eq!(
            legacy.current().overrides,
            [
                None,
                Some(WebLanguage::En),
                None,
                Some(WebLanguage::ZhHant),
                None
            ]
        );
        stored["spaces"][0]["overrides"] = serde_json::json!([null, null, null]);
        assert!(decode(&stored).is_err());

        let space = &mut index.spaces[0];
        space.split = true;
        space.focus = Pane::Right;
        space.right = Site::Muse;
        space.last_site = Site::Muse;
        space.overrides[Site::Muse as usize] = Some(WebLanguage::En);
        index.save(&root).unwrap();
        assert_eq!(Index::open(&root, false).unwrap(), index);
        let disk: serde_json::Value =
            serde_json::from_slice(&fs::read(root.join(INDEX)).unwrap()).unwrap();
        let row = &disk["spaces"][0];
        assert_eq!(row["overrides"].as_array().unwrap().len(), 4);
        assert_ne!(row["left"], row["right"]);
        assert_eq!(row["right"], row["lastSite"]);
        assert_ne!(row["right"], "muse");
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn old_indexes_keep_sites_alive_and_release_is_per_workspace() {
        let root = temp();
        let first = Index::open(&root, true).unwrap();
        let mut data = serde_json::to_value(first).unwrap();
        data["spaces"][0]
            .as_object_mut()
            .unwrap()
            .remove("autoRelease");
        fs::write(root.join(INDEX), serde_json::to_vec(&data).unwrap()).unwrap();
        let mut index = Index::open(&root, true).unwrap();
        assert!(!index.current().auto_release);
        index.spaces[0].auto_release = true;
        index
            .edit(Action::Create {
                name: "Other".into(),
            })
            .unwrap();
        index.save(&root).unwrap();
        let loaded = Index::open(&root, true).unwrap();
        assert!(loaded.current().auto_release);
        assert!(!loaded.spaces[1].auto_release);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn migrate_in_place_and_recover_only_after_confirmation() {
        let root = temp();
        let old = root.join("profiles/x");
        fs::create_dir_all(&old).unwrap();
        fs::write(old.join("marker"), b"keep").unwrap();
        Site::X.save(&root).unwrap();
        let first = Index::open(&root, true).unwrap();
        assert_eq!(first.current().last_site, Site::X);
        assert_eq!(first.active.base(&root), root);
        let mut next = first.clone();
        next.edit(Action::Create {
            name: "../工作".into(),
        })
        .unwrap();
        next.save(&root).unwrap();
        assert!(next.spaces[1]
            .id
            .base(&root)
            .starts_with(root.join("workspaces")));
        assert!(!root.join("workspaces").exists());
        fs::write(root.join(INDEX), b"broken").unwrap();
        assert!(Index::open(&root, false).is_err());
        assert!(next.save(&root).is_err());
        assert!(Index::recover(&root, || false).is_err());
        assert_eq!(fs::read(root.join(INDEX)).unwrap(), b"broken");
        assert_eq!(Index::recover(&root, || true).unwrap(), first);
        assert_eq!(fs::read(old.join("marker")).unwrap(), b"keep");
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn immutable_valid_ids_default_protection_and_cancel() {
        let root = temp();
        let mut index = Index::open(&root, false).unwrap();
        let from = index.active.clone();
        assert!(index.edit(Action::Archive { id: from.clone() }).is_err());
        index
            .edit(Action::Create {
                name: "工作".into(),
            })
            .unwrap();
        let id = index.spaces[1].id.clone();
        assert!(index
            .edit(Action::Switch {
                id,
                from: from.clone(),
                confirmed: false
            })
            .is_err());
        assert_eq!(index.active, from);
        index.spaces[1].id = WorkspaceId("../x".into());
        assert!(index.save(&root).is_err());
        index.spaces[1].id = from;
        assert!(index.save(&root).is_err());
        fs::remove_dir_all(root).unwrap();
    }
}
