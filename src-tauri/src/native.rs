use crate::{model::Site, Event, View};
use std::sync::mpsc::{self, Sender};
use std::time::Duration;
use webview2_com::{
    DOMContentLoadedEventHandler, Microsoft::Web::WebView2::Win32::*,
    NavigationCompletedEventHandler, NavigationStartingEventHandler, ProcessFailedEventHandler,
};
use windows_core::Interface;

/// Match the app's shortcuts and notifications before any top-level windows exist.
pub fn set_shell_identity(identifier: &str) {
    use windows_sys::Win32::UI::Shell::SetCurrentProcessExplicitAppUserModelID;
    let id: Vec<u16> = identifier.encode_utf16().chain([0]).collect();
    // SAFETY: the null-terminated identifier is valid for the duration of this call.
    let hr = unsafe { SetCurrentProcessExplicitAppUserModelID(id.as_ptr()) };
    if hr < 0 {
        eprintln!("Windows could not set the app identity ({hr:#x})");
    }
}

/// Tauri supplies ICON_SMALL. Give the taskbar its own large icon from the same EXE.
pub fn set_taskbar_icon(window: &crate::Host) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetWindowLongPtrW, LoadIconW, SendMessageW, GWLP_HINSTANCE, ICON_BIG, WM_SETICON,
    };
    let Ok(hwnd) = window.hwnd() else { return };
    // SAFETY: the window belongs to this executable. LoadIconW returns a shared icon
    // that remains valid for the lifetime of the process and must not be destroyed.
    unsafe {
        let module = GetWindowLongPtrW(hwnd.0, GWLP_HINSTANCE) as *mut std::ffi::c_void;
        if module.is_null() {
            return;
        }
        let id = tauri::utils::platform::WINDOWS_APP_ICON_RESOURCE_ID;
        let icon = LoadIconW(module, id as *const u16);
        if !icon.is_null() {
            SendMessageW(hwnd.0, WM_SETICON, ICON_BIG as usize, icon as isize);
        }
    }
}

pub fn verified(view: &View, expected: crate::storage::Identity, inline: bool) -> bool {
    let (tx, rx) = mpsc::channel();
    if view
        .with_webview(move |native| {
            // Environment7 returns a CoTaskMem-allocated string on the owning UI thread.
            let folder = || -> windows_core::Result<String> {
                unsafe {
                    let env = native.environment().cast::<ICoreWebView2Environment7>()?;
                    let mut path = windows_core::PWSTR::null();
                    env.UserDataFolder(&mut path)?;
                    Ok(webview2_com::take_pwstr(path))
                }
            };
            let _ =
                tx.send(folder().is_ok_and(|path| expected.matches(std::path::Path::new(&path))));
        })
        .is_err()
    {
        return false;
    }
    if inline {
        rx.try_recv() == Ok(true)
    } else {
        rx.recv_timeout(Duration::from_secs(8)) == Ok(true)
    }
}

/// Shared-environment check: the shared user-data folder identity AND the Named
/// Profile name must both match. Never reduces isolation to "same folder".
pub fn verified_shared(view: &View, expected: crate::storage::Identity, name: &str) -> bool {
    let (tx, rx) = mpsc::channel();
    let wanted = name.to_owned();
    if view
        .with_webview(move |native| {
            let check = || -> windows_core::Result<bool> {
                unsafe {
                    let env = native.environment().cast::<ICoreWebView2Environment7>()?;
                    let mut path = windows_core::PWSTR::null();
                    env.UserDataFolder(&mut path)?;
                    let folder = webview2_com::take_pwstr(path);
                    if !expected.matches(std::path::Path::new(&folder)) {
                        return Ok(false);
                    }
                    let core = native.controller().CoreWebView2()?;
                    let profile = core.cast::<ICoreWebView2_13>()?.Profile()?;
                    let mut actual = windows_core::PWSTR::null();
                    profile.ProfileName(&mut actual)?;
                    Ok(webview2_com::take_pwstr(actual) == wanted)
                }
            };
            let _ = tx.send(check().unwrap_or(false));
        })
        .is_err()
    {
        return false;
    }
    rx.recv_timeout(Duration::from_secs(8)) == Ok(true)
}

