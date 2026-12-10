//! Authenticated, manifest-last selected-artifact transactions.
//! Explicit trusted private paths only. No deletion or live-tree traversal.
use crate::backup::{hash_artifact, verify_artifact};
use crate::backup_crypto::Purpose;
use crate::backup_manifest::{BackupManifest, Component, Coverage};
use crate::backup_stream::{restore_file, seal_file, StreamError, MAX_ARTIFACT};
use ring::digest::{Context, SHA256};
use std::fs;
use std::path::Path;
use zeroize::Zeroizing;

const MAX_CIPHER: u64 = MAX_ARTIFACT + 64 * 1024;

pub(crate) fn slot(component: Component) -> (&'static str, Purpose) {
    match component {
        Component::GitObjects => ("git-objects", Purpose::GitBundle),
        Component::WorkingTree => ("working-tree", Purpose::LocalState),
        Component::GitLocalState => ("git-local-state", Purpose::LocalState),
        Component::Lfs => ("lfs", Purpose::LocalState),
        Component::Ledger => ("ledger", Purpose::Ledger),
        Component::ReleaseAssets => ("release-assets", Purpose::LocalState),
        Component::ForgeMetadata => ("forge-metadata", Purpose::LocalState),
        Component::Wiki => ("wiki", Purpose::LocalState),
    }
}

pub(crate) fn context(snapshot: &[u8; 32], label: &str) -> [u8; 32] {
    let mut ctx = Context::new(&SHA256);
    ctx.update(b"repotidy/backup/transaction/v1");
    ctx.update(snapshot);
    ctx.update(label.as_bytes());
    ctx.finish().as_ref().try_into().expect("SHA-256")
}

fn private_directory(path: &Path) -> Result<(), StreamError> {
    if !path.is_absolute() {
        return Err(StreamError::Invalid);
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        fs::DirBuilder::new()
            .mode(0o700)
            .create(path)
            .map_err(|_| StreamError::Io)?;
    }
    #[cfg(not(unix))]
    fs::create_dir(path).map_err(|_| StreamError::Io)?;
    Ok(())
}

/// Seal one caller-supplied artifact per selected coverage component.
/// The caller must ensure source quiescence, private parents and unique
/// snapshot identity. Persist and roundtrip each key via the callback.
/// A failed transaction may leave ciphertext and orphan keys, but no final
/// manifest. Never resume or overwrite an existing destination.
/// Artifact declarations are not semantic restoration evidence.
pub fn capture_selected(
    snapshot: [u8; 32],
    destination: &Path,
    selected: &[(Component, &Path)],
    mut save: impl FnMut(&[u8; 32], &[u8; 32]) -> Result<(), StreamError>,
) -> Result<BackupManifest, StreamError> {
    if snapshot == [0; 32] || selected.is_empty() || selected.len() > 8 {
        return Err(StreamError::Invalid);
    }
    let mut manifest = BackupManifest::new(snapshot);
    for (i, (component, source)) in selected.iter().enumerate() {
        if !source.is_absolute() || selected[..i].iter().any(|(other, _)| other == component) {
            return Err(StreamError::Invalid);
        }
    }
    private_directory(destination)?;
    crate::backup_stream::sync_directory(destination.parent().ok_or(StreamError::Invalid)?)?;
    for (component, source) in selected {
        let (label, purpose) = slot(*component);
        let id = context(&snapshot, label);
        let encrypted = destination.join(format!("{label}.sealed"));
        seal_file(source, &encrypted, purpose, &id, |key| save(&id, key))?;
        let artifact = hash_artifact(&encrypted, MAX_CIPHER).map_err(|_| StreamError::Io)?;
        let row = manifest
            .components
            .iter_mut()
            .find(|row| row.component == *component)
            .ok_or(StreamError::Invalid)?;
        row.coverage = Coverage::Declared { artifact };
    }
    manifest
        .validate(&snapshot)
        .map_err(|_| StreamError::Invalid)?;
    let bytes = serde_json::to_vec(&manifest).map_err(|_| StreamError::Invalid)?;
    let mut temp = tempfile::NamedTempFile::new_in(destination).map_err(|_| StreamError::Io)?;
    use std::io::Write;
    temp.write_all(&bytes).map_err(|_| StreamError::Io)?;
    temp.as_file().sync_all().map_err(|_| StreamError::Io)?;
    let id = context(&snapshot, "manifest");
    seal_file(
        temp.path(),
        &destination.join("manifest.sealed"),
        Purpose::Manifest,
        &id,
        |key| save(&id, key),
    )?;
    Ok(manifest)
}

