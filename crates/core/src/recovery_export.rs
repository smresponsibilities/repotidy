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
    // A manifest-only declaration is not a recoverable capture.
    if ids.len() == 1 {
        return Err(StreamError::Invalid);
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
    let data = key_records(manifest, &mut load)?;
    seal(data, Purpose::RecoveryKeys, &manifest.snapshot).map_err(|_| StreamError::Recovery)
}

fn key_records(
    manifest: &BackupManifest,
    mut load: impl FnMut(&[u8; 32]) -> Result<Zeroizing<[u8; 32]>, StreamError>,
) -> Result<Zeroizing<Vec<u8>>, StreamError> {
    let ids = ids(manifest)?;
    let mut data = Zeroizing::new(Vec::with_capacity(1 + 64 * ids.len()));
    data.push(ids.len() as u8);
    for id in ids {
        let key = load(&id)?;
        if *key == [0; 32] {
            return Err(StreamError::Invalid);
        }
        data.extend_from_slice(&id);
        data.extend_from_slice(&*key);
    }
    Ok(data)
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
        if *snapshot == [0; 32] || *wrapping_key == [0; 32] || package.len() > 1024 {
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
            if row[32..] == [0; 32] {
                return Err(StreamError::Invalid);
            }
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
    let mut file = std::fs::File::open(path).map_err(|_| StreamError::Io)?;
    check_package_handle(&file, &meta)?;
    let mut bytes = Vec::new();
    file.by_ref()
        .take(1025)
        .read_to_end(&mut bytes)
        .map_err(|_| StreamError::Io)?;
    check_package_handle(&file, &meta)?;
    if bytes.is_empty() || bytes.len() as u64 != meta.len() {
        return Err(StreamError::Invalid);
    }
    Ok(bytes)
}

// Validate the opened regular file and bounded size, not only the path.
// This does not pin ancestor directories or guarantee race-free traversal.
fn check_package_handle(
    file: &std::fs::File,
    expected: &std::fs::Metadata,
) -> Result<(), StreamError> {
    let actual = file.metadata().map_err(|_| StreamError::Io)?;
    if !expected.is_file()
        || !actual.is_file()
        || expected.len() == 0
        || expected.len() > 1024
        || actual.len() != expected.len()
    {
        return Err(StreamError::Invalid);
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if actual.dev() != expected.dev() || actual.ino() != expected.ino() {
            return Err(StreamError::Invalid);
        }
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if actual.file_attributes() & 0x400 != 0 || expected.file_attributes() & 0x400 != 0 {
            return Err(StreamError::Invalid);
        }
    }
    Ok(())
}

/// Rehearse fresh bytes and compare against a separately retained receipt digest.
/// Matching a caller-selected digest proves local binding only, never provider
/// provenance, timestamp authenticity, key custody, or retention authority.
pub fn portable_rehearsal_pinned(
    snapshot: [u8; 32],
    capture: &std::path::Path,
    scratch: &std::path::Path,
    git: &std::path::Path,
    package: &std::path::Path,
    expected_binding: &str,
    key_reader: impl std::io::Read,
) -> Result<serde_json::Value, StreamError> {
    if snapshot_id(expected_binding).is_none() {
        return Err(StreamError::Invalid);
    }
    let mut report =
        portable_rehearsal_report(snapshot, capture, scratch, git, package, key_reader)?;
    if report["recovery_receipt"]["binding_sha256"].as_str() != Some(expected_binding) {
        return Err(StreamError::Authentication);
    }
    report["recovery_receipt"]["expected_binding_matched"] = serde_json::Value::Bool(true);
    Ok(report)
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
    key_reader: impl std::io::Read,
) -> Result<serde_json::Value, StreamError> {
    if snapshot == [0; 32] {
        return Err(StreamError::Invalid);
    }
    if !capture.is_absolute() || !scratch.is_absolute() || !git.is_absolute() {
        return Err(StreamError::Invalid);
    }
    // Refuse invalid capture or scratch paths before consuming the wrapping key.
    for path in [capture, scratch] {
        let meta = std::fs::symlink_metadata(path).map_err(|_| StreamError::Io)?;
        if !meta.is_dir() || meta.file_type().is_symlink() {
            return Err(StreamError::Invalid);
        }
        #[cfg(windows)]
        {
            use std::os::windows::fs::MetadataExt;
            if meta.file_attributes() & 0x400 != 0 {
                return Err(StreamError::Invalid);
            }
        }
    }
    let capture_dir = std::fs::canonicalize(capture).map_err(|_| StreamError::Io)?;
    let scratch_dir = std::fs::canonicalize(scratch).map_err(|_| StreamError::Io)?;
    if scratch_dir.starts_with(&capture_dir) {
        return Err(StreamError::Invalid);
    }
    crate::private_root::require_backup_root(&scratch_dir)?;
    let package = read_package(package)?;
    let key = read_wrapping_key(key_reader)?;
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
    // Bind the independently replayed bytes and authenticated manifest, not
    // a path, marker, or caller assertion. This is an integrity receipt,
    // not a signature, provider timestamp, or deletion authorization.
    let sha256 = |bytes: &[u8]| -> String {
        ring::digest::digest(&ring::digest::SHA256, bytes)
            .as_ref()
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect()
    };
    let manifest_bytes = serde_json::to_vec(&manifest).map_err(|_| StreamError::Invalid)?;
    let manifest_sha256 = sha256(&manifest_bytes);
    let key_package_sha256 = sha256(&package);
    let binding = serde_json::to_vec(&(
        "repotidy-independent-recovery-v1",
        snapshot,
        &manifest_sha256,
        &key_package_sha256,
    ))
    .map_err(|_| StreamError::Invalid)?;
    Ok(serde_json::json!({
        "schema_version":1,
        "completeness":"partial",
        "manifest_authenticated":true,
        "declared_artifacts_rehearsed":true,
        "key_package_reconciled":true,
        "recovery_receipt":{
            "scope":"selected_local_snapshot_and_key_package_only",
            "manifest_sha256":manifest_sha256,
            "key_package_sha256":key_package_sha256,
            "binding_sha256":sha256(&binding),
            "provider_scope_verified":false,
            "capture_freshness_verified":false,
            "receipt_signature_verified":false,
            "retention_authorized":false
        },
        "selected_release_asset_set_verified":manifest.semantic_components.contains(&crate::backup_manifest::Component::ReleaseAssets),
        "selected_forge_metadata_structure_verified":manifest.semantic_components.contains(&crate::backup_manifest::Component::ForgeMetadata),
        "provider_provenance_verified":false,
        "manifest":manifest,
        "missing_components":missing,
        "complete_backup":false,
        "original_forge_identity_restorable":false,
        "live_restore_performed":false,
        "retention_authorized":false,
        "remote_mutation":false
    }))
}

fn read_wrapping_key(mut reader: impl std::io::Read) -> Result<Zeroizing<[u8; 32]>, StreamError> {
    let mut key = Zeroizing::new([0u8; 32]);
    reader
        .read_exact(&mut *key)
        .map_err(|_| StreamError::Recovery)?;
    let mut extra = Zeroizing::new([0u8; 1]);
    if reader.read(&mut *extra).map_err(|_| StreamError::Io)? != 0 || *key == [0; 32] {
        return Err(StreamError::Invalid);
    }
    Ok(key)
}

/// Verify the selected capture before and after wrapping its keys. The output
/// is ciphertext only; the independently provisioned key is never persisted.
pub fn export_portable_report(
    snapshot: [u8; 32],
    paths: (
        &std::path::Path,
        &std::path::Path,
        &std::path::Path,
        &std::path::Path,
    ),
    key_reader: impl std::io::Read,
    mut load: impl FnMut(&[u8; 32]) -> Result<Zeroizing<[u8; 32]>, StreamError>,
) -> Result<serde_json::Value, StreamError> {
    use std::io::Write;
    let (capture, scratch, git, package) = paths;
    if snapshot == [0; 32]
        || [capture, scratch, git, package]
            .iter()
            .any(|path| !path.is_absolute())
    {
        return Err(StreamError::Invalid);
    }
    let parent = package.parent().ok_or(StreamError::Invalid)?;
    let name = package.file_name().ok_or(StreamError::Invalid)?;
    let meta = std::fs::symlink_metadata(parent).map_err(|_| StreamError::Io)?;
    if !meta.is_dir() || meta.file_type().is_symlink() {
        return Err(StreamError::Invalid);
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if meta.file_attributes() & 0x400 != 0 {
            return Err(StreamError::Invalid);
        }
    }
    crate::private_root::require_backup_root(parent)?;
    crate::private_root::require_backup_root(scratch)?;
    let parent = std::fs::canonicalize(parent).map_err(|_| StreamError::Io)?;
    let capture_dir = std::fs::canonicalize(capture).map_err(|_| StreamError::Io)?;
    let scratch_dir = std::fs::canonicalize(scratch).map_err(|_| StreamError::Io)?;
    if parent.starts_with(&capture_dir)
        || parent.starts_with(&scratch_dir)
        || scratch_dir.starts_with(&capture_dir)
    {
        return Err(StreamError::Invalid);
    }
    let destination = parent.join(name);
    match std::fs::symlink_metadata(&destination) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        _ => return Err(StreamError::Exists),
    }
    let key = read_wrapping_key(key_reader)?;
    let manifest = crate::backup_transaction::rehearse_selected_with_git(
        snapshot, capture, scratch, git, &mut load,
    )?;
    let records = key_records(&manifest, &mut load)?;
    let bytes =
        crate::backup_crypto::seal_with_key(records, Purpose::RecoveryKeys, &snapshot, &key)
            .map_err(|_| StreamError::Recovery)?;
    let recovered = RecoveredKeys::open_package(&manifest, &bytes, &key)?;
    let restored = crate::backup_transaction::rehearse_selected_with_git(
        snapshot,
        capture,
        scratch,
        git,
        |id| recovered.load(id),
    )?;
    if restored != manifest {
        return Err(StreamError::Authentication);
    }
    let missing = manifest
        .missing(&snapshot)
        .map_err(|_| StreamError::Invalid)?;
    let mut staged = tempfile::NamedTempFile::new_in(&parent).map_err(|_| StreamError::Io)?;
    staged.write_all(&bytes).map_err(|_| StreamError::Io)?;
    staged.as_file().sync_all().map_err(|_| StreamError::Io)?;
    staged.persist_noclobber(&destination).map_err(|e| {
        if e.error.kind() == std::io::ErrorKind::AlreadyExists {
            StreamError::Exists
        } else {
            StreamError::Io
        }
    })?;
    crate::backup_stream::sync_directory(&parent)?;
    Ok(serde_json::json!({
        "schema_version":1,
        "completeness":"partial",
        "package_created":true,
        "selected_release_asset_set_verified":manifest.semantic_components.contains(&crate::backup_manifest::Component::ReleaseAssets),
        "selected_forge_metadata_structure_verified":manifest.semantic_components.contains(&crate::backup_manifest::Component::ForgeMetadata),
        "provider_provenance_verified":false,
        "key_package_reconciled":true,
        "declared_artifacts_rehearsed":true,
        "missing_components":missing,
        "complete_backup":false,
        "independent_key_custody_verified":false,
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
    fn portable_export_no_clobber_and_independent_recovery() {
        let root = tempfile::tempdir().unwrap();
        let source = root.path().join("fixture");
        let capture = root.path().join("capture");
        let scratch = root.path().join("scratch");
        let package = root.path().join("keys.sealed");
        let git = root.path().join("unused-git");
        std::fs::create_dir(&scratch).unwrap();
        std::fs::write(&source, b"fixture").unwrap();
        let snapshot = [9; 32];
        let mut keys = BTreeMap::new();
        capture_selected(
            snapshot,
            &capture,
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
        let paths = (
            capture.as_path(),
            scratch.as_path(),
            git.as_path(),
            package.as_path(),
        );
        let wrapping = [7u8; 32];
        struct UnreadableKey;
        impl std::io::Read for UnreadableKey {
            fn read(&mut self, _: &mut [u8]) -> std::io::Result<usize> {
                panic!("overlapping scratch must not read wrapping key")
            }
        }
        let nested = capture.join("nested-scratch");
        std::fs::create_dir(&nested).unwrap();
        for invalid_scratch in [&capture, &nested] {
            assert_eq!(
                export_portable_report(
                    snapshot,
                    (&capture, invalid_scratch, &git, &package),
                    UnreadableKey,
                    |_| panic!("overlapping scratch must not load keys"),
                ),
                Err(StreamError::Invalid)
            );
        }
        std::fs::remove_dir(nested).unwrap();
        assert!(export_portable_report(snapshot, paths, &[0u8; 32][..], load).is_err());
        assert!(export_portable_report(snapshot, paths, &wrapping[..31], load).is_err());
        assert!(!package.exists());
        let report = export_portable_report(snapshot, paths, &wrapping[..], load).unwrap();
        assert_eq!(report["package_created"], true);
        assert_eq!(report["retention_authorized"], false);
        assert_eq!(report["missing_components"].as_array().unwrap().len(), 7);
        let before = std::fs::read(&package).unwrap();
        assert_eq!(
            export_portable_report(snapshot, paths, &wrapping[..], load),
            Err(StreamError::Exists)
        );
        assert_eq!(std::fs::read(&package).unwrap(), before);
        drop(keys);
        std::fs::remove_file(source).unwrap();
        let report =
            portable_rehearsal_report(snapshot, &capture, &scratch, &git, &package, &wrapping[..])
                .unwrap();
        assert_eq!(report["key_package_reconciled"], true);
        assert_eq!(report["complete_backup"], false);
    }

    #[test]
    fn recover_backup_without_original_key_store() {
        let empty = BackupManifest::new([9; 32]);
        assert!(matches!(
            export_keys(&empty, |_| panic!("empty capture must not load keys")),
            Err(StreamError::Invalid)
        ));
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
    fn independent_recovery_receipt_refuses_same_snapshot_different_capture() {
        let root = tempfile::tempdir().unwrap();
        let source = root.path().join("fixture");
        let scratch = root.path().join("scratch");
        let first = root.path().join("first");
        let second = root.path().join("second");
        let package = root.path().join("keys.sealed");
        let git = root.path().join("unused-git");
        std::fs::create_dir(&scratch).unwrap();
        let snapshot = [9; 32];
        let mut receipts = Vec::new();
        let mut packages = Vec::new();
        for (capture, content) in [
            (&first, b"first".as_slice()),
            (&second, b"second".as_slice()),
        ] {
            std::fs::write(&source, content).unwrap();
            let mut keys = BTreeMap::new();
            let manifest = capture_selected(
                snapshot,
                capture,
                &[(Component::ReleaseAssets, source.as_path())],
                |id, key| {
                    keys.insert(*id, Zeroizing::new(*key));
                    Ok(())
                },
            )
            .unwrap();
            let sealed = export_keys(&manifest, |id| {
                keys.get(id)
                    .map(|key| Zeroizing::new(**key))
                    .ok_or(StreamError::Recovery)
            })
            .unwrap();
            drop(keys);
            std::fs::write(&package, &sealed.ciphertext).unwrap();
            let report = portable_rehearsal_report(
                snapshot,
                capture,
                &scratch,
                &git,
                &package,
                &sealed.recovery_key[..],
            )
            .unwrap();
            receipts.push(report["recovery_receipt"].clone());
            packages.push(sealed);
        }
        let expected = receipts[0]["binding_sha256"].as_str().unwrap();
        let other = receipts[1]["binding_sha256"].as_str().unwrap();
        // The second capture and its own package are independently valid,
        // but must not satisfy the first capture's externally retained pin.
        assert_eq!(
            portable_rehearsal_pinned(
                snapshot,
                &second,
                &scratch,
                &git,
                &package,
                expected,
                &packages[1].recovery_key[..],
            ),
            Err(StreamError::Authentication)
        );
        let matched = portable_rehearsal_pinned(
            snapshot,
            &second,
            &scratch,
            &git,
            &package,
            other,
            &packages[1].recovery_key[..],
        )
        .unwrap();
        assert_eq!(
            matched["recovery_receipt"]["expected_binding_matched"],
            true
        );
        assert_eq!(matched["retention_authorized"], false);
        assert_eq!(
            matched["recovery_receipt"]["provider_scope_verified"],
            false
        );
        assert_ne!(receipts[0]["binding_sha256"], receipts[1]["binding_sha256"]);
        assert_ne!(
            receipts[0]["manifest_sha256"],
            receipts[1]["manifest_sha256"]
        );
        std::fs::write(&package, &packages[0].ciphertext).unwrap();
        assert!(portable_rehearsal_report(
            snapshot,
            &second,
            &scratch,
            &git,
            &package,
            &packages[0].recovery_key[..],
        )
        .is_err());
        assert_eq!(std::fs::read_dir(&scratch).unwrap().count(), 0);
    }

    #[test]
    fn package_handle_refuses_changed_size_and_unix_identity() {
        let root = tempfile::tempdir().unwrap();
        let package = root.path().join("package");
        let other = root.path().join("other");
        std::fs::write(&package, b"first").unwrap();
        std::fs::write(&other, b"other").unwrap();
        let expected = std::fs::symlink_metadata(&package).unwrap();
        let opened = std::fs::File::open(&package).unwrap();
        assert_eq!(check_package_handle(&opened, &expected), Ok(()));
        assert_eq!(read_package(&package).unwrap(), b"first");
        #[cfg(unix)]
        assert_eq!(
            check_package_handle(&std::fs::File::open(&other).unwrap(), &expected),
            Err(StreamError::Invalid)
        );
        std::fs::write(&package, b"longer").unwrap();
        assert_eq!(
            check_package_handle(&opened, &expected),
            Err(StreamError::Invalid)
        );
        assert_eq!(read_package(&package).unwrap(), b"longer");
        std::fs::write(&package, []).unwrap();
        assert_eq!(read_package(&package), Err(StreamError::Invalid));
        std::fs::write(&package, [0; 1025]).unwrap();
        assert_eq!(read_package(&package), Err(StreamError::Invalid));
        assert_eq!(read_package(root.path()), Err(StreamError::Invalid));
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
        // Reject a known all-zero key even in a correctly authenticated package.
        assert!(matches!(
            export_keys(&manifest, |_| Ok(Zeroizing::new([0; 32]))),
            Err(StreamError::Invalid)
        ));
        let mut records = key_records(&manifest, |id| {
            keys.get(id)
                .map(|key| Zeroizing::new(**key))
                .ok_or(StreamError::Recovery)
        })
        .unwrap();
        for index in 0..usize::from(records[0]) {
            let offset = 1 + 64 * index + 32;
            let mut invalid = Zeroizing::new(records.to_vec());
            invalid[offset..offset + 32].fill(0);
            let sealed = crate::backup_crypto::seal_with_key(
                invalid,
                Purpose::RecoveryKeys,
                &snapshot,
                &package.recovery_key,
            )
            .unwrap();
            assert!(matches!(
                RecoveredKeys::bootstrap(&snapshot, &sealed, &package.recovery_key),
                Err(StreamError::Invalid)
            ));
        }
        // Every malformed fixture is correctly authenticated before parsing.
        // A two-record fixture contains the manifest and one declared artifact.
        assert_eq!(records[0], 2);
        let refuse = |invalid: Zeroizing<Vec<u8>>| {
            let sealed = crate::backup_crypto::seal_with_key(
                invalid,
                Purpose::RecoveryKeys,
                &snapshot,
                &package.recovery_key,
            )
            .unwrap();
            assert!(matches!(
                RecoveredKeys::bootstrap(&snapshot, &sealed, &package.recovery_key),
                Err(StreamError::Invalid)
            ));
        };
        for count in [0, 1, 3, 10, 255] {
            let mut invalid = Zeroizing::new(records.to_vec());
            invalid[0] = count;
            refuse(invalid);
        }
        let mut invalid = Zeroizing::new(records.to_vec());
        assert!(invalid.pop().is_some());
        refuse(invalid);
        let mut invalid = Zeroizing::new(records.to_vec());
        invalid.push(0);
        refuse(invalid);
        let mut invalid = Zeroizing::new(records.to_vec());
        invalid[65..97].copy_from_slice(&records[1..33]);
        refuse(invalid);
        let mut invalid = Zeroizing::new(records.to_vec());
        invalid[1..65].copy_from_slice(&records[65..129]);
        invalid[65..129].copy_from_slice(&records[1..65]);
        refuse(invalid);
        let mut invalid = Zeroizing::new(records.to_vec());
        invalid[65..97].fill(0);
        refuse(invalid);
        // A structurally valid manifest-only package can bootstrap, but may
        // not reconcile with a manifest declaring an additional component.
        let mut incomplete = Zeroizing::new(records[..65].to_vec());
        incomplete[0] = 1;
        let sealed = crate::backup_crypto::seal_with_key(
            incomplete,
            Purpose::RecoveryKeys,
            &snapshot,
            &package.recovery_key,
        )
        .unwrap();
        let recovered =
            RecoveredKeys::bootstrap(&snapshot, &sealed, &package.recovery_key).unwrap();
        assert_eq!(
            recovered.validate_manifest(&manifest),
            Err(StreamError::Invalid)
        );
        records.fill(0);
        std::fs::write(&package_path, &package.ciphertext).unwrap();
        std::fs::remove_file(source).unwrap();
        drop(keys);
        // No Git component is declared, so this path is never executed.
        let git = root.path().join("unused-git");
        let run = |key: &[u8]| {
            portable_rehearsal_report(snapshot, &capture, &scratch, &git, &package_path, key)
        };
        struct UnreadableKey;
        impl std::io::Read for UnreadableKey {
            fn read(&mut self, _: &mut [u8]) -> std::io::Result<usize> {
                panic!("invalid snapshot must not read key")
            }
        }
        assert_eq!(
            portable_rehearsal_report(
                [0; 32],
                &capture,
                &scratch,
                &git,
                &package_path,
                UnreadableKey,
            ),
            Err(StreamError::Invalid)
        );
        let nested = capture.join("nested-scratch");
        std::fs::create_dir(&nested).unwrap();
        for (invalid_capture, invalid_scratch) in [
            (root.path().join("missing-capture"), scratch.clone()),
            (package_path.clone(), scratch.clone()),
            (capture.clone(), capture.clone()),
            (capture.clone(), nested.clone()),
        ] {
            assert!(portable_rehearsal_report(
                snapshot,
                &invalid_capture,
                &invalid_scratch,
                &git,
                &package_path,
                UnreadableKey,
            )
            .is_err());
        }
        std::fs::remove_dir(nested).unwrap();
        assert_eq!(run(&[0; 32]), Err(StreamError::Invalid));
        assert!(run(&[0; 31]).is_err());
        let mut extra = package.recovery_key.to_vec();
        extra.push(0);
        assert!(run(&extra).is_err());
        let report = run(&*package.recovery_key).unwrap();
        assert!(portable_rehearsal_report(
            [8; 32],
            &capture,
            &scratch,
            &git,
            &package_path,
            &package.recovery_key[..],
        )
        .is_err());
        let mut tampered = package.ciphertext.clone();
        let last = tampered.len() - 1;
        tampered[last] ^= 1;
        std::fs::write(&package_path, &tampered).unwrap();
        assert!(run(&*package.recovery_key).is_err());
        assert_eq!(std::fs::read_dir(&scratch).unwrap().count(), 0);
        std::fs::write(&package_path, &package.ciphertext).unwrap();
        assert_eq!(run(&*package.recovery_key).unwrap(), report);
        assert_eq!(report["key_package_reconciled"], true);
        let receipt = &report["recovery_receipt"];
        let pin = receipt["binding_sha256"].as_str().unwrap();
        assert_eq!(pin.len(), 64);
        for invalid in ["bad", &"00".repeat(32), &"AB".repeat(32)] {
            assert_eq!(
                portable_rehearsal_pinned(
                    snapshot,
                    &capture,
                    &scratch,
                    &git,
                    &package_path,
                    invalid,
                    UnreadableKey,
                ),
                Err(StreamError::Invalid)
            );
        }
        // Rewrap exactly the same authenticated records. A valid package for
        // the same capture must still not satisfy a pin for different bytes.
        let recovered =
            RecoveredKeys::bootstrap(&snapshot, &package.ciphertext, &package.recovery_key)
                .unwrap();
        let rewrapped = export_keys(&manifest, |id| recovered.load(id)).unwrap();
        std::fs::write(&package_path, &rewrapped.ciphertext).unwrap();
        let fresh = run(&*rewrapped.recovery_key).unwrap();
        assert_eq!(
            fresh["recovery_receipt"]["manifest_sha256"],
            receipt["manifest_sha256"]
        );
        assert_ne!(
            fresh["recovery_receipt"]["key_package_sha256"],
            receipt["key_package_sha256"]
        );
        assert_eq!(
            portable_rehearsal_pinned(
                snapshot,
                &capture,
                &scratch,
                &git,
                &package_path,
                pin,
                &rewrapped.recovery_key[..],
            ),
            Err(StreamError::Authentication)
        );
        std::fs::write(&package_path, &package.ciphertext).unwrap();
        assert_eq!(run(&*package.recovery_key).unwrap(), report);
        assert_eq!(receipt["provider_scope_verified"], false);
        assert_eq!(receipt["capture_freshness_verified"], false);
        assert_eq!(receipt["retention_authorized"], false);
        assert_eq!(report["missing_components"].as_array().unwrap().len(), 7);
        assert_eq!(report["complete_backup"], false);
        assert_eq!(report["retention_authorized"], false);
        assert_eq!(std::fs::read_dir(&scratch).unwrap().count(), 0);
    }
}
