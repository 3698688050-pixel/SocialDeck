//! Round 04: drive split panes, focus, divider, navigation, shortcuts, transfers, and 50 switches
//! through the real React shell and Tauri bridge on isolated loopback fixtures.
use super::ui03::*;
use super::*;
use crate::workspace::Action as WorkspaceAction;
use std::{fs, time::Duration};
use tauri::PhysicalSize;

pub(super) fn set_split_select(rail: &crate::View, value: &str) {
    let code = format!(
        "(() => {{ const el = document.querySelector('[data-deck=\"split\"]'); if (!el || el.disabled) return false; const setter = Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, 'value').set; setter.call(el, {}); el.dispatchEvent(new Event('change', {{ bubbles: true }})); return true; }})()",
        string(value)
    );
    assert_eq!(
        perf::query(rail, &code),
        "true",
        "could not choose split {value}"
    );
}

fn send_key(rail: &crate::View, selector: Option<&str>, key: &str, opts: &str) {
    wait_until(
        rail,
        8,
        "previous toolbar command completed",
        "document.querySelector('.browser-deck')?.getAttribute('aria-busy') === 'false'",
    );
    let target = selector
        .map(|s| format!("document.querySelector({})", string(s)))
        .unwrap_or_else(|| "window".into());
    let code = format!(
        "(() => {{ const el = {target}; if (!el) return false; el.dispatchEvent(new KeyboardEvent('keydown', {{ key: {}, bubbles: true, cancelable: true, {opts} }})); return true; }})()",
        string(key)
    );
    assert_eq!(perf::query(rail, &code), "true", "could not dispatch {key}");
}

