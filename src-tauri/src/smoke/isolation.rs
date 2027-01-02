use super::*;
use crate::{
    settings::{Languages, UiLanguage, WebLanguage},
    workspace::{Action, Apply},
};
use std::fs;

// Only this local, exact-origin fixture can receive marker scripts.
fn page(host: &Host, c: &Control, site: Site, language: &str, marker: &str, seed: bool) -> u64 {
    let r = wait(c, 15, |r| {
        r.active == Some(site) && r.phases[site as usize] == Some(Phase::Ready)
    });
    let id = r.ids[site as usize].unwrap();
    let view = host.get_webview(&format!("{}-{id}", site.label())).unwrap();
    assert_eq!(view.url().unwrap(), local_url(site).unwrap());
    let start = Instant::now();
    loop {
        let title = perf::query(&view, "document.title");
        if title == format!("\"{language}\"") {
            break;
        }
        assert!(
            start.elapsed() < Duration::from_secs(6),
            "{site:?} expected {language}, got {title}"
        );
        thread::sleep(Duration::from_millis(80));
    }
    if seed {
        assert_eq!(perf::query(&view, "localStorage.getItem('marker')"), "null");
        perf::query(&view, &format!("localStorage.setItem('marker','{marker}')"));
    }
    assert_eq!(
        perf::query(&view, "localStorage.getItem('marker')"),
        format!("\"{marker}\"")
    );
    id
}

