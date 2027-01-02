//! Durable, workspace-scoped notification outbox. The manager is the only dispatcher.
use super::*;
use crate::mail::{
    MailAccountId, MailMessage, MailMessageAction, NotificationEvent, NotificationKind as Kind,
    NotificationOrigin as Origin, NotificationState, RemoteMessageId,
};
use rusqlite::{params, Connection, OptionalExtension};

pub(super) fn load(db: &Connection, ws: &str) -> Result<(Preferences, i64), ()> {
    let row = db
        .query_row(
            "SELECT preferences,mail_since_ms FROM notification_settings WHERE workspace_id=?",
            [ws],
            |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)),
        )
        .optional()
        .map_err(|_| ())?;
    let Some((json, since)) = row else {
        return Ok((Preferences::default(), 0));
    };
    let prefs: Preferences = serde_json::from_str(&json).map_err(|_| ())?;
    prefs.validate()?;
    Ok((prefs, since))
}
pub(super) fn save(db: &Connection, ws: &str, prefs: &Preferences, since: i64) -> Result<(), ()> {
    prefs.validate()?;
    let json = serde_json::to_string(prefs).map_err(|_| ())?;
    db.execute(
        "INSERT INTO notification_settings VALUES(?,?,?) ON CONFLICT(workspace_id) DO UPDATE SET
        preferences=excluded.preferences,mail_since_ms=excluded.mail_since_ms",
        params![ws, json, since],
    )
    .map_err(|_| ())?;
    Ok(())
}
fn source_key(origin: &Origin) -> Result<(&'static str, Option<&str>, String), ()> {
    match origin {
        Origin::Mail {
            account_id,
            remote_id,
        } => Ok((
            "mail",
            Some(account_id.as_str()),
            serde_json::to_string(remote_id).map_err(|_| ())?,
        )),
        Origin::Social { platform, event_id } => Ok((platform.label(), None, event_id.clone())),
        Origin::Application {
            account_id,
            event_id,
        } => Ok((
            "application",
            account_id.as_ref().map(|a| a.as_str()),
            event_id.clone(),
        )),
    }
}
fn kind_name(kind: Kind) -> Result<String, ()> {
    serde_json::to_value(kind)
        .map_err(|_| ())?
        .as_str()
        .map(str::to_owned)
        .ok_or(())
}
/// Exact mail identity survives clock changes. The sliding window also covers
/// arrivals just across adjacent fixed five-minute buckets and reversed arrival order.
fn insert(
    db: &Connection,
    event: &NotificationEvent,
    prefs: &Preferences,
    now: Clock,
    silent: bool,
) -> Result<bool, ()> {
    let (source, account, remote) = source_key(&event.origin)?;
    let ws = event.workspace_id.as_str();
    let kind = kind_name(event.kind)?;
    let (state, retry_at) =
        if event.state == NotificationState::Muted || prefs.is_source_suppressed(source) {
            ("muted", now.ms)
        } else if let Some(until) = prefs.quiet_until_ms(now) {
            // Defer during quiet hours instead of permanently discarding.
            ("pending", until)
        } else {
            ("pending", now.ms)
        };
    let key = event.dedupe_key().map_err(|_| ())?;
    let inserted=db.execute(
        "INSERT INTO notification_events(workspace_id,event_id,source,account_id,remote_key,kind,title,sender,
         occurred_at_ms,unread,state,dedupe_key,created_at_ms,retry_at_ms,silent)
         SELECT ?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15
         WHERE NOT EXISTS (SELECT 1 FROM notification_events WHERE workspace_id=?1 AND source=?3
         AND account_id IS ?4 AND remote_key=?5 AND kind=?6 AND (?3='mail' OR occurred_at_ms BETWEEN ?9-299999 AND ?9+299999))
         ON CONFLICT(workspace_id,dedupe_key) DO NOTHING",
        params![ws,event.id,source,account,remote,kind,event.title,event.sender,event.occurred_at_ms,event.unread,state,key,now.ms,retry_at,silent]
    ).map_err(|_|())?;
    Ok(inserted == 1)
}

