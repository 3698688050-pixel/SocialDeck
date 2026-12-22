use crate::{Host, View};
use std::{
    path::Path,
    sync::{
        atomic::{AtomicUsize, Ordering},
        mpsc, Arc,
    },
    time::Duration,
};
use tauri::Url;
use webview2_com::{
    DownloadStartingEventHandler,
    Microsoft::Web::WebView2::Win32::{
        ICoreWebView2DownloadStartingEventArgs as Download, ICoreWebView2_4,
        COREWEBVIEW2_DOWNLOAD_STATE_IN_PROGRESS,
    },
    StateChangedEventHandler,
};
use windows_core::{Interface, PWSTR};

#[cfg(any(test, not(feature = "smoke")))]
fn misleading(c: char) -> bool {
    c.is_control()
        || matches!(c, '\u{061c}' | '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{2069}' | '\u{feff}')
}

#[cfg(any(test, not(feature = "smoke")))]
fn destination(url: &Url) -> Option<&str> {
    let host = url.domain()?;
    if url.scheme() != "https"
        || url.port_or_known_default() != Some(443)
        || !url.username().is_empty()
        || url.password().is_some()
        || !host.contains('.')
        || host.len() > 253
        || host.split('.').any(|label| {
            !(1..=63).contains(&label.len())
                || label.starts_with('-')
                || label.ends_with('-')
                || label.starts_with("xn--")
                || !label
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-')
        })
    {
        return None;
    }
    // Inspect escaped controls too. Never decode the string passed to the shell.
    let mut bytes = url.as_str().bytes();
    let mut decoded = Vec::new();
    while let Some(b) = bytes.next() {
        decoded.push(if b == b'%' {
            let hi = (bytes.next()? as char).to_digit(16)?;
            let lo = (bytes.next()? as char).to_digit(16)?;
            (hi * 16 + lo) as u8
        } else {
            b
        });
    }
    (!std::str::from_utf8(&decoded).ok()?.contains(misleading)).then_some(host)
}

#[cfg(any(test, not(feature = "smoke")))]
fn suggested_name(path: &str) -> Option<&str> {
    let name = Path::new(path).file_name()?.to_str()?;
    (!name.contains(misleading)
        && !name.contains([':', '*', '?', '"', '<', '>', '|'])
        && !name.ends_with([' ', '.'])
        && name.encode_utf16().count() <= 255)
        .then_some(name)
}

#[cfg(not(feature = "smoke"))]
use dialogs::choose;
#[cfg(not(feature = "smoke"))]
pub use dialogs::external;

#[cfg(not(feature = "smoke"))]
mod dialogs {
    use super::*;
    use crate::settings::{SettingsStore, WebLanguage};
    use std::{cell::Cell, ptr::null_mut, sync::Mutex};
    use tauri::Manager;
    use windows_sys::Win32::{
        Foundation::HWND,
        UI::{Controls::Dialogs::*, Shell::ShellExecuteW, WindowsAndMessaging::*},
    };

    static PROMPT: Mutex<()> = Mutex::new(());