pub(super) fn exercise(host: &Host, c: &Control) {
    let root = profile_root().unwrap();
    let restart = std::env::args().any(|a| a == "isolate-restart");
    let first = c.workspace(Action::List).unwrap();
    let personal = first.index.spaces[0].id.clone();
    let switch =
        |from: &crate::workspace::WorkspaceId, id: &crate::workspace::WorkspaceId| Action::Switch {
            from: from.clone(),
            id: id.clone(),
            confirmed: true,
        };
    assert_eq!(Preferences::load(&root).theme, Theme::Dark);
    if restart {
        let work = first.index.active.clone();
        assert_ne!(work, personal);
        assert_eq!(first.index.current().name, "工作二");
        page(host, c, Site::X, "zh-TW", "B", false);
        c.workspace(switch(&work, &personal)).unwrap();
        page(host, c, Site::X, "en-US", "A", false);
        c.workspace(Action::Override {
            id: personal,
            site: Site::X,
            value: None,
            apply: Apply::ReloadNow,
        })
        .unwrap();
        page(host, c, Site::X, "zh-TW", "A", false);
        println!("PASS restart, persisted overrides, zh-TW and return to inheritance");
        return;
    }
    assert_eq!(first.languages.ui, UiLanguage::ZhHans);
    page(host, c, Site::X, "zh-CN", "A", true);
    let rail = host.get_webview("shell").unwrap();
    rail.eval("window.__TAURI_INTERNALS__.invoke('workspace_action',{action:{kind:'list'}}).then(r=>window.testSpace=r.index.active).catch(()=>window.testSpace='denied')").unwrap();
    let start = Instant::now();
    while perf::query(&rail, "window.testSpace") != "\"default\"" {
        assert!(
            start.elapsed() < Duration::from_secs(5),
            "shell bridge did not return default workspace"
        );
        thread::sleep(Duration::from_millis(40));
    }
    let english = |apply| Action::Override {
        id: personal.clone(),
        site: Site::X,
        value: Some(WebLanguage::En),
        apply,
    };
    assert_eq!(
        c.workspace(english(Apply::Preview)).unwrap().affected,
        [Site::X]
    );
    page(host, c, Site::X, "zh-CN", "A", false);
    c.workspace(english(Apply::ReloadNow)).unwrap();
    let original_x = page(host, c, Site::X, "en-US", "A", false);
    for site in [Site::Whatsapp, Site::Instagram, Site::Telegram] {
        c.choose(site, false).unwrap();
        page(host, c, site, "zh-CN", "other", true);
    }
    // Only the local fixture uses a test marker. No scripts run on real sites.
    let release = || Action::ReleaseBackground {
        id: personal.clone(),
    };
    assert_eq!(c.workspace(release()).unwrap_err(), "stale_workspace");
    super::ui03::click_selector(&rail, "open memory settings", "button.settings-button");
    wait(c, 10, |r| r.panel == Panel::Settings);
    let result = c.workspace(release()).unwrap();
    assert_eq!(result.released, [Site::Whatsapp, Site::X, Site::Instagram]);
    assert!(result.retained.is_empty());
    super::ui03::click_selector(&rail, "return to Telegram", "button.settings-back");
    wait(c, 10, |r| r.panel == Panel::Rail);
    c.choose(Site::X, false).unwrap();
    let a = page(host, c, Site::X, "en-US", "A", false);
    assert_ne!(a, original_x);
    println!("PASS reopened X uses a new instance with the same local marker and language");
    let created = c
        .workspace(Action::Create {
            name: "工作".into(),
        })
        .unwrap();
    let work = created.index.spaces[1].id.clone();
    let obstruction = work.base(&root);
    fs::create_dir_all(obstruction.parent().unwrap()).unwrap();
    fs::write(&obstruction, b"keep").unwrap();
    assert_eq!(
        c.workspace(switch(&personal, &work)).unwrap_err(),
        "storage"
    );
    assert_eq!(page(host, c, Site::X, "en-US", "A", false), a);
    assert_eq!(fs::read(&obstruction).unwrap(), b"keep");
    fs::remove_file(obstruction).unwrap();
    c.workspace(switch(&personal, &work)).unwrap();
    page(host, c, Site::Whatsapp, "zh-CN", "work-wa", true);
    c.choose(Site::X, false).unwrap();
    let b = page(host, c, Site::X, "zh-CN", "B", true);
    c.workspace(Action::Rename {
        id: work.clone(),
        name: "工作二".into(),
    })
    .unwrap();
    c.choose(Site::X, true).unwrap();
    wait(c, 15, |r| r.ids[1].is_some_and(|id| id != b));
    page(host, c, Site::X, "zh-CN", "B", false);
    c.workspace(switch(&work, &personal)).unwrap();
    page(host, c, Site::X, "en-US", "A", false);
    c.workspace(Action::Archive { id: work.clone() }).unwrap();
    assert_eq!(
        c.workspace(switch(&personal, &work)).unwrap_err(),
        "archived"
    );
    c.workspace(Action::Restore { id: work.clone() }).unwrap();
    c.workspace(switch(&personal, &work)).unwrap();
    page(host, c, Site::X, "zh-CN", "B", false);
    if std::env::var_os("SOCIALDECK_MEASURE_SPACES").is_some() {
        for round in 1..=6 {
            c.workspace(switch(&work, &personal)).unwrap();
            page(host, c, Site::X, "en-US", "A", false);
            c.workspace(switch(&personal, &work)).unwrap();
            page(host, c, Site::X, "zh-CN", "B", false);
            if round % 2 == 0 {
                thread::sleep(Duration::from_secs(3));
                println!("Workspace round trips {round}");
                let script =
                    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../tests/performance.ps1");
                assert!(std::process::Command::new("pwsh")
                    .args(["-NoProfile", "-File"])
                    .arg(script)
                    .arg("-SampleProcess")
                    .arg(std::process::id().to_string())
                    .status()
                    .unwrap()
                    .success());
            }
        }
    }
    let state = c
        .workspace(Action::Languages {
            languages: Languages {
                ui: UiLanguage::ZhHans,
                web: WebLanguage::ZhHant,
            },
            apply: Apply::NextStart,
        })
        .unwrap();
    assert_eq!(state.pending.len(), Site::COUNT);
    page(host, c, Site::X, "zh-CN", "B", false);
    println!("PASS shell IPC, zh-CN / en-US request isolation, rollback, rename, retry, archive, restore, deferred reload");
}