/// Called inside the same IMMEDIATE transaction as the cursor and header update.
pub(crate) fn mail_page(db: &Connection, ws: &str, messages: &[MailMessage]) -> Result<(), ()> {
    if messages.is_empty() {
        return Ok(());
    }
    let (prefs, since) = load(db, ws)?;
    if !prefs.mail_sync {
        for m in messages {
            if m.scope.workspace_id.as_str() != ws {
                return Err(());
            }
            db.execute(
                "UPDATE mail_messages SET notification_state='muted' WHERE workspace_id=? AND account_id=?
                AND folder=? AND uid_validity=? AND uid=? AND notification_state='pending'",
                params![
                    ws,
                    m.scope.account_id.as_str(),
                    m.remote_id.folder,
                    m.remote_id.uid_validity,
                    m.remote_id.uid
                ],
            )
            .map_err(|_| ())?;
        }
        return Ok(());
    }
    let now = Clock::local();
    for m in messages {
        if m.scope.workspace_id.as_str() != ws {
            return Err(());
        }
        let historic = m.received_at_ms < since || m.flags.seen || m.flags.deleted;
        let event = NotificationEvent {
            id: uuid::Uuid::new_v4().to_string(),
            workspace_id: m.scope.workspace_id.clone(),
            origin: Origin::Mail {
                account_id: m.scope.account_id.clone(),
                remote_id: m.remote_id.clone(),
            },
            kind: Kind::NewMail,
            title: m.subject.clone().unwrap_or_default(),
            sender: m.sender.clone(),
            occurred_at_ms: m.received_at_ms,
            unread: !m.flags.seen,
            state: if historic {
                NotificationState::Muted
            } else {
                NotificationState::Pending
            },
        };
        if !historic {
            insert(db, &event, &prefs, now, false)?;
        }
        let state = if historic || prefs.is_source_suppressed("mail") {
            "muted"
        } else {
            "pending"
        };
        if state == "muted" {
            db.execute("UPDATE mail_messages SET notification_state='muted' WHERE workspace_id=? AND account_id=?
                AND folder=? AND uid_validity=? AND uid=? AND notification_state='pending'",
                params![ws,m.scope.account_id.as_str(),m.remote_id.folder,m.remote_id.uid_validity,m.remote_id.uid]).map_err(|_|())?;
        }
    }
    Ok(())
}

