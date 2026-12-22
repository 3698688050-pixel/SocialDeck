//! Exact application-owned targets only. No enumeration, config or IPC fallback.
use crate::mail::{AccountScope, MailError};
use std::{fmt, ptr};
use windows_sys::Win32::{
    Foundation::{GetLastError, ERROR_NOT_FOUND},
    Security::Credentials::{
        CredDeleteW, CredFree, CredReadW, CredWriteW, CREDENTIALW, CRED_MAX_CREDENTIAL_BLOB_SIZE,
        CRED_PERSIST_LOCAL_MACHINE, CRED_TYPE_GENERIC,
    },
};
use zeroize::{Zeroize, Zeroizing};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CredentialKind {
    ImapPassword,
    SmtpPassword,
    OauthRefreshToken,
    OauthAccessToken,
    OauthExpiresAt,
    AccessToken,
    AppPassword,
}
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct CredentialKey {
    pub scope: AccountScope,
    pub kind: CredentialKind,
}
impl CredentialKey {
    fn target(&self) -> Vec<u16> {
        let kind = match self.kind {
            CredentialKind::ImapPassword => "imap",
            CredentialKind::SmtpPassword => "smtp",
            CredentialKind::OauthRefreshToken => "refresh",
            CredentialKind::OauthAccessToken => "access",
            CredentialKind::OauthExpiresAt => "expiry",
            CredentialKind::AccessToken => "bearer",
            CredentialKind::AppPassword => "app",
        };
        format!(
            "SocialDeck/mail/v1/{}/{}/{kind}",
            self.scope.workspace_id.as_str(),
            self.scope.account_id.as_str()
        )
        .encode_utf16()
        .chain([0])
        .collect()
    }
}

#[derive(Clone)]
pub struct SecretBytes(Zeroizing<Vec<u8>>);
impl SecretBytes {
    pub fn new(value: Vec<u8>) -> Result<Self, MailError> {
        let value = Zeroizing::new(value);
        if !(1..=CRED_MAX_CREDENTIAL_BLOB_SIZE as usize).contains(&value.len()) {
            return Err(MailError::CredentialStore);
        }
        Ok(Self(value))
    }
    pub(crate) fn as_bytes(&self) -> &[u8] {
        &self.0
    }

    pub fn from_text(value: &str) -> Result<Self, MailError> {
        if value.chars().any(char::is_control) {
            return Err(MailError::InvalidConfiguration);
        }
        Self::new(value.as_bytes().to_vec())
    }
}
impl fmt::Debug for SecretBytes {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("SecretBytes([redacted])")
    }
}
pub trait CredentialStore: Send + Sync {
    fn read(&self, key: &CredentialKey) -> Result<Option<SecretBytes>, MailError>;
    fn write(&self, key: &CredentialKey, secret: SecretBytes) -> Result<(), MailError>;
    fn delete(&self, key: &CredentialKey) -> Result<(), MailError>;
}

