//! Instrumented builds use an isolated test profile. Only the local glass probe is visible.
//! Only the local React controls are driven. No script runs in a remote document.
use crate::settings::{Preferences, Theme};
use crate::{
    manager::Manager,
    model::{Layout, Panel, Phase, Site},
    native, Control, Event, Host,
};
use std::{
    path::PathBuf,
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};
use tauri::{Manager as _, PhysicalSize};

mod glass;
mod gmail_theme;
mod isolation;
mod perf;
mod ui03;
mod ui04;
mod ui05;
mod ui06;
pub use perf::{mark_startup, record_switch};

pub fn glass_probe() -> bool {
    let visible_perf = std::env::var_os("SOCIALDECK_PERF").is_some()
        && std::env::var("SOCIALDECK_GLASS_PROBE").as_deref() == Ok("1");
    (visible_perf || std::env::args().any(|s| s == "glass")) && local_url(Site::X).is_some()
}

pub fn local_url(site: Site) -> Option<tauri::Url> {
    let port = std::env::var("SOCIALDECK_LOCAL_PORT")
        .ok()?
        .parse::<u16>()
        .ok()?;
    Some(
        format!("http://127.0.0.1:{port}/{}", site.label())
            .parse()
            .unwrap(),
    )
}

pub fn profile_root() -> std::io::Result<PathBuf> {
    let id = std::env::var("SOCIALDECK_TEST_ID")
        .unwrap_or_default()
        .parse::<u64>()
        .expect("numeric test ID required");
    Ok(std::env::temp_dir().join(format!("SocialDeck-smoke-{id}")))
}

type Navigation = (String, i32, i32, Option<String>);
#[derive(Debug)]
pub struct Report {
    issue: Option<(Site, Phase)>,
    active: Option<Site>,
    deck: crate::deck::Deck,
    collapsed: bool,
    ids: [Option<u64>; Site::COUNT],
    phases: [Option<Phase>; Site::COUNT],
    details: [Option<Navigation>; Site::COUNT],
    valid: bool,
    width: u32,
    panel: Panel,
    low_memory: [bool; Site::COUNT],
    embedded_webmail: Option<(String, bool)>,
    mail_ready: Option<u64>,
}
pub fn inspect(m: &Manager) -> Report {
    let size = m.host.inner_size().unwrap();
    let scale = m.host.scale_factor().unwrap();
    let layout = Layout::new(size, scale).unwrap();
    let aligned = |view: &crate::View, rect: tauri::Rect| {
        view.size().ok() == Some(rect.size.to_physical(scale))
            && view.position().ok() == Some(rect.position.to_physical(scale))
    };
    let rail_visible = m.panel == Panel::Rail;
    let shell_bounds = layout.full();
    let webmail_valid = match &m.embedded_webmail {
        Some(web) => {
            let expected = layout
                .mail_frame(web.top_bar)
                .filter(|_| m.panel == Panel::Mail && web.workspace == m.index.active);
            let visible = native::visible(&web.view) == Ok(expected.is_some());
            visible && expected.is_none_or(|f| aligned(&web.view, f.rect()))
        }
        None => true,
    };
    let valid = native::visible(&m.shell) == Ok(true)
        && aligned(&m.shell, shell_bounds)
        && webmail_valid
        && Site::ALL.iter().all(|s| {
            let frame = layout.frame(m.deck, *s).filter(|_| rail_visible);
            let selected = frame.is_some();
            match &m.tabs[*s as usize] {
                Some(t) => {
                    native::visible(&t.view) == Ok(selected)
                        && frame.is_none_or(|f| aligned(&t.view, f.rect()))
                }
                None => !selected || m.issue.is_some_and(|(site, _)| site == *s),
            }
        });
    Report {
        issue: m.issue,
        active: m.active,
        deck: m.deck,
        collapsed: m.collapsed,
        ids: m
            .tabs
            .each_ref()
            .map(|tab| tab.as_ref().map(|t| t.instance)),
        phases: m.tabs.each_ref().map(|tab| tab.as_ref().map(|t| t.phase)),
        details: m.tabs.each_ref().map(|tab| {
            tab.as_ref()
                .map(|t| (t.host.clone(), t.http, t.error, t.blocked.clone()))
        }),
        valid,
        width: size.width,
        panel: m.panel,
        low_memory: m
            .tabs
            .each_ref()
            .map(|tab| tab.as_ref().is_some_and(|t| t.low_memory)),
        mail_ready: m
            .embedded_webmail
            .as_ref()
            .filter(|w| !w.loading)
            .map(|w| w.instance),
        embedded_webmail: m.embedded_webmail.as_ref().map(|w| {
            (
                w.account_id.as_str().to_owned(),
                native::visible(&w.view) == Ok(true),
            )
        }),
    }
}
fn wait(c: &Control, seconds: u64, check: impl Fn(&Report) -> bool) -> Report {
    let start = Instant::now();
    loop {
        let (tx, rx) = mpsc::channel();
        c.send(Event::Inspect(tx)).unwrap();
        let report = rx
            .recv_timeout(Duration::from_secs(20))
            .expect("manager timeout");
        if check(&report) && report.valid {
            return report;
        }
        assert!(
            start.elapsed() < Duration::from_secs(seconds),
            "Unexpected window state {report:?}"
        );
        thread::sleep(Duration::from_millis(80));
    }
}
fn assert_muse_ready(all: &Report) {
    let muse = Site::Muse as usize;
    assert_eq!(
        all.phases[muse],
        Some(Phase::Ready),
        "Muse navigation: {:?}",
        all.details[muse]
    );
    assert!(
        matches!(&all.details[muse], Some((host, 200..=299, 0, None)) if host == Site::Muse.host()),
        "Muse did not return from sign-in: {:?}",
        all.details[muse]
    );
    println!("PASS Muse official navigation {:?}", all.details[muse]);
}