pub(super) fn push(
    db: &Connection,
    ws: &MailWorkspaceId,
    origin: Origin,
    kind: Kind,
    prefs: &Preferences,
    silent: bool,
) -> Result<(), ()> {
    let now = Clock::local();
    let event = NotificationEvent {
        id: uuid::Uuid::new_v4().to_string(),
        workspace_id: ws.clone(),
        origin,
        kind,
        title: String::new(),
        sender: None,
        occurred_at_ms: now.ms,
        unread: true,
        state: NotificationState::Pending,
    };
    insert(db, &event, prefs, now, silent).map(|_| ())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Delivery {
    Ready,
    Accepted,
    Blocked,
    Retrying,
    Unavailable,
    Muted,
    #[cfg(any(test, feature = "smoke"))]
    Simulated,
}
pub(super) struct Request {
    pub id: String,
    pub source: String,
    pub kind: String,
    pub silent: bool,
}

pub(super) fn pending(db: &Connection, ws: &str) -> Result<(u32, Option<i64>), ()> {
    db.query_row("SELECT count(*),min(retry_at_ms) FROM notification_events WHERE workspace_id=? AND state='pending'",[ws],|r|Ok((r.get(0)?,r.get(1)?))).map_err(|_|())
}
/// At most five due rows per turn. A stable Windows tag replaces the same toast
/// if the process exits between OS acceptance and the SQLite acknowledgement.
pub(super) fn dispatch(
    db: &mut Connection,
    ws: &str,
    prefs: &Preferences,
    sound: &sound::SoundSettings,
    now: Clock,
    mut show: impl FnMut(&Request) -> Delivery,
) -> Result<Option<Delivery>, ()> {
    let rows=db.prepare("SELECT event_id,source,kind,silent,attempts,created_at_ms,retry_at_ms FROM notification_events
        WHERE workspace_id=? AND state='pending' AND retry_at_ms<=? ORDER BY retry_at_ms,occurred_at_ms,event_id LIMIT 5")
        .map_err(|_|())?.query_map(params![ws,now.ms],|r| Ok((Request{id:r.get(0)?,source:r.get(1)?,kind:r.get(2)?,silent:r.get(3)?},r.get::<_,u8>(4)?,r.get::<_,i64>(5)?,r.get::<_,i64>(6)?)))
        .map_err(|_|())?.collect::<rusqlite::Result<Vec<_>>>().map_err(|_|())?;
    let mut last = None;
    for (mut req, attempts, created, retry_at) in rows {
        let mut defer_until = None;
        let result = if prefs.is_source_suppressed(&req.source) {
            Delivery::Muted
        } else if let Some(until) = prefs.quiet_until_ms(now) {
            defer_until = Some(until);
            Delivery::Muted
        } else if now.ms.saturating_sub(retry_at.max(created)) > 900_000 {
            Delivery::Muted
        } else {
            let rule = sound.resolve(ws, &req.source);
            if rule.muted || rule.volume == 0 {
                req.silent = true;
            }
            show(&req)
        };
        let (state, next_retry, bump_attempts, reported) = if let Some(until) = defer_until {
            ("pending", until, false, Delivery::Muted)
        } else {
            match result {
                #[cfg(any(test, feature = "smoke"))]
                Delivery::Simulated => ("shown", now.ms, true, result),
                Delivery::Accepted => ("shown", now.ms, true, result),
                Delivery::Unavailable if attempts < 3 => (
                    "pending",
                    now.ms + [5_000, 30_000, 120_000][attempts as usize],
                    true,
                    Delivery::Retrying,
                ),
                _ => ("muted", now.ms, true, result),
            }
        };
        let tx = db.transaction().map_err(|_| ())?;
        tx.execute(
            "UPDATE notification_events SET state=?,attempts=CASE WHEN ? THEN min(4,attempts+1) ELSE attempts END,retry_at_ms=?
            WHERE workspace_id=? AND event_id=? AND state='pending'",
            params![state, bump_attempts, next_retry, ws, req.id],
        )
        .map_err(|_| ())?;
        if req.source == "mail" && state != "pending" {
            tx.execute("UPDATE mail_messages SET notification_state=?1 WHERE workspace_id=?2 AND
                (account_id,folder,uid_validity,uid)=(SELECT account_id,json_extract(remote_key,'$.folder'),
                json_extract(remote_key,'$.uidValidity'),json_extract(remote_key,'$.uid') FROM notification_events
                WHERE workspace_id=?2 AND event_id=?3)",params![state,ws,req.id]).map_err(|_|())?;
        }
        tx.commit().map_err(|_| ())?;
        last = Some(reported);
    }
    Ok(last)
}

fn parse_site(source: &str) -> Option<Site> {
    Site::SOCIAL.into_iter().find(|s| s.label() == source)
}
fn parse_kind(kind: &str) -> Option<Kind> {
    serde_json::from_value(serde_json::Value::String(kind.to_owned())).ok()
}
fn parse_state(state: &str) -> Option<NotificationState> {
    serde_json::from_value(serde_json::Value::String(state.to_owned())).ok()
}

pub(super) fn list_events(
    db: &Connection,
    ws: &MailWorkspaceId,
) -> Result<Vec<NotificationEvent>, ()> {
    let mut stmt = db
        .prepare(
            "SELECT event_id,source,account_id,remote_key,kind,title,sender,occurred_at_ms,unread,state
             FROM notification_events WHERE workspace_id=? AND state<>'dismissed'
             ORDER BY occurred_at_ms DESC, event_id DESC LIMIT 200",
        )
        .map_err(|_| ())?;
    let rows = stmt
        .query_map(params![ws.as_str()], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, Option<String>>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, String>(4)?,
                r.get::<_, String>(5)?,
                r.get::<_, Option<String>>(6)?,
                r.get::<_, i64>(7)?,
                r.get::<_, bool>(8)?,
                r.get::<_, String>(9)?,
            ))
        })
        .map_err(|_| ())?;
    let mut list = Vec::new();
    for row in rows {
        let (
            id,
            source,
            account_id,
            remote_key,
            kind_s,
            title,
            sender,
            occurred_at_ms,
            unread,
            state_s,
        ) = row.map_err(|_| ())?;
        let Some(kind) = parse_kind(&kind_s) else {
            continue;
        };
        let Some(state) = parse_state(&state_s) else {
            continue;
        };
        let origin = if source == "mail" {
            let Ok(acc) = account_id.unwrap_or_default().try_into() else {
                continue;
            };
            let Ok(remote_id) = serde_json::from_str::<RemoteMessageId>(&remote_key) else {
                continue;
            };
            Origin::Mail {
                account_id: acc,
                remote_id,
            }
        } else if let Some(platform) = parse_site(&source) {
            Origin::Social {
                platform,
                event_id: remote_key,
            }
        } else {
            let acc = account_id.and_then(|s| s.try_into().ok());
            Origin::Application {
                account_id: acc,
                event_id: remote_key,
            }
        };
        list.push(NotificationEvent {
            id,
            workspace_id: ws.clone(),
            origin,
            kind,
            title,
            sender,
            occurred_at_ms,
            unread,
            state,
        });
    }
    Ok(list)
}

