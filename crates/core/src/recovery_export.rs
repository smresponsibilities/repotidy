//! Portable encrypted recovery-key package. No plaintext key file is written.
//! Keep the independently generated wrapping key offline, separate from both
//! the backup and the package. Losing that key prevents package recovery.
use crate::backup_crypto::{open, seal, Purpose, SealedBackup};
use crate::backup_manifest::{BackupManifest, Coverage, COMPONENTS};
use crate::backup_stream::StreamError;
use crate::backup_transaction::{context, slot};
use zeroize::Zeroizing;

fn ids(manifest: &BackupManifest) -> Result<Vec<[u8; 32]>, StreamError> {
    manifest
        .validate(&manifest.snapshot)
        .map_err(|_| StreamError::Invalid)?;
    let mut ids = vec![context(&manifest.snapshot, "manifest")];
    for row in &manifest.components {
        if matches!(&row.coverage, Coverage::Declared { .. }) {
            ids.push(context(&manifest.snapshot, slot(row.component).0));
        }
    }
    Ok(ids)
}

/// Export only the expected snapshot keys, not the entire OS credential store.
/// The caller must obtain the manifest by independent authenticated rehearsal.
/// Returned recovery_key is the independent wrapping key, not a password.
pub fn export_keys(
    manifest: &BackupManifest,
    mut load: impl FnMut(&[u8; 32]) -> Result<Zeroizing<[u8; 32]>, StreamError>,
) -> Result<SealedBackup, StreamError> {
    let ids = ids(manifest)?;
    let mut data = Zeroizing::new(Vec::with_capacity(1 + 64 * ids.len()));
    data.push(ids.len() as u8);
    for id in ids {
        let key = load(&id)?;
        data.extend_from_slice(&id);
        data.extend_from_slice(&*key);
    }
    seal(data, Purpose::RecoveryKeys, &manifest.snapshot).map_err(|_| StreamError::Recovery)
}

/// Authenticated recovered keys stay in zeroizing memory; no Debug/Clone.
pub struct RecoveredKeys {
    records: Zeroizing<Vec<u8>>,
}

impl RecoveredKeys {
    pub fn open_package(
        manifest: &BackupManifest,
        package: &[u8],
        wrapping_key: &[u8; 32],
    ) -> Result<Self, StreamError> {
        let recovered = Self::bootstrap(&manifest.snapshot, package, wrapping_key)?;
        recovered.validate_manifest(manifest)?;
        Ok(recovered)
    }

    /// Recover on a fresh machine using only snapshot identity and wrapping key.
    /// Authenticate and validate the actual backup manifest afterwards.
    pub fn bootstrap(
        snapshot: &[u8; 32],
        package: &[u8],
        wrapping_key: &[u8; 32],
    ) -> Result<Self, StreamError> {
        if *snapshot == [0; 32] || package.len() > 1024 {
            return Err(StreamError::Invalid);
        }
        let records = open(package, wrapping_key, Purpose::RecoveryKeys, snapshot)
            .map_err(|_| StreamError::Authentication)?;
        let count = records.first().copied().ok_or(StreamError::Invalid)? as usize;
        if count == 0 || count > 9 || records.len() != 1 + 64 * count {
            return Err(StreamError::Invalid);
        }
        let mut possible = vec![context(snapshot, "manifest")];
        possible.extend(
            COMPONENTS
                .iter()
                .map(|component| context(snapshot, slot(*component).0)),
        );
        let mut next = 0;
        for (index, row) in records[1..].chunks_exact(64).enumerate() {
            let offset = possible[next..]
                .iter()
                .position(|id| row[..32] == *id)
                .ok_or(StreamError::Invalid)?;
            if index == 0 && offset != 0 {
                return Err(StreamError::Invalid);
            }
            next += offset + 1;
        }
        Ok(Self { records })
    }

