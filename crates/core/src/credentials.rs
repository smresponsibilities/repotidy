//! Explicit credential boundary. Native credential-store adapters must implement
//! the source contract without a plaintext fallback. Explicit platform native backend.

use crate::inventory::RepoId;
use std::io::Read;
use zeroize::Zeroizing;

const MAX: usize = 4096;
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CredentialError {
    Invalid,
    Unavailable,
    Missing,
    Locked,
    Exists,
}

/// No Clone, Debug, Display, serialization or persistence implementation.
/// The owned input buffer is zeroized on drop. HTTP/TLS internal copies cannot
/// be guaranteed zeroized by this type.
pub struct SessionToken(Zeroizing<Vec<u8>>);
impl SessionToken {
    pub fn from_reader(reader: impl Read) -> Result<Self, CredentialError> {
        // One allocation, including an overflow sentinel and optional CRLF.
        let mut bytes = Zeroizing::new(Vec::with_capacity(MAX + 3));
        reader
            .take((MAX + 3) as u64)
            .read_to_end(&mut bytes)
            .map_err(|_| CredentialError::Unavailable)?;
        let trimmed = bytes
            .strip_suffix(b"\r\n")
            .or_else(|| bytes.strip_suffix(b"\n"))
            .unwrap_or(&bytes)
            .len();
        if trimmed == 0 || trimmed > MAX || !bytes[..trimmed].iter().all(|b| b.is_ascii_graphic()) {
            return Err(CredentialError::Invalid);
        }
        // Truncation only removes newline bytes, not secret bytes.
        bytes.truncate(trimmed);
        Ok(Self(bytes))
    }
    fn from_stored(bytes: Vec<u8>) -> Result<Self, CredentialError> {
        let bytes = Zeroizing::new(bytes);
        if bytes.is_empty() || bytes.len() > MAX || !bytes.iter().all(|b| b.is_ascii_graphic()) {
            return Err(CredentialError::Invalid);
        }
        Ok(Self(bytes))
    }
    pub(crate) fn expose(&self) -> &str {
        // ASCII validated before construction.
        std::str::from_utf8(&self.0).expect("validated ASCII session credential")
    }
}

/// Stable account and credential selection, never an account login or token.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CredentialSlot {
    actor: RepoId,
    selection: u64,
}
impl CredentialSlot {
    pub fn new(actor: RepoId, selection: u64) -> Option<Self> {
        if actor.host() != "github.com" || selection == 0 {
            return None;
        }
        Some(Self { actor, selection })
    }
    pub fn actor(&self) -> &RepoId {
        &self.actor
    }
    pub fn selection(&self) -> u64 {
        self.selection
    }
    pub fn service(&self) -> &'static str {
        "com.repotidy.github.session.v1"
    }
    pub fn account(&self) -> String {
        format!("{}:{}", self.actor.provider_id(), self.selection)
    }
}

pub trait CredentialSource {
    fn load(&self, slot: &CredentialSlot) -> Result<SessionToken, CredentialError>;
}

mod native {
    use super::*;
    use keyring_core::{CredentialStore, Entry, Error};
    use std::sync::Arc;

    /// Directly bound OS store. No global default, mock, sample or plaintext fallback.
    pub struct NativeStore {
        store: Arc<CredentialStore>,
    }

    fn map_error(error: Error) -> CredentialError {
        match error {
            Error::NoEntry => CredentialError::Missing,
            Error::NoStorageAccess(_) => CredentialError::Locked,
            _ => CredentialError::Unavailable,
        }
    }
    impl NativeStore {
        pub fn open() -> Result<Self, CredentialError> {
            #[cfg(target_os = "linux")]
            let store: Arc<CredentialStore> =
                dbus_secret_service_keyring_store::Store::new().map_err(map_error)?;
            #[cfg(target_os = "windows")]
            let store: Arc<CredentialStore> =
                windows_native_keyring_store::Store::new().map_err(map_error)?;
            #[cfg(target_os = "macos")]
            let store: Arc<CredentialStore> =
                apple_native_keyring_store::keychain::Store::new().map_err(map_error)?;
            #[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
            return Err(CredentialError::Unavailable);
            #[cfg(any(target_os = "linux", target_os = "windows", target_os = "macos"))]
            Ok(Self { store })
        }
        fn recovery_entry(&self, id: &[u8; 32]) -> Result<Entry, CredentialError> {
            if *id == [0; 32] {
                return Err(CredentialError::Invalid);
            }
            let account: String = id.iter().map(|b| format!("{b:02x}")).collect();
            self.store
                .build("com.repotidy.backup.recovery.v1", &account, None)
                .map_err(map_error)
        }