fn exercise(host: &Host, c: &Control) {
    if std::env::args().any(|arg| arg == "muse-only") {
        let report = wait(c, 55, |r| {
            r.active == Some(Site::Muse)
                && !matches!(
                    r.phases[Site::Muse as usize],
                    None | Some(Phase::Creating | Phase::Loading)
                )
        });
        assert_eq!(report.ids.iter().flatten().count(), 1);
        assert_muse_ready(&report);
        return;
    }
    if std::env::args().any(|a| a == "mismatch") {
        let report = wait(c, 15, |r| r.issue == Some((Site::Whatsapp, Phase::Storage)));
        assert!(report.active.is_none() && report.ids.iter().all(Option::is_none));
        println!("PASS mismatched environment blocked before navigation");
        return;
    }
    if std::env::args().any(|a| a == "first") {
        let status = std::process::Command::new(std::env::current_exe().unwrap())
            .arg("duplicate")
            .status()
            .unwrap();
        assert!(status.success());
    }
    assert!(!std::env::args().any(|a| a == "duplicate"));
    let restart = std::env::args().any(|s| s == "restart");
    let initial = if restart {
        Site::Telegram
    } else {
        Site::Whatsapp
    };
    let first = wait(c, 14, |r| r.active == Some(initial));
    assert_eq!(first.ids.iter().flatten().count(), 1);
    println!(
        "PASS lazy start {initial:?}, scale {}",
        host.scale_factor().unwrap()
    );
    if restart {
        assert_eq!(
            Preferences::load(&profile_root().unwrap()).theme,
            Theme::Light
        );
        println!("PASS saved theme restored after restart");
        return;
    }
    let rail = host.get_webview("shell").unwrap();
    for site in Site::ALL.into_iter().skip(1) {
        rail.eval(format!(
            "document.querySelector('button.{}').click()",
            site.label()
        ))
        .unwrap();
        wait(c, 14, |r| r.active == Some(site));
    }
    let all = wait(c, 55, |r| {
        r.phases
            .iter()
            .all(|p| !matches!(p, None | Some(Phase::Creating | Phase::Loading)))
    });
    println!("Site navigation {:?} {:?}", all.phases, all.details);
    for site in Site::ALL {
        let i = site as usize;
        if all.phases[i] != Some(Phase::Ready) {
            c.choose(site, true).unwrap();
            let retry = wait(c, 60, |r| {
                r.active == Some(site)
                    && r.ids[i] != all.ids[i]
                    && !matches!(r.phases[i], None | Some(Phase::Creating | Phase::Loading))
            });
            println!(
                "Foreground tab retry {site:?} {:?} {:?}",
                retry.phases[i], retry.details[i]
            );
        }
    }
    let all = wait(c, 5, |_| true);
    if local_url(Site::Muse).is_some() {
        perf::validate_loaded(&all.phases).unwrap();
    } else {
        assert_muse_ready(&all);
    }
    let size = PhysicalSize::new(
        (1000.0 * host.scale_factor().unwrap()) as u32,
        (680.0 * host.scale_factor().unwrap()) as u32,
    );
    host.set_size(size).unwrap();
    wait(c, 6, |r| r.width == size.width);
    println!("PASS React buttons, host resize, controller visibility and physical bounds");
    for i in 0..200 {
        let site = Site::ALL[i % Site::COUNT];
        c.choose(site, false).unwrap();
        let r = wait(c, 6, |r| r.active == Some(site));
        assert_eq!(all.ids, r.ids);
    }
    println!(
        "PASS 200 sequential switches, {} reused instances",
        Site::COUNT
    );
    for i in 0..201 {
        c.choose(Site::ALL[i % Site::COUNT], false).unwrap();
    }
    wait(c, 6, |r| r.active == Some(Site::Whatsapp));
    c.choose(Site::X, true).unwrap();
    let after = wait(c, 15, |r| r.active == Some(Site::X));
    for i in 0..Site::COUNT {
        assert_eq!(all.ids[i] == after.ids[i], i != Site::X as usize);
    }
    let rail = host.get_webview("shell").unwrap();
    rail.eval("document.querySelector('button.settings-button').click()")
        .unwrap();
    let opened = wait(c, 10, |r| r.panel == Panel::Settings);
    assert_eq!(opened.active, Some(Site::X));
    println!("PASS settings opens full-width and hides active site");
    let root = profile_root().unwrap();
    let select_light = r#"(() => {
        if (window.__smokeSettingsRequested) return;
        const choice = document.querySelector('input[name="theme"][value="light"]');
        if (!choice || choice.disabled) return;
        window.__smokeSettingsRequested = true;
        choice.click();
    })()"#;
    let start = Instant::now();
    while Preferences::load(&root).theme != Theme::Light {
        assert!(
            start.elapsed() < Duration::from_secs(10),
            "settings save did not reach disk"
        );
        rail.eval(select_light).unwrap();
        thread::sleep(Duration::from_millis(120));
    }
    println!("PASS theme saved through React settings controls");
    rail.eval(
        "const waitBack = setInterval(() => {
                const back = document.querySelector('button.settings-back');
                if (back && !back.disabled) { clearInterval(waitBack); back.click(); }
            }, 50)",
    )
    .unwrap();
    let closed = wait(c, 10, |r| r.panel == Panel::Rail);
    assert_eq!(closed.active, Some(Site::X));
    assert_eq!(closed.ids, after.ids);
    println!("PASS returning from settings restores active platform");
    c.choose(Site::Telegram, false).unwrap();
    wait(c, 6, |r| r.active == Some(Site::Telegram));
    // Exit without waiting for the debounce. The parent asserts the file and the
    // second process confirms the restored selection after normal shutdown.
    println!("PASS burst selection, single-site recreation and immediate close");
}
pub fn start(host: Host, control: Control) {
    if glass_probe() {
        use windows_sys::Win32::UI::WindowsAndMessaging::{ShowWindow, SW_SHOWNOACTIVATE};
        // SAFETY: setup owns the test host. Never activate it over the user's app.
        unsafe {
            ShowWindow(host.hwnd().unwrap().0, SW_SHOWNOACTIVATE);
        }
    }
    thread::spawn(move || {
        let success = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            if glass_probe() && std::env::args().any(|s| s == "glass") {
                return glass::exercise(&host, &control);
            }
            if std::env::args().any(|arg| arg == "ui03" || arg == "ui03-restart") {
                ui03::exercise(&host, &control);
            } else if std::env::args().any(|arg| arg == "ui04" || arg == "ui04-restart") {
                ui04::exercise(&host, &control);
            } else if std::env::args().any(|arg| arg == "ui05" || arg == "ui05-restart") {
                ui05::exercise(&host, &control);
            } else if std::env::args().any(|arg| arg == "ui06") {
                ui06::exercise(&host, &control);
            } else if std::env::args().any(|arg| arg == "gmail-theme") {
                gmail_theme::exercise(&host, &control);
            } else if std::env::args().any(|arg| arg == "gmail-perf") {
                perf::gmail(&control);
            } else if std::env::var_os("SOCIALDECK_PERF").is_some() {
                perf::exercise(&host, &control);
            } else if local_url(Site::X).is_some()
                && !std::env::args()
                    .any(|a| matches!(a.as_str(), "mismatch" | "first" | "restart" | "duplicate"))
            {
                isolation::exercise(&host, &control);
            } else {
                exercise(&host, &control);
            }
        }))
        .is_ok();
        if !success {
            std::process::exit(1);
        }
        host.close().unwrap();
    });
}
