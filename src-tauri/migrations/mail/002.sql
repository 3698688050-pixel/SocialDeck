-- Only run on a validated SocialDeck v1 database. Never rewrite existing profiles.
BEGIN IMMEDIATE;
CREATE TEMP TABLE notification_guard(ok INTEGER NOT NULL CHECK(ok=1));
INSERT OR ROLLBACK INTO notification_guard SELECT
    (SELECT application_id FROM pragma_application_id)=0x53444d31 AND
    (SELECT user_version FROM pragma_user_version)=1 AND
    (SELECT foreign_keys FROM pragma_foreign_keys)=1;
DROP TABLE temp.notification_guard;
ALTER TABLE mail_accounts ADD COLUMN login_name TEXT;
ALTER TABLE notification_events ADD COLUMN created_at_ms INTEGER NOT NULL DEFAULT 0;
ALTER TABLE notification_events ADD COLUMN attempts INTEGER NOT NULL DEFAULT 0 CHECK(attempts BETWEEN 0 AND 4);
ALTER TABLE notification_events ADD COLUMN retry_at_ms INTEGER NOT NULL DEFAULT 0;
ALTER TABLE notification_events ADD COLUMN silent INTEGER NOT NULL DEFAULT 0 CHECK(silent IN (0,1));
CREATE INDEX notification_due ON notification_events(workspace_id,state,retry_at_ms,occurred_at_ms);
CREATE INDEX notification_identity ON notification_events(workspace_id,source,account_id,remote_key,kind,occurred_at_ms);
CREATE TABLE notification_settings(
    workspace_id TEXT PRIMARY KEY NOT NULL,
    preferences TEXT NOT NULL,
    mail_since_ms INTEGER NOT NULL
);
PRAGMA user_version=2;
COMMIT;
