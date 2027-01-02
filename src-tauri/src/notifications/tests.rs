use super::*;
use rusqlite::Connection;

#[test]
fn muse_is_not_a_notification_source() {
    let prefs = Preferences {
        web: [Permission::Allow; Site::SOCIAL.len()],
        ..Default::default()
    };
    assert_eq!(prefs.permission(Site::Muse), Permission::Deny);
    assert!(prefs.is_source_suppressed("muse"));
    assert!(!Preferences::valid_source("muse"));
    assert!(Site::SOCIAL
        .iter()
        .all(|s| Preferences::valid_source(s.label())));
    assert_eq!(prefs.permission(Site::Telegram), Permission::Allow);
}

fn mail_msg(
    ws: &MailWorkspaceId,
    account: &MailAccountId,
    uid: u32,
    received_at_ms: i64,
    seen: bool,
) -> crate::mail::MailMessage {
    crate::mail::MailMessage {
        scope: crate::mail::AccountScope {
            workspace_id: ws.clone(),
            account_id: account.clone(),
        },
        remote_id: crate::mail::RemoteMessageId {
            folder: "INBOX".into(),
            uid_validity: std::num::NonZeroU32::MIN,
            uid: std::num::NonZeroU32::new(uid).unwrap(),
        },
        subject: Some("Synthetic".into()),
        sender: Some("mock@example.invalid".into()),
        received_at_ms,
        flags: crate::mail::MailFlags {
            seen,
            ..Default::default()
        },
        notification_state: crate::mail::NotificationState::Pending,
    }
}

#[test]
fn quiet_hours_and_source_muting_validate_and_suppress() {
    let mut prefs = Preferences {
        enabled: true,
        mail_sync: true,
        quiet: Some([22 * 60, 7 * 60]),
        muted: vec!["x".into()],
        web: [Permission::Allow; 4],
    };
    assert!(prefs.validate().is_ok());
    assert!(prefs.suppressed("mail", 23 * 60));
    assert!(prefs.suppressed("mail", 6 * 60));
    assert!(!prefs.suppressed("mail", 12 * 60));
    assert!(prefs.suppressed("x", 12 * 60));
    assert!(!prefs.suppressed("whatsapp", 12 * 60));

    prefs.quiet = Some([600, 600]);
    assert!(prefs.validate().is_err());
    prefs.quiet = None;
    prefs.muted = vec!["unknown".into()];
    assert!(prefs.validate().is_err());
}

#[test]
fn mail_page_deduplicates_skips_historic_and_retries_bounded() {
    let mut index = Index::open(Connection::open_in_memory().unwrap()).unwrap();
    let ws: MailWorkspaceId = "default".to_owned().try_into().unwrap();
    let account = crate::mail::MailAccount {
        scope: crate::mail::AccountScope {
            workspace_id: ws.clone(),
            account_id: MailAccountId::generate(),
        },
        display_name: "Test".into(),
        address: "test@example.invalid".into(),
        connection: MailConnection::Web { url: None },
        created_at_ms: 1,
        oauth: None,
        bridge: None,
    };
    index.register_web(&account).unwrap();

    let prefs = Preferences {
        enabled: true,
        mail_sync: true,
        quiet: None,
        muted: vec![],
        web: [Permission::Allow; 4],
    };
    queue::save(&index.0, ws.as_str(), &prefs, 1_000).unwrap();

    let old_msg = mail_msg(&ws, &account.scope.account_id, 1, 500, false);
    let new_msg = mail_msg(&ws, &account.scope.account_id, 2, 1_500, false);
    let seen_msg = mail_msg(&ws, &account.scope.account_id, 3, 2_000, true);
    queue::mail_page(&index.0, ws.as_str(), &[old_msg, new_msg.clone(), seen_msg]).unwrap();
    // Duplicate sync of same message must not enqueue a second event.
    queue::mail_page(&index.0, ws.as_str(), &[new_msg]).unwrap();

    let (count, _) = queue::pending(&index.0, ws.as_str()).unwrap();
    assert_eq!(count, 1);

    let now = Clock::local();
    let sound = sound::SoundSettings::default();
    let res = queue::dispatch(&mut index.0, ws.as_str(), &prefs, &sound, now, |_| {
        Delivery::Unavailable
    })
    .unwrap();
    assert_eq!(res, Some(Delivery::Retrying));
    let (count, retry_at) = queue::pending(&index.0, ws.as_str()).unwrap();
    assert_eq!(count, 1);
    assert_eq!(retry_at, Some(now.ms + 5_000));

    let res = queue::dispatch(
        &mut index.0,
        ws.as_str(),
        &prefs,
        &sound,
        Clock {
            ms: now.ms + 5_000,
            minute: 12 * 60,
        },
        |_| Delivery::Simulated,
    )
    .unwrap();
    assert_eq!(res, Some(Delivery::Simulated));
    assert_eq!(queue::pending(&index.0, ws.as_str()).unwrap().0, 0);
}

