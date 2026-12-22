use crate::{storage, workspace::WorkspaceId};
use serde::{Deserialize, Serialize};
use std::{collections::HashSet, fs, io, path::Path};
use uuid::Uuid;

const FILE: &str = "snippets.json";
const VERSION: u32 = 1;
pub const MAX_TITLE_CHARS: usize = 120;
pub const MAX_CONTENT_CHARS: usize = 20_000;
pub const MAX_SNIPPETS: usize = 10_000;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Snippet {
    pub id: String,
    pub title: String,
    pub content: String,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct State {
    pub workspace: WorkspaceId,
    pub workspace_name: String,
    pub snippets: Vec<Snippet>,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Action {
    List,
    Create {
        title: String,
        content: String,
    },
    Update {
        id: String,
        title: String,
        content: String,
    },
    Delete {
        id: String,
    },
}

#[derive(Debug, Serialize, Deserialize)]
struct Document {
    version: u32,
    snippets: Vec<Snippet>,
}

fn valid_body(title: &str, content: &str) -> Result<String, &'static str> {
    let title = title.trim();
    if title.is_empty()
        || title.chars().count() > MAX_TITLE_CHARS
        || title.chars().any(char::is_control)
    {
        return Err("snippet_invalid");
    }
    if content.trim().is_empty() || content.chars().count() > MAX_CONTENT_CHARS {
        return Err("snippet_invalid");
    }
    Ok(title.to_owned())
}

fn valid_document(document: &Document) -> bool {
    if document.version != VERSION || document.snippets.len() > MAX_SNIPPETS {
        return false;
    }
    let mut ids = HashSet::new();
    document.snippets.iter().all(|snippet| {
        valid_body(&snippet.title, &snippet.content).is_ok_and(|title| title == snippet.title)
            && Uuid::parse_str(&snippet.id)
                .is_ok_and(|id| id.to_string() == snippet.id && ids.insert(snippet.id.clone()))
    })
}

fn load(base: &Path) -> Result<Vec<Snippet>, &'static str> {
    let path = base.join(FILE);
    match fs::read(&path) {
        Ok(bytes) => {
            let document: Document =
                serde_json::from_slice(&bytes).map_err(|_| "snippets_corrupt")?;
            if !valid_document(&document) {
                return Err("snippets_corrupt");
            }
            Ok(document.snippets)
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(_) => Err("snippets_load_failed"),
    }
}

fn save(base: &Path, snippets: &[Snippet]) -> Result<(), &'static str> {
    fs::create_dir_all(base).map_err(|_| "snippets_save_failed")?;
    let document = Document {
        version: VERSION,
        snippets: snippets.to_vec(),
    };
    let bytes = serde_json::to_vec_pretty(&document).map_err(|_| "snippets_save_failed")?;
    storage::replace(&base.join(FILE), &bytes).map_err(|_| "snippets_save_failed")
}

/// All changes go through this function. A damaged document is never replaced
/// with an empty list: callers see the error and the original bytes stay intact.
pub fn apply(base: &Path, action: Action) -> Result<Vec<Snippet>, &'static str> {
    let mut snippets = load(base)?;
    let changed = match action {
        Action::List => return Ok(snippets),
        Action::Create { title, content } => {
            let title = valid_body(&title, &content)?;
            if snippets.len() >= MAX_SNIPPETS {
                return Err("snippet_limit");
            }
            snippets.push(Snippet {
                id: Uuid::new_v4().to_string(),
                title,
                content,
            });
            true
        }
        Action::Update { id, title, content } => {
            let title = valid_body(&title, &content)?;
            let snippet = snippets
                .iter_mut()
                .find(|snippet| snippet.id == id)
                .ok_or("snippet_not_found")?;
            snippet.title = title;
            snippet.content = content;
            true
        }
        Action::Delete { id } => {
            let before = snippets.len();
            snippets.retain(|snippet| snippet.id != id);
            if before == snippets.len() {
                return Err("snippet_not_found");
            }
            true
        }
    };
    if changed {
        save(base, &snippets)?;
    }
    Ok(snippets)
}

#[cfg(any(test, feature = "smoke"))]
static LAST_COPIED: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);

#[cfg(any(test, feature = "smoke"))]
pub fn last_copied_for_smoke() -> Option<String> {
    LAST_COPIED.lock().ok()?.clone()
}

#[cfg(not(any(test, feature = "smoke")))]
fn write_clipboard(text: &str) -> bool {
    use windows_sys::Win32::{
        Foundation::GlobalFree,
        System::{
            DataExchange::{CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData},
            Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE},
            Ole::CF_UNICODETEXT,
        },
    };
    let wide: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
    let Some(bytes) = wide.len().checked_mul(std::mem::size_of::<u16>()) else {
        return false;
    };
    // SAFETY: the clipboard is opened for this write only, immediately closed,
    // and no clipboard contents are ever read. SetClipboardData owns the
    // movable block after success; failed transfers are freed here.
    unsafe {
        if OpenClipboard(std::ptr::null_mut()) == 0 {
            return false;
        }
        let ok = if EmptyClipboard() == 0 {
            false
        } else {
            let handle = GlobalAlloc(GMEM_MOVEABLE, bytes);
            if handle.is_null() {
                false
            } else {
                let pointer = GlobalLock(handle) as *mut u16;
                if pointer.is_null() {
                    GlobalFree(handle);
                    false
                } else {
                    std::ptr::copy_nonoverlapping(wide.as_ptr(), pointer, wide.len());
                    GlobalUnlock(handle);
                    if SetClipboardData(CF_UNICODETEXT as u32, handle).is_null() {
                        GlobalFree(handle);
                        false
                    } else {
                        true
                    }
                }
            }
        };
        CloseClipboard();
        ok
    }
}

