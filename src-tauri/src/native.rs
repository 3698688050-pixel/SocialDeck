use crate::{model::Site, Event, View};
use std::sync::mpsc::{self, Sender};
use std::time::Duration;
use webview2_com::{
    DOMContentLoadedEventHandler, Microsoft::Web::WebView2::Win32::*,
    NavigationCompletedEventHandler, NavigationStartingEventHandler, ProcessFailedEventHandler,
};
use windows_core::Interface;

#[derive(Debug, PartialEq, Eq)]
pub enum Signal {
    Started(u64),
    Document(u64),
    Completed(u64, bool, i32, i32),
    Gone,
    Unresponsive,
    Blocked(String),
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
pub fn attach(view: &View, site: Site, instance: u64, tx: Sender<Event>) -> Result<(), ()> {
    let (done, result) = mpsc::channel();
    view.with_webview(move |native| {
        let send = move |signal| {
            let _ = tx.send(Event::Browser(site, instance, signal));
        };
        let start = send.clone();
        let document = send.clone();
        let complete = send.clone();
        // SAFETY: the controller belongs to this thread. WebView2 owns the handlers
        // until destruction and none of them retains the controller or webview.
        let install = || -> windows_core::Result<()> {
            unsafe {
                let core = native.controller().CoreWebView2()?;
                let mut token = 0;
                core.add_NavigationStarting(
                    &NavigationStartingEventHandler::create(Box::new(move |_, args| {
                        if let Some(a) = args {
                            let mut cancelled = Default::default();
                            a.Cancel(&mut cancelled)?;
                            if !cancelled.as_bool() {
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

// Target the documented low-memory mode only for background pages. It does
// not suspend the page. Older runtimes keep their default behaviour.
pub fn background(view: &View, low: bool) -> bool {
    let (tx, rx) = mpsc::channel();
    let requested = if low {
        COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW
    } else {
        COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL
    };
    if view
        .with_webview(move |native| {
            let apply = || -> windows_core::Result<bool> {
                // SAFETY: the COM calls stay on the UI thread, with no retained handles.
                unsafe {
                    let core = native
                        .controller()
                        .CoreWebView2()?
                        .cast::<ICoreWebView2_19>()?;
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