pub(super) fn set_events_read(
    db: &mut Connection,
    ws: &str,
    event_ids: &[String],
    unread: bool,
) -> Result<(), ()> {
    update_events(db, ws, event_ids, unread, false)
}

pub(super) fn dismiss_events(
    db: &mut Connection,
    ws: &str,
    event_ids: &[String],
) -> Result<(), ()> {
    update_events(db, ws, event_ids, false, true)
}

fn update_events(
    db: &mut Connection,
    ws: &str,
    event_ids: &[String],
    unread: bool,
    dismiss: bool,
) -> Result<(), ()> {
    let sql = if dismiss {
        "UPDATE notification_events SET state='dismissed', unread=? WHERE workspace_id=? AND event_id=?"
    } else {
        "UPDATE notification_events SET unread=? WHERE workspace_id=? AND event_id=?"
    };
    let tx = db.transaction().map_err(|_| ())?;
    let mut stmt = tx.prepare_cached(sql).map_err(|_| ())?;
    for id in event_ids {
        stmt.execute(params![unread, ws, id]).map_err(|_| ())?;
    }
    drop(stmt);
    tx.commit().map_err(|_| ())
}

/// Resolves every event_id strictly within `ws` and rejects any non-mail or missing event.
pub(super) fn resolve_mail_events(
    db: &Connection,
    ws: &str,
    event_ids: &[String],
) -> Result<Vec<(String, MailAccountId, RemoteMessageId)>, &'static str> {
    if event_ids.is_empty() || event_ids.len() > 200 {
        return Err("mail_action_invalid");
    }
    let mut out = Vec::with_capacity(event_ids.len());
    for id in event_ids {
        let row: Option<(String, Option<String>, String)> = db
            .query_row(
                "SELECT source,account_id,remote_key FROM notification_events WHERE workspace_id=? AND event_id=? AND state<>'dismissed'",
                params![ws, id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()
            .map_err(|_| "notification_storage")?;
        let Some((source, Some(acc_str), remote_json)) = row else {
            return Err("mail_action_not_allowed");
        };
        if source != "mail" {
            return Err("mail_action_not_allowed");
        }
        let account_id: MailAccountId =
            acc_str.try_into().map_err(|_| "mail_action_not_allowed")?;
        let remote_id: RemoteMessageId =
            serde_json::from_str(&remote_json).map_err(|_| "mail_action_not_allowed")?;
        out.push((id.clone(), account_id, remote_id));
    }
    Ok(out)
}

pub(super) fn apply_local_mail_action(
    db: &mut Connection,
    ws: &str,
    items: &[(String, MailAccountId, RemoteMessageId)],
    action: MailMessageAction,
) -> Result<(), ()> {
    let tx = db.transaction().map_err(|_| ())?;
    for (event_id, account_id, remote) in items {
        match action {
            MailMessageAction::MarkRead => {
                tx.execute(
                    "UPDATE mail_messages SET flags=(flags | 1) WHERE workspace_id=? AND account_id=? AND folder=? AND uid_validity=? AND uid=?",
                    params![ws, account_id.as_str(), remote.folder, remote.uid_validity, remote.uid],
                ).map_err(|_| ())?;
                tx.execute(
                    "UPDATE notification_events SET unread=0 WHERE workspace_id=? AND event_id=?",
                    params![ws, event_id],
                )
                .map_err(|_| ())?;
            }
            MailMessageAction::MarkUnread => {
                tx.execute(
                    "UPDATE mail_messages SET flags=(flags & ~1) WHERE workspace_id=? AND account_id=? AND folder=? AND uid_validity=? AND uid=?",
                    params![ws, account_id.as_str(), remote.folder, remote.uid_validity, remote.uid],
                ).map_err(|_| ())?;
                tx.execute(
                    "UPDATE notification_events SET unread=1 WHERE workspace_id=? AND event_id=?",
                    params![ws, event_id],
                )
                .map_err(|_| ())?;
            }
            MailMessageAction::Star => {
                tx.execute(
                    "UPDATE mail_messages SET flags=(flags | 2) WHERE workspace_id=? AND account_id=? AND folder=? AND uid_validity=? AND uid=?",
                    params![ws, account_id.as_str(), remote.folder, remote.uid_validity, remote.uid],
                ).map_err(|_| ())?;
            }
            MailMessageAction::Unstar => {
                tx.execute(
                    "UPDATE mail_messages SET flags=(flags & ~2) WHERE workspace_id=? AND account_id=? AND folder=? AND uid_validity=? AND uid=?",
                    params![ws, account_id.as_str(), remote.folder, remote.uid_validity, remote.uid],
                ).map_err(|_| ())?;
            }
            MailMessageAction::MoveMessages | MailMessageAction::ArchiveMessages => {
                tx.execute(
                    "DELETE FROM mail_messages WHERE workspace_id=? AND account_id=? AND folder=? AND uid_validity=? AND uid=?",
                    params![ws, account_id.as_str(), remote.folder, remote.uid_validity, remote.uid],
                ).map_err(|_| ())?;
                tx.execute(
                    "UPDATE notification_events SET state='dismissed', unread=0 WHERE workspace_id=? AND event_id=?",
                    params![ws, event_id],
                ).map_err(|_| ())?;
            }
            MailMessageAction::DeleteMessages => {
                tx.execute(
                    "DELETE FROM mail_messages WHERE workspace_id=? AND account_id=? AND folder=? AND uid_validity=? AND uid=?",
                    params![ws, account_id.as_str(), remote.folder, remote.uid_validity, remote.uid],
                ).map_err(|_| ())?;
                tx.execute(
                    "UPDATE notification_events SET state='dismissed', unread=0 WHERE workspace_id=? AND event_id=?",
                    params![ws, event_id],
                ).map_err(|_| ())?;
            }
        }
    }
    tx.commit().map_err(|_| ())
}
