-- Upgrade the validated SocialDeck v3 mail index to the v4 authentication contract.
-- Secrets and tokens remain exclusively in Windows Credential Manager.
BEGIN IMMEDIATE;
CREATE TEMP TABLE v4_guard(ok INTEGER NOT NULL CHECK(ok=1));
INSERT OR ROLLBACK INTO v4_guard SELECT
    (SELECT application_id FROM pragma_application_id)=0x53444d31 AND
    (SELECT user_version FROM pragma_user_version)=3 AND
    (SELECT foreign_keys FROM pragma_foreign_keys)=1;
DROP TABLE temp.v4_guard;

-- Keep the legacy auth columns for old readers. New auth modes are carried in
-- parallel metadata columns, allowing a safe 003 -> 004 migration without
-- copying user mail data or putting any secret in SQLite.
ALTER TABLE mail_accounts ADD COLUMN imap_auth_mode TEXT
    CHECK(imap_auth_mode IS NULL OR imap_auth_mode IN ('password','appPassword','oauth','accessToken'));
ALTER TABLE mail_accounts ADD COLUMN smtp_auth_mode TEXT
    CHECK(smtp_auth_mode IS NULL OR smtp_auth_mode IN ('password','appPassword','oauth','accessToken'));
ALTER TABLE mail_accounts ADD COLUMN provider_preset TEXT;
ALTER TABLE mail_accounts ADD COLUMN bridge_mode INTEGER NOT NULL DEFAULT 0 CHECK(bridge_mode IN (0,1));
ALTER TABLE mail_accounts ADD COLUMN bridge_cert_sha256 TEXT
    CHECK(bridge_cert_sha256 IS NULL OR length(bridge_cert_sha256)=64);
ALTER TABLE mail_accounts ADD COLUMN oauth_authorization_endpoint TEXT;
ALTER TABLE mail_accounts ADD COLUMN oauth_token_endpoint TEXT;
ALTER TABLE mail_accounts ADD COLUMN oauth_client_id TEXT;
ALTER TABLE mail_accounts ADD COLUMN oauth_scope TEXT;
PRAGMA user_version=4;
COMMIT;