#[derive(Debug, PartialEq, Eq)]
pub enum Signal {
    Focus,
    Shortcut(Site),
    OpenMail,
    Command(crate::deck::Action),
    History(bool, bool),
    External(tauri::Url),
    Started(u64),
    Document(u64),
    Completed(u64, bool, i32, i32),
    Gone,
    Unresponsive,
    Blocked(String),
}

fn key_signal(key: u32, ctrl: bool, alt: bool, shift: bool) -> Option<Signal> {
    if shift {
        return None;
    }
    use crate::deck::Action;
    match (ctrl, alt, key) {
        (true, false, 0x31..=0x34) => Some(Signal::Shortcut(Site::SOCIAL[(key - 0x31) as usize])),
        (true, false, 0x35) => Some(Signal::OpenMail),
        (true, false, 0x36) => Some(Signal::Shortcut(Site::Muse)),
        (true, false, 0x52) => Some(Signal::Command(Action::Reload)),
        (false, true, 0x25) => Some(Signal::Command(Action::Back)),
        (false, true, 0x27) => Some(Signal::Command(Action::Forward)),
        (false, true, 0x24) => Some(Signal::Command(Action::Home)),
        _ => None,
    }
}

fn is_key_down(kind: COREWEBVIEW2_KEY_EVENT_KIND) -> bool {
    kind == COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN
        || kind == COREWEBVIEW2_KEY_EVENT_KIND_SYSTEM_KEY_DOWN
}

fn external_uri(raw: String, site: Site) -> Option<Signal> {
    if raw.chars().any(char::is_control) {
        return None;
    }
    let url = tauri::Url::parse(&raw).ok()?;
    (url.scheme() == "https"
        && !site.allows(&url)
        && !site.google_entry(&url)
        && url.username().is_empty()
        && url.password().is_none())
    .then_some(Signal::External(url))
}

pub fn navigate(view: &View, site: Site, action: crate::deck::Action) -> Result<(), ()> {
    let home = site.home();
    #[cfg(feature = "smoke")]
    let home = crate::smoke::local_url(site).unwrap_or(home);
    navigate_raw(view, action, home)
}

pub fn navigate_raw(view: &View, action: crate::deck::Action, home: tauri::Url) -> Result<(), ()> {
    use crate::deck::Action;
    if action == Action::Home {
        return view.navigate(home).map_err(|_| ());
    }
    let (tx, rx) = mpsc::channel();
    view.with_webview(move |native| {
        let go = || -> windows_core::Result<()> {
            unsafe {
                let core = native.controller().CoreWebView2()?;
                match action {
                    Action::Back => core.GoBack(),
                    Action::Forward => core.GoForward(),
                    Action::Reload => core.Reload(),
                    _ => unreachable!(),
                }
            }
        };
        let _ = tx.send(go().map_err(|_| ()));
    })
    .map_err(|_| ())?;
    rx.recv_timeout(Duration::from_secs(5)).map_err(|_| ())?
}

pub fn classify_process_failure(kind: COREWEBVIEW2_PROCESS_FAILED_KIND) -> Option<Signal> {
    match kind {
        COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED
        | COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED => Some(Signal::Gone),
        COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_UNRESPONSIVE => Some(Signal::Unresponsive),
        _ => None,
    }
}

