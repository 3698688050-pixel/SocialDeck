//! Idle WebViews keep their own data folders, renderer sandbox and live connections.
use crate::View;
use std::{
    os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle},
    sync::mpsc,
    time::Duration,
};
use webview2_com::Microsoft::Web::WebView2::Win32::*;
use windows_core::Interface;
use windows_sys::Win32::System::{
    ProcessStatus::K32EmptyWorkingSet,
    Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SET_QUOTA},
};

// Avoid speculative documents and prefer compact JS heaps. No hard heap cap:
// complex conversations and media must be able to grow. These hints are optional.
pub const BROWSER_ARGS: &str = concat!(
    "--disable-features=msWebOOUI,msPdfOOUI,BackForwardCache,Prerender2,SpareRendererForSitePerProcess ",
    "--js-flags=--optimize-for-size"
);
const BROWSER_ARGS_DEFAULT_JS: &str =
    "--disable-features=msWebOOUI,msPdfOOUI,BackForwardCache,Prerender2,SpareRendererForSitePerProcess";

pub fn browser_args() -> &'static str {
    if std::env::var("SOCIALDECK_JS_OPTIMIZE_SIZE").as_deref() == Ok("0") {
        BROWSER_ARGS_DEFAULT_JS
    } else {
        BROWSER_ARGS
    }
}

/// The local React shell only draws controls. Keep hardware acceleration on
/// for third-party pages, including Gmail editors, media and video calls.
pub fn shell_args() -> String {
    format!("{} --disable-gpu", browser_args())
}

/// Gmail is a heavy SPA where `--optimize-for-size` slows JIT compilation for
/// opening messages and initializing the reply editor. Default it off for Gmail
/// unless explicitly overridden via `SOCIALDECK_JS_OPTIMIZE_SIZE`.
pub fn webmail_browser_args(gmail_mode: bool) -> &'static str {
    match std::env::var("SOCIALDECK_JS_OPTIMIZE_SIZE").as_deref() {
        Ok("0") => BROWSER_ARGS_DEFAULT_JS,
        Ok("1") => BROWSER_ARGS,
        _ if gmail_mode => BROWSER_ARGS_DEFAULT_JS,
        _ => BROWSER_ARGS,
    }
}

pub fn target(view: &View, low: bool) -> bool {
    let requested = if low {
        COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW
    } else {
        COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL
    };
    let (tx, rx) = mpsc::channel();
    if view
        .with_webview(move |native| {
            // SAFETY: controller and COM interfaces stay on the UI thread.
            let apply = || -> windows_core::Result<bool> {
                unsafe {
                    let controller = native.controller();
                    let mut visible = Default::default();
                    controller.IsVisible(&mut visible)?;
                    if low && visible.as_bool() {
                        return Ok(false);
                    }
                    let core = controller.CoreWebView2()?.cast::<ICoreWebView2_19>()?;
                    core.SetMemoryUsageTargetLevel(requested)?;
                    let mut actual = Default::default();
                    core.MemoryUsageTargetLevel(&mut actual)?;
                    Ok(actual == requested)
                }
            };
            let _ = tx.send(apply().unwrap_or(false));
        })
        .is_err()
    {
        return false;
    }
    rx.recv_timeout(Duration::from_secs(2)).unwrap_or(false)
}

pub fn suspension_enabled() -> bool {
    static ENABLED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ENABLED.get_or_init(|| std::env::var("SOCIALDECK_SUSPEND_HIDDEN").as_deref() == Ok("1"))
}

/// Freeze a hidden renderer after the LOW-memory target has settled. DOM and
/// scroll state are retained. Skipped unless explicitly enabled so existing
/// background-site behavior remains unchanged by default.
pub fn suspend_hidden(view: &View) -> bool {
    if !suspension_enabled() {
        return false;
    }
    let (tx, rx) = mpsc::channel();
    if view
        .with_webview(move |native| {
            let send = tx.clone();
            let ok = (|| -> windows_core::Result<()> {
                unsafe {
                    let controller = native.controller();
                    let mut visible = Default::default();
                    controller.IsVisible(&mut visible)?;
                    if visible.as_bool() {
                        return Ok(());
                    }
                    let core = controller.CoreWebView2()?.cast::<ICoreWebView2_3>()?;
                    core.TrySuspend(&webview2_com::TrySuspendCompletedHandler::create(Box::new(
                        move |hr, success| {
                            if !success || hr.is_err() {
                                // Surface why the freeze was refused (diagnostics only;
                                // fixed text, never page content or URLs).
                                eprintln!(
                                    "SOCIALDECK_TRY_SUSPEND failed success={success} hr={hr:?}"
                                );
                            }
                            let _ = send.send(hr.is_ok() && success);
                            Ok(())
                        },
                    )))?;
                }
                Ok(())
            })();
            if ok.is_err() {
                let _ = tx.send(false);
            }
        })
        .is_err()
    {
        return false;
    }
    rx.recv_timeout(Duration::from_secs(2)).unwrap_or(false)
}

