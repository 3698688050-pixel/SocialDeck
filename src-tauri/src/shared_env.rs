//! Opt-in shared WebView2 environment: `SOCIALDECK_ENV_MODE=shared`.
//!
//! One `ICoreWebView2Environment10` (a single browser / GPU / network process
//! group) plus one Named Profile per workspace × site (and per webmail account)
//! keeps cookies, localStorage, IndexedDB and service workers isolated while
//! collapsing 31–37 environment processes down to ~8–12.
//!
//! Default is `isolated` (one environment per profile — unchanged, the safe
//! fallback). `shared` only turns on when explicitly requested.

use crate::storage::Identity;
use std::{path::Path, sync::OnceLock};
use webview2_com::Microsoft::Web::WebView2::Win32::*;

/// `shared` only when explicitly requested; anything else stays `isolated`.
pub fn enabled() -> bool {
    static MODE: OnceLock<bool> = OnceLock::new();
    *MODE.get_or_init(|| std::env::var("SOCIALDECK_ENV_MODE").as_deref() == Ok("shared"))
}

/// The shared COM interface is only ever used on the UI thread; the wrapper just
/// lets it live in a process-wide `OnceLock`.
#[derive(Clone)]
struct SharedEnv(ICoreWebView2Environment);
unsafe impl Send for SharedEnv {}
unsafe impl Sync for SharedEnv {}

static ENV: OnceLock<SharedEnv> = OnceLock::new();
static IDENTITY: OnceLock<Identity> = OnceLock::new();

/// The single shared environment (None until `init` ran in shared mode).
pub fn environment() -> Option<ICoreWebView2Environment> {
    ENV.get().map(|env| env.0.clone())
}

/// Identity (volume serial + file index) of the verified shared user-data folder.
pub fn identity() -> Option<Identity> {
    IDENTITY.get().copied()
}

/// Creates the one shared environment. Must run on the UI thread with a message
/// pump available (called from Tauri setup, like wry's own environment creation).
pub fn init(folder: &Path, expected: Identity) -> Result<(), &'static str> {
    if ENV.get().is_some() {
        return Ok(());
    }
    let folder_text = windows_core::HSTRING::from(folder.as_os_str());
    let (tx, rx) = std::sync::mpsc::channel();
    let handler = webview2_com::CreateCoreWebView2EnvironmentCompletedHandler::create(Box::new(
        move |hr, env| {
            let result = match (hr, env) {
                (Ok(()), Some(env)) => Some(env),
                _ => None,
            };
            let _ = tx.send(result);
            Ok(())
        },
    ));
    // SAFETY: called on the UI thread; the completed handler runs on this thread's pump.
    unsafe {
        CreateCoreWebView2EnvironmentWithOptions(
            windows_core::PCWSTR::null(),
            &folder_text,
            None::<&ICoreWebView2EnvironmentOptions>,
            &handler,
        )
        .map_err(|_| "shared_env_create_failed")?;
    }
    let env = webview2_com::wait_with_pump(rx)
        .map_err(|_| "shared_env_create_failed")?
        .ok_or("shared_env_create_failed")?;
    ENV.set(SharedEnv(env))
        .map_err(|_| "shared_env_create_failed")?;
    let _ = IDENTITY.set(expected);
    Ok(())
}

/// Deterministic Named Profile for one logical key (workspace × site, or
/// workspace × mail account). FNV-1a 64-bit: stable across builds, no extra crate.
pub fn profile_name(key: &str) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in key.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("sd_{hash:016x}")
}