fn first_launch(host: &Host, c: &Control, rail: &crate::View) {
    let root = profile_root().unwrap();
    let initial = wait(c, 25, |r| {
        r.panel == Panel::Rail
            && r.active == Some(Site::Whatsapp)
            && r.phases[0] == Some(Phase::Ready)
    });
    assert!(!initial.deck.split && initial.deck.left == Site::Whatsapp);

    // 1. Enter split mode with X, verify both views foreground and aligned.
    set_split_select(rail, "x");
    let split = wait(c, 20, |r| {
        r.deck.split
            && r.deck.left == Site::Whatsapp
            && r.deck.right == Site::X
            && r.phases[Site::Whatsapp as usize] == Some(Phase::Ready)
            && r.phases[Site::X as usize] == Some(Phase::Ready)
    });
    assert_eq!(split.deck.ratio, 50);
    assert_eq!(split.deck.focus, crate::workspace::Pane::Left);
    assert_eq!(split.low_memory, [false; Site::COUNT]);
    let wa_id = split.ids[Site::Whatsapp as usize].unwrap();
    let x_id = split.ids[Site::X as usize].unwrap();
    wait_until(
        rail,
        8,
        "split badges and native-frame focus",
        r#"document.querySelector(".site-button.whatsapp .pane-mark[data-side=left]") &&
           document.querySelector(".site-button.x .pane-mark[data-side=right]") &&
           document.querySelector(".deck-bar[data-focused=true] .pane-mark[data-side=left]") &&
           document.querySelector(".deck-frame[data-active=true][data-side=left]")"#,
    );
    println!("PASS split view opens X alongside WhatsApp in foreground");

    // 2. Selecting the already-open peer via rail only transfers focus without recreating.
    click_selector(rail, "rail focus X", "button.site-button.x");
    let focused_x = wait(c, 10, |r| {
        r.active == Some(Site::X) && r.deck.focus == crate::workspace::Pane::Right
    });
    assert_eq!(focused_x.ids, split.ids);
    click_selector(rail, "toolbar focus left", "[data-deck='focus-left']");
    let focused_wa = wait(c, 10, |r| {
        r.active == Some(Site::Whatsapp) && r.deck.focus == crate::workspace::Pane::Left
    });
    assert_eq!(focused_wa.ids, split.ids);
    assert_eq!(wa_id, focused_wa.ids[Site::Whatsapp as usize].unwrap());
    println!("PASS selecting existing peer transfers focus without recreating");

    // 3. Selecting a third platform replaces only the focused pane.
    click_selector(
        rail,
        "replace left with Telegram",
        "button.site-button.telegram",
    );
    let with_tg = wait(c, 20, |r| {
        r.active == Some(Site::Telegram)
            && r.deck.left == Site::Telegram
            && r.deck.right == Site::X
            && r.phases[Site::Telegram as usize] == Some(Phase::Ready)
    });
    assert_eq!(with_tg.ids[Site::X as usize], Some(x_id));
    let tg_id = with_tg.ids[Site::Telegram as usize].unwrap();
    println!("PASS third platform replaces focused pane while peer stays intact");

    // 4. Divider keyboard resize updates ratio and physical bounds, then swap panes.
    send_key(
        rail,
        Some("[data-deck='divider']"),
        "ArrowRight",
        "shiftKey: true",
    );
    let resized = wait(c, 10, |r| r.deck.ratio == 55);
    assert!(resized.valid);
    click_selector(rail, "swap panes", "[data-deck='swap']");
    let swapped = wait(c, 10, |r| {
        r.deck.left == Site::X
            && r.deck.right == Site::Telegram
            && r.deck.focus == crate::workspace::Pane::Right
            && r.active == Some(Site::Telegram)
    });
    assert_eq!(swapped.ids[Site::X as usize], Some(x_id));
    assert_eq!(swapped.ids[Site::Telegram as usize], Some(tg_id));
    wait_until(
        rail,
        8,
        "swap updates both badges and active frame",
        r#"document.querySelector(".site-button.x .pane-mark[data-side=left]") &&
           document.querySelector(".site-button.telegram .pane-mark[data-side=right]") &&
           document.querySelector(".deck-bar[data-focused=true] .pane-mark[data-side=right]") &&
           document.querySelector(".deck-frame[data-active=true][data-side=right]")"#,
    );
    println!("PASS divider resize (55%) and swap preserve panes and focus");

    // 5. Retry left pane (X) without refreshing or recreating right pane (Telegram).
    let tg_view = host.get_webview(&format!("telegram-{tg_id}")).unwrap();
    perf::query(&tg_view, "window.__keepAlive = 'still-here'");
    let x_view_old = host.get_webview(&format!("x-{x_id}")).unwrap();
    x_view_old.eval("location.href='/x/fail'").unwrap();
    wait(c, 15, |r| {
        r.phases[Site::X as usize] == Some(Phase::Failed)
            && r.phases[Site::Telegram as usize] == Some(Phase::Ready)
    });
    click_selector(rail, "retry left X", "[data-deck='retry-left']");
    let retried = wait(c, 20, |r| {
        r.ids[Site::X as usize].is_some_and(|id| id != x_id)
            && r.phases[Site::X as usize] == Some(Phase::Ready)
    });
    let x_id = retried.ids[Site::X as usize].unwrap();
    assert_eq!(retried.ids[Site::Telegram as usize], Some(tg_id));
    assert_eq!(
        perf::query(&tg_view, "window.__keepAlive"),
        "\"still-here\""
    );
    println!("PASS single-pane retry recreates only X and leaves Telegram untouched");

    // 6. Narrow collapse (960x640), switch focused pane while collapsed, expand (1920x1080), restore (1440x900).
    let scale = host.scale_factor().unwrap();
    host.set_size(PhysicalSize::new(
        (960.0 * scale).round() as u32,
        (640.0 * scale).round() as u32,
    ))
    .unwrap();
    wait(c, 10, |r| r.collapsed && r.active == Some(Site::Telegram));
    wait_gone(
        rail,
        8,
        "[data-deck='divider']",
        "divider hidden on collapse",
    );
    click_selector(
        rail,
        "collapsed switch to left X",
        "[data-deck='focus-left']",
    );
    let collapsed_x = wait(c, 10, |r| r.collapsed && r.active == Some(Site::X));
    assert_eq!(collapsed_x.ids[Site::Telegram as usize], Some(tg_id));

    host.set_size(PhysicalSize::new(
        (1920.0 * scale).round() as u32,
        (1080.0 * scale).round() as u32,
    ))
    .unwrap();
    wait(c, 10, |r| {
        !r.collapsed && r.width == (1920.0 * scale).round() as u32
    });
    host.set_size(PhysicalSize::new(
        (1440.0 * scale).round() as u32,
        (900.0 * scale).round() as u32,
    ))
    .unwrap();
    let restored = wait(c, 10, |r| {
        !r.collapsed && r.width == (1440.0 * scale).round() as u32
    });
    assert_eq!(restored.deck.ratio, 55);
    assert_eq!(restored.active, Some(Site::X), "resize stole pane focus");
    println!(
        "PASS narrow collapse, peer switch, wide expansion, and restore preserve split layout"
    );

    // 7. Opening settings hides both panes, closing restores split layout and ratio.
    click_selector(rail, "open settings", "button.settings-button");
    wait(c, 10, |r| r.panel == Panel::Settings);
    click_selector(rail, "release background", "[data-memory='release']");
    click_selector(rail, "confirm release", "[data-memory='confirm']");
    let kept = wait(c, 10, |r| r.ids[Site::Whatsapp as usize].is_none());
    assert_eq!(kept.ids[Site::X as usize], Some(x_id));
    assert_eq!(kept.ids[Site::Telegram as usize], Some(tg_id));
    wait_until(rail, 8, "released WhatsApp", "document.querySelector('.memory-settings [role=status]')?.textContent.includes('WhatsApp')");
    println!("PASS release closes only off-deck views, retaining both covered panes");
    click_selector(rail, "close settings", "button.settings-back");
    let after_settings = wait(c, 10, |r| r.panel == Panel::Rail && r.deck.split);
    assert_eq!(after_settings.ids[Site::X as usize], Some(x_id));
    assert_eq!(after_settings.ids[Site::Telegram as usize], Some(tg_id));
    assert_eq!(after_settings.deck.ratio, 55);
    assert_eq!(
        after_settings.active,
        Some(Site::X),
        "settings return stole pane focus"
    );
    println!("PASS settings hides both panes and restores split layout on close");

    // 8. Navigation (back, forward, reload, home) & shell keyboard shortcuts.
    let x_view = host.get_webview(&format!("x-{x_id}")).unwrap();
    await_title(&x_view, "zh-CN");
    x_view
        .eval("document.getElementById('go-next').click()")
        .unwrap();
    await_title(&x_view, "zh-CN:next");
    wait_until(
        rail,
        10,
        "back button enabled",
        "!document.querySelector('[data-deck=\"back\"]').disabled",
    );
    click_selector(rail, "toolbar back", "[data-deck='back']");
    await_title(&x_view, "zh-CN");
    wait_until(
        rail,
        10,
        "forward button enabled",
        "!document.querySelector('[data-deck=\"forward\"]').disabled",
    );
    click_selector(rail, "toolbar forward", "[data-deck='forward']");
    await_title(&x_view, "zh-CN:next");
    // The title is identical before and after reload. Verify a new document
    // before requesting Home so the two commands cannot race each other.
    assert_eq!(perf::query(&x_view, "window.__beforeReload = true"), "true");
    click_selector(rail, "toolbar reload", "[data-deck='reload']");
    wait_until(
        &x_view,
        10,
        "toolbar reload replaced document",
        "!window.__beforeReload && document.readyState === 'complete'",
    );
    await_title(&x_view, "zh-CN:next");
    click_selector(rail, "toolbar home", "[data-deck='home']");
    await_title(&x_view, "zh-CN");

    x_view
        .eval("document.getElementById('go-next').click()")
        .unwrap();
    await_title(&x_view, "zh-CN:next");
    send_key(rail, None, "ArrowLeft", "altKey: true");
    await_title(&x_view, "zh-CN");
    send_key(rail, None, "ArrowRight", "altKey: true");
    await_title(&x_view, "zh-CN:next");
    assert_eq!(perf::query(&x_view, "window.__beforeReload = true"), "true");
    send_key(rail, None, "r", "ctrlKey: true");
    wait_until(
        &x_view,
        10,
        "Ctrl+R replaced document",
        "!window.__beforeReload && document.readyState === 'complete'",
    );
    await_title(&x_view, "zh-CN:next");
    send_key(rail, None, "Home", "altKey: true");
    await_title(&x_view, "zh-CN");
    send_key(rail, None, "4", "ctrlKey: true");
    wait(c, 8, |r| r.active == Some(Site::Telegram));
    send_key(rail, None, "2", "ctrlKey: true");
    wait(c, 8, |r| r.active == Some(Site::X));
    println!("PASS toolbar navigation and keyboard shortcuts act on focused pane");

    // Use the same loopback fixture and native manager as the other sites.
    let muse = Site::Muse as usize;
    assert!(wait(c, 5, |_| true).ids[muse].is_none());
    wait_until(
        rail,
        8,
        "packaged Muse icon",
        "document.querySelector('button.mail + button.muse img')?.naturalWidth > 0",
    );
    click_selector(rail, "Muse below mail", "button.mail + button.muse");
    let ready = wait(c, 15, |r| {
        r.active == Some(Site::Muse) && r.phases[muse] == Some(Phase::Ready)
    });
    let muse_id = ready.ids[muse].unwrap();
    let view = host.get_webview(&format!("muse-{muse_id}")).unwrap();
    assert_eq!(view.url().unwrap(), local_url(Site::Muse).unwrap());
    // Only the loopback fixture is scripted. Verify both the opener and close callback.
    let open_login = || {
        view.eval("window.loginTest = window.open('/muse/login', '_blank')")
            .unwrap();
        wait_until(
            &view,
            12,
            "Muse login in opener environment",
            "window.loginTest?.location.pathname === '/muse/login'",
        );
    };
    // Gmail connections can reserve a window before the OAuth URL is ready.
    view.eval("window.loginTest = window.open('', '_blank')")
        .unwrap();
    wait_until(
        &view,
        8,
        "Muse reserved a blank OAuth window",
        "window.loginTest && !window.loginTest.closed && window.loginTest.location.href === 'about:blank'",
    );
    let login = host
        .get_webview_window(&format!("login-{muse_id}"))
        .unwrap();
    assert!(!login.is_visible().unwrap());
    view.eval("window.loginTest.location = '/muse/relay?u=' + encodeURIComponent(location.origin + '/muse/google') + '&h=test'")
        .unwrap();
    wait_until(
        &view,
        8,
        "Google fixture",
        "window.loginTest.location.pathname === '/muse/google'",
    );
    let showing = Instant::now();
    while !login.is_visible().unwrap() {
        assert!(
            showing.elapsed() < Duration::from_secs(5),
            "Google window did not show"
        );
        thread::sleep(Duration::from_millis(50));
    }
    login
        .eval("location.href = 'https://blocked.invalid/'")
        .unwrap();
    wait(c, 8, |r| {
        r.details[muse].as_ref().and_then(|d| d.3.as_deref()) == Some("blocked.invalid")
    });
    assert_eq!(login.url().unwrap().path(), "/muse/google");
    login.eval("location.href = '/muse/return'").unwrap();
    wait_until(
        &view,
        8,
        "Muse redirect",
        "window.loginTest.location.pathname === '/muse/return'",
    );
    login
        .eval("window.opener.loginReturned = true; window.close()")
        .unwrap();
    wait_until(
        &view,
        8,
        "Muse login callback",
        "window.loginReturned === true && window.loginTest.closed",
    );
    let closed = Instant::now();
    while host
        .get_webview_window(&format!("login-{muse_id}"))
        .is_some()
    {
        assert!(
            closed.elapsed() < Duration::from_secs(4),
            "stale Tauri login window"
        );
        thread::sleep(Duration::from_millis(50));
    }
    println!("PASS Muse hidden relay reached Google fixture and returned to its opener");
    view.eval("window.rejected = window.open('about:blank', '_blank'); window.rejected.location = '/muse/relay?u=https%3A%2F%2Funrelated.invalid%2F&h=test'").unwrap();
    wait(c, 8, |r| {
        r.details[muse].as_ref().and_then(|d| d.3.as_deref()) == Some("unrelated.invalid")
    });
    wait_until(
        &view,
        8,
        "rejected reservation released",
        "window.rejected.closed",
    );
    println!("PASS Muse rejected non-Google first navigation and released the popup");
    open_login();
    let login = host
        .get_webview_window(&format!("login-{muse_id}"))
        .unwrap();
    login
        .eval("location.href = 'https://example.invalid/blocked'")
        .unwrap();
    wait(c, 8, |r| {
        r.details[muse].as_ref().and_then(|d| d.3.as_deref()) == Some("example.invalid")
    });
    assert_eq!(login.url().unwrap().path(), "/muse/login");
    send_key(rail, None, "2", "ctrlKey: true");
    wait(c, 8, |r| r.active == Some(Site::X));
    send_key(rail, None, "6", "ctrlKey: true");
    let resumed = wait(c, 8, |r| r.active == Some(Site::Muse));
    assert_eq!(resumed.ids[muse], Some(muse_id));
    send_key(rail, None, "2", "ctrlKey: true");
    wait(c, 8, |r| r.active == Some(Site::X));
    println!("PASS Muse below mail, lazy load and Ctrl+6 reuse");

    // 9. File download save + duplicate/cancel + external origin blocked.
    std::env::set_var("SOCIALDECK_SMOKE_DOWNLOAD", "save");
    let download_file = root.join("download.bin");
    x_view
        .eval("document.getElementById('go-download').click()")
        .unwrap();
    let start = Instant::now();
    while fs::read(&download_file).ok().as_deref() != Some(b"hello-download") {
        assert!(
            start.elapsed() < Duration::from_secs(10),
            "download.bin not saved"
        );
        thread::sleep(Duration::from_millis(60));
    }
    let before_cancel = crate::transfers::cancelled_downloads();
    std::env::set_var("SOCIALDECK_SMOKE_DOWNLOAD", "cancel");
    click_selector(rail, "home before second download", "[data-deck='home']");
    wait(c, 10, |r| r.phases[Site::X as usize] == Some(Phase::Ready));
    await_title(&x_view, "zh-CN");
    x_view
        .eval("document.getElementById('go-download').click()")
        .unwrap();
    let start = Instant::now();
    while crate::transfers::cancelled_downloads() <= before_cancel {
        assert!(
            start.elapsed() < Duration::from_secs(10),
            "duplicate download was not cancelled"
        );
        thread::sleep(Duration::from_millis(60));
    }
    click_selector(rail, "home after download", "[data-deck='home']");
    wait(c, 10, |r| r.phases[Site::X as usize] == Some(Phase::Ready));
    std::env::remove_var("SOCIALDECK_SMOKE_DOWNLOAD");
    assert_eq!(fs::read(&download_file).unwrap(), b"hello-download");

    x_view
        .eval("document.getElementById('go-ext').click()")
        .unwrap();
    wait(c, 8, |r| {
        r.details[Site::X as usize]
            .as_ref()
            .and_then(|d| d.3.as_deref())
            == Some("example.org")
    });
    assert_eq!(x_view.url().unwrap(), local_url(Site::X).unwrap());
    println!("PASS download save/cancel hook and external URL blocking verified");

    // 10. Regression with Round 03 UI: create workspace, change UI+web language to English,
    //     verify work X gets en-US, then run 50 alternating workspace/split switches.
    click_selector(rail, "open workspaces", "button.workspace-button");
    workspaces_ready(rail, "工作空间");
    click_selector(rail, "new workspace", ".workspace-new-button");
    dialog_title(rail, "#workspace-dialog-title", "新建工作空间");
    set_input(rail, "#workspace-name", "工作");
    click_selector(
        rail,
        "create work",
        ".workspace-dialog button[type='submit']",
    );
    dialog_title(rail, "#workspace-dialog-title", "切换到「工作」？");
    click_selector(
        rail,
        "confirm switch to work",
        ".workspace-dialog button[type='submit']",
    );
    dialog_closed(rail);
    wait_text(rail, 15, ".workspace-current-name", "工作");
    click_selector(rail, "open settings in work", "button.settings-button");
    settings_ready(rail, "设置");
    click_selector(
        rail,
        "switch UI language to English",
        "input[name='ui-language'][value='en']",
    );
    dialog_title(rail, "#language-dialog-title", "Interface language updated");
    click_selector(rail, "reload now", ".confirm-dialog .dialog-button.primary");
    dialog_closed(rail);
    click_selector(rail, "close settings in work", "button.settings-back");
    wait(c, 15, |r| r.panel == Panel::Rail);
    click_selector(rail, "select X in work", "button.site-button.x");
    let work_x_report = wait(c, 15, |r| {
        r.active == Some(Site::X) && r.phases[Site::X as usize] == Some(Phase::Ready)
    });
    let work_x_view = host
        .get_webview(&format!(
            "x-{}",
            work_x_report.ids[Site::X as usize].unwrap()
        ))
        .unwrap();
    await_title(&work_x_view, "en-US");

    let spaces = c.workspace(WorkspaceAction::List).unwrap().index;
    let personal = spaces.spaces[0].id.clone();
    let work = spaces.spaces[1].id.clone();
    assert_eq!(spaces.active, work);
    assert!(host
        .get_webview_window(&format!("login-{muse_id}"))
        .is_none());
    println!("PASS Muse login rejects unrelated origins and closes on workspace switch");

    let measure = std::env::var_os("SOCIALDECK_MEASURE_SPLIT").is_some();
    for step in 0..50 {
        let (from, to) = if step % 2 == 0 {
            (&work, &personal)
        } else {
            (&personal, &work)
        };
        c.workspace(WorkspaceAction::Switch {
            from: from.clone(),
            id: to.clone(),
            confirmed: true,
        })
        .unwrap();
        let state = wait(c, 20, |r| {
            r.panel == Panel::Rail
                && if *to == personal {
                    r.deck.split && r.deck.left == Site::X && r.deck.right == Site::Telegram
                } else {
                    !r.deck.split && r.active == Some(Site::X)
                }
        });
        assert!(state.ids.iter().flatten().count() <= 2);
        if measure && matches!(step + 1, 10 | 30 | 50) {
            thread::sleep(Duration::from_secs(2));
            println!("Split workspace switches {}", step + 1);
            let script = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../tests/performance.ps1");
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
    // End on personal split (X + Telegram, focus Left, ratio 55) for restart persistence check.
    c.workspace(WorkspaceAction::Switch {
        from: work,
        id: personal,
        confirmed: true,
    })
    .unwrap();
    let final_state = wait(c, 20, |r| {
        r.deck.split
            && r.deck.left == Site::X
            && r.deck.right == Site::Telegram
            && r.deck.focus == crate::workspace::Pane::Left
            && r.deck.ratio == 55
            && r.phases[Site::X as usize] == Some(Phase::Ready)
            && r.phases[Site::Telegram as usize] == Some(Phase::Ready)
    });
    assert!(final_state.valid);
    println!("PASS 50 alternating workspace/split switches without residual views or language regression");
}

fn restart(host: &Host, c: &Control, rail: &crate::View) {
    let restored = wait(c, 25, |r| {
        r.panel == Panel::Rail
            && r.deck.split
            && r.deck.left == Site::X
            && r.deck.right == Site::Telegram
            && r.deck.focus == crate::workspace::Pane::Left
            && r.deck.ratio == 55
            && r.active == Some(Site::X)
            && r.phases[Site::X as usize] == Some(Phase::Ready)
            && r.phases[Site::Telegram as usize] == Some(Phase::Ready)
    });
    assert!(restored.valid);
    assert_true(
        rail,
        10,
        "English UI restored alongside split deck",
        "document.documentElement.lang === 'en-US' && document.querySelector('[data-deck=\"swap\"]') !== null",
    );
    let x_view = host
        .get_webview(&format!("x-{}", restored.ids[Site::X as usize].unwrap()))
        .unwrap();
    await_title(&x_view, "en-US");

    // Exit split via toolbar [data-deck="single"], verify clean return to single pane.
    click_selector(rail, "exit split", "[data-deck='single']");
    let single = wait(c, 12, |r| !r.deck.split && r.active == Some(Site::X));
    assert!(single.valid);
    println!(
        "PASS restart preserves split layout, ratio 55, focus, language, and exits split cleanly"
    );
}

pub(super) fn exercise(host: &Host, c: &Control) {
    let rail = host.get_webview("shell").expect("shell webview");
    if std::env::args().any(|a| a == "ui04-restart") {
        restart(host, c, &rail);
    } else {
        first_launch(host, c, &rail);
    }
}