// Keep COM interfaces on the UI thread. Only small value types leave the callbacks.
pub type LanguageHeader = std::sync::Arc<std::sync::Mutex<Option<&'static str>>>;
pub fn attach(
    view: &View,
    workspace: crate::workspace::WorkspaceId,
    site: Site,
    instance: u64,
    tx: Sender<Event>,
    header: LanguageHeader,
    gate: crate::notifications::web::Gate,
) -> Result<(), ()> {
    let (done, result) = mpsc::channel();
    view.with_webview(move |native| {
        let notify = tx.clone();
        let scope = workspace.clone();
        let send = move |signal| {
            let _ = tx.send(Event::Browser(workspace.clone(), site, instance, signal));
        };
        let start = send.clone();
        let focus = send.clone();
        let keys = send.clone();
        let history = send.clone();
        let popup = send.clone();
        let document = send.clone();
        let complete = send.clone();
        // SAFETY: the controller belongs to this thread. WebView2 owns the handlers
        // until destruction and none of them retains the controller or webview.
        let install = || -> windows_core::Result<()> {
            unsafe {
                let core = native.controller().CoreWebView2()?;
                crate::notifications::web::install(&core, site, gate, move |notice| {
                    let _ = notify.send(Event::WebNotice(scope.clone(), site, instance, notice));
                });
                let mut token = 0;
                native.controller().add_GotFocus(
                    &webview2_com::FocusChangedEventHandler::create(Box::new(move |_, _| {
                        focus(Signal::Focus);
                        Ok(())
                    })),
                    &mut token,
                )?;
                native.controller().add_AcceleratorKeyPressed(
                    &webview2_com::AcceleratorKeyPressedEventHandler::create(Box::new(
                        move |_, args| {
                            use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
                                GetKeyState, VK_CONTROL, VK_MENU, VK_SHIFT,
                            };
                            if let Some(a) = args {
                                let mut kind = Default::default();
                                a.KeyEventKind(&mut kind)?;
                                if is_key_down(kind) {
                                    let mut status = Default::default();
                                    a.PhysicalKeyStatus(&mut status)?;
                                    if status.WasKeyDown.as_bool() {
                                        return Ok(());
                                    }
                                    let mut key = 0;
                                    a.VirtualKey(&mut key)?;
                                    let held = |vk: u16| GetKeyState(i32::from(vk)) < 0;
                                    if let Some(signal) = key_signal(
                                        key,
                                        held(VK_CONTROL),
                                        held(VK_MENU),
                                        held(VK_SHIFT),
                                    ) {
                                        a.SetHandled(true)?;
                                        keys(signal);
                                    }
                                }
                            }
                            Ok(())
                        },
                    )),
                    &mut token,
                )?;
                core.add_HistoryChanged(
                    &webview2_com::HistoryChangedEventHandler::create(Box::new(
                        move |sender, _| {
                            if let Some(sender) = sender {
                                let mut back = Default::default();
                                let mut forward = Default::default();
                                sender.CanGoBack(&mut back)?;
                                sender.CanGoForward(&mut forward)?;
                                history(Signal::History(back.as_bool(), forward.as_bool()));
                            }
                            Ok(())
                        },
                    )),
                    &mut token,
                )?;
                core.add_NewWindowRequested(
                    &webview2_com::NewWindowRequestedEventHandler::create(Box::new(
                        move |_, args| {
                            if let Some(a) = args {
                                a.SetHandled(true)?;
                                let mut user = Default::default();
                                a.IsUserInitiated(&mut user)?;
                                if user.as_bool() {
                                    let mut uri = windows_core::PWSTR::null();
                                    a.Uri(&mut uri)?;
                                    if let Some(event) =
                                        external_uri(webview2_com::take_pwstr(uri), site)
                                    {
                                        popup(event);
                                    }
                                }
                            }
                            Ok(())
                        },
                    )),
                    &mut token,
                )?;
                // Only document navigations need the language override. Filtering ALL
                // resources made every JS/CSS/image/XHR synchronously round-trip to the
                // Rust UI thread, queueing request handlers during tab switches.
                core.AddWebResourceRequestedFilter(
                    windows_core::w!("*"),
                    COREWEBVIEW2_WEB_RESOURCE_CONTEXT_DOCUMENT,
                )?;
                core.add_WebResourceRequested(
                    &webview2_com::WebResourceRequestedEventHandler::create(Box::new(
                        move |_, args| {
                            let language = *header.lock().unwrap();
                            if let (Some(args), Some(value)) = (args, language) {
                                args.Request()?.Headers()?.SetHeader(
                                    windows_core::w!("Accept-Language"),
                                    &windows_core::HSTRING::from(value),
                                )?;
                            }
                            Ok(())
                        },
                    )),
                    &mut token,
                )?;
                core.add_NavigationStarting(
                    &NavigationStartingEventHandler::create(Box::new(move |_, args| {
                        if let Some(a) = args {
                            let mut cancelled = Default::default();
                            a.Cancel(&mut cancelled)?;
                            if cancelled.as_bool() {
                                // Wry already denied the foreign origin. Only an explicit
                                // user navigation is eligible for the OS confirmation.
                                let mut user = Default::default();
                                let mut redirected = Default::default();
                                a.IsUserInitiated(&mut user)?;
                                a.IsRedirected(&mut redirected)?;
                                if user.as_bool() && !redirected.as_bool() {
                                    let mut uri = windows_core::PWSTR::null();
                                    a.Uri(&mut uri)?;
                                    if let Some(event) =
                                        external_uri(webview2_com::take_pwstr(uri), site)
                                    {
                                        start(event);
                                    }
                                }
                            } else {
                                let mut id = 0;
                                a.NavigationId(&mut id)?;
                                start(Signal::Started(id));
                            }
                        }
                        Ok(())
                    })),
                    &mut token,
                )?;
                core.cast::<ICoreWebView2_2>()?.add_DOMContentLoaded(
                    &DOMContentLoadedEventHandler::create(Box::new(move |_, args| {
                        if let Some(a) = args {
                            let mut id = 0;
                            a.NavigationId(&mut id)?;
                            document(Signal::Document(id));
                        }
                        Ok(())
                    })),
                    &mut token,
                )?;
                core.add_NavigationCompleted(
                    &NavigationCompletedEventHandler::create(Box::new(move |_, args| {
                        if let Some(a) = args {
                            let mut id = 0;
                            a.NavigationId(&mut id)?;
                            let mut success = Default::default();
                            a.IsSuccess(&mut success)?;
                            let mut code = Default::default();
                            a.WebErrorStatus(&mut code)?;
                            let mut http = 0;
                            if let Ok(v2) = a.cast::<ICoreWebView2NavigationCompletedEventArgs2>() {
                                let _ = v2.HttpStatusCode(&mut http);
                            }
                            complete(Signal::Completed(id, success.as_bool(), http, code.0));
                        }
                        Ok(())
                    })),
                    &mut token,
                )?;
                core.add_ProcessFailed(
                    &ProcessFailedEventHandler::create(Box::new(move |_, args| {
                        if let Some(a) = args {
                            let mut kind = Default::default();
                            a.ProcessFailedKind(&mut kind)?;
                            if let Some(signal) = classify_process_failure(kind) {
                                send(signal);
                            }
                        }
                        Ok(())
                    })),
                    &mut token,
                )?;
                Ok(())
            }
        };
        let _ = done.send(install().map_err(|_| ()));
    })
    .map_err(|_| ())?;
    result
        .recv_timeout(Duration::from_secs(8))
        .map_err(|_| ())?
}

