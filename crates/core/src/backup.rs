//! Independent Git backup evidence verification. The Git bundle is only one
//! component; a valid bundle never proves local files, LFS or forge metadata.

use ring::digest::{Context, SHA256};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs::File;
use std::io::Read;
use std::path::Path;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BackupError {
    Io,
    InvalidRef,
    DuplicateRef,
    RefMismatch,
    InvalidDigest,
    DigestMismatch,
    Incomplete,
    Oversized,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ArtifactDigest {
    pub bytes: u64,
    pub sha256: String,
}

// Check the opened handle against the original observation. This does not
// pin ancestors or guarantee that a concurrently written file is stable.
fn check_artifact_handle(file: &File, expected: &std::fs::Metadata) -> Result<(), BackupError> {
    let actual = file.metadata().map_err(|_| BackupError::Io)?;
    if !expected.is_file() || !actual.is_file() || actual.len() != expected.len() {
        return Err(BackupError::DigestMismatch);
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if actual.dev() != expected.dev()
            || actual.ino() != expected.ino()
            || actual.mtime() != expected.mtime()
            || actual.mtime_nsec() != expected.mtime_nsec()
            || actual.ctime() != expected.ctime()
            || actual.ctime_nsec() != expected.ctime_nsec()
        {
            return Err(BackupError::DigestMismatch);
        }
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if actual.file_attributes() & 0x400 != 0
            || expected.file_attributes() & 0x400 != 0
            || actual.last_write_time() != expected.last_write_time()
        {
            return Err(BackupError::DigestMismatch);
        }
    }
    Ok(())
}

/// Hash a regular file via streaming reads with an explicit size budget.
/// Caller must choose a private staging directory; concurrent replacement is
/// not prevented by this function.
pub fn hash_artifact(path: &Path, max_bytes: u64) -> Result<ArtifactDigest, BackupError> {
    let meta = std::fs::symlink_metadata(path).map_err(|_| BackupError::Io)?;
    if !meta.is_file() || meta.file_type().is_symlink() {
        return Err(BackupError::Io);
    }
    if meta.len() > max_bytes {
        return Err(BackupError::Oversized);
    }
    let mut file = File::open(path).map_err(|_| BackupError::Io)?;
    check_artifact_handle(&file, &meta)?;
    let mut ctx = Context::new(&SHA256);
    let mut buffer = zeroize::Zeroizing::new(vec![0u8; 64 * 1024]);
    let mut bytes = 0u64;
    loop {
        let n = file.read(&mut buffer[..]).map_err(|_| BackupError::Io)?;
        if n == 0 {
            break;
        }
        bytes = bytes.checked_add(n as u64).ok_or(BackupError::Oversized)?;
        if bytes > max_bytes {
            return Err(BackupError::Oversized);
        }
        ctx.update(&buffer[..n]);
    }
    check_artifact_handle(&file, &meta)?;
    if bytes != meta.len() {
        return Err(BackupError::DigestMismatch);
    }
    let sha256 = ctx
        .finish()
        .as_ref()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<String>();
    Ok(ArtifactDigest { bytes, sha256 })
}

pub fn verify_artifact(
    path: &Path,
    expected: &ArtifactDigest,
    max_bytes: u64,
) -> Result<(), BackupError> {
    if expected.sha256.len() != 64
        || !expected
            .sha256
            .bytes()
            .all(|b| b.is_ascii_digit() || matches!(b, b'a'..=b'f'))
    {
        return Err(BackupError::InvalidDigest);
    }
    if &hash_artifact(path, max_bytes)? != expected {
        return Err(BackupError::DigestMismatch);
    }
    Ok(())
}

/// Parse exact for-each-ref --format='%(refname) %(objectname)' output.
/// Preserve every ref (not merely branches) and reject duplicates or invalid OIDs.
pub fn parse_refs(bytes: &[u8]) -> Result<BTreeMap<Vec<u8>, String>, BackupError> {
    if bytes.len() > 16 * 1024 * 1024 {
        return Err(BackupError::Oversized);
    }
    if bytes.is_empty() || !bytes.ends_with(b"\n") {
        return Err(BackupError::Incomplete);
    }
    let mut result = BTreeMap::new();
    let mut oid_width = None;
    for line in bytes[..bytes.len() - 1].split(|b| *b == b'\n') {
        let line = line.strip_suffix(b"\r").unwrap_or(line);
        let mut fields = line.split(|b| *b == b' ');
        let name = fields.next().ok_or(BackupError::InvalidRef)?;
        let oid = fields.next().ok_or(BackupError::InvalidRef)?;
        if fields.next().is_some()
            || !name.starts_with(b"refs/")
            || name.len() <= 5
            || name.ends_with(b"/")
            || name.ends_with(b".")
            || name
                .windows(2)
                .any(|w| w == b".." || w == b"//" || w == b"@{")
            || name
                .iter()
                .any(|b| *b <= 32 || *b == 127 || b"~^:?*[\\".contains(b))
            || name
                .split(|b| *b == b'/')
                .any(|p| p.is_empty() || p.starts_with(b".") || p.ends_with(b".lock"))
            || !matches!(oid.len(), 40 | 64)
            || oid.iter().all(|&b| b == b'0')
            || oid_width.is_some_and(|width| width != oid.len())
            || !oid
                .iter()
                .all(|b| b.is_ascii_digit() || matches!(b, b'a'..=b'f'))
        {
            return Err(BackupError::InvalidRef);
        }
        oid_width = Some(oid.len());
        let oid = String::from_utf8(oid.to_vec()).map_err(|_| BackupError::InvalidRef)?;
        if result.insert(name.to_vec(), oid).is_some() {
            return Err(BackupError::DuplicateRef);
        }
    }
    Ok(result)
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BundleEvidence {
    pub artifact: ArtifactDigest,
    pub exact_refs: usize,
    pub git_objects_verified: bool,
    pub local_files_verified: bool,
    pub lfs_verified: bool,
    pub forge_metadata_verified: bool,
    pub complete_backup: bool,
}

/// Compare source-before, source-after and independently restored refs and
/// require successful bundle verification/fsck. Exit evidence is provided by
/// the caller; this function does not invoke Git or attest process provenance.
pub fn verify_bundle_evidence(
    artifact: &Path,
    expected: &ArtifactDigest,
    max_bytes: u64,
    source_before: &[u8],
    source_after: &[u8],
    restored: &[u8],
    git_checks: [bool; 2],
) -> Result<BundleEvidence, BackupError> {
    if git_checks != [true, true] {
        return Err(BackupError::Incomplete);
    }
    if expected.bytes == 0 {
        return Err(BackupError::InvalidDigest);
    }
    verify_artifact(artifact, expected, max_bytes)?;
    let before = parse_refs(source_before)?;
    if before != parse_refs(source_after)? || before != parse_refs(restored)? {
        return Err(BackupError::RefMismatch);
    }
    Ok(BundleEvidence {
        artifact: expected.clone(),
        exact_refs: before.len(),
        git_objects_verified: true,
        local_files_verified: false,
        lfs_verified: false,
        forge_metadata_verified: false,
        complete_backup: false,
    })
}

/// Persistable, bounded evidence of one verified capture. This is not signed,
/// an authorization, or proof of a complete repository backup.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CaptureManifest {
    pub schema_version: u32,
    pub evidence: BundleEvidence,
    pub refs: Vec<ManifestRef>,
    pub head_oid: String,
    pub head_ref_hex: String,
}
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManifestRef {
    pub name_hex: String,
    pub oid: String,
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}
fn unhex(value: &str) -> Result<Vec<u8>, BackupError> {
    if !value.len().is_multiple_of(2) || value.len() > 8192 {
        return Err(BackupError::InvalidRef);
    }
    value
        .as_bytes()
        .chunks_exact(2)
        .map(|pair| {
            let nibble = |b: u8| match b {
                b'0'..=b'9' => Ok(b - b'0'),
                b'a'..=b'f' => Ok(b - b'a' + 10),
                _ => Err(BackupError::InvalidRef),
            };
            Ok(nibble(pair[0])? * 16 + nibble(pair[1])?)
        })
        .collect()
}

impl CaptureManifest {
    pub fn new(
        evidence: BundleEvidence,
        refs: &[u8],
        head_ref: &[u8],
        head_oid: &str,
    ) -> Result<Self, BackupError> {
        let refs = parse_refs(refs)?;
        if refs.len() != evidence.exact_refs
            || refs.get(head_ref).map(String::as_str) != Some(head_oid)
        {
            return Err(BackupError::RefMismatch);
        }
        if !head_ref.starts_with(b"refs/heads/") {
            return Err(BackupError::InvalidRef);
        }
        let manifest = Self {
            schema_version: 1,
            evidence,
            refs: refs
                .into_iter()
                .map(|(name, oid)| ManifestRef {
                    name_hex: hex(&name),
                    oid,
                })
                .collect(),
            head_oid: head_oid.into(),
            head_ref_hex: hex(head_ref),
        };
        manifest.validate()?;
        Ok(manifest)
    }

    fn validate(&self) -> Result<(), BackupError> {
        let artifact = &self.evidence.artifact;
        if artifact.bytes == 0
            || artifact.sha256.len() != 64
            || !artifact
                .sha256
                .bytes()
                .all(|b| b.is_ascii_digit() || matches!(b, b'a'..=b'f'))
        {
            return Err(BackupError::InvalidDigest);
        }
        if self.schema_version != 1
            || !self.evidence.git_objects_verified
            || self.evidence.complete_backup
            || self.evidence.local_files_verified
            || self.evidence.lfs_verified
            || self.evidence.forge_metadata_verified
            || self.refs.is_empty()
            || self.refs.len() > 100000
            || self.refs.len() != self.evidence.exact_refs
        {
            return Err(BackupError::Incomplete);
        }
        let mut raw = Vec::new();
        for row in &self.refs {
            let name = unhex(&row.name_hex)?;
            if name.iter().any(|b| *b == b'\n' || *b == b'\r') {
                return Err(BackupError::InvalidRef);
            }
            raw.extend(name);
            raw.push(b' ');
            if !matches!(row.oid.len(), 40 | 64)
                || !row
                    .oid
                    .bytes()
                    .all(|b| b.is_ascii_digit() || matches!(b, b'a'..=b'f'))
            {
                return Err(BackupError::InvalidRef);
            }
            raw.extend(row.oid.as_bytes());
            raw.push(b'\n');
            if raw.len() > 16 * 1024 * 1024 {
                return Err(BackupError::Oversized);
            }
        }
        let refs = parse_refs(&raw)?;
        let head = unhex(&self.head_ref_hex)?;
        if !head.starts_with(b"refs/heads/")
            || refs.get(&head).map(String::as_str) != Some(self.head_oid.as_str())
        {
            return Err(BackupError::RefMismatch);
        }
        Ok(())
    }

    /// Compare independently restored refs and HEAD against the stored manifest.
    /// This checks identity, not authenticity of an unsigned manifest.
    pub fn verify_restored(
        &self,
        refs: &[u8],
        head_ref: &[u8],
        head_oid: &str,
    ) -> Result<(), BackupError> {
        self.validate()?;
        let restored = parse_refs(refs)?;
        if restored.len() != self.refs.len()
            || self.head_ref_hex != hex(head_ref)
            || self.head_oid != head_oid
        {
            return Err(BackupError::RefMismatch);
        }
        for row in &self.refs {
            if restored.get(&unhex(&row.name_hex)?) != Some(&row.oid) {
                return Err(BackupError::RefMismatch);
            }
        }
        Ok(())
    }

    /// Revalidate bytes and manifest structure only. Independent restore must
    /// still be executed to establish object/ref completeness at a later time.
    pub fn verify_file(&self, bundle: &Path, max_bytes: u64) -> Result<(), BackupError> {
        self.validate()?;
        verify_artifact(bundle, &self.evidence.artifact, max_bytes)
    }

    pub fn read(path: &Path) -> Result<Self, BackupError> {
        let meta = std::fs::symlink_metadata(path).map_err(|_| BackupError::Io)?;
        if !meta.is_file() || meta.file_type().is_symlink() || meta.len() > 32 * 1024 * 1024 {
            return Err(BackupError::Oversized);
        }
        let mut bytes = Vec::new();
        let mut file = File::open(path).map_err(|_| BackupError::Io)?;
        check_artifact_handle(&file, &meta)?;
        file.by_ref()
            .take(32 * 1024 * 1024 + 1)
            .read_to_end(&mut bytes)
            .map_err(|_| BackupError::Io)?;
        if bytes.len() > 32 * 1024 * 1024 {
            return Err(BackupError::Oversized);
        }
        check_artifact_handle(&file, &meta)?;
        if bytes.len() as u64 != meta.len() {
            return Err(BackupError::DigestMismatch);
        }
        let manifest: Self = serde_json::from_slice(&bytes).map_err(|_| BackupError::Incomplete)?;
        manifest.validate()?;
        Ok(manifest)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn known_sha256_and_tamper_refusal() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("artifact");
        std::fs::write(&path, b"abc").unwrap();
        let digest = hash_artifact(&path, 3).unwrap();
        assert_eq!(
            digest.sha256,
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(hash_artifact(&path, 2), Err(BackupError::Oversized));
        std::fs::write(&path, b"abd").unwrap();
        assert_eq!(
            verify_artifact(&path, &digest, 3),
            Err(BackupError::DigestMismatch)
        );
    }
    #[test]
    fn artifact_handle_refuses_size_and_unix_identity_drift() {
        let root = tempfile::tempdir().unwrap();
        let source = root.path().join("source");
        let other = root.path().join("other");
        std::fs::write(&source, b"abc").unwrap();
        std::fs::write(&other, b"def").unwrap();
        let meta = std::fs::symlink_metadata(&source).unwrap();
        let file = File::open(&source).unwrap();
        assert_eq!(check_artifact_handle(&file, &meta), Ok(()));
        #[cfg(unix)]
        assert_eq!(
            check_artifact_handle(&File::open(&other).unwrap(), &meta),
            Err(BackupError::DigestMismatch)
        );
        std::fs::write(&source, b"longer").unwrap();
        assert_eq!(
            check_artifact_handle(&file, &meta),
            Err(BackupError::DigestMismatch)
        );
        assert_eq!(hash_artifact(&source, 6).unwrap().bytes, 6);
    }

    #[test]
    fn ref_parser_refuses_duplicates_and_truncation() {
        let row = format!("refs/heads/main {}\n", "a".repeat(40));
        assert_eq!(parse_refs(row.as_bytes()).unwrap().len(), 1);
        assert_eq!(
            parse_refs(format!("{row}{row}").as_bytes()),
            Err(BackupError::DuplicateRef)
        );
        assert_eq!(
            parse_refs(&row.as_bytes()[..row.len() - 1]),
            Err(BackupError::Incomplete)
        );
    }
    #[test]
    fn ref_parser_refuses_invalid_names_zero_and_mixed_object_formats() {
        for name in [
            "refs/heads/trailing.",
            "refs/heads/.hidden",
            "refs/heads/a.lock",
        ] {
            let row = format!("{name} {}\n", "a".repeat(40));
            assert_eq!(parse_refs(row.as_bytes()), Err(BackupError::InvalidRef));
        }
        for width in [40, 64] {
            let zero = format!("refs/heads/main {}\n", "0".repeat(width));
            assert_eq!(parse_refs(zero.as_bytes()), Err(BackupError::InvalidRef));
            let good = format!(
                "refs/heads/main {}\nrefs/tags/v1 {}\n",
                "a".repeat(width),
                "b".repeat(width)
            );
            assert_eq!(parse_refs(good.as_bytes()).unwrap().len(), 2);
        }
        let mixed = format!(
            "refs/heads/main {}\nrefs/tags/v1 {}\n",
            "a".repeat(40),
            "b".repeat(64)
        );
        assert_eq!(parse_refs(mixed.as_bytes()), Err(BackupError::InvalidRef));
        let nested_dot = format!("refs/heads/a./b {}\n", "a".repeat(40));
        assert_eq!(parse_refs(nested_dot.as_bytes()).unwrap().len(), 1);
    }

    #[test]
    fn capture_manifest_rejects_invalid_bundle_digest_before_restore() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("bundle");
        let manifest_path = root.path().join("manifest.json");
        std::fs::write(&path, b"fixture").unwrap();
        let head = "a".repeat(40);
        let refs = format!("refs/heads/main {head}\n");
        let evidence = verify_bundle_evidence(
            &path,
            &hash_artifact(&path, 100).unwrap(),
            100,
            refs.as_bytes(),
            refs.as_bytes(),
            refs.as_bytes(),
            [true, true],
        )
        .unwrap();
        let manifest =
            CaptureManifest::new(evidence, refs.as_bytes(), b"refs/heads/main", &head).unwrap();
        let write = |value: &CaptureManifest| {
            std::fs::write(&manifest_path, serde_json::to_vec(value).unwrap()).unwrap();
        };
        write(&manifest);
        assert_eq!(CaptureManifest::read(&manifest_path).unwrap(), manifest);
        for artifact in [
            ArtifactDigest {
                bytes: 0,
                sha256: "a".repeat(64),
            },
            ArtifactDigest {
                bytes: 7,
                sha256: "a".repeat(63),
            },
            ArtifactDigest {
                bytes: 7,
                sha256: "A".repeat(64),
            },
            ArtifactDigest {
                bytes: 7,
                sha256: "g".repeat(64),
            },
        ] {
            let mut invalid = manifest.clone();
            invalid.evidence.artifact = artifact;
            write(&invalid);
            assert_eq!(
                CaptureManifest::read(&manifest_path),
                Err(BackupError::InvalidDigest)
            );
            assert_eq!(
                invalid.verify_restored(refs.as_bytes(), b"refs/heads/main", &head),
                Err(BackupError::InvalidDigest)
            );
        }
        std::fs::write(&path, b"").unwrap();
        assert_eq!(
            verify_bundle_evidence(
                &path,
                &hash_artifact(&path, 100).unwrap(),
                100,
                refs.as_bytes(),
                refs.as_bytes(),
                refs.as_bytes(),
                [true, true],
            ),
            Err(BackupError::InvalidDigest)
        );
    }

    #[test]
    fn changed_unique_tag_and_failed_restore_are_blocked() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("artifact");
        std::fs::write(&path, b"fixture").unwrap();
        let digest = hash_artifact(&path, 100).unwrap();
        let main = format!("refs/heads/main {}\n", "a".repeat(40));
        let all = format!("{main}refs/tags/unique {}\n", "b".repeat(40));
        assert_eq!(
            verify_bundle_evidence(
                &path,
                &digest,
                100,
                all.as_bytes(),
                all.as_bytes(),
                main.as_bytes(),
                [true, true]
            ),
            Err(BackupError::RefMismatch)
        );
        assert_eq!(
            verify_bundle_evidence(
                &path,
                &digest,
                100,
                all.as_bytes(),
                all.as_bytes(),
                all.as_bytes(),
                [true, false]
            ),
            Err(BackupError::Incomplete)
        );
        let ok = verify_bundle_evidence(
            &path,
            &digest,
            100,
            all.as_bytes(),
            all.as_bytes(),
            all.as_bytes(),
            [true, true],
        )
        .unwrap();
        assert!(!ok.complete_backup);
    }
}