    fn labels(host: &Host) -> (&'static str, &'static str) {
        let prefs = host.state::<SettingsStore>().current().unwrap_or_default();
        match prefs.languages.header(Some(WebLanguage::Interface)) {
            Some(lang) if lang.starts_with("zh-CN") => ("用系统浏览器打开此网站？", "下载另存为"),
            Some(lang) if lang.starts_with("zh-TW") => ("用系統瀏覽器開啟此網站？", "下載另存為"),
            _ => (
                "Open this site in your default browser?",
                "Save download as",
            ),
        }
    }

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain([0]).collect()
    }

    pub fn external(host: &Host, url: &Url) {
        let Some(domain) = destination(url) else {
            return;
        };
        let origin = format!("https://{domain}");
        let address = wide(url.as_str());
        let owner = host.clone();
        let _ = host.run_on_main_thread(move || {
            let Ok(_guard) = PROMPT.try_lock() else {
                return;
            };
            let Ok(hwnd) = owner.hwnd() else { return };
            let message = wide(&format!("{}\n\n{origin}", labels(&owner).0));
            // Only the canonical origin is shown. No path or query can disguise it.
            unsafe {
                if MessageBoxW(
                    hwnd.0,
                    message.as_ptr(),
                    windows_sys::w!("SocialDeck"),
                    MB_YESNO | MB_DEFBUTTON2 | MB_ICONWARNING,
                ) == IDYES
                {
                    ShellExecuteW(
                        hwnd.0,
                        windows_sys::w!("open"),
                        address.as_ptr(),
                        std::ptr::null(),
                        std::ptr::null(),
                        SW_SHOWNORMAL,
                    );
                }
            }
        });
    }

    fn save_as(host: &Host, name: &str) -> Option<String> {
        let title = wide(labels(host).1);
        let mut file = wide(name);
        file.resize(32_768, 0);
        let mut dialog = OPENFILENAMEW {
            lStructSize: std::mem::size_of::<OPENFILENAMEW>() as u32,
            hwndOwner: host.hwnd().ok()?.0,
            lpstrFile: file.as_mut_ptr(),
            nMaxFile: file.len() as u32,
            lpstrTitle: title.as_ptr(),
            Flags: OFN_EXPLORER
                | OFN_PATHMUSTEXIST
                | OFN_OVERWRITEPROMPT
                | OFN_NOCHANGEDIR
                | OFN_NOREADONLYRETURN
                | OFN_DONTADDTORECENT
                | OFN_HIDEREADONLY,
            ..Default::default()
        };
        // Both buffers live until the native dialog returns. Error and Cancel coincide.
        if unsafe { GetSaveFileNameW(&mut dialog) } == 0 {
            return None;
        }
        let path = String::from_utf16(&file[..file.iter().position(|&c| c == 0)?]).ok()?;
        suggested_name(&path)?;
        Path::new(&path).is_absolute().then_some(path)
    }

    // A modal loop inside a WebView2 callback is unsupported. A one-shot UI timer
    // returns control to WebView2 first and keeps all COM objects on their STA.
    thread_local! {
        static PENDING: Cell<Option<Box<dyn FnOnce()>>> = const { Cell::new(None) };
    }
    unsafe extern "system" fn show(_: HWND, _: u32, id: usize, _: u32) {
        unsafe { KillTimer(null_mut(), id) };
        if let Some(prompt) = PENDING.take() {
            prompt();
        }
    }

    pub(super) fn choose(
        host: &Host,
        args: Download,
        active: &Arc<AtomicUsize>,
    ) -> windows_core::Result<()> {
        let Ok(guard) = PROMPT.try_lock() else {
            return Ok(());
        };
        let mut path = PWSTR::null();
        unsafe { args.ResultFilePath(&mut path)? };
        let path = webview2_com::take_pwstr(path);
        let Some(name) = suggested_name(&path).map(str::to_owned) else {
            return Ok(());
        };
        let owner = host.clone();
        let counter = active.clone();
        let deferral = unsafe { args.GetDeferral()? };
        if unsafe { SetTimer(null_mut(), 0, 1, Some(show)) } == 0 {
            return unsafe { deferral.Complete() };
        }
        let prompt = ActiveDownloadGuard::new(counter.clone());
        PENDING.set(Some(Box::new(move || {
            if let Some(path) = save_as(&owner, &name) {
                let _ = accept(&args, Path::new(&path), &counter);
            }
            let _ = unsafe { deferral.Complete() };
            drop(prompt);
            drop(guard);
        })));
        Ok(())
    }
}

#[cfg(feature = "smoke")]
pub fn external(_: &Host, _: &Url) {}

#[cfg(feature = "smoke")]
static CANCELLED: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

#[cfg(feature = "smoke")]
pub fn cancelled_downloads() -> usize {
    CANCELLED.load(std::sync::atomic::Ordering::Relaxed)
}

#[cfg(feature = "smoke")]
fn choose(_: &Host, args: Download, active: &Arc<AtomicUsize>) -> windows_core::Result<()> {
    use std::os::windows::fs::MetadataExt;
    use windows_sys::Win32::Storage::FileSystem::FILE_ATTRIBUTE_REPARSE_POINT;
    let mut uri = PWSTR::null();
    unsafe { args.DownloadOperation()?.Uri(&mut uri)? };
    let uri = webview2_com::take_pwstr(uri);
    let Some(local) = crate::smoke::local_url(crate::model::Site::X) else {
        return Ok(());
    };
    if !Url::parse(&uri).is_ok_and(|url| url.origin() == local.origin() && url.scheme() == "http") {
        return Ok(());
    }
    let root = crate::smoke::profile_root().ok();
    if let Some(root) = root.filter(|p| {
        p.is_absolute()
            && p.symlink_metadata().is_ok_and(|m| {
                m.is_dir() && m.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT == 0
            })
    }) {
        let file = root.join("download.bin");
        if std::env::var("SOCIALDECK_SMOKE_DOWNLOAD").as_deref() == Ok("save")
            && file
                .symlink_metadata()
                .is_err_and(|e| e.kind() == std::io::ErrorKind::NotFound)
        {
            return accept(&args, &file, active);
        }
    }
    CANCELLED.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    Ok(())
}

struct ActiveDownloadGuard(Option<Arc<AtomicUsize>>);

