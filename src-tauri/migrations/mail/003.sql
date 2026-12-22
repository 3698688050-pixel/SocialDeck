-- Upgrade validated SocialDeck v2 database to v3 (webmail URL, capabilities, sound settings).
BEGIN IMMEDIATE;
CREATE TEMP TABLE v3_guard(ok INTEGER NOT NULL CHECK(ok=1));
INSERT OR ROLLBACK INTO v3_guard SELECT
    (SELECT application_id FROM pragma_application_id)=0x53444d31 AND
    (SELECT user_version FROM pragma_user_version)=2 AND
    (SELECT foreign_keys FROM pragma_foreign_keys)=1;
DROP TABLE temp.v3_guard;
ALTER TABLE mail_accounts ADD COLUMN webmail_url TEXT;
ALTER TABLE mail_accounts ADD COLUMN capabilities TEXT;
CREATE TABLE sound_settings(
    id INTEGER PRIMARY KEY CHECK(id=1),
    settings TEXT NOT NULL
);
CREATE TABLE imported_sounds(
    sound_id TEXT PRIMARY KEY NOT NULL,
    ext TEXT NOT NULL CHECK(ext IN ('wav','mp3')),
    created_at_ms INTEGER NOT NULL
);
PRAGMA user_version=3;
COMMIT;