#[test]
fn quiet_hours_defer_without_permanently_muting_and_mail_action_rejects_non_mail_or_unconfirmed() {
    let root = std::env::temp_dir().join(format!("SocialDeck-hub-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&root).unwrap();
    let (tx, _rx) = mpsc::channel();
    let ws_id: WorkspaceId = serde_json::from_str("\"default\"").unwrap();
    let mut hub = Hub::new(&root, &ws_id, tx);

    // Save quiet hours 22:00 - 07:00
    let prefs = Preferences {
        enabled: true,
        mail_sync: true,
        quiet: Some([22 * 60, 7 * 60]),
        muted: vec![],
        web: [Permission::Allow; 4],
    };
    let status = hub
        .action(Action::Save {
            preferences: prefs.clone(),
        })
        .unwrap();
    assert!(status.preferences.enabled);

    // Enqueue a social event during quiet hours and verify it stays pending for post-quiet delivery.
    let index = hub.index.as_mut().unwrap();
    let social_origin = NotificationOrigin::Social {
        platform: Site::X,
        event_id: "evt-quiet".into(),
    };
    let quiet_clock = Clock {
        ms: 100_000,
        minute: 23 * 60,
    };
    let event = crate::mail::NotificationEvent {
        id: "ev-social".into(),
        workspace_id: hub.ws.clone(),
        origin: social_origin,
        kind: NotificationKind::WebNotification,
        title: "Social".into(),
        sender: None,
        occurred_at_ms: quiet_clock.ms,
        unread: true,
        state: crate::mail::NotificationState::Pending,
    };
    let sound = sound::SoundSettings::default();
    queue::push(
        &index.0,
        &hub.ws,
        event.origin.clone(),
        event.kind,
        &prefs,
        false,
    )
    .unwrap();
    let listed = queue::list_events(&index.0, &hub.ws).unwrap();
    assert_eq!(listed.len(), 1);
    let social_id = listed[0].id.clone();

    // Attempting mail delete on a social event must be rejected by Rust.
    assert_eq!(
        hub.action(Action::MailAction {
            event_ids: vec![social_id.clone()],
            action: MailMessageAction::DeleteMessages,
            target_folder: None,
            confirmed: true,
        })
        .err(),
        Some("mail_action_not_allowed")
    );

    // Unconfirmed destructive action must be rejected.
    assert_eq!(
        hub.action(Action::MailAction {
            event_ids: vec![social_id],
            action: MailMessageAction::DeleteMessages,
            target_folder: None,
            confirmed: false,
        })
        .err(),
        Some("confirmation_required")
    );

    // Direct quiet-hour dispatch defers rather than permanently muting.
    let idx = hub.index.as_mut().unwrap();
    idx.0
        .execute(
            "UPDATE notification_events SET state='pending', retry_at_ms=? WHERE workspace_id='default'",
            [quiet_clock.ms],
        )
        .unwrap();
    let deferred = queue::dispatch(&mut idx.0, "default", &prefs, &sound, quiet_clock, |_| {
        Delivery::Simulated
    })
    .unwrap();
    assert_eq!(deferred, Some(Delivery::Muted));
    let (pending_after_quiet, next_due) = queue::pending(&idx.0, "default").unwrap();
    assert_eq!(pending_after_quiet, 1);
    assert!(next_due.unwrap() > quiet_clock.ms);
    let delivered = queue::dispatch(
        &mut idx.0,
        "default",
        &prefs,
        &sound,
        Clock {
            ms: next_due.unwrap(),
            minute: 7 * 60,
        },
        |_| Delivery::Simulated,
    )
    .unwrap();
    assert_eq!(delivered, Some(Delivery::Simulated));
    assert_eq!(queue::pending(&idx.0, "default").unwrap().0, 0);

    drop(hub);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
#[ignore = "local SQLite benchmark: compare one-by-one and batched notification commands"]
fn notification_command_cost() {
    let root = std::env::temp_dir().join(format!("SocialDeck-cost-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir(&root).unwrap();
    let (tx, _rx) = mpsc::channel();
    let ws: WorkspaceId = serde_json::from_str("\"default\"").unwrap();
    let mut hub = Hub::new(&root, &ws, tx);
    hub.ensure_open().unwrap();
    for n in 0..200 {
        let origin = NotificationOrigin::Social {
            platform: Site::X,
            event_id: n.to_string(),
        };
        queue::push(
            &hub.index.as_ref().unwrap().0,
            &hub.ws,
            origin,
            NotificationKind::WebNotification,
            &hub.prefs,
            true,
        )
        .unwrap();
    }
    let ids: Vec<_> = hub
        .action(Action::ListEvents)
        .unwrap()
        .events
        .into_iter()
        .map(|e| e.id)
        .collect();
    assert_eq!(ids.len(), 200);
    for chunk in [1, 200, 200, 1, 1, 200] {
        hub.action(Action::SetEventsRead {
            event_ids: ids.clone(),
            unread: true,
        })
        .unwrap();
        let mut bytes = 0;
        let start = Instant::now();
        for part in ids.chunks(chunk) {
            let result = hub
                .action(Action::SetEventsRead {
                    event_ids: part.to_vec(),
                    unread: false,
                })
                .unwrap();
            bytes += serde_json::to_vec(&result).unwrap().len();
        }
        println!(
            "batch={chunk} bytes={bytes} us={}",
            start.elapsed().as_micros()
        );
        let events = hub.action(Action::ListEvents).unwrap().events;
        assert_eq!(events.len(), ids.len());
        assert!(events.iter().all(|e| !e.unread));
    }
    drop(hub);
    std::fs::remove_dir_all(root).unwrap();
}
