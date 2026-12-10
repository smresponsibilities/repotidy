//! Portable encrypted recovery-key package. No plaintext key file is written.
//! Keep the independently generated wrapping key offline, separate from both
//! the backup and the package. Losing that key prevents package recovery.
use crate::backup_crypto::{open, seal, Purpose, SealedBackup};
use crate::backup_manifest::{BackupManifest, Coverage};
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
        let ids = ids(manifest)?;
        if package.len() > 1024 {
            return Err(StreamError::Oversized);
        }
        let records = open(
            package,
            wrapping_key,
            Purpose::RecoveryKeys,
            &manifest.snapshot,
        )
        .map_err(|_| StreamError::Authentication)?;
        if records.len() != 1 + 64 * ids.len() || records[0] as usize != ids.len() {
            return Err(StreamError::Invalid);
        }
        for (row, id) in records[1..].chunks_exact(64).zip(ids) {
            if row[..32] != id {
                return Err(StreamError::Invalid);
            }
        }
        Ok(Self { records })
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
            &[(Component::Lfs, source.as_path())],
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
        let recovered = RecoveredKeys::open_package(
            &manifest,
            &package.ciphertext,
            &package.recovery_key,
        )
        .unwrap();
        assert_eq!(
            rehearse_selected(snapshot, &destination, root.path(), |id| recovered.load(id))
                .unwrap(),
            manifest
        );
        assert!(recovered.load(&[0; 32]).is_err());
        let mut damaged = package.ciphertext.clone();
        damaged[60] ^= 1;
        assert!(RecoveredKeys::open_package(&manifest, &damaged, &package.recovery_key).is_err());
    }
}