/// Independently decrypt and check every declared ciphertext in fresh private
/// staging. No restored bytes or complete-backup authorization returned.
/// This does not replace Git fsck, ledger schema checks, or key recovery export.
pub fn rehearse_selected(
    snapshot: [u8; 32],
    capture: &Path,
    private_scratch: &Path,
    load: impl FnMut(&[u8; 32]) -> Result<Zeroizing<[u8; 32]>, StreamError>,
) -> Result<BackupManifest, StreamError> {
    rehearse_impl(snapshot, capture, private_scratch, None, load)
}

/// Explicit trusted Git executable for semantic bundle verification. Without
/// it, a declared Git capture is refused rather than marked verified.
pub fn rehearse_selected_with_git(
    snapshot: [u8; 32],
    capture: &Path,
    private_scratch: &Path,
    git: &Path,
    load: impl FnMut(&[u8; 32]) -> Result<Zeroizing<[u8; 32]>, StreamError>,
) -> Result<BackupManifest, StreamError> {
    rehearse_impl(snapshot, capture, private_scratch, Some(git), load)
}

fn rehearse_impl(
    snapshot: [u8; 32],
    capture: &Path,
    private_scratch: &Path,
    git: Option<&Path>,
    mut load: impl FnMut(&[u8; 32]) -> Result<Zeroizing<[u8; 32]>, StreamError>,
) -> Result<BackupManifest, StreamError> {
    if snapshot == [0; 32] || !capture.is_absolute() || !private_scratch.is_absolute() {
        return Err(StreamError::Invalid);
    }
    // The scratch must not be the capture itself or a descendant. Caller
    // controls the private parent; canonicalization is not race-proof.
    for path in [capture, private_scratch] {
        let meta = fs::symlink_metadata(path).map_err(|_| StreamError::Io)?;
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
    let capture = fs::canonicalize(capture).map_err(|_| StreamError::Io)?;
    let private_scratch = fs::canonicalize(private_scratch).map_err(|_| StreamError::Io)?;
    if private_scratch.starts_with(&capture) {
        return Err(StreamError::Invalid);
    }
    let scratch = tempfile::tempdir_in(private_scratch).map_err(|_| StreamError::Io)?;
    let manifest_path = scratch.path().join("manifest.json");
    let id = context(&snapshot, "manifest");
    if fs::symlink_metadata(capture.join("manifest.sealed"))
        .map_err(|_| StreamError::Io)?
        .len()
        > 64 * 1024 + 128
    {
        return Err(StreamError::Oversized);
    }
    let recovery = load(&id)?;
    restore_file(
        &capture.join("manifest.sealed"),
        &manifest_path,
        Purpose::Manifest,
        &id,
        &recovery,
    )?;
    if fs::metadata(&manifest_path)
        .map_err(|_| StreamError::Io)?
        .len()
        > 64 * 1024
    {
        return Err(StreamError::Oversized);
    }
    let bytes = fs::read(&manifest_path).map_err(|_| StreamError::Io)?;
    let manifest = BackupManifest::parse(&bytes, &snapshot).map_err(|_| StreamError::Invalid)?;
    for row in &manifest.components {
        let (label, purpose) = slot(row.component);
        let source = capture.join(format!("{label}.sealed"));
        match &row.coverage {
            Coverage::Declared { artifact } => {
                verify_artifact(&source, artifact, MAX_CIPHER)
                    .map_err(|_| StreamError::Authentication)?;
                let id = context(&snapshot, label);
                let restored = scratch.path().join(label);
                let recovery = load(&id)?;
                restore_file(&source, &restored, purpose, &id, &recovery)?;
                if row.component == Component::Ledger {
                    let digest =
                        hash_artifact(&restored, MAX_ARTIFACT).map_err(|_| StreamError::Io)?;
                    crate::ledger::Ledger::verify_backup(&restored, &digest, MAX_ARTIFACT)
                        .map_err(|_| StreamError::Authentication)?;
                }
                let scope = match row.component {
                    Component::WorkingTree => Some(crate::local_archive::TreeScope::WorkingTree),
                    Component::GitLocalState => Some(crate::local_archive::TreeScope::GitDirectory),
                    Component::GitObjects | Component::Wiki => {
                        Some(crate::local_archive::TreeScope::GitCapturePair)
                    }
                    Component::Lfs => Some(crate::local_archive::TreeScope::LfsObjects),
                    _ => None,
                };
                if let Some(scope) = scope {
                    let tree =
                        crate::local_archive::rehearse_tree(&restored, scratch.path(), scope)
                            .map_err(|_| StreamError::Authentication)?;
                    if matches!(row.component, Component::GitObjects | Component::Wiki) {
                        let git = git.ok_or(StreamError::Invalid)?;
                        crate::git_capture::rehearse_trusted_bundle(
                            git,
                            tree.path(),
                            scratch.path(),
                            MAX_ARTIFACT,
                            std::time::Duration::from_secs(120),
                        )
                        .map_err(|_| StreamError::Authentication)?;
                    }
                }
                fs::remove_file(restored).map_err(|_| StreamError::Io)?;
            }
            Coverage::Missing { .. } => match fs::symlink_metadata(&source) {
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                _ => return Err(StreamError::Invalid),
            },
        }
    }
    let expected = manifest
        .components
        .iter()
        .filter(|row| matches!(&row.coverage, Coverage::Declared { .. }))
        .count()
        + 1;
    let actual = fs::read_dir(&capture)
        .map_err(|_| StreamError::Io)?
        .take(10)
        .collect::<Result<Vec<_>, _>>()
        .map_err(|_| StreamError::Io)?
        .len();
    if actual != expected {
        return Err(StreamError::Invalid);
    }
    Ok(manifest)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    #[test]
    fn interrupted_transaction_never_publishes_manifest() {
        let root = tempfile::tempdir().unwrap();
        let source = root.path().join("local");
        let dest = root.path().join("capture");
        fs::write(&source, b"private fixture").unwrap();
        let selected = [(Component::ReleaseAssets, source.as_path())];
        assert_eq!(
            capture_selected([1; 32], &dest, &selected, |_, _| Err(StreamError::Recovery)),
            Err(StreamError::Recovery)
        );
        assert!(!dest.join("manifest.sealed").exists());
        assert!(capture_selected([1; 32], &dest, &selected, |_, _| Ok(())).is_err());
        assert!(rehearse_selected([1; 32], &dest, root.path(), |_| {
            Err(StreamError::Recovery)
        })
        .is_err());
    }

    #[test]
    fn independent_rehearsal_checks_ledger_and_missing_coverage() {
        let root = tempfile::tempdir().unwrap();
        let source = root.path().join("ledger.db");
        let empty = root.path().join("empty");
        fs::write(&empty, []).unwrap();
        let ledger = crate::ledger::Ledger::in_memory().unwrap();
        ledger.backup(&source).unwrap();
        let dest = root.path().join("capture");
        let snapshot = [4; 32];
        let selected = [
            (Component::Ledger, source.as_path()),
            (Component::ReleaseAssets, empty.as_path()),
        ];
        let mut keys = BTreeMap::new();
        let manifest = capture_selected(snapshot, &dest, &selected, |id, key| {
            if keys.insert(*id, *key).is_some() {
                return Err(StreamError::Recovery);
            }
            Ok(())
        })
        .unwrap();
        fs::remove_file(source).unwrap();
        fs::remove_file(empty).unwrap();
        let load = |id: &[u8; 32]| {
            keys.get(id)
                .copied()
                .map(Zeroizing::new)
                .ok_or(StreamError::Recovery)
        };
        assert_eq!(manifest.missing(&snapshot).unwrap().len(), 6);
        assert_eq!(
            rehearse_selected(snapshot, &dest, root.path(), load).unwrap(),
            manifest
        );
        let path = dest.join("release-assets.sealed");
        let mut bytes = fs::read(&path).unwrap();
        bytes[0] ^= 1;
        fs::write(path, bytes).unwrap();
        assert!(rehearse_selected(snapshot, &dest, root.path(), load).is_err());
    }
}
