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
}
