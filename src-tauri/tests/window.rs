#![cfg(feature = "smoke")]

use std::{
    fs,
    process::Command,
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

// Each child boots the actual React rail. Keep the test profiles separate from real accounts.
#[test]
fn manages_views_across_two_processes() {
    let id = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos()
        .to_string();
    let root = std::env::temp_dir().join(format!("SocialDeck-smoke-{id}"));
    fs::create_dir(&root).unwrap();
    for mode in ["first", "restart"] {
        let mut child = Command::new(env!("CARGO_BIN_EXE_socialdeck"))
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
        assert_eq!(
            fs::read_to_string(root.join("last-site")).unwrap(),
            "telegram"
        );
    }
    for _ in 0..20 {
        if fs::remove_dir_all(&root).is_ok() {
            return;
        }
        thread::sleep(Duration::from_millis(200));
    }
    panic!("test profile still in use: {}", root.display());
}
