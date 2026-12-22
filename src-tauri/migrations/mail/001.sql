-- Dedicated SQLite connection. On any error the caller must roll back and stop.
PRAGMA foreign_keys = ON;
BEGIN IMMEDIATE;
CREATE TEMP TABLE mail_init_guard (ok INTEGER NOT NULL CHECK(ok = 1));
INSERT OR ROLLBACK INTO mail_init_guard SELECT
    (SELECT foreign_keys FROM pragma_foreign_keys) = 1
    AND (SELECT application_id FROM pragma_application_id) = 0
    AND (SELECT user_version FROM pragma_user_version) = 0
    AND NOT EXISTS (SELECT 1 FROM main.sqlite_master WHERE name NOT LIKE 'sqlite_%');
DROP TABLE temp.mail_init_guard;

CREATE TABLE mail_accounts (
    workspace_id TEXT NOT NULL,
    account_id TEXT NOT NULL,
    display_name TEXT NOT NULL,
    address TEXT NOT NULL,
    mode TEXT NOT NULL CHECK(mode IN ('web','standard','officialAuthorization')),
    provider TEXT,
    imap_host TEXT, imap_port INTEGER CHECK(imap_port BETWEEN 1 AND 65535),
    imap_tls TEXT CHECK(imap_tls IN ('implicit','startTls')),
    imap_auth TEXT CHECK(imap_auth IN ('password','appPassword','oauth')),
    smtp_host TEXT, smtp_port INTEGER CHECK(smtp_port BETWEEN 1 AND 65535),
    smtp_tls TEXT CHECK(smtp_tls IN ('implicit','startTls')),
    smtp_auth TEXT CHECK(smtp_auth IN ('password','appPassword','oauth')),
    created_at_ms INTEGER NOT NULL,
    PRIMARY KEY(workspace_id, account_id),
    CHECK((mode = 'officialAuthorization') = (provider IS NOT NULL)),
    CHECK((mode = 'standard' AND imap_host IS NOT NULL AND imap_port IS NOT NULL AND imap_tls IS NOT NULL AND imap_auth IS NOT NULL)
       OR (mode <> 'standard' AND imap_host IS NULL AND imap_port IS NULL AND imap_tls IS NULL AND imap_auth IS NULL)),
    CHECK((mode = 'standard' AND smtp_host IS NOT NULL AND smtp_port IS NOT NULL AND smtp_tls IS NOT NULL AND smtp_auth IS NOT NULL)
       OR (smtp_host IS NULL AND smtp_port IS NULL AND smtp_tls IS NULL AND smtp_auth IS NULL))
);
CREATE TABLE mail_sync_state (
    workspace_id TEXT NOT NULL, account_id TEXT NOT NULL,
    folder TEXT NOT NULL CHECK(length(folder) > 0),
    uid_validity INTEGER NOT NULL CHECK(uid_validity BETWEEN 1 AND 4294967295),
    last_uid INTEGER CHECK(last_uid BETWEEN 1 AND 4294967295),
    PRIMARY KEY(workspace_id, account_id, folder),
    UNIQUE(workspace_id, account_id, folder, uid_validity),
    FOREIGN KEY(workspace_id, account_id) REFERENCES mail_accounts ON DELETE CASCADE
);
CREATE TABLE mail_messages (
    workspace_id TEXT NOT NULL, account_id TEXT NOT NULL,
    folder TEXT NOT NULL, uid_validity INTEGER NOT NULL,
    uid INTEGER NOT NULL CHECK(uid BETWEEN 1 AND 4294967295),
    subject TEXT, sender TEXT, received_at_ms INTEGER NOT NULL,
    flags INTEGER NOT NULL CHECK(flags BETWEEN 0 AND 15),
    notification_state TEXT NOT NULL CHECK(notification_state IN ('pending','shown','dismissed','muted')),
    PRIMARY KEY(workspace_id, account_id, folder, uid_validity, uid),
    FOREIGN KEY(workspace_id, account_id, folder, uid_validity)
        REFERENCES mail_sync_state(workspace_id, account_id, folder, uid_validity) ON DELETE CASCADE
);
CREATE TABLE notification_events (
    workspace_id TEXT NOT NULL, event_id TEXT NOT NULL,
    source TEXT NOT NULL CHECK(source IN ('mail','whatsapp','x','instagram','telegram','application')),
    account_id TEXT, remote_key TEXT NOT NULL, kind TEXT NOT NULL,
    title TEXT NOT NULL, sender TEXT, occurred_at_ms INTEGER NOT NULL,
    unread INTEGER NOT NULL CHECK(unread IN (0,1)),
    state TEXT NOT NULL CHECK(state IN ('pending','shown','dismissed','muted')),
    dedupe_key TEXT NOT NULL,
    PRIMARY KEY(workspace_id,event_id), UNIQUE(workspace_id,dedupe_key),
    CHECK(source = 'application' OR (source = 'mail') = (account_id IS NOT NULL)),
    FOREIGN KEY(workspace_id, account_id) REFERENCES mail_accounts ON DELETE CASCADE
);
CREATE INDEX messages_by_time ON mail_messages(workspace_id,account_id,received_at_ms DESC);
CREATE INDEX events_by_time ON notification_events(workspace_id,occurred_at_ms DESC);
PRAGMA application_id = 0x53444d31;
PRAGMA user_version = 1;
COMMIT;