/// Attaches language header, Ctrl+1..4 and Ctrl+6 return shortcuts, and safe external link
/// interception to an embedded isolated webmail WebView2 child.
pub fn attach_webmail(
    view: &View,
    workspace: crate::workspace::WorkspaceId,
    instance: u64,
    tx: Sender<Event>,
    header: LanguageHeader,
    allowed_origin: tauri::Url,
    gmail_mode: bool,
) -> Result<(), ()> {
    let (done, result) = mpsc::channel();
    view.with_webview(move |native| {
        let keys_tx = tx.clone();
        let popup_tx = tx.clone();
        let start_tx = tx.clone();
        let complete_tx = tx.clone();
        let fail_tx = tx;
        let start_ws = workspace.clone();
        let complete_ws = workspace.clone();
        let fail_ws = workspace;
        let nav_origin = allowed_origin.origin();
        let install = || -> windows_core::Result<()> {
            unsafe {
                let core = native.controller().CoreWebView2()?;
                let mut token = 0;
                native.controller().add_AcceleratorKeyPressed(
                    &webview2_com::AcceleratorKeyPressedEventHandler::create(Box::new(
                        move |_, args| {
                            use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
                                GetKeyState, VK_CONTROL, VK_MENU, VK_SHIFT,
                            };
                            if let Some(a) = args {
                                let mut kind = Default::default();
                                a.KeyEventKind(&mut kind)?;
                                if is_key_down(kind) {
                                    let mut status = Default::default();
                                    a.PhysicalKeyStatus(&mut status)?;
                                    if status.WasKeyDown.as_bool() {
                                        return Ok(());
                                    }
                                    let mut key = 0;
                                    a.VirtualKey(&mut key)?;
                                    let held = |vk: u16| GetKeyState(i32::from(vk)) < 0;
                                    if let Some(Signal::Shortcut(site)) = key_signal(
                                        key,
                                        held(VK_CONTROL),
                                        held(VK_MENU),
                                        held(VK_SHIFT),
                                    ) {
                                        a.SetHandled(true)?;
                                        let _ = keys_tx.send(Event::WebmailShortcut(site));
                                    }
                                }
                            }
                            Ok(())
                        },
                    )),
                    &mut token,
                )?;
                core.add_NewWindowRequested(
                    &webview2_com::NewWindowRequestedEventHandler::create(Box::new(
                        move |sender, args| {
                            if let Some(a) = args {
                                a.SetHandled(true)?;
                                let mut user = Default::default();
                                a.IsUserInitiated(&mut user)?;
                                if user.as_bool() {
                                    let mut uri = windows_core::PWSTR::null();
                                    a.Uri(&mut uri)?;
                                    let raw = webview2_com::take_pwstr(uri);
                                    if !raw.chars().any(char::is_control) {
                                        if let Ok(url) = tauri::Url::parse(&raw) {
                                            if gmail_mode && crate::manager::allows_gmail_url(&url)
                                            {
                                                if let Some(core_view) = sender {
                                                    let _ = core_view.Navigate(
                                                        &windows_core::HSTRING::from(url.as_str()),
                                                    );
                                                }
                                            } else if url.scheme() == "https"
                                                && url.origin() != nav_origin
                                                && url.username().is_empty()
                                                && url.password().is_none()
                                            {
                                                let _ = popup_tx.send(Event::WebmailExternal(url));
                                            }
                                        }
                                    }
                                }
                            }
                            Ok(())
                        },
                    )),
                    &mut token,
                )?;
                core.AddWebResourceRequestedFilter(
                    windows_core::w!("*"),
                    COREWEBVIEW2_WEB_RESOURCE_CONTEXT_DOCUMENT,
                )?;
                core.add_WebResourceRequested(
                    &webview2_com::WebResourceRequestedEventHandler::create(Box::new(
                        move |_, args| {
                            let language = *header.lock().unwrap();
                            if let (Some(args), Some(value)) = (args, language) {
                                args.Request()?.Headers()?.SetHeader(
                                    windows_core::w!("Accept-Language"),
                                    &windows_core::HSTRING::from(value),
                                )?;
                            }
                            Ok(())
                        },
                    )),
                    &mut token,
                )?;
                core.add_NavigationStarting(
                    &NavigationStartingEventHandler::create(Box::new(move |_, args| {
                        if let Some(a) = args {
                            let mut cancelled = Default::default();
                            a.Cancel(&mut cancelled)?;
                            if !cancelled.as_bool() {
                                let mut id = 0;
                                a.NavigationId(&mut id)?;
                                let _ = start_tx.send(Event::WebmailSignal(
                                    start_ws.clone(),
                                    instance,
                                    Signal::Started(id),
                                ));
                            }
                        }
                        Ok(())
                    })),
                    &mut token,
                )?;
                core.add_NavigationCompleted(
                    &NavigationCompletedEventHandler::create(Box::new(move |_, args| {
                        if let Some(a) = args {
                            let mut id = 0;
                            a.NavigationId(&mut id)?;
                            let mut success = Default::default();
                            a.IsSuccess(&mut success)?;
                            let mut code = Default::default();
                            a.WebErrorStatus(&mut code)?;
                            let mut http = 0;
                            if let Ok(v2) = a.cast::<ICoreWebView2NavigationCompletedEventArgs2>() {
                                let _ = v2.HttpStatusCode(&mut http);
                            }
                            let _ = complete_tx.send(Event::WebmailSignal(
                                complete_ws.clone(),
                                instance,
                                Signal::Completed(id, success.as_bool(), http, code.0),
                            ));
                        }
                        Ok(())
                    })),
                    &mut token,
                )?;
                core.add_ProcessFailed(
                    &ProcessFailedEventHandler::create(Box::new(move |_, args| {
                        if let Some(a) = args {
                            let mut kind = Default::default();
                            a.ProcessFailedKind(&mut kind)?;
                            if let Some(signal) = classify_process_failure(kind) {
                                let _ = fail_tx.send(Event::WebmailSignal(
                                    fail_ws.clone(),
                                    instance,
                                    signal,
                                ));
                            }
                        }
                        Ok(())
                    })),
                    &mut token,
                )?;
                Ok(())
            }
        };
        let _ = done.send(install().map_err(|_| ()));
    })
    .map_err(|_| ())?;
    result
        .recv_timeout(Duration::from_secs(8))
        .map_err(|_| ())?
}