    pub fn validate_manifest(&self, manifest: &BackupManifest) -> Result<(), StreamError> {
        let expected = ids(manifest)?;
        if self.records.len() != 1 + 64 * expected.len() {
            return Err(StreamError::Invalid);
        }
        for (row, id) in self.records[1..].chunks_exact(64).zip(expected) {
            if row[..32] != id {
                return Err(StreamError::Invalid);
            }
        }
        Ok(())
    }

    pub fn load(&self, id: &[u8; 32]) -> Result<Zeroizing<[u8; 32]>, StreamError> {
        for row in self.records[1..].chunks_exact(64) {
            if &row[..32] == id {
                let mut key = Zeroizing::new([0; 32]);
                key.copy_from_slice(&row[32..]);
                return Ok(key);
            }
        }
        Err(StreamError::Recovery)
    }
}

/// Parse a canonical non-secret snapshot identifier, not a recovery key.
pub fn snapshot_id(value: &str) -> Option<[u8; 32]> {
    if value.len() != 64 {
        return None;
    }
    let nibble = |b| match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        _ => None,
    };
    let mut id = [0; 32];
    for (byte, pair) in id.iter_mut().zip(value.as_bytes().chunks_exact(2)) {
        *byte = (nibble(pair[0])? << 4) | nibble(pair[1])?;
    }
    (id != [0; 32]).then_some(id)
}

fn read_package(path: &std::path::Path) -> Result<Vec<u8>, StreamError> {
    use std::io::Read;
    if !path.is_absolute() {
        return Err(StreamError::Invalid);
    }
    let meta = std::fs::symlink_metadata(path).map_err(|_| StreamError::Io)?;
    if !meta.is_file() || meta.file_type().is_symlink() || meta.len() > 1024 {
        return Err(StreamError::Invalid);
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if meta.file_attributes() & 0x400 != 0 {
            return Err(StreamError::Invalid);
        }
    }
    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .map_err(|_| StreamError::Io)?
        .take(1025)
        .read_to_end(&mut bytes)
        .map_err(|_| StreamError::Io)?;
    if bytes.is_empty() || bytes.len() > 1024 {
        return Err(StreamError::Invalid);
    }
    Ok(bytes)
}

