//! A loopback-only Gmail stand-in. Never inspect live Google documents.
use super::*;
use crate::gmail_theme::APPLIED;
use std::sync::atomic::Ordering;

pub(super) fn exercise(host: &Host, c: &Control) {
    let url = local_url(Site::X).unwrap().join("/gmail").unwrap();
    let rail = host.get_webview("shell").unwrap();
    let initial = wait(c, 30, |r| {
        r.panel == Panel::Rail && r.phases[0] == Some(Phase::Ready)
    });
    let social = host
        .get_webview(&format!("whatsapp-{}", initial.ids[0].unwrap()))
        .unwrap();
    assert_eq!(social.url().unwrap(), local_url(Site::Whatsapp).unwrap());
    let media = "matchMedia('(prefers-color-scheme: dark)').matches";
    let social_dark = perf::query(&social, media);
    let open = || {
        let (tx, rx) = mpsc::channel();
        c.send(Event::OpenMail(tx)).unwrap();
        rx.recv_timeout(Duration::from_secs(15)).unwrap().unwrap();
        wait(c, 15, |r| r.panel == Panel::Mail && r.mail_ready.is_some())
            .mail_ready
            .unwrap()
    };
    let id = open();
    let mail = host.get_webview(&format!("mail-web-{id}")).unwrap();
    assert_eq!(mail.url().unwrap(), url);
    let check = |dark: bool| {
        let expected = if dark { 2 } else { 1 };
        let start = Instant::now();
        loop {
            assert_eq!(mail.url().unwrap(), url);
            let actual = perf::query(&mail, media);
            let applied = APPLIED.load(Ordering::Acquire);
            if actual == dark.to_string() && applied == expected {
                break;
            }
            assert!(
                start.elapsed() < Duration::from_secs(8),
                "expected dark={dark}, actual media={actual}, auto-dark result={applied}"
            );
            thread::sleep(Duration::from_millis(80));
        }
    };
    check(true);
    assert_eq!(
        perf::query(
            &mail,
            "(() => {document.querySelector('#editor').value='unsent';return true})()"
        ),
        "true"
    );
    for theme in ["light", "dark", "system"] {
        ui03::click_selector(&rail, "settings", "button.settings-button");
        wait(c, 10, |r| r.panel == Panel::Settings);
        ui03::settings_ready(&rail, "设置");
        let selector = format!("input[name='theme'][value='{theme}']");
        APPLIED.store(0, Ordering::Release);
        ui03::click_selector(&rail, "change theme", &selector);
        ui03::wait_until(&rail,8,"saved theme",&format!("document.documentElement.dataset.theme === '{theme}' && !document.querySelector('button.settings-back').disabled"));
        let expected = perf::query(
            &rail,
            "document.documentElement.dataset.resolvedTheme==='dark'",
        ) == "true";
        assert!(theme == "system" || expected == (theme == "dark"));
        ui03::click_selector(&rail, "back", "button.settings-back");
        wait(c, 10, |r| r.panel == Panel::Rail);
        assert_eq!(open(), id);
        check(expected);
        assert_eq!(
            perf::query(&mail, "document.querySelector('#editor').value==='unsent'"),
            "true"
        );
        assert_eq!(perf::query(&social, media), social_dark);
        println!("PASS Gmail {theme}: matches shell, editor retained, other site unchanged");
    }
    ui03::click_selector(
        &rail,
        "other mail",
        ".deck-layout .deck-pill-btn:not(.primary)",
    );
    ui03::wait_until(
        &rail,
        10,
        "other mail ready",
        "document.querySelector('.mail-ws-topbar button')?.textContent.includes('Gmail')",
    );
    wait(c, 10, |r| r.embedded_webmail.is_none());
    ui03::click_selector(&rail, "return to Gmail", ".mail-ws-topbar button");
    wait(c, 15, |r| r.panel == Panel::Mail && r.mail_ready.is_some());
    ui03::wait_until(
        &rail,
        10,
        "Gmail toolbar restored",
        "!!document.querySelector('.gmail-title') && !document.querySelector('.mail-workspace')",
    );
    println!("PASS Gmail -> other accounts -> Gmail through real IPC");
}
