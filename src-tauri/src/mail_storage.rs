//! Upgrade only the dedicated, verified mail index. Each step is transactional.
pub const MAIL_SCHEMA_VERSION: u32 = 4;
pub const APPLICATION_ID: u32 = 0x53444d31;
pub const INITIAL_SCHEMA: &str = include_str!("../migrations/mail/001.sql");
pub const NOTIFICATIONS: &str = include_str!("../migrations/mail/002.sql");
pub const V3_EXTENSIONS: &str = include_str!("../migrations/mail/003.sql");
pub const V4_AUTH_CONTRACT: &str = include_str!("../migrations/mail/004.sql");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MigrationError {
    ForeignDatabase,
    NewerVersion,
    InvalidSchema,
}

/// Read PRAGMA application_id, PRAGMA user_version and the number of user tables first.
/// The SQL repeats the initial preconditions under its writer lock.
pub fn migration(
    app_id: u32,
    version: u32,
    tables: usize,
) -> Result<Option<&'static str>, MigrationError> {
    match (app_id, version, tables) {
        (0, 0, 0) => Ok(Some(INITIAL_SCHEMA)),
        (APPLICATION_ID, 1, 4) => Ok(Some(NOTIFICATIONS)),
        (APPLICATION_ID, 2, 5) => Ok(Some(V3_EXTENSIONS)),
        (APPLICATION_ID, 3, 7) => Ok(Some(V4_AUTH_CONTRACT)),
        (APPLICATION_ID, MAIL_SCHEMA_VERSION, 7) => Ok(None),
        (APPLICATION_ID, v, _) if v > MAIL_SCHEMA_VERSION => Err(MigrationError::NewerVersion),
        (APPLICATION_ID, _, _) => Err(MigrationError::InvalidSchema),
        _ => Err(MigrationError::ForeignDatabase),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_empty_database_can_initialize() {
        assert_eq!(migration(0, 0, 0), Ok(Some(INITIAL_SCHEMA)));
        assert_eq!(migration(APPLICATION_ID, 1, 4), Ok(Some(NOTIFICATIONS)));
        assert_eq!(migration(APPLICATION_ID, 2, 5), Ok(Some(V3_EXTENSIONS)));
        assert_eq!(migration(APPLICATION_ID, 3, 7), Ok(Some(V4_AUTH_CONTRACT)));
        assert_eq!(migration(APPLICATION_ID, 4, 7), Ok(None));
        assert_eq!(
            migration(APPLICATION_ID, 1, 3),
            Err(MigrationError::InvalidSchema)
        );
        assert_eq!(
            migration(APPLICATION_ID, 5, 7),
            Err(MigrationError::NewerVersion)
        );
        assert_eq!(migration(0, 0, 1), Err(MigrationError::ForeignDatabase));
        assert_eq!(migration(42, 1, 4), Err(MigrationError::ForeignDatabase));
    }
}