pub fn resume(view: &View) -> bool {
    if !suspension_enabled() {
        return false;
    }
    view.with_webview(|native| {
        if let Ok(core) = unsafe {
            native
                .controller()
                .CoreWebView2()
                .and_then(|c| c.cast::<ICoreWebView2_3>())
        } {
            let _ = unsafe { core.Resume() };
        }
    })
    .is_ok()
}

// Give Windows cold pages once per hidden interval, without suspending scripts.
// This only affects residency. Closing an explicitly selected idle view is what
// releases the environment's allocations. Never enumerate unrelated processes.
pub fn trim_hidden(view: &View) {
    trim_environment(view, Trim::Hidden);
}

/// The local shell loads the JS bundle and startup resources only once. Return
/// its cold startup pages once, never on a timer loop.
pub fn trim_startup_shell(view: &View) {
    if view.label() == "shell" {
        trim_environment(view, Trim::Shell);
    }
}

/// After first navigation, return startup pages from the browser and services
/// only. Leave the live page renderer and compositor working sets untouched.
pub fn trim_startup_services(view: &View) {
    trim_environment(view, Trim::Services);
}

#[derive(Clone, Copy, PartialEq)]
enum Trim {
    Hidden,
    Shell,
    Services,
}

fn trim_environment(view: &View, scope: Trim) {
    // A shared environment's GetProcessInfos lists every webview's processes, so
    // never trim another tab's renderer. The shell has its own environment and
    // the startup service pass already excludes all renderers and GPU processes.
    if crate::shared_env::enabled() && scope == Trim::Hidden {
        return;
    }
    let (tx, rx) = mpsc::channel();
    if view
        .with_webview(move |native| {
            let handles = || -> windows_core::Result<Vec<OwnedHandle>> {
                // SAFETY: GetProcessInfos is scoped to the verified environment.
                // Take ownership immediately so a queued PID cannot be reused.
                unsafe {
                    let mut visible = Default::default();
                    native.controller().IsVisible(&mut visible)?;
                    if scope == Trim::Hidden && visible.as_bool() {
                        return Ok(Vec::new());
                    }
                    let infos = native
                        .environment()
                        .cast::<ICoreWebView2Environment8>()?
                        .GetProcessInfos()?;
                    let mut count = 0;
                    infos.Count(&mut count)?;
                    let mut result = Vec::new();
                    for i in 0..count {
                        let info = infos.GetValueAtIndex(i)?;
                        if scope == Trim::Services {
                            let mut kind = Default::default();
                            info.Kind(&mut kind)?;
                            if kind != COREWEBVIEW2_PROCESS_KIND_BROWSER
                                && kind != COREWEBVIEW2_PROCESS_KIND_UTILITY
                            {
                                continue;
                            }
                        }
                        let mut pid = 0;
                        info.ProcessId(&mut pid)?;
                        if pid <= 0 || pid as u32 == std::process::id() {
                            continue;
                        }
                        let handle = OpenProcess(
                            PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SET_QUOTA,
                            0,
                            pid as u32,
                        );
                        if !handle.is_null() {
                            result.push(OwnedHandle::from_raw_handle(handle));
                        }
                    }
                    Ok(result)
                }
            };
            let _ = tx.send(handles().unwrap_or_default());
        })
        .is_err()
    {
        return;
    }
    if let Ok(handles) = rx.recv_timeout(Duration::from_secs(1)) {
        for handle in handles {
            // SAFETY: the manager serializes visibility changes until we return.
            unsafe {
                let _ = K32EmptyWorkingSet(handle.as_raw_handle());
            }
        }
    }
}

/// An unknown controller state must never authorize discarding a tab.
pub fn quiet_and_hidden(view: &View) -> bool {
    let (tx, rx) = mpsc::channel();
    if view
        .with_webview(move |native| {
            let check = || -> windows_core::Result<bool> {
                // SAFETY: read only controller state on its owning thread.
                unsafe {
                    let controller = native.controller();
                    let mut visible = Default::default();
                    controller.IsVisible(&mut visible)?;
                    let mut playing = Default::default();
                    controller
                        .CoreWebView2()?
                        .cast::<ICoreWebView2_8>()?
                        .IsDocumentPlayingAudio(&mut playing)?;
                    Ok(!visible.as_bool() && !playing.as_bool())
                }
            };
            let _ = tx.send(check().unwrap_or(false));
        })
        .is_err()
    {
        return false;
    }
    rx.recv_timeout(Duration::from_secs(1)).unwrap_or(false)
}