impl ActiveDownloadGuard {
    fn new(counter: Arc<AtomicUsize>) -> Self {
        counter.fetch_add(1, Ordering::AcqRel);
        Self(Some(counter))
    }
    fn finish(&mut self) {
        if let Some(counter) = self.0.take() {
            counter.fetch_sub(1, Ordering::AcqRel);
        }
    }
}

impl Drop for ActiveDownloadGuard {
    fn drop(&mut self) {
        self.finish();
    }
}

fn track_download(args: &Download, active: &Arc<AtomicUsize>) -> windows_core::Result<()> {
    unsafe {
        let op = args.DownloadOperation()?;
        let mut state = Default::default();
        op.State(&mut state)?;
        if state != COREWEBVIEW2_DOWNLOAD_STATE_IN_PROGRESS {
            return Ok(());
        }
        let mut slot = ActiveDownloadGuard::new(active.clone());
        let mut token = 0;
        let handler = StateChangedEventHandler::create(Box::new(move |sender, _| {
            let finished = sender.is_some_and(|op| {
                let mut current = Default::default();
                op.State(&mut current).is_ok() && current != COREWEBVIEW2_DOWNLOAD_STATE_IN_PROGRESS
            });
            if finished {
                slot.finish();
            }
            Ok(())
        }));
        op.add_StateChanged(&handler, &mut token)
    }
}

fn accept(args: &Download, path: &Path, active: &Arc<AtomicUsize>) -> windows_core::Result<()> {
    unsafe {
        args.SetResultFilePath(&windows_core::HSTRING::from(path))?;
        args.SetCancel(false)?;
        if track_download(args, active).is_err() {
            // Preserve the download even if this runtime cannot track it. Keep
            // this instance exempt until the user closes or retries it.
            active.fetch_add(1, Ordering::AcqRel);
        }
        Ok(())
    }
}

pub fn install(view: &View, active: Arc<AtomicUsize>) -> Result<(), ()> {
    let host = view.window();
    let (tx, rx) = mpsc::channel();
    view.with_webview(move |native| {
        let register = || -> windows_core::Result<()> {
            unsafe {
                let core = native
                    .controller()
                    .CoreWebView2()?
                    .cast::<ICoreWebView2_4>()?;
                let mut token = 0;
                core.add_DownloadStarting(
                    &DownloadStartingEventHandler::create(Box::new(move |_, args| {
                        let Some(args) = args else { return Ok(()) };
                        if args.SetCancel(true).is_err() {
                            return args.DownloadOperation()?.Cancel();
                        }
                        args.SetHandled(true)?;
                        choose(&host, args, &active)
                    })),
                    &mut token,
                )
            }
        };
        let _ = tx.send(register().map_err(|_| ()));
    })
    .map_err(|_| ())?;
    rx.recv_timeout(Duration::from_secs(8)).map_err(|_| ())?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn downloads_stay_protected_until_the_last_operation_finishes() {
        let count = Arc::new(AtomicUsize::new(0));
        let mut first = ActiveDownloadGuard::new(count.clone());
        let second = ActiveDownloadGuard::new(count.clone());
        first.finish();
        first.finish();
        drop(first);
        assert_eq!(count.load(Ordering::Acquire), 1);
        drop(second);
        assert_eq!(count.load(Ordering::Acquire), 0);
    }

    #[test]
    fn only_unambiguous_https_origins() {
        let url = Url::parse("https://EXAMPLE.org:443/文档?q=1#top").unwrap();
        assert_eq!(destination(&url), Some("example.org"));
        for url in [
            "http://example.org/",
            "file:///C:/foo",
            "https://ok.com@evil.org/",
            "https://:pw@evil.org/",
            "https://example.org:8443/",
            "https://example.org./",
            "https://localhost/",
            "https://127.0.0.1/",
            "https://[::1]/",
            "https://аpple.com/",
            "https://bad..org/",
            "https://-bad.com/",
            "https://example.org/%0d%0A",
            "https://example.org/?x=%00",
            "https://example.org/#%E2%80%AE",
        ] {
            assert!(
                Url::parse(url)
                    .ok()
                    .as_ref()
                    .and_then(destination)
                    .is_none(),
                "{url}"
            );
        }
    }

    #[test]
    fn suggest_only_a_plain_leaf() {
        assert_eq!(
            suggested_name(r"C:\Users\a\下载\表格.xlsx"),
            Some("表格.xlsx")
        );
        for name in [
            "",
            "..",
            "a.txt:secret",
            "a\u{202e}gpj.exe",
            "a\n.txt",
            "a.*",
            "a.",
        ] {
            assert_eq!(suggested_name(name), None);
        }
    }
}
