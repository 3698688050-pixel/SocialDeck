//! Theme the dedicated Gmail controller without touching messages, scripts or account settings.
use crate::{
    settings::{SettingsStore, Theme},
    Host, View,
};
use tauri::Manager;
use webview2_com::{
    CallDevToolsProtocolMethodCompletedHandler, Microsoft::Web::WebView2::Win32::*,
};
use windows_core::Interface;

fn dark(theme: Theme, system_dark: bool) -> bool {
    match theme {
        Theme::Dark => true,
        Theme::Light => false,
        Theme::System => system_dark,
    }
}

#[cfg(feature = "smoke")]
pub(crate) static APPLIED: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

/// Queue the native update on the controller's UI thread. No navigation, no
/// synchronous waits, and no dependency on the Gmail DOM or on WebView labels.
pub(crate) fn sync(host: &Host, view: &View) {
    let Ok(prefs) = host.state::<SettingsStore>().current() else {
        return;
    };
    let is_dark = dark(
        prefs.theme,
        prefs.theme == Theme::System && matches!(host.theme(), Ok(tauri::Theme::Dark)),
    );
    let _ = view.with_webview(move |native| {
        // SAFETY: WebView2 references are used only on their owning UI thread.
        unsafe {
            let controller = native.controller();
            if let Ok(ctrl) = controller.cast::<ICoreWebView2Controller2>() {
                let (r, g, b) = if is_dark { (8, 9, 10) } else { (249, 251, 252) };
                let _ = ctrl.SetDefaultBackgroundColor(COREWEBVIEW2_COLOR {
                    A: 255,
                    R: r,
                    G: g,
                    B: b,
                });
            }
            let Ok(core) = controller.CoreWebView2() else {
                return;
            };
            if let Ok(profile) = core.cast::<ICoreWebView2_13>().and_then(|c| c.Profile()) {
                let scheme = if is_dark {
                    COREWEBVIEW2_PREFERRED_COLOR_SCHEME_DARK
                } else {
                    COREWEBVIEW2_PREFERRED_COLOR_SCHEME_LIGHT
                };
                let _ = profile.SetPreferredColorScheme(scheme);
            }

            // A color preference alone leaves fixed white surfaces unchanged.
            // Only send the rendering flag; WebView2 does not need a debug port.
            // On older runtimes keep the profile preference even if this fails.
            let params = if is_dark {
                windows_core::w!("{\"enabled\":true}")
            } else {
                windows_core::w!("{\"enabled\":false}")
            };
            let done =
                CallDevToolsProtocolMethodCompletedHandler::create(Box::new(move |result, _| {
                    if result.is_err() {
                        eprintln!("Gmail automatic color adjustment is unavailable");
                    } else {
                        #[cfg(feature = "smoke")]
                        APPLIED.store(
                            if is_dark { 2 } else { 1 },
                            std::sync::atomic::Ordering::Release,
                        );
                    }
                    Ok(())
                }));
            if core
                .CallDevToolsProtocolMethod(
                    windows_core::w!("Emulation.setAutoDarkModeOverride"),
                    params,
                    &done,
                )
                .is_err()
            {
                eprintln!("Gmail automatic color adjustment could not be requested");
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fixed_themes_override_the_system_and_auto_tracks_it() {
        for system in [false, true] {
            assert!(dark(Theme::Dark, system));
            assert!(!dark(Theme::Light, system));
            assert_eq!(dark(Theme::System, system), system);
        }
    }
}
