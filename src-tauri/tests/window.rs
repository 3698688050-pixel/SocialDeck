#![cfg(feature = "smoke")]

use std::{
    fs,
    process::Command,
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

mod fixture;
static WINDOW_TEST: std::sync::Mutex<()> = std::sync::Mutex::new(());

#[test]
#[ignore = "shows an isolated WebView2 window on an interactive Windows desktop"]
fn glass_overlay() {
    let _serial = WINDOW_TEST.lock().unwrap_or_else(|err| err.into_inner());
    fixture::verify_glass();
}

#[test]
fn gmail_follows_the_app_theme_without_reloading() {
    let _serial = WINDOW_TEST.lock().unwrap_or_else(|err| err.into_inner());
    fixture::verify_gmail_theme();
}

#[test]
fn isolates_workspaces_and_language() {
    let _serial = WINDOW_TEST.lock().unwrap_or_else(|err| err.into_inner());
    fixture::verify();
}

#[test]
fn round03_ui_uses_real_bridge() {
    let _serial = WINDOW_TEST.lock().unwrap_or_else(|err| err.into_inner());
    fixture::verify_ui03();
}

#[test]
fn round04_split_navigation_and_transfers() {
    let _serial = WINDOW_TEST.lock().unwrap_or_else(|err| err.into_inner());
    fixture::verify_ui04();
}

#[test]
fn round05_snippets_local_isolation() {
    let _serial = WINDOW_TEST.lock().unwrap_or_else(|err| err.into_inner());
    fixture::verify_ui05();
}

#[test]
fn round02_mail_view_and_embedded_webmail() {
    let _serial = WINDOW_TEST.lock().unwrap_or_else(|err| err.into_inner());
    fixture::verify_ui06();
}

// Each child boots the actual React rail. Keep the test profiles separate from real accounts.
#[test]
fn manages_views_across_two_processes() {
    let _serial = WINDOW_TEST.lock().unwrap_or_else(|err| err.into_inner());
    verify_restart(None);
}

#[test]
fn manages_views_offline() {
    let _serial = WINDOW_TEST.lock().unwrap_or_else(|err| err.into_inner());
    let server = fixture::start_server();
    verify_restart(Some(server.addr.port()));
}

fn verify_restart(port: Option<u16>) {
    let id = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos()
        .to_string();
    let root = std::env::temp_dir().join(format!("SocialDeck-smoke-{id}"));
    fs::create_dir(&root).unwrap();
    let rejected = Command::new(env!("CARGO_BIN_EXE_socialdeck"))
        .env("SOCIALDECK_TEST_ID", &id)
        .arg("bad-shell")
        .status()
        .unwrap();
    assert_eq!(rejected.code(), Some(2));
    assert!(!root.join("profiles/whatsapp").exists());
    for mode in ["mismatch", "first", "restart"] {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_socialdeck"));
        if let Some(port) = port {
            cmd.env("SOCIALDECK_LOCAL_PORT", port.to_string());
        }
        let mut child = cmd
            .env("SOCIALDECK_TEST_ID", &id)
            .arg(mode)
            .spawn()
            .unwrap();
        let started = Instant::now();
        loop {
            if let Some(code) = child.try_wait().unwrap() {
                assert!(code.success(), "{mode}: {code}");
                break;
            }
            if started.elapsed() > Duration::from_secs(330) {
                let _ = child.kill();
                let _ = child.wait();
                panic!("window test timed out: {mode}");
            }
            thread::sleep(Duration::from_millis(150));
        }
        if mode == "mismatch" {
            assert!(!root.join("last-site").exists());
            continue;
        }
        assert_eq!(
            fs::read_to_string(root.join("last-site")).unwrap(),
            "telegram"
        );
    }
    // WebView2 may continue flushing profile files after the host has exited.
    // Only extend the cleanup grace period, never the app or navigation deadlines.
    let cleanup = Instant::now();
    loop {
        match fs::remove_dir_all(&root) {
            Ok(()) => break,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound && !root.exists() => break,
            Err(error) if cleanup.elapsed() >= Duration::from_secs(15) => {
                panic!("test profile cleanup failed at {}: {error}", root.display());
            }
            Err(_) => thread::sleep(Duration::from_millis(250)),
        }
    }
}