/// Replaces a set of secrets as one logical operation. Windows Credential
/// Manager writes are per target, so rollback restores every target if one
/// write fails and never leaves a partially updated set behind.
pub fn replace_atomically(
    store: &dyn CredentialStore,
    updates: &[(CredentialKey, SecretBytes)],
) -> Result<(), MailError> {
    if updates.is_empty() {
        return Err(MailError::InvalidConfiguration);
    }
    let mut previous = Vec::with_capacity(updates.len());
    for (key, _) in updates {
        previous.push((key.clone(), store.read(key)?));
    }
    for (key, secret) in updates {
        if let Err(error) = store.write(key, secret.clone()) {
            let mut rollback_failed = false;
            for (old_key, old_secret) in &previous {
                let restored = match old_secret {
                    Some(old) => store
                        .write(old_key, old.clone())
                        .and_then(|()| store.read(old_key))
                        .map(|current| {
                            current.is_some_and(|value| value.as_bytes() == old.as_bytes())
                        })
                        .unwrap_or(false),
                    None => {
                        store.delete(old_key).is_ok()
                            && store.read(old_key).is_ok_and(|value| value.is_none())
                    }
                };
                if !restored {
                    rollback_failed = true;
                }
            }
            return Err(if rollback_failed {
                MailError::CredentialStore
            } else {
                error
            });
        }
    }
    Ok(())
}
pub struct WindowsCredentialStore;
impl CredentialStore for WindowsCredentialStore {
    fn read(&self, key: &CredentialKey) -> Result<Option<SecretBytes>, MailError> {
        let target = key.target();
        let mut raw = ptr::null_mut();
        // SAFETY: target is NUL terminated, raw receives the single CredFree allocation.
        if unsafe { CredReadW(target.as_ptr(), CRED_TYPE_GENERIC, 0, &mut raw) } == 0 {
            return if unsafe { GetLastError() } == ERROR_NOT_FOUND {
                Ok(None)
            } else {
                Err(MailError::CredentialStore)
            };
        }
        // SAFETY: the blob belongs to this returned buffer until CredFree. Never form a null slice.
        unsafe {
            let cred = raw.as_ref().ok_or(MailError::CredentialStore)?;
            let len = cred.CredentialBlobSize as usize;
            let result = if cred.CredentialBlob.is_null()
                || !(1..=CRED_MAX_CREDENTIAL_BLOB_SIZE as usize).contains(&len)
            {
                Err(MailError::CredentialStore)
            } else {
                let blob = std::slice::from_raw_parts_mut(cred.CredentialBlob, len);
                let value = SecretBytes::new(blob.to_vec());
                blob.zeroize();
                value.map(Some)
            };
            CredFree(raw.cast());
            result
        }
    }
    fn write(&self, key: &CredentialKey, mut secret: SecretBytes) -> Result<(), MailError> {
        let mut target = key.target();
        let credential = CREDENTIALW {
            Type: CRED_TYPE_GENERIC,
            TargetName: target.as_mut_ptr(),
            CredentialBlobSize: secret.as_bytes().len() as u32,
            CredentialBlob: secret.0.as_mut_ptr(),
            Persist: CRED_PERSIST_LOCAL_MACHINE,
            ..Default::default()
        };
        // SAFETY: both buffers remain alive for this synchronous copy. Size was checked at construction.
        if unsafe { CredWriteW(&credential, 0) } == 0 {
            return Err(MailError::CredentialStore);
        }
        Ok(())
    }
    fn delete(&self, key: &CredentialKey) -> Result<(), MailError> {
        let target = key.target();
        // SAFETY: only the validated application key is passed, with a trailing NUL.
        if unsafe { CredDeleteW(target.as_ptr(), CRED_TYPE_GENERIC, 0) } == 0
            && unsafe { GetLastError() } != ERROR_NOT_FOUND
        {
            return Err(MailError::CredentialStore);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mail::MailAccountId;
    use std::{collections::HashMap, sync::Mutex};
    #[derive(Default)]
    struct MemoryStore {
        data: Mutex<HashMap<Vec<u16>, SecretBytes>>,
        writes: Mutex<usize>,
        fail_writes: Mutex<Vec<usize>>,
    }
    impl MemoryStore {
        fn fail_writes(&self, calls: &[usize]) {
            *self.writes.lock().unwrap() = 0;
            *self.fail_writes.lock().unwrap() = calls.to_vec();
        }
    }
    impl CredentialStore for MemoryStore {
        fn read(&self, key: &CredentialKey) -> Result<Option<SecretBytes>, MailError> {
            self.data
                .lock()
                .unwrap()
                .get(&key.target())
                .map(|s| SecretBytes::new(s.as_bytes().to_vec()))
                .transpose()
        }
        fn write(&self, key: &CredentialKey, value: SecretBytes) -> Result<(), MailError> {
            let call = {
                let mut count = self.writes.lock().unwrap();
                *count += 1;
                *count
            };
            if self.fail_writes.lock().unwrap().contains(&call) {
                return Err(MailError::ServerUnavailable);
            }
            self.data.lock().unwrap().insert(key.target(), value);
            Ok(())
        }
        fn delete(&self, key: &CredentialKey) -> Result<(), MailError> {
            self.data.lock().unwrap().remove(&key.target());
            Ok(())
        }
    }
    #[test]
    fn isolated_targets_and_redacted_values() {
        let store = MemoryStore::default();
        let key = CredentialKey {
            scope: AccountScope {
                workspace_id: "default".to_owned().try_into().unwrap(),
                account_id: MailAccountId::generate(),
            },
            kind: CredentialKind::ImapPassword,
        };
        store
            .write(&key, SecretBytes::new(vec![42, 0, 7]).unwrap())
            .unwrap();
        let value = store.read(&key).unwrap().unwrap();
        assert!(value.as_bytes() == [42, 0, 7]);
        assert_eq!(format!("{value:?}"), "SecretBytes([redacted])");
        let mut other = key.clone();
        other.kind = CredentialKind::SmtpPassword;
        assert!(store.read(&other).unwrap().is_none());
        other = key.clone();
        other.scope.workspace_id = uuid::Uuid::new_v4().to_string().try_into().unwrap();
        assert!(store.read(&other).unwrap().is_none());
        store.delete(&key).unwrap();
        store.delete(&key).unwrap();
        assert!(store.read(&key).unwrap().is_none());
        for len in [0, CRED_MAX_CREDENTIAL_BLOB_SIZE as usize + 1] {
            assert!(SecretBytes::new(vec![0; len]).is_err());
        }
    }

    #[test]
    fn atomic_replace_restores_previous_values_on_store_failure() {
        let store = MemoryStore::default();
        let scope = AccountScope {
            workspace_id: "default".to_owned().try_into().unwrap(),
            account_id: MailAccountId::generate(),
        };
        let key = CredentialKey {
            scope: scope.clone(),
            kind: CredentialKind::AccessToken,
        };
        store
            .write(&key, SecretBytes::from_text("old-token").unwrap())
            .unwrap();
        replace_atomically(
            &store,
            &[(key.clone(), SecretBytes::from_text("new-token").unwrap())],
        )
        .unwrap();
        assert_eq!(store.read(&key).unwrap().unwrap().as_bytes(), b"new-token");
    }

    #[test]
    fn atomic_replace_restores_every_target_after_a_mid_write_failure() {
        let store = MemoryStore::default();
        let scope = AccountScope {
            workspace_id: "default".to_owned().try_into().unwrap(),
            account_id: MailAccountId::generate(),
        };
        let first = CredentialKey {
            scope: scope.clone(),
            kind: CredentialKind::ImapPassword,
        };
        let second = CredentialKey {
            scope: scope.clone(),
            kind: CredentialKind::SmtpPassword,
        };
        store
            .write(&first, SecretBytes::from_text("old-one").unwrap())
            .unwrap();
        store
            .write(&second, SecretBytes::from_text("old-two").unwrap())
            .unwrap();
        store.fail_writes(&[2]);
        let error = replace_atomically(
            &store,
            &[
                (first.clone(), SecretBytes::from_text("new-one").unwrap()),
                (second.clone(), SecretBytes::from_text("new-two").unwrap()),
            ],
        )
        .unwrap_err();
        assert_eq!(error, MailError::ServerUnavailable);
        assert_eq!(store.read(&first).unwrap().unwrap().as_bytes(), b"old-one");
        assert_eq!(store.read(&second).unwrap().unwrap().as_bytes(), b"old-two");
    }

    #[test]
    fn atomic_replace_reports_when_rollback_itself_fails() {
        let store = MemoryStore::default();
        let scope = AccountScope {
            workspace_id: "default".to_owned().try_into().unwrap(),
            account_id: MailAccountId::generate(),
        };
        let first = CredentialKey {
            scope: scope.clone(),
            kind: CredentialKind::ImapPassword,
        };
        let second = CredentialKey {
            scope: scope.clone(),
            kind: CredentialKind::SmtpPassword,
        };
        store
            .write(&first, SecretBytes::from_text("old-one").unwrap())
            .unwrap();
        store
            .write(&second, SecretBytes::from_text("old-two").unwrap())
            .unwrap();
        // The second new write fails, then restoring the first old value also fails.
        store.fail_writes(&[2, 3]);
        let error = replace_atomically(
            &store,
            &[
                (first.clone(), SecretBytes::from_text("new-one").unwrap()),
                (second.clone(), SecretBytes::from_text("new-two").unwrap()),
            ],
        )
        .unwrap_err();
        assert_eq!(error, MailError::CredentialStore);
        assert_eq!(store.read(&first).unwrap().unwrap().as_bytes(), b"new-one");
    }
}
