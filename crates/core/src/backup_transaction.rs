//! Authenticated, manifest-last selected-artifact transactions.
//! Explicit trusted private paths only. No deletion or live-tree traversal.
use crate::backup::hash_artifact;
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
    let parent = path.parent().ok_or(StreamError::Invalid)?;
    crate::private_root::require_backup_root(parent)?;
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
    save: impl FnMut(&[u8; 32], &[u8; 32]) -> Result<(), StreamError>,
) -> Result<BackupManifest, StreamError> {
    capture_selected_formats(snapshot, destination, selected, &[], save)
}

fn selected_source_digest(path: &Path) -> Result<crate::backup::ArtifactDigest, StreamError> {
    let meta = fs::symlink_metadata(path).map_err(|_| StreamError::Io)?;
    if !meta.is_file() || meta.file_type().is_symlink() {
        return Err(StreamError::Invalid);
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if meta.file_attributes() & 0x400 != 0 {
            return Err(StreamError::Invalid);
        }
    }
    hash_artifact(path, MAX_ARTIFACT).map_err(|error| match error {
        crate::backup::BackupError::Oversized => StreamError::Oversized,
        crate::backup::BackupError::DigestMismatch => StreamError::Authentication,
        _ => StreamError::Io,
    })
}

fn capture_selected_formats(
    snapshot: [u8; 32],
    destination: &Path,
    selected: &[(Component, &Path)],
    semantic: &[Component],
    mut save: impl FnMut(&[u8; 32], &[u8; 32]) -> Result<(), StreamError>,
) -> Result<BackupManifest, StreamError> {
    if snapshot == [0; 32] || selected.is_empty() || selected.len() > 8 {
        return Err(StreamError::Invalid);
    }
    let mut manifest = BackupManifest::new(snapshot);
    manifest.semantic_components = [
        Component::ReleaseAssets,
        Component::ForgeMetadata,
        Component::Lfs,
    ]
    .into_iter()
    .filter(|component| semantic.contains(component))
    .collect();
    if !manifest.semantic_components.is_empty() {
        manifest.version = 2;
    }
    for (i, (component, source)) in selected.iter().enumerate() {
        if !source.is_absolute() || selected[..i].iter().any(|(other, _)| other == component) {
            return Err(StreamError::Invalid);
        }
    }
    // Bind the complete selected set before sealing any component.
    let before = selected
        .iter()
        .map(|(_, source)| selected_source_digest(source))
        .collect::<Result<Vec<_>, _>>()?;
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
    // A change to any earlier component while sealing a later one must not
    // publish a verified manifest. This is not a race-proof snapshot.
    for ((_, source), expected) in selected.iter().zip(&before) {
        if selected_source_digest(source)? != *expected {
            return Err(StreamError::Authentication);
        }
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
    crate::private_root::require_backup_root(&private_scratch)?;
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
    // Capture requires at least one selected artifact. Authentication alone
    // must not turn an empty coverage declaration into a rehearsed backup.
    if !manifest
        .components
        .iter()
        .any(|row| matches!(&row.coverage, Coverage::Declared { .. }))
    {
        return Err(StreamError::Invalid);
    }
    let bound_lfs = manifest.semantic_components.contains(&Component::Lfs);
    let mut expected_lfs = None;
    for row in &manifest.components {
        let (label, purpose) = slot(row.component);
        let source = capture.join(format!("{label}.sealed"));
        match &row.coverage {
            Coverage::Declared { artifact } => {
                if artifact.bytes > MAX_CIPHER {
                    return Err(StreamError::Oversized);
                }
                let id = context(&snapshot, label);
                let restored = scratch.path().join(label);
                let recovery = load(&id)?;
                crate::backup_stream::restore_file_verified(
                    &source, &restored, purpose, &id, &recovery, artifact,
                )?;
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
                        if bound_lfs && row.component == Component::GitObjects {
                            expected_lfs = Some(
                                crate::git_capture::rehearse_bundle_lfs(
                                    git,
                                    tree.path(),
                                    scratch.path(),
                                )
                                .map_err(|_| StreamError::Authentication)?,
                            );
                        } else {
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
                    if bound_lfs && row.component == Component::Lfs {
                        crate::lfs_capture::verify_object_set(
                            tree.path(),
                            expected_lfs.as_ref().ok_or(StreamError::Invalid)?,
                        )?;
                    }
                }
                if manifest.semantic_components.contains(&row.component) {
                    match row.component {
                        Component::ReleaseAssets => {
                            let tree = crate::local_archive::rehearse_tree(
                                &restored,
                                scratch.path(),
                                crate::local_archive::TreeScope::ReleaseAssets,
                            )
                            .map_err(|_| StreamError::Authentication)?;
                            crate::semantic_backup::verify_release_set(tree.path())?;
                        }
                        Component::ForgeMetadata => {
                            crate::semantic_backup::verify_forge_snapshot(&restored)?;
                        }
                        Component::Lfs => {} // Already bound to independently restored Git.
                        _ => return Err(StreamError::Invalid),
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

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct SelectedArtifact {
    component: Component,
    path: std::path::PathBuf,
    #[serde(default)]
    format: Option<SelectedFormat>,
}

#[derive(Clone, Copy, Eq, PartialEq, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
enum SelectedFormat {
    ReleaseSetV1,
    ForgeObservationV1,
    GitBundle,
    WorkingTree,
    GitDirectory,
    LfsObjects,
    LfsBoundObjects,
    LedgerOnline,
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct CapturePlan {
    schema_version: u32,
    artifacts: Vec<SelectedArtifact>,
}

// Validate the output parent before provider acquisition or local staging.
fn vacant_destination(destination: &Path) -> Result<std::path::PathBuf, StreamError> {
    if !destination.is_absolute() {
        return Err(StreamError::Invalid);
    }
    let parent = destination.parent().ok_or(StreamError::Invalid)?;
    let name = destination.file_name().ok_or(StreamError::Invalid)?;
    let path = fs::canonicalize(parent)
        .map_err(|_| StreamError::Io)?
        .join(name);
    crate::private_root::require_backup_root(parent)?;
    match fs::symlink_metadata(&path) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(path),
        Err(_) => Err(StreamError::Io),
        Ok(_) => Err(StreamError::Invalid),
    }
}

/// Explicitly selected, quiescent local artifacts only. The key callbacks
/// must independently persist and recover each generated key. No rollback
/// deletes ciphertext or keys after a failed rehearsal.
pub fn capture_rehearsed_report(
    snapshot: [u8; 32],
    paths: (&Path, &Path, &Path),
    bytes: &[u8],
    save: impl FnMut(&[u8; 32], &[u8; 32]) -> Result<(), StreamError>,
    load: impl FnMut(&[u8; 32]) -> Result<Zeroizing<[u8; 32]>, StreamError>,
) -> Result<serde_json::Value, StreamError> {
    capture_rehearsed_with_claim(snapshot, paths, bytes, save, load, None)
}

fn capture_rehearsed_with_claim(
    snapshot: [u8; 32],
    paths: (&Path, &Path, &Path),
    bytes: &[u8],
    save: impl FnMut(&[u8; 32], &[u8; 32]) -> Result<(), StreamError>,
    load: impl FnMut(&[u8; 32]) -> Result<Zeroizing<[u8; 32]>, StreamError>,
    claim: Option<&CaptureClaim>,
) -> Result<serde_json::Value, StreamError> {
    let (destination, scratch, git) = paths;
    if bytes.len() > 64 * 1024
        || snapshot == [0; 32]
        || [destination, scratch, git].iter().any(|p| !p.is_absolute())
    {
        return Err(StreamError::Invalid);
    }
    let plan: CapturePlan = serde_json::from_slice(bytes).map_err(|_| StreamError::Invalid)?;
    if plan.schema_version != 1 || !(1..=8).contains(&plan.artifacts.len()) {
        return Err(StreamError::Invalid);
    }
    let scratch_meta = fs::symlink_metadata(scratch).map_err(|_| StreamError::Io)?;
    if !scratch_meta.is_dir() || scratch_meta.file_type().is_symlink() {
        return Err(StreamError::Invalid);
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if scratch_meta.file_attributes() & 0x400 != 0 {
            return Err(StreamError::Invalid);
        }
    }
    // Resolve the actual destination parent before any journal or staging write.
    // A backup must never write into a selected source directory.
    let destination_path = vacant_destination(destination)?;
    let scratch_path = fs::canonicalize(scratch).map_err(|_| StreamError::Io)?;
    for artifact in &plan.artifacts {
        if !artifact.path.is_absolute() {
            return Err(StreamError::Invalid);
        }
        let source = fs::canonicalize(&artifact.path).map_err(|_| StreamError::Io)?;
        if source.is_dir()
            && (destination_path.starts_with(&source) || scratch_path.starts_with(&source))
        {
            return Err(StreamError::Invalid);
        }
    }
    let _local_claim = if claim.is_none() {
        Some(CaptureClaim::begin(snapshot, scratch)?)
    } else {
        None
    };
    let journal = CaptureJournal::begin(snapshot, scratch)?;
    let result = capture_plan(snapshot, paths, plan, save, load, &journal);
    match result {
        Ok(report) => {
            journal.mark("verified")?;
            Ok(report)
        }
        Err(error) => {
            journal.mark("failed")?;
            Err(error)
        }
    }
}

/// Acquire one explicitly selected provider observation into a private temporary
/// source, then use the existing manifest-last encrypted capture and rehearsal.
/// Caller must supply a trusted private, quiescent scratch root; temporary
/// plaintext is not secure-erased and crash leftovers remain possible.
pub fn capture_forge_report(
    snapshot: [u8; 32],
    paths: (&Path, &Path, &Path),
    target: (&crate::github::Github, &crate::inventory::RepoId, &str),
    save: impl FnMut(&[u8; 32], &[u8; 32]) -> Result<(), StreamError>,
    load: impl FnMut(&[u8; 32]) -> Result<Zeroizing<[u8; 32]>, StreamError>,
) -> Result<serde_json::Value, StreamError> {
    use std::io::Write;
    let (destination, scratch, git) = paths;
    if snapshot == [0; 32]
        || [destination, scratch, git]
            .iter()
            .any(|path| !path.is_absolute())
    {
        return Err(StreamError::Invalid);
    }
    let meta = fs::symlink_metadata(scratch).map_err(|_| StreamError::Io)?;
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
    vacant_destination(destination)?;
    let claim = CaptureClaim::begin(snapshot, scratch)?;
    let (provider, repo, path) = target;
    let observation = provider
        .forge_observation(repo, path)
        .map_err(|_| StreamError::Recovery)?;
    let bytes = Zeroizing::new(serde_json::to_vec(&observation).map_err(|_| StreamError::Invalid)?);
    if bytes.len() > 16 * 1024 * 1024 {
        return Err(StreamError::Oversized);
    }
    let mut file = tempfile::NamedTempFile::new_in(scratch).map_err(|_| StreamError::Io)?;
    file.write_all(&bytes).map_err(|_| StreamError::Io)?;
    file.as_file().sync_all().map_err(|_| StreamError::Io)?;
    let plan = serde_json::json!({"schema_version":1,"artifacts":[{
        "component":"forge_metadata","path":file.path(),"format":"forge_observation_v1"
    }]});
    let mut report = capture_rehearsed_with_claim(
        snapshot,
        paths,
        plan.to_string().as_bytes(),
        save,
        load,
        Some(&claim),
    )?;
    file.close().map_err(|_| StreamError::Io)?;
    report["provider_acquisition_observed_this_session"] = true.into();
    report["provider_repository_id"] = repo.provider_id().into();
    report["provider_provenance_verified"] = false.into();
    report["provider_metadata_atomic"] = false.into();
    Ok(report)
}

/// Acquire a selected GitHub Git or wiki mirror with a same-snapshot claim,
/// compare advertised refs and repository identity, then use the existing
/// encrypted capture and independent bundle rehearsal. No remote writes.
pub fn capture_remote_git_report(
    snapshot: [u8; 32],
    paths: (&Path, &Path, &Path),
    target: (
        &crate::github::Github,
        &crate::inventory::RepoId,
        &str,
        bool,
        bool,
    ),
    save: impl FnMut(&[u8; 32], &[u8; 32]) -> Result<(), StreamError>,
    load: impl FnMut(&[u8; 32]) -> Result<Zeroizing<[u8; 32]>, StreamError>,
) -> Result<serde_json::Value, StreamError> {
    let (destination, scratch, git) = paths;
    if snapshot == [0; 32] || [destination, scratch, git].iter().any(|p| !p.is_absolute()) {
        return Err(StreamError::Invalid);
    }
    let meta = fs::symlink_metadata(scratch).map_err(|_| StreamError::Io)?;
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
    vacant_destination(destination)?;
    let claim = CaptureClaim::begin(snapshot, scratch)?;
    let (provider, repo, path, wiki, lfs) = target;
    if wiki && lfs {
        return Err(StreamError::Invalid);
    }
    let identity = provider
        .git_identity(repo, path)
        .map_err(|_| StreamError::Recovery)?;
    if wiki && !identity.1 {
        return Err(StreamError::Invalid);
    }
    let header = provider
        .git_authorization()
        .map_err(|_| StreamError::Recovery)?;
    let stage = crate::git_capture::acquire_github_mirror(git, scratch, &identity.0, wiki, &header)
        .map_err(|_| StreamError::Recovery)?;
    let mut lfs_count = 0;
    if lfs {
        let wanted = crate::git_capture::lfs_pointers(git, stage.path())
            .map_err(|_| StreamError::Recovery)?;
        lfs_count = wanted.len();
        if !wanted.is_empty() {
            crate::lfs_capture::download(&identity.0, &header, &wanted, &stage.path().join("lfs"))?;
        }
    }
    drop(header);
    if provider
        .git_identity(repo, path)
        .map_err(|_| StreamError::Recovery)?
        != identity
    {
        return Err(StreamError::Recovery);
    }
    let component = if wiki { "wiki" } else { "git_objects" };
    let mut artifacts = vec![serde_json::json!({
        "component":component,"path":stage.path().join("mirror.git"),"format":"git_bundle"
    })];
    if lfs_count != 0 {
        artifacts.push(serde_json::json!({
            "component":"lfs","path":stage.path().join("lfs"),"format":"lfs_bound_objects"
        }));
    }
    let plan = serde_json::json!({"schema_version":1,"artifacts":artifacts});
    let mut report = capture_rehearsed_with_claim(
        snapshot,
        paths,
        plan.to_string().as_bytes(),
        save,
        load,
        Some(&claim),
    )?;
    stage.close().map_err(|_| StreamError::Io)?;
    report["provider_repository_id"] = repo.provider_id().into();
    report["provider_git_mirror_observed_this_session"] = true.into();
    report["provider_git_wiki"] = wiki.into();
    report["provider_git_advertised_refs_rechecked"] = true.into();
    report["provider_git_atomic"] = false.into();
    report["provider_git_hidden_refs_verified"] = false.into();
    report["provider_git_lfs_verified"] = false.into();
    report["selected_lfs_pointer_scan"] = lfs.into();
    report["selected_lfs_downloaded_objects"] = lfs_count.into();
    Ok(report)
}

/// Acquire and independently rehearse one release's exact asset set. Private
/// scratch is mandatory; plaintext staging is normally removed, not erased.
pub fn capture_release_report(
    snapshot: [u8; 32],
    paths: (&Path, &Path, &Path),
    target: (&crate::github::Github, &crate::inventory::RepoId, &str, u64),
    save: impl FnMut(&[u8; 32], &[u8; 32]) -> Result<(), StreamError>,
    load: impl FnMut(&[u8; 32]) -> Result<Zeroizing<[u8; 32]>, StreamError>,
) -> Result<serde_json::Value, StreamError> {
    let (destination, scratch, git) = paths;
    if snapshot == [0; 32] || [destination, scratch, git].iter().any(|p| !p.is_absolute()) {
        return Err(StreamError::Invalid);
    }
    let meta = fs::symlink_metadata(scratch).map_err(|_| StreamError::Io)?;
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
    vacant_destination(destination)?;
    let claim = CaptureClaim::begin(snapshot, scratch)?;
    let staging = tempfile::tempdir_in(scratch).map_err(|_| StreamError::Io)?;
    let (provider, repo, path, release_id) = target;
    provider
        .acquire_release_set(repo, path, release_id, staging.path())
        .map_err(|_| StreamError::Recovery)?;
    let plan = serde_json::json!({"schema_version":1,"artifacts":[
        {"component":"release_assets","path":staging.path(),"format":"release_set_v1"}
    ]});
    let mut report = capture_rehearsed_with_claim(
        snapshot,
        paths,
        plan.to_string().as_bytes(),
        save,
        load,
        Some(&claim),
    )?;
    staging.close().map_err(|_| StreamError::Io)?;
    report["provider_asset_acquisition_observed_this_session"] = true.into();
    report["provider_repository_id"] = repo.provider_id().into();
    report["provider_release_id"] = release_id.into();
    report["provider_provenance_verified"] = false.into();
    Ok(report)
}

// Same-scratch, same-snapshot acquisition claim. Atomic directory creation
// serializes local and provider captures before staging or network access.
// A process killed before cleanup leaves a conservative retry refusal.
// This is not a global lock, an authenticated journal, or a recovery proof.
struct CaptureClaim {
    directory: std::path::PathBuf,
}

impl CaptureClaim {
    fn path(snapshot: [u8; 32], scratch: &Path) -> std::path::PathBuf {
        let name: String = snapshot.iter().map(|byte| format!("{byte:02x}")).collect();
        scratch.join(format!("repotidy-acquire-{name}"))
    }

    fn begin(snapshot: [u8; 32], scratch: &Path) -> Result<Self, StreamError> {
        crate::private_root::require_backup_root(scratch)?;
        refuse_existing_capture_claim(snapshot, scratch)?;
        let directory = Self::path(snapshot, scratch);
        let mut builder = fs::DirBuilder::new();
        builder.recursive(false);
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            builder.mode(0o700);
        }
        builder.create(&directory).map_err(|error| {
            if error.kind() == std::io::ErrorKind::AlreadyExists {
                StreamError::Exists
            } else {
                StreamError::Io
            }
        })?;
        let claim = Self { directory };
        crate::backup_stream::sync_directory(scratch)?;
        refuse_existing_capture_claim(snapshot, scratch)?;
        Ok(claim)
    }
}

impl Drop for CaptureClaim {
    fn drop(&mut self) {
        // Remove only our empty claim directory. If cleanup fails or the
        // process dies, its existence continues to block automatic retry.
        if fs::remove_dir(&self.directory).is_ok() {
            if let Some(parent) = self.directory.parent() {
                let _ = crate::backup_stream::sync_directory(parent);
            }
        }
    }
}

// A durable journal also blocks every new acquisition of the same snapshot.
fn refuse_existing_capture_claim(snapshot: [u8; 32], scratch: &Path) -> Result<(), StreamError> {
    let name: String = snapshot.iter().map(|byte| format!("{byte:02x}")).collect();
    match fs::symlink_metadata(scratch.join(format!("repotidy-capture-{name}"))) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(_) => Err(StreamError::Io),
        Ok(_) => Err(StreamError::Exists),
    }
}

/// The journal is a non-authoritative local attempt record and same-scratch
/// exclusive claim. It is not a key-store transaction or a global lock.
struct CaptureJournal {
    directory: std::path::PathBuf,
}

impl CaptureJournal {
    fn begin(snapshot: [u8; 32], scratch: &Path) -> Result<Self, StreamError> {
        let name: String = snapshot.iter().map(|byte| format!("{byte:02x}")).collect();
        let directory = scratch.join(format!("repotidy-capture-{name}"));
        private_directory(&directory)?;
        crate::backup_stream::sync_directory(scratch)?;
        let journal = Self { directory };
        journal.mark("staged")?;
        Ok(journal)
    }

    fn mark(&self, phase: &str) -> Result<(), StreamError> {
        use std::io::Write;
        let mut options = fs::OpenOptions::new();
        options.create_new(true).write(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut file = options
            .open(self.directory.join(phase))
            .map_err(|_| StreamError::Io)?;
        file.write_all(b"repotidy-capture-journal-v1\n")
            .map_err(|_| StreamError::Io)?;
        file.sync_all().map_err(|_| StreamError::Io)?;
        crate::backup_stream::sync_directory(&self.directory)
    }
}

/// Inspect a trusted, quiescent private scratch directory without opening keys,
/// restoring data or authorizing cleanup. Journal markers are not authenticated.
pub fn capture_journal_report(
    snapshot: [u8; 32],
    scratch: &Path,
) -> Result<serde_json::Value, StreamError> {
    use std::io::Read;
    if snapshot == [0; 32] || !scratch.is_absolute() {
        return Err(StreamError::Invalid);
    }
    let safe_directory = |path: &Path| -> Result<(), StreamError> {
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
        Ok(())
    };
    safe_directory(scratch)?;
    let acquisition = CaptureClaim::path(snapshot, scratch);
    let acquisition_claim_exists = match fs::symlink_metadata(&acquisition) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => false,
        Err(_) => return Err(StreamError::Io),
        Ok(_) => {
            safe_directory(&acquisition)?;
            true
        }
    };
    let name: String = snapshot.iter().map(|byte| format!("{byte:02x}")).collect();
    let dir = scratch.join(format!("repotidy-capture-{name}"));
    let phases = ["staged", "captured", "verified", "failed"];
    let mut present = [false; 4];
    let mut unknown_entry = false;
    let mut journal_exists = false;
    match fs::symlink_metadata(&dir) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(_) => return Err(StreamError::Io),
        Ok(_) => {
            safe_directory(&dir)?;
            journal_exists = true;
            for (index, entry) in fs::read_dir(&dir).map_err(|_| StreamError::Io)?.enumerate() {
                if index >= 4 {
                    unknown_entry = true;
                    break;
                }
                let entry = entry.map_err(|_| StreamError::Io)?;
                let filename = entry.file_name();
                let Some(index) = phases
                    .iter()
                    .position(|phase| filename == std::ffi::OsStr::new(phase))
                else {
                    unknown_entry = true;
                    continue;
                };
                let meta = fs::symlink_metadata(entry.path()).map_err(|_| StreamError::Io)?;
                if !meta.is_file() || meta.file_type().is_symlink() || meta.len() != 28 {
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
                fs::File::open(entry.path())
                    .map_err(|_| StreamError::Io)?
                    .take(29)
                    .read_to_end(&mut bytes)
                    .map_err(|_| StreamError::Io)?;
                if bytes != b"repotidy-capture-journal-v1\n" {
                    return Err(StreamError::Invalid);
                }
                present[index] = true;
            }
        }
    }
    let state = match (present, unknown_entry) {
        ([true, true, true, false], false) => "verified_marker_observed",
        ([true, _, false, true], false) => "failed_marker_observed",
        ([true, _, false, false], false) => "incomplete_or_interrupted",
        ([false, false, false, false], false) if journal_exists || acquisition_claim_exists => {
            "incomplete_or_interrupted"
        }
        ([false, false, false, false], false) => "no_markers_observed",
        _ => "inconsistent_or_unknown",
    };
    Ok(serde_json::json!({
        "schema_version":1,"snapshot":name,"journal_state":state,
        "journal_exists":journal_exists,
        "acquisition_claim_exists":acquisition_claim_exists,
        "markers":phases.iter().zip(present).filter_map(|(phase, exists)| exists.then_some(phase)).collect::<Vec<_>>(),
        "journal_authenticated":false,"restore_rehearsed":false,"retention_authorized":false,
        "retry_authorized":false,"remote_mutation":false
    }))
}

fn capture_plan(
    snapshot: [u8; 32],
    paths: (&Path, &Path, &Path),
    plan: CapturePlan,
    save: impl FnMut(&[u8; 32], &[u8; 32]) -> Result<(), StreamError>,
    load: impl FnMut(&[u8; 32]) -> Result<Zeroizing<[u8; 32]>, StreamError>,
    journal: &CaptureJournal,
) -> Result<serde_json::Value, StreamError> {
    let (destination, scratch, git) = paths;
    let mut sources = std::collections::BTreeSet::new();
    let mut directories = Vec::new();
    let mut selected = Vec::new();
    let mut semantic = Vec::new();
    let mut staging = Vec::new();
    for artifact in &plan.artifacts {
        if !artifact.path.is_absolute()
            || selected
                .iter()
                .any(|(component, _)| *component == artifact.component)
        {
            return Err(StreamError::Invalid);
        }
        let canonical = fs::canonicalize(&artifact.path).map_err(|_| StreamError::Io)?;
        if artifact.format.is_none() && !sources.insert(canonical.clone()) {
            return Err(StreamError::Invalid);
        }
        let scope = match artifact.format {
            Some(SelectedFormat::WorkingTree) if artifact.component == Component::WorkingTree => {
                Some(crate::local_archive::TreeScope::WorkingTree)
            }
            Some(SelectedFormat::GitDirectory)
                if artifact.component == Component::GitLocalState =>
            {
                Some(crate::local_archive::TreeScope::GitDirectory)
            }
            Some(SelectedFormat::LfsObjects | SelectedFormat::LfsBoundObjects)
                if artifact.component == Component::Lfs =>
            {
                if artifact.format == Some(SelectedFormat::LfsBoundObjects) {
                    semantic.push(Component::Lfs);
                }
                Some(crate::local_archive::TreeScope::LfsObjects)
            }
            Some(
                SelectedFormat::WorkingTree
                | SelectedFormat::GitDirectory
                | SelectedFormat::LfsObjects
                | SelectedFormat::LfsBoundObjects,
            ) => {
                return Err(StreamError::Invalid);
            }
            _ => None,
        };
        if let Some(scope) = scope {
            let archive = crate::local_archive::pack_tree(&artifact.path, scratch, scope)
                .map_err(|_| StreamError::Invalid)?;
            selected.push((artifact.component, archive.path().to_path_buf()));
            staging.push(archive);
            continue;
        }
        if artifact.format == Some(SelectedFormat::GitBundle) {
            if !matches!(artifact.component, Component::GitObjects | Component::Wiki) {
                return Err(StreamError::Invalid);
            }
            let directory = tempfile::tempdir_in(scratch).map_err(|_| StreamError::Io)?;
            let pair = directory.path().join("pair");
            crate::git_capture::capture_trusted_bundle(
                git,
                &artifact.path,
                &pair,
                MAX_ARTIFACT,
                std::time::Duration::from_secs(120),
            )
            .map_err(|_| StreamError::Invalid)?;
            let archive = crate::local_archive::pack_tree(
                &pair,
                scratch,
                crate::local_archive::TreeScope::GitCapturePair,
            )
            .map_err(|_| StreamError::Invalid)?;
            selected.push((artifact.component, archive.path().to_path_buf()));
            staging.push(archive);
            continue;
        }
        if artifact.format == Some(SelectedFormat::LedgerOnline) {
            if artifact.component != Component::Ledger {
                return Err(StreamError::Invalid);
            }
            let directory = tempfile::tempdir_in(scratch).map_err(|_| StreamError::Io)?;
            let output = directory.path().join("ledger.db");
            let ledger = crate::ledger::Ledger::open_read_only(&artifact.path)
                .map_err(|_| StreamError::Invalid)?;
            ledger
                .backup_with_digest(&output, MAX_ARTIFACT)
                .map_err(|_| StreamError::Authentication)?;
            selected.push((artifact.component, output));
            directories.push(directory);
            continue;
        }
        if artifact.format == Some(SelectedFormat::ReleaseSetV1) {
            if artifact.component != Component::ReleaseAssets {
                return Err(StreamError::Invalid);
            }
            crate::semantic_backup::verify_release_set(&artifact.path)?;
            let archive = crate::local_archive::pack_tree(
                &artifact.path,
                scratch,
                crate::local_archive::TreeScope::ReleaseAssets,
            )
            .map_err(|_| StreamError::Invalid)?;
            selected.push((artifact.component, archive.path().to_path_buf()));
            semantic.push(artifact.component);
            staging.push(archive);
            continue;
        }
        if artifact.format == Some(SelectedFormat::ForgeObservationV1) {
            if artifact.component != Component::ForgeMetadata {
                return Err(StreamError::Invalid);
            }
            crate::semantic_backup::verify_forge_snapshot(&artifact.path)?;
            semantic.push(artifact.component);
        }
        let meta = fs::symlink_metadata(&artifact.path).map_err(|_| StreamError::Io)?;
        if !meta.is_file() || meta.file_type().is_symlink() || meta.len() > MAX_ARTIFACT {
            return Err(StreamError::Invalid);
        }
        #[cfg(windows)]
        {
            use std::os::windows::fs::MetadataExt;
            if meta.file_attributes() & 0x400 != 0 {
                return Err(StreamError::Invalid);
            }
        }
        selected.push((artifact.component, artifact.path.clone()));
    }
    let selected: Vec<_> = selected
        .iter()
        .map(|(component, path)| (*component, path.as_path()))
        .collect();
    if semantic.contains(&Component::Lfs) {
        let git_archive = selected
            .iter()
            .find(|(component, _)| *component == Component::GitObjects)
            .ok_or(StreamError::Invalid)?
            .1;
        let lfs_archive = selected
            .iter()
            .find(|(component, _)| *component == Component::Lfs)
            .ok_or(StreamError::Invalid)?
            .1;
        let git_tree = crate::local_archive::rehearse_tree(
            git_archive,
            scratch,
            crate::local_archive::TreeScope::GitCapturePair,
        )
        .map_err(|_| StreamError::Authentication)?;
        let wanted = crate::git_capture::rehearse_bundle_lfs(git, git_tree.path(), scratch)
            .map_err(|_| StreamError::Authentication)?;
        let lfs_tree = crate::local_archive::rehearse_tree(
            lfs_archive,
            scratch,
            crate::local_archive::TreeScope::LfsObjects,
        )
        .map_err(|_| StreamError::Authentication)?;
        crate::lfs_capture::verify_object_set(lfs_tree.path(), &wanted)?;
    }
    let captured = capture_selected_formats(snapshot, destination, &selected, &semantic, save)?;
    journal.mark("captured")?;
    let recovered = rehearse_selected_with_git(snapshot, destination, scratch, git, load)?;
    if captured != recovered {
        return Err(StreamError::Authentication);
    }
    let missing = recovered
        .missing(&snapshot)
        .map_err(|_| StreamError::Invalid)?;
    let declared = recovered.components.len() - missing.len();
    Ok(serde_json::json!({
        "schema_version":1,"completeness":"partial",
        "manifest":recovered,"declared_count":declared,"missing_components":missing,
        "manifest_authenticated":true,"declared_artifacts_rehearsed":true,
        "selected_artifact_digests_rechecked_before_manifest":true,
        "capture_atomic":false,"provider_capture_freshness_verified":false,
        "local_capture_journal":true,"global_capture_lock_verified":false,
        "selected_release_asset_set_verified":recovered.semantic_components.contains(&Component::ReleaseAssets),
        "selected_forge_metadata_structure_verified":recovered.semantic_components.contains(&Component::ForgeMetadata),
        "selected_git_lfs_pointer_set_verified":recovered.semantic_components.contains(&Component::Lfs),
        "provider_provenance_verified":false,
        "release_assets_semantic_coverage_verified":false,
        "forge_metadata_semantic_coverage_verified":false,
        "portable_key_package_created":false,"complete_backup":false,
        "original_forge_identity_restorable":false,"live_restore_performed":false,
        "retention_authorized":false,"remote_mutation":false
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    #[test]
    fn killed_capture_process_leaves_no_verified_manifest() {
        const CHILD_ROOT: &str = "REPOTIDY_TEST_KILLED_CAPTURE_ROOT";
        let snapshot = [29; 32];
        if let Some(root) = std::env::var_os(CHILD_ROOT) {
            let root = std::path::PathBuf::from(root);
            let source = root.join("source");
            let destination = root.join("capture");
            let plan = serde_json::json!({
                "schema_version":1,"artifacts":[{"component":"release_assets","path":source}]
            })
            .to_string();
            let result = capture_rehearsed_report(
                snapshot,
                (&destination, &root, &root),
                plan.as_bytes(),
                |id, _| {
                    if id == &context(&snapshot, "manifest") {
                        fs::write(root.join("ready"), b"manifest not published")
                            .map_err(|_| StreamError::Io)?;
                        std::thread::sleep(std::time::Duration::from_secs(30));
                        return Err(StreamError::Recovery);
                    }
                    Ok(())
                },
                |_| Err(StreamError::Recovery),
            );
            panic!("child was not terminated: {result:?}");
        }

        let root = tempfile::tempdir().unwrap();
        let source = root.path().join("source");
        let prior = root.path().join("prior");
        fs::write(&source, b"fixture data").unwrap();
        fs::write(&prior, b"prior immutable bytes").unwrap();
        let mut child = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "backup_transaction::tests::killed_capture_process_leaves_no_verified_manifest",
                "--nocapture",
            ])
            .env(CHILD_ROOT, root.path())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .unwrap();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(15);
        let ready = loop {
            if root.path().join("ready").is_file() {
                break true;
            }
            if !matches!(child.try_wait(), Ok(None)) || std::time::Instant::now() >= deadline {
                break false;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        };
        let killed = child.kill();
        let status = child.wait().unwrap();
        assert!(
            ready,
            "child never reached the manifest persistence boundary"
        );
        killed.unwrap();
        assert!(!status.success());
        let destination = root.path().join("capture");
        assert!(destination.join("release-assets.sealed").is_file());
        assert!(!destination.join("manifest.sealed").exists());
        let report = capture_journal_report(snapshot, root.path()).unwrap();
        assert_eq!(report["journal_state"], "incomplete_or_interrupted");
        assert_eq!(report["acquisition_claim_exists"], true);
        assert_eq!(report["retry_authorized"], false);
        assert_eq!(report["retention_authorized"], false);
        assert_eq!(fs::read(prior).unwrap(), b"prior immutable bytes");
        assert_eq!(fs::read(source).unwrap(), b"fixture data");
        // Abrupt termination can leave private temporary files. Never infer
        // successful recovery or automatic cleanup from journal markers.
    }

    // Only explicitly invoked in a disposable CI native-store fixture. Random
    // IDs isolate synthetic native credentials from all actual backup keys.
    #[cfg(any(target_os = "linux", target_os = "windows", target_os = "macos"))]
    #[test]
    #[ignore = "requires isolated native credential fixture"]
    fn native_key_interruption_preserves_prior_capture_and_refuses_retry() {
        use crate::credentials::{CredentialError, NativeStore};
        use ring::rand::{SecureRandom, SystemRandom};
        use std::time::{Duration, Instant};

        assert_eq!(std::env::var("GITHUB_ACTIONS").as_deref(), Ok("true"));
        assert_eq!(
            std::env::var("REPOTIDY_NATIVE_KEY_FIXTURE").as_deref(),
            Ok("1")
        );
        const CHILD: &str = "REPOTIDY_NATIVE_KEY_CHILD";
        let store = NativeStore::open().expect("isolated native credential store");
        if let Some(path) = std::env::var_os(CHILD) {
            let root = std::path::PathBuf::from(path);
            let snapshot: [u8; 32] = fs::read(root.join("snapshot")).unwrap().try_into().unwrap();
            let source = root.join("source");
            let destination = root.join("interrupted");
            let plan = serde_json::json!({
                "schema_version":1,"artifacts":[{"component":"release_assets","path":source}]
            })
            .to_string();
            let result = capture_rehearsed_report(
                snapshot,
                (&destination, &root, &root),
                plan.as_bytes(),
                |id, key| {
                    store
                        .save_recovery_key(id, key)
                        .map_err(|_| StreamError::Recovery)?;
                    if id == &context(&snapshot, "manifest") {
                        fs::write(root.join("ready"), b"native key persisted")
                            .map_err(|_| StreamError::Io)?;
                        std::thread::sleep(Duration::from_secs(90));
                        return Err(StreamError::Recovery);
                    }
                    Ok(())
                },
                |id| {
                    store
                        .load_recovery_key(id)
                        .map_err(|_| StreamError::Recovery)
                },
            );
            panic!("fixture child not killed: {result:?}");
        }

        struct Cleanup<'a> {
            store: &'a NativeStore,
            ids: Vec<[u8; 32]>,
        }
        impl Drop for Cleanup<'_> {
            fn drop(&mut self) {
                for id in &self.ids {
                    let _ = self.store.remove_recovery_key(id);
                }
            }
        }
        let root = tempfile::tempdir().unwrap();
        crate::private_root::private_fixture(root.path());
        let root_path = fs::canonicalize(root.path()).unwrap();
        let mut prior = [0; 32];
        let mut snapshot = [0; 32];
        SystemRandom::new().fill(&mut prior).unwrap();
        SystemRandom::new().fill(&mut snapshot).unwrap();
        let ids: Vec<_> = [prior, snapshot]
            .iter()
            .flat_map(|id| [context(id, "release-assets"), context(id, "manifest")])
            .collect();
        for id in &ids {
            assert!(matches!(
                store.load_recovery_key(id),
                Err(CredentialError::Missing)
            ));
        }
        let _cleanup = Cleanup { store: &store, ids };
        let source = root_path.join("source");
        let prior_path = root_path.join("prior");
        fs::write(&source, b"native fixture").unwrap();
        fs::write(root_path.join("snapshot"), snapshot).unwrap();
        capture_selected(
            prior,
            &prior_path,
            &[(Component::ReleaseAssets, &source)],
            |id, key| {
                store
                    .save_recovery_key(id, key)
                    .map_err(|_| StreamError::Recovery)
            },
        )
        .unwrap();
        let load = |id: &[u8; 32]| {
            store
                .load_recovery_key(id)
                .map_err(|_| StreamError::Recovery)
        };
        let before = rehearse_selected(prior, &prior_path, &root_path, load).unwrap();
        let mut child = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "backup_transaction::tests::native_key_interruption_preserves_prior_capture_and_refuses_retry",
                "--ignored",
                "--nocapture",
            ])
            .env(CHILD, &root_path)
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .unwrap();
        let deadline = Instant::now() + Duration::from_secs(60);
        let ready = loop {
            if root_path.join("ready").is_file() {
                break true;
            }
            if !matches!(child.try_wait(), Ok(None)) || Instant::now() >= deadline {
                break false;
            }
            std::thread::sleep(Duration::from_millis(20));
        };
        let killed = child.kill();
        let status = child.wait().unwrap();
        assert!(ready, "native persistence boundary not reached");
        killed.unwrap();
        assert!(!status.success());
        let interrupted = root_path.join("interrupted");
        assert!(interrupted.join("release-assets.sealed").is_file());
        assert!(!interrupted.join("manifest.sealed").exists());
        let orphan = context(&snapshot, "manifest");
        let persisted = store.load_recovery_key(&orphan).unwrap();
        assert_eq!(
            store.save_recovery_key(&orphan, &[17; 32]),
            Err(CredentialError::Exists)
        );
        assert_eq!(&*store.load_recovery_key(&orphan).unwrap(), &*persisted);
        let journal = capture_journal_report(snapshot, &root_path).unwrap();
        assert_eq!(journal["retry_authorized"], false);
        assert_eq!(journal["retention_authorized"], false);
        assert!(rehearse_selected(snapshot, &interrupted, &root_path, load).is_err());
        assert_eq!(
            rehearse_selected(prior, &prior_path, &root_path, load).unwrap(),
            before
        );
        // Clean only the four unique fixture key IDs, never a production slot.
        for id in &_cleanup.ids {
            store.remove_recovery_key(id).unwrap();
            assert!(matches!(
                store.load_recovery_key(id),
                Err(CredentialError::Missing)
            ));
        }
    }

    #[test]
    fn acquisition_claim_serializes_contenders_and_never_authorizes_retry() {
        let root = tempfile::tempdir().unwrap();
        let snapshot = [35; 32];
        let claim = CaptureClaim::begin(snapshot, root.path()).unwrap();
        let report = capture_journal_report(snapshot, root.path()).unwrap();
        assert_eq!(report["journal_state"], "incomplete_or_interrupted");
        assert_eq!(report["acquisition_claim_exists"], true);
        assert_eq!(report["retry_authorized"], false);
        std::thread::scope(|scope| {
            for _ in 0..8 {
                let path = root.path();
                scope.spawn(move || {
                    assert!(matches!(
                        CaptureClaim::begin(snapshot, path),
                        Err(StreamError::Exists)
                    ));
                });
            }
        });
        let other = CaptureClaim::begin([36; 32], root.path()).unwrap();
        drop(other);
        drop(claim);
        let report = capture_journal_report(snapshot, root.path()).unwrap();
        assert_eq!(report["journal_state"], "no_markers_observed");
        assert_eq!(report["acquisition_claim_exists"], false);
        assert_eq!(report["retry_authorized"], false);
        assert!(CaptureClaim::begin(snapshot, root.path()).is_ok());
    }

    #[test]
    fn journal_inspection_never_promotes_markers_to_authority() {
        let root = tempfile::tempdir().unwrap();
        let snapshot = [8; 32];
        let report = |root: &Path| capture_journal_report(snapshot, root).unwrap();
        assert_eq!(report(root.path())["journal_state"], "no_markers_observed");
        let journal = CaptureJournal::begin(snapshot, root.path()).unwrap();
        assert_eq!(
            report(root.path())["journal_state"],
            "incomplete_or_interrupted"
        );
        journal.mark("captured").unwrap();
        journal.mark("verified").unwrap();
        let result = report(root.path());
        assert_eq!(result["journal_state"], "verified_marker_observed");
        assert_eq!(result["journal_authenticated"], false);
        assert_eq!(result["retention_authorized"], false);
        journal.mark("failed").unwrap();
        assert_eq!(
            report(root.path())["journal_state"],
            "inconsistent_or_unknown"
        );
        fs::write(journal.directory.join("staged"), b"tampered").unwrap();
        assert!(capture_journal_report(snapshot, root.path()).is_err());
    }

    #[test]
    fn destination_preflight_refuses_existing_or_missing_parent() {
        let root = tempfile::tempdir().unwrap();
        let existing = root.path().join("existing");
        fs::write(&existing, b"preserve").unwrap();
        assert_eq!(vacant_destination(&existing), Err(StreamError::Invalid));
        assert_eq!(
            vacant_destination(&root.path().join("missing").join("capture")),
            Err(StreamError::Io)
        );
        let vacant = root.path().join("vacant");
        assert!(vacant_destination(&vacant).is_ok());
        assert!(!vacant.exists());
        assert_eq!(fs::read(existing).unwrap(), b"preserve");
    }

    #[test]
    fn capture_refuses_destination_or_scratch_inside_source_before_writes() {
        let root = tempfile::tempdir().unwrap();
        let source = root.path().join("source");
        fs::create_dir(&source).unwrap();
        let nested = source.join("scratch");
        fs::create_dir(&nested).unwrap();
        let data = source.join("data");
        fs::write(&data, b"unchanged").unwrap();
        let plan = serde_json::json!({"schema_version":1,"artifacts":[
            {"component":"working_tree","path":source,"format":"working_tree"}
        ]})
        .to_string();
        let inside = source.join("capture");
        let outside = root.path().join("capture");
        let snapshot = [24; 32];
        for (destination, scratch) in [
            (inside.as_path(), root.path()),
            (outside.as_path(), nested.as_path()),
        ] {
            assert_eq!(
                capture_rehearsed_report(
                    snapshot,
                    (destination, scratch, root.path()),
                    plan.as_bytes(),
                    |_, _| panic!("must not persist keys"),
                    |_| panic!("must not load keys"),
                ),
                Err(StreamError::Invalid)
            );
            assert!(!destination.exists());
            assert_eq!(
                capture_journal_report(snapshot, scratch).unwrap()["journal_state"],
                "no_markers_observed"
            );
        }
        assert_eq!(fs::read(data).unwrap(), b"unchanged");
        assert_eq!(fs::read_dir(&source).unwrap().count(), 2);
        assert_eq!(fs::read_dir(&nested).unwrap().count(), 0);
    }

    #[test]
    fn journal_claim_refuses_same_snapshot_and_records_failed_capture() {
        let root = tempfile::tempdir().unwrap();
        let source = root.path().join("asset");
        fs::write(&source, b"asset").unwrap();
        let plan = serde_json::json!({
            "schema_version":1,"artifacts":[{"component":"release_assets","path":source}]
        });
        let snapshot = [6; 32];
        let dest = root.path().join("capture");
        let paths = (dest.as_path(), root.path(), root.path());
        let load = |_: &[u8; 32]| Err(StreamError::Recovery);
        assert!(capture_rehearsed_report(
            snapshot,
            paths,
            plan.to_string().as_bytes(),
            |_, _| Err(StreamError::Recovery),
            load,
        )
        .is_err());
        let journal = root
            .path()
            .join(format!("repotidy-capture-{}", "06".repeat(32)));
        assert!(journal.join("staged").is_file());
        assert!(journal.join("failed").is_file());
        assert!(!journal.join("verified").exists());
        assert!(!dest.join("manifest.sealed").exists());
        assert!(capture_rehearsed_report(
            snapshot,
            (&root.path().join("other"), root.path(), root.path()),
            plan.to_string().as_bytes(),
            |_, _| panic!("duplicate claim"),
            load,
        )
        .is_err());
    }

    #[test]
    fn acquired_worktree_and_ledger_rehearse_without_sources() {
        let root = tempfile::tempdir().unwrap();
        let repo = root.path().join("repo");
        fs::create_dir(&repo).unwrap();
        fs::create_dir(repo.join(".git")).unwrap();
        fs::write(repo.join("untracked"), b"fixture").unwrap();
        let db = root.path().join("source.db");
        crate::ledger::Ledger::in_memory()
            .unwrap()
            .backup(&db)
            .unwrap();
        let plan = serde_json::json!({"schema_version":1,"artifacts":[
            {"component":"working_tree","path":repo,"format":"working_tree"},
            {"component":"ledger","path":db,"format":"ledger_online"}
        ]});
        let capture = root.path().join("capture");
        let keys = std::cell::RefCell::new(BTreeMap::new());
        let save = |id: &[u8; 32], key: &[u8; 32]| {
            keys.borrow_mut().insert(*id, Zeroizing::new(*key));
            Ok(())
        };
        let load = |id: &[u8; 32]| {
            keys.borrow()
                .get(id)
                .map(|key| Zeroizing::new(**key))
                .ok_or(StreamError::Recovery)
        };
        let snapshot = [7; 32];
        let report = capture_rehearsed_report(
            snapshot,
            (&capture, root.path(), root.path()),
            plan.to_string().as_bytes(),
            save,
            load,
        )
        .unwrap();
        assert_eq!(report["declared_count"], 2);
        assert_eq!(report["retention_authorized"], false);
        let journal = root
            .path()
            .join(format!("repotidy-capture-{}", "07".repeat(32)));
        assert!(journal.join("captured").is_file());
        assert!(journal.join("verified").is_file());
        fs::remove_dir_all(repo).unwrap();
        fs::remove_file(db).unwrap();
        assert_eq!(
            rehearse_selected(snapshot, &capture, root.path(), load)
                .unwrap()
                .missing(&snapshot)
                .unwrap()
                .len(),
            6
        );
    }

    #[test]
    fn semantic_release_capture_rehearses_selected_files_after_source_loss() {
        let root = tempfile::tempdir().unwrap();
        let source = root.path().join("release");
        fs::create_dir(&source).unwrap();
        let file = source.join("asset-9.bin");
        fs::write(&file, b"asset").unwrap();
        let digest = hash_artifact(&file, MAX_ARTIFACT).unwrap();
        let metadata = serde_json::json!({
            "schema_version":1,"repository_id":42,"release_id":7,"tag_name":"v1",
            "assets":[{"id":9,"name":"fixture.zip","size":digest.bytes,
            "digest":format!("sha256:{}",digest.sha256),"state":"uploaded"}]
        });
        fs::write(source.join("release-set.json"), metadata.to_string()).unwrap();
        let config = serde_json::json!({
            "schema_version":1,"artifacts":[{
                "component":"release_assets","path":source,"format":"release_set_v1"
            }]
        });
        let capture = root.path().join("capture");
        let keys = std::cell::RefCell::new(BTreeMap::new());
        let save = |id: &[u8; 32], key: &[u8; 32]| {
            keys.borrow_mut().insert(*id, Zeroizing::new(*key));
            Ok(())
        };
        let load = |id: &[u8; 32]| {
            keys.borrow()
                .get(id)
                .map(|key| Zeroizing::new(**key))
                .ok_or(StreamError::Recovery)
        };
        let report = capture_rehearsed_report(
            [8; 32],
            (&capture, root.path(), root.path()),
            config.to_string().as_bytes(),
            save,
            load,
        )
        .unwrap();
        assert_eq!(report["selected_release_asset_set_verified"], true);
        assert_eq!(report["provider_provenance_verified"], false);
        assert_eq!(report["complete_backup"], false);
        fs::remove_dir_all(source).unwrap();
        let manifest = rehearse_selected([8; 32], &capture, root.path(), load).unwrap();
        assert_eq!(manifest.version, 2);
        assert_eq!(manifest.semantic_components, vec![Component::ReleaseAssets]);
    }

    #[test]
    fn selected_capture_report_checks_rehearsal_and_refuses_existing_destination() {
        let root = tempfile::tempdir().unwrap();
        let source = root.path().join("asset");
        let dest = root.path().join("capture");
        fs::write(&source, b"fixture bytes").unwrap();
        let config = serde_json::json!({
            "schema_version":1,"artifacts":[{"component":"release_assets","path":source}]
        });
        let keys = std::cell::RefCell::new(BTreeMap::new());
        let save = |id: &[u8; 32], key: &[u8; 32]| {
            if keys
                .borrow_mut()
                .insert(*id, Zeroizing::new(*key))
                .is_some()
            {
                return Err(StreamError::Recovery);
            }
            Ok(())
        };
        let load = |id: &[u8; 32]| {
            keys.borrow()
                .get(id)
                .map(|key| Zeroizing::new(**key))
                .ok_or(StreamError::Recovery)
        };
        let bytes = config.to_string();
        let paths = (dest.as_path(), root.path(), root.path());
        let result =
            capture_rehearsed_report([5; 32], paths, bytes.as_bytes(), save, load).unwrap();
        assert_eq!(result["declared_count"], 1);
        assert_eq!(result["missing_components"].as_array().unwrap().len(), 7);
        assert_eq!(result["retention_authorized"], false);
        assert_eq!(result["declared_artifacts_rehearsed"], true);
        assert_eq!(fs::read(source).unwrap(), b"fixture bytes");
        assert!(capture_rehearsed_report([5; 32], paths, bytes.as_bytes(), save, load).is_err());
    }

    #[test]
    fn changed_earlier_component_refuses_manifest_publication() {
        let root = tempfile::tempdir().unwrap();
        let first = root.path().join("first");
        let second = root.path().join("second");
        let dest = root.path().join("capture");
        fs::write(&first, b"original").unwrap();
        fs::write(&second, b"second").unwrap();
        let snapshot = [47; 32];
        let selected = [
            (Component::WorkingTree, first.as_path()),
            (Component::ReleaseAssets, second.as_path()),
        ];
        let result = capture_selected(snapshot, &dest, &selected, |id, _| {
            if id == &context(&snapshot, "release-assets") {
                fs::write(&first, b"modified").map_err(|_| StreamError::Io)?;
            }
            Ok(())
        });
        assert!(matches!(result, Err(StreamError::Authentication)));
        assert!(!dest.join("manifest.sealed").exists());
        assert_eq!(fs::read(&first).unwrap(), b"modified");
        assert_eq!(fs::read(&second).unwrap(), b"second");
    }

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
    fn empty_capture_claim_is_interrupted_not_absent() {
        let root = tempfile::tempdir().unwrap();
        let snapshot = [24; 32];
        let absent = capture_journal_report(snapshot, root.path()).unwrap();
        assert_eq!(absent["journal_state"], "no_markers_observed");
        assert_eq!(absent["journal_exists"], false);
        let claim = root
            .path()
            .join(format!("repotidy-capture-{}", "18".repeat(32)));
        private_directory(&claim).unwrap();
        let interrupted = capture_journal_report(snapshot, root.path()).unwrap();
        assert_eq!(interrupted["journal_state"], "incomplete_or_interrupted");
        assert_eq!(interrupted["journal_exists"], true);
        assert_eq!(interrupted["retry_authorized"], false);
        assert_eq!(interrupted["retention_authorized"], false);
        assert!(CaptureJournal::begin(snapshot, root.path()).is_err());
        assert_eq!(fs::read_dir(claim).unwrap().count(), 0);
    }

    #[test]
    fn recovery_faults_preserve_prior_snapshot_and_never_mark_failed_verified() {
        let root = tempfile::tempdir().unwrap();
        let source = root.path().join("asset");
        fs::write(&source, b"private fixture").unwrap();
        let plan = serde_json::json!({
            "schema_version":1,"artifacts":[{"component":"release_assets","path":source}]
        });
        let bytes = plan.to_string();
        let prior = root.path().join("prior");
        let keys = std::cell::RefCell::new(BTreeMap::new());
        let save = |id: &[u8; 32], key: &[u8; 32]| {
            keys.borrow_mut().insert(*id, Zeroizing::new(*key));
            Ok(())
        };
        let load = |id: &[u8; 32]| {
            keys.borrow()
                .get(id)
                .map(|key| Zeroizing::new(**key))
                .ok_or(StreamError::Recovery)
        };
        let scratch = root.path();
        capture_rehearsed_report(
            [21; 32],
            (&prior, scratch, scratch),
            bytes.as_bytes(),
            save,
            load,
        )
        .unwrap();
        let original_manifest = fs::read(prior.join("manifest.sealed")).unwrap();
        let original_asset = fs::read(prior.join("release-assets.sealed")).unwrap();

        // Fail specifically at manifest key persistence, after the asset sealed.
        let failed = root.path().join("failed");
        let snapshot = [22; 32];
        let manifest_id = context(&snapshot, "manifest");
        assert!(capture_rehearsed_report(
            snapshot,
            (&failed, scratch, scratch),
            bytes.as_bytes(),
            |id, key| {
                if id == &manifest_id {
                    return Err(StreamError::Recovery);
                }
                save(id, key)
            },
            load,
        )
        .is_err());
        assert!(failed.join("release-assets.sealed").is_file());
        assert!(!failed.join("manifest.sealed").exists());
        let report = capture_journal_report(snapshot, scratch).unwrap();
        assert_eq!(report["retention_authorized"], false);
        let journal = scratch.join(format!("repotidy-capture-{}", "16".repeat(32)));
        assert!(journal.join("failed").is_file());
        assert!(!journal.join("verified").exists());

        // Wrong manifest key on independent rehearsal is not verification.
        let failed = root.path().join("bad-key");
        let snapshot = [23; 32];
        assert!(capture_rehearsed_report(
            snapshot,
            (&failed, scratch, scratch),
            bytes.as_bytes(),
            save,
            |id| {
                let mut key = load(id)?;
                if id == &context(&snapshot, "manifest") {
                    key[0] ^= 1;
                }
                Ok(key)
            },
        )
        .is_err());
        let journal = scratch.join(format!("repotidy-capture-{}", "17".repeat(32)));
        assert!(journal.join("failed").is_file());
        assert!(!journal.join("verified").exists());

        assert_eq!(
            fs::read(prior.join("manifest.sealed")).unwrap(),
            original_manifest
        );
        assert_eq!(
            fs::read(prior.join("release-assets.sealed")).unwrap(),
            original_asset
        );
        assert!(rehearse_selected([21; 32], &prior, scratch, load).is_ok());
        assert_eq!(fs::read(source).unwrap(), b"private fixture");

        // An authenticated manifest without any declared artifacts cannot
        // produce a successful rehearsal, even with exact directory contents.
        let empty_capture = root.path().join("manifest-only");
        private_directory(&empty_capture).unwrap();
        let snapshot = [25; 32];
        let empty_manifest = BackupManifest::new(snapshot);
        let bytes = serde_json::to_vec(&empty_manifest).unwrap();
        assert_eq!(
            BackupManifest::parse(&bytes, &snapshot).unwrap(),
            empty_manifest
        );
        let input = root.path().join("empty-manifest.json");
        fs::write(&input, &bytes).unwrap();
        let id = context(&snapshot, "manifest");
        let sealed = empty_capture.join("manifest.sealed");
        seal_file(&input, &sealed, Purpose::Manifest, &id, |key| {
            save(&id, key)
        })
        .unwrap();
        let original = fs::read(&sealed).unwrap();
        assert_eq!(
            rehearse_selected(snapshot, &empty_capture, scratch, load),
            Err(StreamError::Invalid)
        );
        assert_eq!(fs::read(&sealed).unwrap(), original);
        assert_eq!(fs::read_dir(&empty_capture).unwrap().count(), 1);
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
