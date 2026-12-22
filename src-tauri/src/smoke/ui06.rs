//! v1.52 Round 02 local window regression:
//! Verifies main-window Mail panel switching, embedded isolated webmail WebView2
//! (data-dir verification, Accept-Language header, DPI-scaled bounds & resize),
//! lossless restoration of 4-site split layout/ratio/focus/state, and workspace cleanup.
use super::ui03::*;
use super::*;
use crate::{
    mail::{AccountScope, MailAccount, MailAccountId, MailConnection, MailWorkspaceId},
    mail_accounts::open_production_index,
    mail_workspace::Action as MailWorkspaceAction,
    workspace::Action as WorkspaceAction,
};
use std::sync::mpsc;
use tauri::PhysicalSize;

fn set_split_select(rail: &crate::View, value: &str) {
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

pub fn exercise(host: &Host, c: &Control) {
    let root = profile_root().unwrap();
    let rail = host.get_webview("shell").unwrap();

    let default_ws = crate::workspace::WorkspaceId::personal();

    // 1. Wait for initial ready site (WhatsApp), enter split mode with X, set ratio=55, focus right (X).
    let initial = wait(c, 25, |r| {
        r.panel == Panel::Rail
            && r.active == Some(Site::Whatsapp)
            && r.phases[Site::Whatsapp as usize] == Some(Phase::Ready)
    });
    assert!(!initial.deck.split);

    set_split_select(&rail, "x");
    let _split = wait(c, 20, |r| {
        r.deck.split
            && r.deck.left == Site::Whatsapp
            && r.deck.right == Site::X
            && r.phases[Site::Whatsapp as usize] == Some(Phase::Ready)
            && r.phases[Site::X as usize] == Some(Phase::Ready)
    });
    let (tx, rx) = mpsc::channel();
    c.send(Event::Deck(
        default_ws.clone(),
        Some(Site::Whatsapp),
        crate::deck::Action::Ratio { value: 55 },
        tx,
    ))
    .unwrap();
    rx.recv().unwrap().unwrap();
    let (tx, rx) = mpsc::channel();
    c.send(Event::Deck(
        default_ws.clone(),
        Some(Site::Whatsapp),
        crate::deck::Action::Focus { site: Site::X },
        tx,
    ))
    .unwrap();
    rx.recv().unwrap().unwrap();

    let before_mail = wait(c, 10, |r| {
        r.panel == Panel::Rail
            && r.deck.split
            && r.deck.ratio == 55
            && r.deck.focus == crate::workspace::Pane::Right
            && r.active == Some(Site::X)
    });
    let wa_id = before_mail.ids[Site::Whatsapp as usize].unwrap();
    let x_id = before_mail.ids[Site::X as usize].unwrap();
    let x_view = host.get_webview(&format!("x-{x_id}")).unwrap();
    perf::query(&x_view, "window.__mailSwitchAlive = 'preserved'");

    // 2. Register an isolated loopback webmail account in SQLite (never touches Credential Manager).
    let port = std::env::var("SOCIALDECK_LOCAL_PORT").unwrap();
    let ws_id: MailWorkspaceId = "default".to_owned().try_into().unwrap();
    let acc_id = MailAccountId::generate();
    let web_account = MailAccount {
        scope: AccountScope {
            workspace_id: ws_id,
            account_id: acc_id.clone(),
        },
        display_name: "Fixture Webmail".into(),
        address: "web@example.invalid".into(),
        connection: MailConnection::Web {
            url: Some(format!("http://127.0.0.1:{port}/mail")),
        },
        created_at_ms: 1,
        oauth: None,
        bridge: None,
    };
    let mut index = open_production_index(&root).unwrap();
    index.register_web(&web_account).unwrap();
    drop(index);

    // 3. Switch to main-window Mail panel; verify both split sites hide while preserving deck & instances.
    let (tx, rx) = mpsc::channel();
    c.send(Event::OpenMail(tx)).unwrap();
    rx.recv().unwrap().unwrap();
    let mail_open = wait(c, 10, |r| r.panel == Panel::Mail);
    assert!(mail_open.deck.split && mail_open.deck.ratio == 55);
    assert_eq!(mail_open.ids[Site::Whatsapp as usize], Some(wa_id));
    assert_eq!(mail_open.ids[Site::X as usize], Some(x_id));
    assert!(mail_open.embedded_webmail.is_none());
    println!("PASS Panel::Mail hides split social views while keeping instances");

    // 4. Mount embedded isolated webmail WebView2 inside the main window content region.
    let (tx, rx) = mpsc::channel();
    c.send(Event::MailWorkspace(
        default_ws.clone(),
        Box::new(MailWorkspaceAction::OpenEmbeddedWebmail {
            account_id: acc_id.clone(),
            top_bar_px: Some(88),
        }),
        tx,
    ))
    .unwrap();
    let res = rx.recv().unwrap().unwrap();
    assert_eq!(res.embedded_webmail_account_id, Some(acc_id.clone()));
    let mounted = wait(c, 15, |r| {
        r.panel == Panel::Mail
            && r.embedded_webmail
                .as_ref()
                .is_some_and(|(id, vis)| id == acc_id.as_str() && *vis)
    });
    assert!(mounted.valid);
    assert!(root
        .join("mail")
        .join("web")
        .join("default")
        .join(acc_id.as_str())
        .exists());
    let webmail_view = host
        .webviews()
        .into_iter()
        .find(|v| v.label().starts_with("mail-web-"))
        .expect("embedded webmail child webview");
    let started_lang = Instant::now();
    loop {
        if perf::query(&webmail_view, "document.title") == "\"zh-CN\"" {
            break;
        }
        assert!(
            started_lang.elapsed() < Duration::from_secs(10),
            "embedded webmail did not receive Accept-Language header"
        );
        thread::sleep(Duration::from_millis(80));
    }
    println!("PASS embedded webmail mounts with verified isolated profile and aligned frame");

    // 5. Resize window to 960x640 and back to 1440x900; verify embedded webmail frame stays aligned.
    let scale = host.scale_factor().unwrap();
    host.set_size(PhysicalSize::new(
        (960.0 * scale).round() as u32,
        (640.0 * scale).round() as u32,
    ))
    .unwrap();
    let narrow = wait(c, 10, |r| {
        r.panel == Panel::Mail && r.width == (960.0 * scale).round() as u32
    });
    assert!(narrow.valid);
    host.set_size(PhysicalSize::new(
        (1440.0 * scale).round() as u32,
        (900.0 * scale).round() as u32,
    ))
    .unwrap();
    let wide = wait(c, 10, |r| {
        r.panel == Panel::Mail && r.width == (1440.0 * scale).round() as u32
    });
    assert!(wide.valid);
    println!("PASS embedded webmail tracks narrow 960x640 and 1440x900 resizes");

    // 6. Opening Settings hides embedded webmail; returning to Mail shows it again.
    let (tx, rx) = mpsc::channel();
    c.send(Event::OpenSettings(tx)).unwrap();
    rx.recv().unwrap().unwrap();
    let in_settings = wait(c, 10, |r| {
        r.panel == Panel::Settings && r.embedded_webmail.as_ref().is_some_and(|(_, vis)| !*vis)
    });
    assert!(in_settings.valid);

    // 7. Return from Settings/Mail to 4-site Rail: exact split layout (55%, right focus X) & JS state restored!
    let (tx, rx) = mpsc::channel();
    c.send(Event::CloseMail(tx)).unwrap();
    rx.recv().unwrap().unwrap();
    let restored = wait(c, 10, |r| {
        r.panel == Panel::Rail
            && r.deck.split
            && r.deck.left == Site::Whatsapp
            && r.deck.right == Site::X
            && r.deck.ratio == 55
            && r.deck.focus == crate::workspace::Pane::Right
            && r.active == Some(Site::X)
            && r.embedded_webmail.as_ref().is_some_and(|(_, vis)| !*vis)
    });
    assert_eq!(restored.ids[Site::Whatsapp as usize], Some(wa_id));
    assert_eq!(restored.ids[Site::X as usize], Some(x_id));
    assert_eq!(
        perf::query(&x_view, "window.__mailSwitchAlive"),
        "\"preserved\""
    );
    println!("PASS returning to 4-site rail restores split layout, focus, and live JS state");

    // 8. Ctrl+5 shortcut (Signal::OpenMail) enters Mail, and WebmailShortcut(Site::Whatsapp) returns to Rail.
    c.send(Event::Browser(
        default_ws.clone(),
        Site::X,
        x_id,
        native::Signal::OpenMail,
    ))
    .unwrap();
    wait(c, 10, |r| {
        r.panel == Panel::Mail && r.embedded_webmail.as_ref().is_some_and(|(_, vis)| *vis)
    });
    c.send(Event::WebmailShortcut(Site::Whatsapp)).unwrap();
    let back_wa = wait(c, 10, |r| {
        r.panel == Panel::Rail
            && r.active == Some(Site::Whatsapp)
            && r.deck.split
            && r.deck.ratio == 55
            && r.embedded_webmail.as_ref().is_some_and(|(_, vis)| !*vis)
    });
    assert_eq!(back_wa.ids[Site::Whatsapp as usize], Some(wa_id));
    assert_eq!(back_wa.ids[Site::X as usize], Some(x_id));
    println!("PASS Ctrl+5 and webmail Ctrl+1 shortcut switch seamlessly");

    // 9. Switching workspace destroys the previous workspace's embedded webmail WebView2.
    let (tx, rx) = mpsc::channel();
    c.send(Event::OpenSettings(tx)).unwrap();
    rx.recv().unwrap().unwrap();
    let (tx, rx) = mpsc::channel();
    c.send(Event::Workspace(
        WorkspaceAction::Create {
            name: "工作".into(),
        },
        tx,
    ))
    .unwrap();
    let created = rx.recv().unwrap().unwrap();
    let work_id = created
        .index
        .spaces
        .iter()
        .find(|s| s.name == "工作")
        .unwrap()
        .id
        .clone();
    let (tx, rx) = mpsc::channel();
    c.send(Event::Workspace(
        WorkspaceAction::Switch {
            id: work_id,
            from: default_ws,
            confirmed: true,
        },
        tx,
    ))
    .unwrap();
    rx.recv().unwrap().unwrap();
    let switched = wait(c, 15, |r| r.embedded_webmail.is_none());
    assert!(switched.valid);
    println!("PASS workspace switch tears down old embedded webmail WebView2");
}