/// Writes only the selected snippet text. Never reads or subscribes to clipboard data.
pub fn copy_text(text: &str) -> Result<(), &'static str> {
    if text.trim().is_empty() || text.chars().count() > MAX_CONTENT_CHARS {
        return Err("snippet_invalid");
    }
    #[cfg(any(test, feature = "smoke"))]
    {
        *LAST_COPIED.lock().map_err(|_| "clipboard_failed")? = Some(text.to_owned());
        Ok(())
    }
    #[cfg(not(any(test, feature = "smoke")))]
    {
        if write_clipboard(text) {
            Ok(())
        } else {
            Err("clipboard_failed")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn temp() -> PathBuf {
        let path = std::env::temp_dir().join(format!("SocialDeck-snippets-{}", Uuid::new_v4()));
        fs::create_dir(&path).unwrap();
        path
    }

    #[test]
    fn same_title_and_edits_are_isolated_between_workspaces_and_reload() {
        let root = temp();
        let personal = root.join("personal");
        let work = root.join("work");
        let first = apply(
            &personal,
            Action::Create {
                title: "报价回复".into(),
                content: "个人版：100 元".into(),
            },
        )
        .unwrap();
        assert!(apply(&work, Action::List).unwrap().is_empty());
        let second = apply(
            &work,
            Action::Create {
                title: "报价回复".into(),
                content: "工作版：200 元".into(),
            },
        )
        .unwrap();
        let personal_id = first[0].id.clone();
        let work_id = second[0].id.clone();
        assert_ne!(personal_id, work_id);
        assert_eq!(
            apply(&personal, Action::List).unwrap()[0].content,
            "个人版：100 元"
        );
        assert_eq!(
            apply(&work, Action::List).unwrap()[0].content,
            "工作版：200 元"
        );

        let edited = apply(
            &personal,
            Action::Update {
                id: personal_id.clone(),
                title: "报价回复".into(),
                content: "个人版：150 元\n保留换行。".into(),
            },
        )
        .unwrap();
        assert_eq!(edited[0].content, "个人版：150 元\n保留换行。");
        assert_eq!(
            apply(&work, Action::List).unwrap()[0].content,
            "工作版：200 元"
        );
        assert_eq!(
            apply(
                &work,
                Action::Delete {
                    id: personal_id.clone()
                }
            ),
            Err("snippet_not_found")
        );
        assert_eq!(
            apply(&personal, Action::Delete { id: personal_id }).unwrap(),
            vec![]
        );
        assert_eq!(apply(&work, Action::List).unwrap()[0].id, work_id);
        assert!(personal.join(FILE).exists() && work.join(FILE).exists());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn invalid_input_and_damaged_files_never_replace_existing_data() {
        let root = temp();
        for (title, content) in [
            ("", "正文"),
            ("   ", "正文"),
            ("标题", " \n "),
            (&"x".repeat(121), "正文"),
            ("标\n题", "正文"),
            ("标题", &"x".repeat(20_001)),
        ] {
            assert_eq!(
                apply(
                    &root,
                    Action::Create {
                        title: title.into(),
                        content: content.into()
                    }
                ),
                Err("snippet_invalid")
            );
        }
        assert_eq!(apply(&root, Action::List).unwrap(), vec![]);
        assert!(!root.join(FILE).exists());
        fs::write(root.join(FILE), b"{broken").unwrap();
        assert_eq!(apply(&root, Action::List), Err("snippets_corrupt"));
        assert_eq!(
            apply(
                &root,
                Action::Create {
                    title: "不应覆盖".into(),
                    content: "正文".into()
                }
            ),
            Err("snippets_corrupt")
        );
        assert_eq!(fs::read(root.join(FILE)).unwrap(), b"{broken");
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn copy_validation_and_test_seam_hold_the_exact_text_without_logging() {
        assert!(copy_text("  \n").is_err());
        assert!(copy_text(&"x".repeat(20_001)).is_err());
        let text = "第一行报价\n第二行 emoji 😀";
        copy_text(text).unwrap();
        assert_eq!(last_copied_for_smoke().as_deref(), Some(text));
    }

    #[test]
    fn the_create_limit_keeps_every_saved_document_loadable() {
        let root = temp();
        let full = Document {
            version: VERSION,
            snippets: (0..MAX_SNIPPETS)
                .map(|_| Snippet {
                    id: Uuid::new_v4().to_string(),
                    title: "已满".into(),
                    content: "正文".into(),
                })
                .collect(),
        };
        fs::write(root.join(FILE), serde_json::to_vec(&full).unwrap()).unwrap();
        let before = fs::read(root.join(FILE)).unwrap();
        assert_eq!(
            apply(
                &root,
                Action::Create {
                    title: "多一条".into(),
                    content: "不应写入".into()
                }
            ),
            Err("snippet_limit")
        );
        assert_eq!(fs::read(root.join(FILE)).unwrap(), before);
        assert_eq!(apply(&root, Action::List).unwrap().len(), MAX_SNIPPETS);

        let removed = apply(
            &root,
            Action::Delete {
                id: full.snippets[0].id.clone(),
            },
        )
        .unwrap();
        assert_eq!(removed.len(), MAX_SNIPPETS - 1);
        assert_eq!(
            apply(
                &root,
                Action::Create {
                    title: "再来一条".into(),
                    content: "可再次保存".into()
                }
            )
            .unwrap()
            .len(),
            MAX_SNIPPETS
        );
        assert_eq!(apply(&root, Action::List).unwrap().len(), MAX_SNIPPETS);
        fs::remove_dir_all(root).unwrap();
    }
}
