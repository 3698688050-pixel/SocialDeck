use super::*;
use std::{
    io::{BufRead, BufReader, Write},
    net::TcpListener,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
};

pub(super) struct Server {
    pub(super) addr: std::net::SocketAddr,
    stop: Arc<AtomicBool>,
    thread: Option<thread::JoinHandle<()>>,
}
impl Drop for Server {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        let _ = std::net::TcpStream::connect(self.addr);
        if let Some(handle) = self.thread.take() {
            let _ = handle.join();
        }
    }
}

pub(super) fn start_server() -> Server {
    serve("")
}

fn serve(style: &'static str) -> Server {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let stop = Arc::new(AtomicBool::new(false));
    let stopped = stop.clone();
    let handle = thread::spawn(move || {
        for stream in listener.incoming() {
            if stopped.load(Ordering::Acquire) {
                break;
            }
            let Ok(mut stream) = stream else { break };
            thread::spawn(move || {
                let _ = stream.set_read_timeout(Some(Duration::from_secs(3)));
                let mut path = String::new();
                let mut language = String::new();
                for (idx, line) in BufReader::new(&stream)
                    .lines()
                    .map_while(Result::ok)
                    .enumerate()
                {
                    if line.is_empty() {
                        break;
                    }
                    if idx == 0 {
                        path = line.split_whitespace().nth(1).unwrap_or("/").to_owned();
                    }
                    if let Some((name, value)) = line.split_once(':') {
                        if name.eq_ignore_ascii_case("accept-language") {
                            language = value
                                .trim()
                                .split(',')
                                .next()
                                .unwrap()
                                .chars()
                                .filter(|c| c.is_ascii_alphanumeric() || *c == '-')
                                .collect();
                        }
                    }
                }
                if path.starts_with("/muse/relay?") {
                    let _ = write!(
                        stream,
                        "HTTP/1.1 302 Found\r\nLocation: /muse/google\r\nContent-Length: 0\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n"
                    );
                    return;
                }
                if path.ends_with("/download") {
                    let payload = "hello-download";
                    let _ = write!(
                        stream,
                        "HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\nContent-Disposition: attachment; filename=\"report.txt\"\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n{payload}",
                        payload.len()
                    );
                    return;
                }
                if path.ends_with("/fail") {
                    let _ = write!(
                        stream,
                        "HTTP/1.1 500 Internal Server Error\r\nContent-Length: 4\r\nCache-Control: no-store\r\nConnection: close\r\n\r\nfail"
                    );
                    return;
                }
                let body = if path.ends_with("/next") {
                    format!(
                        "<!doctype html><title>{language}:next</title><body><input id=\"editor\" value=\"\" /><a id=\"back-home\" href=\"/x\">home</a></body>"
                    )
                } else {
                    format!(
                        "<!doctype html><title>{language}</title>{style}<body><input id=\"editor\" value=\"\" /><a id=\"go-next\" href=\"/x/next\">next</a><a id=\"go-download\" href=\"/x/download\">download</a><a id=\"go-ext\" href=\"https://example.org/ext\">ext</a></body>"
                    )
                };
                let _ = write!(
                    stream,
                    "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
            });
        }
    });
    Server {
        addr,
        stop,
        thread: Some(handle),
    }
}

fn cleanup_root(root: &std::path::Path) {
    for _ in 0..40 {
        if fs::remove_dir_all(root).is_ok() {
            return;
        }
        thread::sleep(Duration::from_millis(150));
    }
    panic!("fixture still in use");
}

// A stable loopback origin across both launches. Echo only the first language tag.
pub fn verify() {
    let id = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos()
        .to_string();
    let root = std::env::temp_dir().join(format!("SocialDeck-smoke-{id}"));
    fs::create_dir(&root).unwrap();
    fs::write(root.join("settings.json"), r#"{"theme":"dark"}"#).unwrap();
    fs::write(root.join("last-site"), "x").unwrap();
    let server = start_server();
    for mode in ["isolate", "isolate-restart"] {
        let mut child = Command::new(env!("CARGO_BIN_EXE_socialdeck"))
            .env("SOCIALDECK_TEST_ID", &id)
            .env("SOCIALDECK_LOCAL_PORT", server.addr.port().to_string())
            .arg(mode)
            .spawn()
            .unwrap();
        let start = Instant::now();
        loop {
            if let Some(status) = child.try_wait().unwrap() {
                assert!(status.success(), "{mode}: {status}");
                break;
            }
            if start.elapsed() > Duration::from_secs(100) {
                let _ = child.kill();
                let _ = child.wait();
                panic!("{mode} timeout");
            }
            thread::sleep(Duration::from_millis(100));
        }
        assert_eq!(fs::read_to_string(root.join("last-site")).unwrap(), "x");
    }
    drop(server);
    cleanup_root(&root);
}

/// Drive v1.52 Round 02 main-window Mail panel & embedded isolated webmail WebView2.
pub fn verify_ui06() {
    let id = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos()
        .to_string();
    let root = std::env::temp_dir().join(format!("SocialDeck-smoke-{id}"));
    fs::create_dir(&root).unwrap();
    fs::write(
        root.join("settings.json"),
        r#"{"theme":"dark","languages":{"ui":"zhHans","web":"interface"}}"#,
    )
    .unwrap();
    let server = start_server();
    let mut child = Command::new(env!("CARGO_BIN_EXE_socialdeck"))
        .env("SOCIALDECK_TEST_ID", &id)
        .env("SOCIALDECK_LOCAL_PORT", server.addr.port().to_string())
        .arg("ui06")
        .spawn()
        .unwrap();
    let start = Instant::now();
    loop {
        if let Some(status) = child.try_wait().unwrap() {
            assert!(status.success(), "ui06: {status}");
            break;
        }
        if start.elapsed() > Duration::from_secs(180) {
            let _ = child.kill();
            let _ = child.wait();
            panic!("ui06 timed out after 180s");
        }
        thread::sleep(Duration::from_millis(100));
    }
    drop(server);
    cleanup_root(&root);
}

/// Drive the real React shell and Rust bridge at the minimum window size. Two launches
/// share the same loopback origin and isolated profile root, never real user data.
pub fn verify_ui03() {
    let id = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos()
        .to_string();
    let root = std::env::temp_dir().join(format!("SocialDeck-smoke-{id}"));
    fs::create_dir(&root).unwrap();
    fs::write(
        root.join("settings.json"),
        r#"{"theme":"dark","languages":{"ui":"zhHans","web":"interface"}}"#,
    )
    .unwrap();
    let server = start_server();
    for (mode, limit) in [("ui03", 180), ("ui03-restart", 120)] {
        let mut child = Command::new(env!("CARGO_BIN_EXE_socialdeck"))
            .env("SOCIALDECK_TEST_ID", &id)
            .env("SOCIALDECK_LOCAL_PORT", server.addr.port().to_string())
            .arg(mode)
            .spawn()
            .unwrap();
        let start = Instant::now();
        loop {
            if let Some(status) = child.try_wait().unwrap() {
                assert!(status.success(), "{mode}: {status}");
                break;
            }
            if start.elapsed() > Duration::from_secs(limit) {
                let _ = child.kill();
                let _ = child.wait();
                panic!("{mode} timed out after {limit}s");
            }
            thread::sleep(Duration::from_millis(100));
        }
        let preferences: serde_json::Value =
            serde_json::from_slice(&fs::read(root.join("settings.json")).unwrap()).unwrap();
        assert_eq!(preferences["theme"], "dark");
        assert_eq!(preferences["languages"]["ui"], "en");
        assert_eq!(preferences["languages"]["web"], "en");
        let index: serde_json::Value =
            serde_json::from_slice(&fs::read(root.join("workspaces.json")).unwrap()).unwrap();
        let spaces = index["spaces"].as_array().unwrap();
        assert_eq!(spaces[0]["id"], "default");
        assert_eq!(spaces[0]["overrides"][1], "zhHant");
        let work = spaces
            .iter()
            .find(|space| space["name"] == "工作 · 客服")
            .expect("renamed work workspace");
        assert_eq!(work["archived"], false);
        assert!(work["overrides"][1].is_null());
        if mode == "ui03" {
            assert_eq!(index["active"], "default");
        } else {
            assert_eq!(index["active"], work["id"]);
        }
    }
    drop(server);
    cleanup_root(&root);
}

pub fn verify_gmail_theme() {
    let id = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos()
        .to_string();
    let root = std::env::temp_dir().join(format!("SocialDeck-smoke-{id}"));
    fs::create_dir(&root).unwrap();
    fs::write(
        root.join("settings.json"),
        r#"{"theme":"dark","languages":{"ui":"zhHans","web":"interface"}}"#,
    )
    .unwrap();
    let server = serve("<style>html{background:white;color:black}</style>");
    let mut child = Command::new(env!("CARGO_BIN_EXE_socialdeck"))
        .env("SOCIALDECK_TEST_ID", &id)
        .env("SOCIALDECK_LOCAL_PORT", server.addr.port().to_string())
        .env("SOCIALDECK_MAIL_ENTRY_MODE", "gmail-primary")
        .arg("gmail-theme")
        .spawn()
        .unwrap();
    let start = Instant::now();
    loop {
        if let Some(status) = child.try_wait().unwrap() {
            cleanup_root(&root);
            assert!(status.success(), "gmail-theme: {status}");
            break;
        }
        if start.elapsed() > Duration::from_secs(100) {
            let _ = child.kill();
            let _ = child.wait();
            cleanup_root(&root);
            panic!("Gmail theme smoke test timed out");
        }
        thread::sleep(Duration::from_millis(100));
    }
}

pub fn verify_glass() {
    let server = serve("<style>html{background:rgb(96,144,144)}</style>");
    for (mode, gpu) in [
        ("native-overlay", true),
        ("native-overlay", false),
        ("shell-backdrop", true),
        ("off", true),
    ] {
        let id = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
            .to_string();
        let root = std::env::temp_dir().join(format!("SocialDeck-smoke-{id}"));
        fs::create_dir(&root).unwrap();
        let theme = if gpu { "dark" } else { "light" };
        fs::write(
            root.join("settings.json"),
            format!(r#"{{"theme":"{theme}"}}"#),
        )
        .unwrap();
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_socialdeck"));
        cmd.env("SOCIALDECK_TEST_ID", &id)
            .env("SOCIALDECK_LOCAL_PORT", server.addr.port().to_string())
            .env("SOCIALDECK_GLASS_TRANSITION", mode)
            .arg("glass");
        if !gpu {
            cmd.env("WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS", "--disable-gpu");
        }
        println!("glass mode={mode} theme={theme} disable_gpu={}", !gpu);
        let mut child = cmd.spawn().unwrap();
        let start = Instant::now();
        let result = loop {
            if let Some(status) = child.try_wait().unwrap() {
                break status;
            }
            if start.elapsed() > Duration::from_secs(60) {
                let _ = child.kill();
                break child.wait().unwrap();
            }
            thread::sleep(Duration::from_millis(100));
        };
        cleanup_root(&root);
        assert!(result.success(), "glass {mode}: {result}");
    }
}

/// Drive Round 04 split panes, navigation, shortcuts, downloads, 50 switches, and restart.
pub fn verify_ui04() {
    let id = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos()
        .to_string();
    let root = std::env::temp_dir().join(format!("SocialDeck-smoke-{id}"));
    fs::create_dir(&root).unwrap();
    fs::write(
        root.join("settings.json"),
        r#"{"theme":"dark","languages":{"ui":"zhHans","web":"interface"}}"#,
    )
    .unwrap();
    let server = start_server();
    for (mode, limit) in [("ui04", 240), ("ui04-restart", 120)] {
        let mut child = Command::new(env!("CARGO_BIN_EXE_socialdeck"))
            .env("SOCIALDECK_TEST_ID", &id)
            .env("SOCIALDECK_LOCAL_PORT", server.addr.port().to_string())
            .arg(mode)
            .spawn()
            .unwrap();
        let start = Instant::now();
        loop {
            if let Some(status) = child.try_wait().unwrap() {
                assert!(status.success(), "{mode}: {status}");
                break;
            }
            if start.elapsed() > Duration::from_secs(limit) {
                let _ = child.kill();
                let _ = child.wait();
                panic!("{mode} timed out after {limit}s");
            }
            thread::sleep(Duration::from_millis(100));
        }
        let index: serde_json::Value =
            serde_json::from_slice(&fs::read(root.join("workspaces.json")).unwrap()).unwrap();
        assert_eq!(index["active"], "default");
        let default_space = &index["spaces"][0];
        assert_eq!(default_space["split"], mode == "ui04");
        assert_eq!(default_space["ratioPercent"], 55);
        assert_eq!(default_space["lastSite"], "x");
    }
    drop(server);
    cleanup_root(&root);
}

/// Drive Round 05 snippets through the real UI across two workspaces and a process restart.
pub fn verify_ui05() {
    let id = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos()
        .to_string();
    let root = std::env::temp_dir().join(format!("SocialDeck-smoke-{id}"));
    fs::create_dir(&root).unwrap();
    fs::write(
        root.join("settings.json"),
        r#"{"theme":"dark","languages":{"ui":"zhHans","web":"interface"}}"#,
    )
    .unwrap();
    let server = start_server();
    for (mode, limit) in [("ui05", 180), ("ui05-restart", 120)] {
        let mut child = Command::new(env!("CARGO_BIN_EXE_socialdeck"))
            .env("SOCIALDECK_TEST_ID", &id)
            .env("SOCIALDECK_LOCAL_PORT", server.addr.port().to_string())
            .arg(mode)
            .spawn()
            .unwrap();
        let start = Instant::now();
        loop {
            if let Some(status) = child.try_wait().unwrap() {
                assert!(status.success(), "{mode}: {status}");
                break;
            }
            if start.elapsed() > Duration::from_secs(limit) {
                let _ = child.kill();
                let _ = child.wait();
                panic!("{mode} timed out after {limit}s");
            }
            thread::sleep(Duration::from_millis(100));
        }
        let preferences: serde_json::Value =
            serde_json::from_slice(&fs::read(root.join("settings.json")).unwrap()).unwrap();
        assert_eq!(preferences["theme"], "dark");
        assert_eq!(preferences["languages"]["ui"], "zhHans");
        let index: serde_json::Value =
            serde_json::from_slice(&fs::read(root.join("workspaces.json")).unwrap()).unwrap();
        let spaces = index["spaces"].as_array().unwrap();
        let work = spaces
            .iter()
            .find(|space| space["name"] == "工作")
            .expect("work workspace");
        if mode == "ui05" {
            assert_eq!(index["active"], "default");
        } else {
            assert_eq!(index["active"], work["id"]);
        }
        let personal_file: serde_json::Value =
            serde_json::from_slice(&fs::read(root.join("snippets.json")).unwrap()).unwrap();
        assert_eq!(personal_file["version"], 1);
        let personal = personal_file["snippets"].as_array().unwrap();
        assert_eq!(personal.len(), 1);
        assert_eq!(personal[0]["title"], "报价回复");
        assert_eq!(personal[0]["content"], "个人报价：120 元\n已更新");

        let work_dir = root
            .join("workspaces")
            .join(work["id"].as_str().expect("work workspace id"));
        let work_file: serde_json::Value =
            serde_json::from_slice(&fs::read(work_dir.join("snippets.json")).unwrap()).unwrap();
        let work_snippets = work_file["snippets"].as_array().unwrap();
        assert_eq!(work_snippets.len(), 1);
        assert_eq!(work_snippets[0]["title"], "报价回复");
        assert_eq!(work_snippets[0]["content"], "工作报价：200 元");
    }
    drop(server);
    cleanup_root(&root);
}