/// Offline fresh-machine rehearsal using a portable encrypted key package.
/// Exactly 32 raw key bytes are read into zeroizing storage; never printed.
/// No original credential store, live destination, or key persistence.
pub fn portable_rehearsal_report(
    snapshot: [u8; 32],
    capture: &std::path::Path,
    scratch: &std::path::Path,
    git: &std::path::Path,
    package: &std::path::Path,
    mut key_reader: impl std::io::Read,
) -> Result<serde_json::Value, StreamError> {
    if !capture.is_absolute() || !scratch.is_absolute() || !git.is_absolute() {
        return Err(StreamError::Invalid);
    }
    let package = read_package(package)?;
    let mut key = Zeroizing::new([0u8; 32]);
    key_reader
        .read_exact(&mut *key)
        .map_err(|_| StreamError::Recovery)?;
    let mut extra = Zeroizing::new([0u8; 1]);
    if key_reader.read(&mut *extra).map_err(|_| StreamError::Io)? != 0 {
        return Err(StreamError::Invalid);
    }
    let recovered = RecoveredKeys::bootstrap(&snapshot, &package, &key)?;
    let manifest = crate::backup_transaction::rehearse_selected_with_git(
        snapshot,
        capture,
        scratch,
        git,
        |id| recovered.load(id),
    )?;
    recovered.validate_manifest(&manifest)?;
    let missing = manifest
        .missing(&snapshot)
        .map_err(|_| StreamError::Invalid)?;
    Ok(serde_json::json!({
        "schema_version":1,
        "completeness":"partial",
        "manifest_authenticated":true,
        "declared_artifacts_rehearsed":true,
        "key_package_reconciled":true,
        "manifest":manifest,
        "missing_components":missing,
        "complete_backup":false,
        "original_forge_identity_restorable":false,
        "live_restore_performed":false,
        "retention_authorized":false,
        "remote_mutation":false
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backup_manifest::Component;
    use crate::backup_transaction::{capture_selected, rehearse_selected};
    use std::collections::BTreeMap;

    #[test]
    fn recover_backup_without_original_key_store() {
        let root = tempfile::tempdir().unwrap();
        let source = root.path().join("source");
        let destination = root.path().join("capture");
        std::fs::write(&source, b"fixture").unwrap();
        let snapshot = [9; 32];
        let mut keys = BTreeMap::new();
        let manifest = capture_selected(
            snapshot,
            &destination,
            &[(Component::ReleaseAssets, source.as_path())],
            |id, key| {
                keys.insert(*id, Zeroizing::new(*key));
                Ok(())
            },
        )
        .unwrap();
        let load = |id: &[u8; 32]| {
            keys.get(id)
                .map(|key| Zeroizing::new(**key))
                .ok_or(StreamError::Recovery)
        };
        let package = export_keys(&manifest, load).unwrap();
        drop(keys);
        assert!(RecoveredKeys::open_package(&manifest, &package.ciphertext, &[0; 32]).is_err());
        let recovered =
            RecoveredKeys::bootstrap(&snapshot, &package.ciphertext, &package.recovery_key)
                .unwrap();
        assert_eq!(
            rehearse_selected(snapshot, &destination, root.path(), |id| recovered.load(id))
                .unwrap(),
            manifest
        );
        recovered.validate_manifest(&manifest).unwrap();
        assert!(recovered.load(&[0; 32]).is_err());
        let mut damaged = package.ciphertext.clone();
        damaged[60] ^= 1;
        assert!(RecoveredKeys::open_package(&manifest, &damaged, &package.recovery_key).is_err());
    }

    #[test]
    fn portable_rehearsal_reports_missing_and_refuses_bad_keys() {
        let root = tempfile::tempdir().unwrap();
        let source = root.path().join("fixture");
        let capture = root.path().join("capture");
        let package_path = root.path().join("keys.sealed");
        let scratch = root.path().join("scratch");
        std::fs::create_dir(&scratch).unwrap();
        std::fs::write(&source, b"fixture").unwrap();
        let snapshot = [9; 32];
        assert_eq!(snapshot_id(&"09".repeat(32)), Some(snapshot));
        assert_eq!(snapshot_id(&"00".repeat(32)), None);
        assert_eq!(snapshot_id(&"AF".repeat(32)), None);
        let mut keys = BTreeMap::new();
        let manifest = capture_selected(
            snapshot,
            &capture,
            &[(Component::ReleaseAssets, source.as_path())],
            |id, key| {
                keys.insert(*id, Zeroizing::new(*key));
                Ok(())
            },
        )
        .unwrap();
        let package = export_keys(&manifest, |id| {
            keys.get(id)
                .map(|key| Zeroizing::new(**key))
                .ok_or(StreamError::Recovery)
        })
        .unwrap();
        std::fs::write(&package_path, &package.ciphertext).unwrap();
        std::fs::remove_file(source).unwrap();
        drop(keys);
        // No Git component is declared, so this path is never executed.
        let git = root.path().join("unused-git");
        let run = |key: &[u8]| {
            portable_rehearsal_report(snapshot, &capture, &scratch, &git, &package_path, key)
        };
        assert!(run(&[0; 32]).is_err());
        assert!(run(&[0; 31]).is_err());
        let mut extra = package.recovery_key.to_vec();
        extra.push(0);
        assert!(run(&extra).is_err());
        let report = run(&*package.recovery_key).unwrap();
        assert_eq!(report["key_package_reconciled"], true);
        assert_eq!(report["missing_components"].as_array().unwrap().len(), 7);
        assert_eq!(report["complete_backup"], false);
        assert_eq!(report["retention_authorized"], false);
        assert_eq!(std::fs::read_dir(&scratch).unwrap().count(), 0);
    }
}
