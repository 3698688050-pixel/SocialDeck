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

/// Freeze a hidden renderer after the LOW-memory target has settled. DOM and
/// scroll state are retained. Skipped unless explicitly enabled so existing
/// background-site behavior remains unchanged by default.
pub fn suspend_hidden(view: &View) -> bool {
    if std::env::var_os("SOCIALDECK_SUSPEND_HIDDEN").is_none() {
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
    if std::env::var_os("SOCIALDECK_SUSPEND_HIDDEN").is_none() {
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
    let (tx, rx) = mpsc::channel();
    if view
        .with_webview(move |native| {
            let handles = || -> windows_core::Result<Vec<OwnedHandle>> {
                // SAFETY: GetProcessInfos is scoped to the verified environment.
                // Take ownership immediately so a queued PID cannot be reused.
                unsafe {
                    let mut visible = Default::default();
                    native.controller().IsVisible(&mut visible)?;
                    if visible.as_bool() {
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
                        let mut pid = 0;
                        infos.GetValueAtIndex(i)?.ProcessId(&mut pid)?;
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