        /// Separate binary recovery-key namespace. Caller serializes writes;
        /// native stores do not provide an atomic cross-process create-if-absent.
        pub fn save_recovery_key(
            &self,
            id: &[u8; 32],
            key: &[u8; 32],
        ) -> Result<(), CredentialError> {
            let entry = self.recovery_entry(id)?;
            match entry.get_secret() {
                Ok(bytes) => {
                    drop(Zeroizing::new(bytes));
                    return Err(CredentialError::Exists);
                }
                Err(Error::NoEntry) => {}
                Err(error) => return Err(map_error(error)),
            }
            entry.set_secret(key).map_err(map_error)?;
            let recovered = self.load_recovery_key(id)?;
            if &*recovered != key {
                return Err(CredentialError::Unavailable);
            }
            Ok(())
        }

        pub fn load_recovery_key(
            &self,
            id: &[u8; 32],
        ) -> Result<Zeroizing<[u8; 32]>, CredentialError> {
            let bytes = Zeroizing::new(self.recovery_entry(id)?.get_secret().map_err(map_error)?);
            let mut key = Zeroizing::new([0; 32]);
            if bytes.len() != key.len() {
                return Err(CredentialError::Invalid);
            }
            key.copy_from_slice(&bytes);
            Ok(key)
        }

        /// Explicit only. Removing the sole recovery key can make backups unreadable.
        pub fn remove_recovery_key(&self, id: &[u8; 32]) -> Result<(), CredentialError> {
            self.recovery_entry(id)?
                .delete_credential()
                .map_err(map_error)
        }

        fn entry(&self, slot: &CredentialSlot) -> Result<Entry, CredentialError> {
            self.store
                .build(slot.service(), &slot.account(), None)
                .map_err(map_error)
        }
        /// Refuse existing credential; caller must explicitly remove/rotate it.
        /// Not an atomic compare-and-set across processes. Caller must serialize writes.
        pub fn save_new(
            &self,
            slot: &CredentialSlot,
            token: &SessionToken,
        ) -> Result<(), CredentialError> {
            let entry = self.entry(slot)?;
            match entry.get_secret() {
                Ok(bytes) => {
                    drop(Zeroizing::new(bytes));
                    return Err(CredentialError::Exists);
                }
                Err(Error::NoEntry) => {}
                Err(error) => return Err(map_error(error)),
            }
            entry
                .set_secret(token.expose().as_bytes())
                .map_err(map_error)
        }
        pub fn remove(&self, slot: &CredentialSlot) -> Result<(), CredentialError> {
            self.entry(slot)?.delete_credential().map_err(map_error)
        }
    }
    impl CredentialSource for NativeStore {
        fn load(&self, slot: &CredentialSlot) -> Result<SessionToken, CredentialError> {
            SessionToken::from_stored(self.entry(slot)?.get_secret().map_err(map_error)?)
        }
    }
}
pub use native::NativeStore;

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bounded_input_and_newline_handling() {
        for bytes in [
            b"".as_slice(),
            b"\n",
            b"a\nb",
            b"a\r",
            b"a\t",
            b"\xff",
            b"a\n\n",
        ] {
            assert!(matches!(
                SessionToken::from_reader(bytes),
                Err(CredentialError::Invalid)
            ));
        }
        for bytes in [b"fixture".as_slice(), b"fixture\n", b"fixture\r\n"] {
            assert_eq!(
                SessionToken::from_reader(bytes).unwrap().expose(),
                "fixture"
            );
        }
        let max = vec![b'x'; MAX];
        assert_eq!(
            SessionToken::from_reader(&max[..]).unwrap().expose().len(),
            MAX
        );
        let too_long = vec![b'x'; MAX + 1];
        assert!(matches!(
            SessionToken::from_reader(&too_long[..]),
            Err(CredentialError::Invalid)
        ));
    }
    #[test]
    fn credential_slots_are_stable_and_separate_accounts_and_selections() {
        let a = RepoId::new("github.com", 1).unwrap();
        let b = RepoId::new("github.com", 2).unwrap();
        let first = CredentialSlot::new(a.clone(), 1).unwrap();
        assert_eq!(first.account(), "1:1");
        assert_ne!(
            first.account(),
            CredentialSlot::new(a.clone(), 2).unwrap().account()
        );
        assert_ne!(
            first.account(),
            CredentialSlot::new(b, 1).unwrap().account()
        );
        assert!(CredentialSlot::new(a, 0).is_none());
        assert!(CredentialSlot::new(RepoId::new("example.invalid", 1).unwrap(), 1).is_none());
    }
}
