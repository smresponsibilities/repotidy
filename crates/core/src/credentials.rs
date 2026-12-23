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

// Verify the selected slot without including either secret in diagnostics.
fn verify_session_readback(
    expected: &SessionToken,
    actual: Result<SessionToken, CredentialError>,
) -> Result<(), CredentialError> {
    let actual = actual.map_err(|_| CredentialError::Unavailable)?;
    if actual.expose().as_bytes() != expected.expose().as_bytes() {
        return Err(CredentialError::Unavailable);
    }
    Ok(())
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

// A single persistent lock inode per trusted user profile, independent of
// the selected backup/scratch directory. Never delete or truncate the lock
// file. No key material or account identifiers are stored here.
struct ProfileWriterGuard {
    file: std::fs::File,
    #[cfg(windows)]
    _lock_directory: std::fs::File,
    #[cfg(windows)]
    _profile_directory: std::fs::File,
}

impl Drop for ProfileWriterGuard {
    fn drop(&mut self) {
        // Release the advisory lock explicitly, even if a concurrent Unix fork
        // temporarily inherited the open file description before exec.
        // Closing still provides the OS fallback on an unlock error.
        let _ = self.file.unlock();
    }
}

#[cfg(windows)]
fn configure_lock_handle(options: &mut std::fs::OpenOptions) {
    use std::os::windows::fs::OpenOptionsExt;
    // Allow cooperating readers/writers but refuse deletion or renaming
    // while the handle is held. Inspect the reparse point itself, not its target.
    const FILE_SHARE_READ_WRITE: u32 = 3;
    const FILE_FLAG_OPEN_REPARSE_POINT: u32 = 0x0020_0000;
    options
        .share_mode(FILE_SHARE_READ_WRITE)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT);
}

#[cfg(windows)]
fn pin_lock_directory(path: &std::path::Path) -> Result<std::fs::File, CredentialError> {
    use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
    const FILE_FLAG_BACKUP_SEMANTICS: u32 = 0x0200_0000;
    let mut options = std::fs::OpenOptions::new();
    options.read(true);
    configure_lock_handle(&mut options);
    options.custom_flags(FILE_FLAG_BACKUP_SEMANTICS | 0x0020_0000);
    let directory = options
        .open(path)
        .map_err(|_| CredentialError::Unavailable)?;
    let metadata = directory
        .metadata()
        .map_err(|_| CredentialError::Unavailable)?;
    if !metadata.is_dir() || metadata.file_attributes() & 0x400 != 0 {
        return Err(CredentialError::Invalid);
    }
    Ok(directory)
}

