//! Keep a single sign-in window tied to its originating site instance.
use super::{NewWindowResponse, Site, Tab, WebviewUrl};
use crate::storage::Identity;
use tauri::{webview::NewWindowFeatures, AppHandle, Manager, Url, WebviewWindowBuilder, Wry};

fn label(instance: u64) -> String {
    format!("login-{instance}")
}

impl Drop for Tab {
    fn drop(&mut self) {
        if let Some(login) = self
            .view
            .app_handle()
            .get_webview_window(&label(self.instance))
        {
            let _ = login.destroy();
        }
    }
}

pub(super) fn handler(
    app: AppHandle,
    site: Site,
    instance: u64,
    identity: Identity,
    shared_profile: Option<String>,
    blocked: impl Fn(&Url) + Clone + Send + Sync + 'static,
) -> impl Fn(Url, NewWindowFeatures) -> NewWindowResponse<Wry> + Send {
    move |url, features| {
        // Wry defers this callback. A retry or workspace switch may have removed the opener.
        let Some(opener) = app.get_webview(&format!("{}-{instance}", site.label())) else {
            return NewWindowResponse::Deny;
        };
        let reserved = url.as_str() == "about:blank";
        let google = reserved || site.google_entry(&url);
        if (google && !opener.url().is_ok_and(|source| site.muse_origin(&source)))
            || (!google && !site.allows_auth_window(&url))
        {
            blocked(&url);
            return NewWindowResponse::Deny;
        }
        let label = label(instance);
        if let Some(existing) = app.get_webview_window(&label) {
            if existing.is_visible().unwrap_or(false) {
                let _ = existing.unminimize();
                let _ = existing.set_focus();
            }
            return NewWindowResponse::Deny;
        }
        let report = blocked.clone();
        // A blank reservation has no trusted destination yet. Only Google can
        // unlock the return to Muse, and the window stays hidden until commit.
        let started = std::cell::Cell::new(false);
        let (ready, pending) = std::sync::mpsc::channel();
        let reject = ready.clone();
        // WebView2 supplies the opener's environment. Do not navigate to the sign-in
        // URL manually: WebView2 must deliver the original request and opener.
        let builder = WebviewWindowBuilder::new(
            &app,
            &label,
            WebviewUrl::External("about:blank".parse().unwrap()),
        )
        .window_features(features)
        .title(if google {
            "SocialDeck · Muse — Google"
        } else {
            "SocialDeck · Muse — Meta"
        })
        .visible(!google && !cfg!(feature = "smoke"))
        .on_navigation(move |target| {
            if target.as_str() == "about:blank" {
                return !started.get();
            }
            if google && site.google_login(target) {
                started.set(true);
                return true;
            }
            // A validated relay can run only before Google, never reveal the
            // hidden window or grant permission to navigate back to Muse.
            if google && !started.get() && site.google_entry(target) {
                return true;
            }
            if (google && started.get() && site.muse_origin(target))
                || (!google && site.allows(target))
            {
                return true;
            }
            if google && !started.get() {
                let _ = reject.send(false);
            }
            report(target);
            false
        })
        .on_page_load(move |_, page| {
            if google && site.google_login(page.url()) {
                let _ = ready.send(true);
            }
        })
        .on_download(|_, _| false)
        .on_new_window(|_, _| NewWindowResponse::Deny);
        // Exercise show() in the isolated test without taking desktop focus.
        #[cfg(feature = "smoke")]
        let builder = builder
            .position(-32000.0, -32000.0)
            .skip_taskbar(true)
            .focused(false);
        let _binding = crate::shared_env::binding(&label, shared_profile.as_deref());
        let Ok(window) = builder.build() else {
            blocked(&url);
            return NewWindowResponse::Deny;
        };
        let verified =
            crate::shared_env::verified(window.as_ref(), identity, shared_profile.as_deref(), true);
        if !verified || !close_with_document(&window) {
            let _ = window.destroy();
            blocked(&url);
            return NewWindowResponse::Deny;
        }
        if google {
            // Release the single login slot if the opener never assigns a URL.
            let popup = window.clone();
            std::thread::spawn(move || {
                match pending.recv_timeout(std::time::Duration::from_secs(30)) {
                    Ok(true) => {
                        let _ = popup.show();
                        if !cfg!(feature = "smoke") {
                            let _ = popup.set_focus();
                        }
                    }
                    Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => (),
                    _ => {
                        let _ = popup.destroy();
                    }
                }
            });
        }
        NewWindowResponse::Create { window }
    }
}

// Wry closes the child HWND on window.close(), but Tauri still owns the outer
// window. Release that too so another login can use the same instance label.
fn close_with_document(window: &tauri::WebviewWindow) -> bool {
    let app = window.app_handle().clone();
    let label = window.label().to_owned();
    let (tx, rx) = std::sync::mpsc::channel();
    let install = window.with_webview(move |native| {
        let handler =
            webview2_com::WindowCloseRequestedEventHandler::create(Box::new(move |_, _| {
                if let Some(login) = app.get_webview_window(&label) {
                    let _ = login.close();
                }
                Ok(())
            }));
        // SAFETY: Tauri invokes this on the controller's UI thread. The handler
        // retains no controller reference and is released with the WebView.
        let result = unsafe {
            native.controller().CoreWebView2().and_then(|core| {
                let mut token = 0;
                core.add_WindowCloseRequested(&handler, &mut token)
            })
        };
        let _ = tx.send(result.is_ok());
    });
    install.is_ok() && rx.try_recv() == Ok(true)
}