fn request_visibility(view: &View) -> Result<mpsc::Receiver<Result<bool, ()>>, ()> {
    let (tx, rx) = mpsc::channel();
    view.with_webview(move |native| {
        let mut state = Default::default();
        // SAFETY: IsVisible writes one BOOL on the owning thread.
        let result = unsafe { native.controller().IsVisible(&mut state) }
            .map(|_| state.as_bool())
            .map_err(|_| ());
        let _ = tx.send(result);
    })
    .map_err(|_| ())?;
    Ok(rx)
}

#[cfg(feature = "smoke")]
pub fn visible(view: &View) -> Result<bool, ()> {
    request_visibility(view)?
        .recv_timeout(Duration::from_secs(5))
        .map_err(|_| ())?
}

/// Wry dispatches with_webview inline on its UI thread. Never block that thread.
pub fn visible_now(view: &View) -> Result<bool, ()> {
    request_visibility(view)?.try_recv().map_err(|_| ())?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_shortcuts_and_external_origins() {
        for (i, site) in Site::SOCIAL.into_iter().enumerate() {
            assert_eq!(
                key_signal(49 + i as u32, true, false, false),
                Some(Signal::Shortcut(site))
            );
        }
        assert_eq!(
            key_signal(0x52, true, false, false),
            Some(Signal::Command(crate::deck::Action::Reload))
        );
        assert_eq!(
            key_signal(0x25, false, true, false),
            Some(Signal::Command(crate::deck::Action::Back))
        );
        assert_eq!(
            key_signal(0x27, false, true, false),
            Some(Signal::Command(crate::deck::Action::Forward))
        );
        assert_eq!(
            key_signal(0x24, false, true, false),
            Some(Signal::Command(crate::deck::Action::Home))
        );
        assert_eq!(key_signal(0x35, true, false, false), Some(Signal::OpenMail));
        assert_eq!(
            key_signal(0x36, true, false, false),
            Some(Signal::Shortcut(Site::Muse))
        );
        assert!(is_key_down(COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN));
        assert!(is_key_down(COREWEBVIEW2_KEY_EVENT_KIND_SYSTEM_KEY_DOWN));
        assert!(!is_key_down(COREWEBVIEW2_KEY_EVENT_KIND_KEY_UP));
        for args in [
            (48, true, false, false),
            (55, true, false, false),
            (53, true, true, false),
            (53, true, false, true),
            (49, false, false, false),
            (49, true, true, false),
            (49, true, false, true),
            (0x25, true, false, false),
            (0x24, false, false, false),
            (0x52, false, true, false),
        ] {
            assert!(key_signal(args.0, args.1, args.2, args.3).is_none());
        }
        for raw in [
            "https://x.com/",
            "http://example.org",
            "javascript:void(0)",
            "https://name@example.org",
            "https://example.org/\n",
        ] {
            assert!(external_uri(raw.into(), Site::X).is_none());
        }
        assert!(external_uri("https://example.org/".into(), Site::X).is_some());
        assert!(external_uri("https://accounts.google.com/".into(), Site::Muse).is_none());
    }

    #[test]
    fn maps_process_failure_kinds_to_signals() {
        assert_eq!(
            classify_process_failure(COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED),
            Some(Signal::Gone)
        );
        assert_eq!(
            classify_process_failure(COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED),
            Some(Signal::Gone)
        );
        assert_eq!(
            classify_process_failure(COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_UNRESPONSIVE),
            Some(Signal::Unresponsive)
        );
        assert_eq!(
            classify_process_failure(COREWEBVIEW2_PROCESS_FAILED_KIND_FRAME_RENDER_PROCESS_EXITED),
            None
        );
        assert_eq!(
            classify_process_failure(COREWEBVIEW2_PROCESS_FAILED_KIND_GPU_PROCESS_EXITED),
            None
        );
    }
}