fn lock_in_profile(profile: &std::path::Path) -> Result<ProfileWriterGuard, CredentialError> {
    use std::fs::{self, DirBuilder, OpenOptions, TryLockError};
    use std::io::ErrorKind;

    if !profile.is_absolute() {
        return Err(CredentialError::Invalid);
    }
    let profile = fs::canonicalize(profile).map_err(|_| CredentialError::Unavailable)?;
    // Pin the immediate profile directory before creating the lock folder.
    // Ancestors remain subject to the trusted-profile contract.
    #[cfg(windows)]
    let profile_directory = pin_lock_directory(&profile)?;
    let directory = profile.join(".repotidy-credential-lock-v1");
    let mut builder = DirBuilder::new();
    builder.recursive(false);
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    match builder.create(&directory) {
        Ok(()) => {}
        Err(error) if error.kind() == ErrorKind::AlreadyExists => {}
        Err(_) => return Err(CredentialError::Unavailable),
    }
    let meta = fs::symlink_metadata(&directory).map_err(|_| CredentialError::Unavailable)?;
    if !meta.is_dir() || meta.file_type().is_symlink() {
        return Err(CredentialError::Invalid);
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        let owner = fs::metadata(&profile).map_err(|_| CredentialError::Unavailable)?;
        if meta.mode() & 0o077 != 0 || meta.uid() != owner.uid() {
            return Err(CredentialError::Invalid);
        }
    }
    #[cfg(windows)]
    let lock_directory = pin_lock_directory(&directory)?;
    if !crate::private_root::backup_root_allowed(&directory) {
        return Err(CredentialError::Invalid);
    }

    let path = directory.join("writer.lock");
    let mut options = OpenOptions::new();
    options.read(true).write(true).create_new(true);
    #[cfg(windows)]
    configure_lock_handle(&mut options);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let file = match options.open(&path) {
        Ok(file) => file,
        Err(error) if error.kind() == ErrorKind::AlreadyExists => {
            let meta = fs::symlink_metadata(&path).map_err(|_| CredentialError::Unavailable)?;
            if !meta.is_file() || meta.file_type().is_symlink() {
                return Err(CredentialError::Invalid);
            }
            #[cfg(windows)]
            {
                use std::os::windows::fs::MetadataExt;
                if meta.file_attributes() & 0x400 != 0 {
                    return Err(CredentialError::Invalid);
                }
            }
            let mut existing = OpenOptions::new();
            existing.read(true).write(true);
            #[cfg(windows)]
            configure_lock_handle(&mut existing);
            existing
                .open(&path)
                .map_err(|_| CredentialError::Unavailable)?
        }
        Err(_) => {
            // Windows can deny CREATE_NEW for an existing directory rather
            // than return AlreadyExists. Inspect only metadata; never retry
            // a failed open or grant access based on this classification.
            #[cfg(windows)]
            {
                use std::os::windows::fs::MetadataExt;
                if let Ok(meta) = fs::symlink_metadata(&path) {
                    if !meta.is_file() || meta.file_attributes() & 0x400 != 0 {
                        return Err(CredentialError::Invalid);
                    }
                }
            }
            return Err(CredentialError::Unavailable);
        }
    };
    let file_meta = file.metadata().map_err(|_| CredentialError::Unavailable)?;
    if !file_meta.is_file() || file_meta.len() != 0 {
        return Err(CredentialError::Invalid);
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if file_meta.file_attributes() & 0x400 != 0 {
            return Err(CredentialError::Invalid);
        }
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        let path_meta = fs::symlink_metadata(&path).map_err(|_| CredentialError::Unavailable)?;
        if file_meta.mode() & 0o077 != 0
            || file_meta.uid() != meta.uid()
            || file_meta.nlink() != 1
            || file_meta.ino() != path_meta.ino()
            || file_meta.dev() != path_meta.dev()
        {
            return Err(CredentialError::Invalid);
        }
    }
    file.try_lock().map_err(|error| match error {
        TryLockError::WouldBlock => CredentialError::Locked,
        TryLockError::Error(_) => CredentialError::Unavailable,
    })?;
    Ok(ProfileWriterGuard {
        file,
        #[cfg(windows)]
        _lock_directory: lock_directory,
        #[cfg(windows)]
        _profile_directory: profile_directory,
    })
}

