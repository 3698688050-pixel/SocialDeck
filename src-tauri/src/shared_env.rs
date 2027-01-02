//! WebView2 shares the browser process for controllers using the same data folder
//! and browser options. Wry creates the environment on its COM-initialized UI thread.
//! The default remains isolated to preserve existing accounts.
use crate::{memory, native, storage::Profile, Host, View};
use std::{path::PathBuf, sync::OnceLock};
use tauri::{
    webview::{NewWindowResponse, WebviewBuilder},
    PhysicalPosition, PhysicalSize, WebviewUrl,
};

static SHARED: OnceLock<Profile> = OnceLock::new();

pub fn enabled() -> bool {
    std::env::var("SOCIALDECK_ENV_MODE").as_deref() == Ok("shared")
}

pub fn init(profile: Profile) {
    // Hold the verified directory handles throughout the lifetime of the environment.
    assert!(SHARED.set(profile).is_ok());
}

pub fn directory(profile: &Profile) -> PathBuf {
    SHARED.get().unwrap_or(profile).path.clone()
}

pub fn binding(label: &str, name: Option<&str>) -> Option<tauri_runtime_wry::ProfileBinding> {
    name.map(|name| tauri_runtime_wry::bind_profile(label, name))
}

pub fn verified(
    view: &View,
    expected: crate::storage::Identity,
    name: Option<&str>,
    inline: bool,
) -> bool {
    match (SHARED.get(), name) {
        (Some(folder), Some(name)) => native::verified_shared(view, folder.id, name),
        (None, None) => native::verified(view, expected, inline),
        _ => false,
    }
}

/// Deterministic Named Profile for one logical key (workspace × site, or
/// workspace × mail account). FNV-1a 64-bit: stable across builds, no extra crate.
pub fn profile_name(key: &str) -> Option<String> {
    SHARED.get()?;
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in key.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    Some(format!("sd_{hash:016x}"))
}

/// Keep the default controller alive only until the first named controller exists.
/// On a fresh user data folder, creating a named profile first can block for 5s.
pub fn warm_if_new(host: &Host, x: i32) -> Option<View> {
    let shared = SHARED.get()?;
    if !matches!(shared.path.join("EBWebView").try_exists(), Ok(false)) {
        return None;
    }
    let builder = WebviewBuilder::new(
        "shared-warmup",
        WebviewUrl::External("about:blank".parse().ok()?),
    )
    .data_directory(shared.path.clone())
    .additional_browser_args(memory::browser_args())
    .focused(false)
    .on_navigation(|url| url.as_str() == "about:blank")
    .on_new_window(|_, _| NewWindowResponse::Deny);
    let view = host
        .add_child(
            builder,
            PhysicalPosition::new(x, 0),
            PhysicalSize::new(1u32, 1u32),
        )
        .ok()?;
    if view.hide().is_err() || !native::verified(&view, shared.id, false) {
        let _ = view.close();
        return None;
    }
    #[cfg(feature = "smoke")]
    crate::smoke::mark_startup("warmup");
    Some(view)
}