fn native_writer_lock() -> Result<ProfileWriterGuard, CredentialError> {
    let home = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" })
        .ok_or(CredentialError::Unavailable)?;
    lock_in_profile(std::path::Path::new(&home))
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

        /// Separate binary recovery-key namespace. Serialize cooperating writers
        /// in the same trusted user profile, across different scratch roots.
        /// Not an OS keyring compare-and-set against external writers.
        pub fn save_recovery_key(
            &self,
            id: &[u8; 32],
            key: &[u8; 32],
        ) -> Result<(), CredentialError> {
            let entry = self.recovery_entry(id)?;
            let _writer = native_writer_lock()?;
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
            let entry = self.recovery_entry(id)?;
            let _writer = native_writer_lock()?;
            entry.delete_credential().map_err(map_error)
        }

        fn entry(&self, slot: &CredentialSlot) -> Result<Entry, CredentialError> {
            self.store
                .build(slot.service(), &slot.account(), None)
                .map_err(map_error)
        }
        /// Refuse existing credential; caller must explicitly remove/rotate it.
        /// Cooperating writers share the same trusted profile lock.
        pub fn save_new(
            &self,
            slot: &CredentialSlot,
            token: &SessionToken,
        ) -> Result<(), CredentialError> {
            let entry = self.entry(slot)?;
            let _writer = native_writer_lock()?;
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
                .map_err(map_error)?;
            // Read a freshly bound entry while the writer lock is held.
            // Failed verification never authorizes deletion or overwrite.
            verify_session_readback(token, self.load(slot))
        }
        pub fn remove(&self, slot: &CredentialSlot) -> Result<(), CredentialError> {
            let entry = self.entry(slot)?;
            let _writer = native_writer_lock()?;
            entry.delete_credential().map_err(map_error)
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
    fn session_readback_requires_exact_secret_without_disclosing_it() {
        let expected = SessionToken::from_reader(b"fixture-only".as_slice()).unwrap();
        assert_eq!(
            verify_session_readback(
                &expected,
                SessionToken::from_stored(b"fixture-only".to_vec())
            ),
            Ok(())
        );
        for bytes in [
            b"fixture-onl".as_slice(),
            b"fixture-only-extra",
            b"Fixture-only",
            b"",
            b"fixture-only\n",
            b"\xff",
        ] {
            assert_eq!(
                verify_session_readback(&expected, SessionToken::from_stored(bytes.to_vec())),
                Err(CredentialError::Unavailable)
            );
        }
        for error in [
            CredentialError::Missing,
            CredentialError::Locked,
            CredentialError::Invalid,
            CredentialError::Unavailable,
        ] {
            assert_eq!(
                verify_session_readback(&expected, Err(error)),
                Err(CredentialError::Unavailable)
            );
        }
    }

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
    fn profile_writer_lock_excludes_other_process_and_releases_on_exit() {
        const CHILD: &str = "REPOTIDY_TEST_PROFILE_LOCK_CHILD";
        // The child must be allowed to finish its bounded ACL preflight.
        // Keep contention and immediate-reacquisition assertions unchanged.
        #[cfg(windows)]
        let child_timeout = crate::private_root::ACL_PREFLIGHT_TIMEOUT_SECS + 15;
        #[cfg(not(windows))]
        let child_timeout = 30;
        if let Some(path) = std::env::var_os(CHILD) {
            let path = std::path::Path::new(&path);
            if std::env::var_os("REPOTIDY_TEST_PROFILE_LOCK_HOLDER").is_some() {
                let _guard = lock_in_profile(path).unwrap();
                std::fs::write(path.join("holder-ready"), b"locked").unwrap();
                // Parent may wait for readiness and perform its own ACL check.
                std::thread::sleep(std::time::Duration::from_secs(child_timeout * 3));
                panic!("holder was not terminated");
            }
            assert!(matches!(
                lock_in_profile(path),
                Err(CredentialError::Locked)
            ));
            return;
        }
        let root = tempfile::tempdir().unwrap();
        crate::private_root::private_fixture(root.path());
        let guard = lock_in_profile(root.path()).unwrap();
        let mut child = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "credentials::tests::profile_writer_lock_excludes_other_process_and_releases_on_exit",
            ])
            .env(CHILD, root.path())
            .spawn()
            .unwrap();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(child_timeout);
        loop {
            if let Some(status) = child.try_wait().unwrap() {
                assert!(status.success());
                break;
            }
            if std::time::Instant::now() >= deadline {
                let _ = child.kill();
                let _ = child.wait();
                panic!("lock child timed out");
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        // Model an inherited Unix open file description deterministically.
        // The original strict immediate reacquisition assertion remains.
        #[cfg(unix)]
        let inherited = guard.file.try_clone().unwrap();
        drop(guard);
        assert!(lock_in_profile(root.path()).is_ok());
        #[cfg(unix)]
        drop(inherited);
        let mut holder = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "credentials::tests::profile_writer_lock_excludes_other_process_and_releases_on_exit",
            ])
            .env(CHILD, root.path())
            .env("REPOTIDY_TEST_PROFILE_LOCK_HOLDER", "1")
            .spawn()
            .unwrap();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(child_timeout);
        let ready = loop {
            if root.path().join("holder-ready").is_file() {
                break true;
            }
            if !matches!(holder.try_wait(), Ok(None)) || std::time::Instant::now() >= deadline {
                break false;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        };
        let blocked = matches!(lock_in_profile(root.path()), Err(CredentialError::Locked));
        let killed = holder.kill();
        let status = holder.wait().unwrap();
        assert!(ready && blocked);
        killed.unwrap();
        assert!(!status.success());
        assert!(lock_in_profile(root.path()).is_ok());
        assert!(root
            .path()
            .join(".repotidy-credential-lock-v1/writer.lock")
            .is_file());
    }

    #[test]
    fn profile_writer_lock_refuses_nonempty_and_directory_entries() {
        let root = tempfile::tempdir().unwrap();
        crate::private_root::private_fixture(root.path());
        let guard = lock_in_profile(root.path()).unwrap();
        let path = root.path().join(".repotidy-credential-lock-v1/writer.lock");
        #[cfg(windows)]
        {
            assert!(std::fs::remove_file(&path).is_err());
            assert!(std::fs::rename(&path, path.with_extension("moved")).is_err());
            let directory = path.parent().unwrap();
            assert!(std::fs::rename(directory, directory.with_extension("moved")).is_err());
            assert!(std::fs::rename(root.path(), root.path().with_extension("moved")).is_err());
        }
        drop(guard);
        std::fs::write(&path, b"unexpected contents").unwrap();
        assert!(matches!(
            lock_in_profile(root.path()),
            Err(CredentialError::Invalid)
        ));
        assert_eq!(std::fs::read(&path).unwrap(), b"unexpected contents");
        std::fs::remove_file(&path).unwrap();
        std::fs::create_dir(&path).unwrap();
        assert!(matches!(
            lock_in_profile(root.path()),
            Err(CredentialError::Invalid)
        ));
        assert!(path.is_dir());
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
