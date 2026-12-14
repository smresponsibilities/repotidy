//! Experimental streaming authenticated artifact format. Caller-controlled,
//! quiescent private directories only; no arbitrary tree traversal or extraction.
use crate::backup::ArtifactDigest;
use crate::backup_crypto::Purpose;
use ring::aead::{Aad, LessSafeKey, Nonce, UnboundKey, AES_256_GCM};
use ring::rand::{SecureRandom, SystemRandom};
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::Path;
use zeroize::Zeroizing;

const CHUNK: usize = 1024 * 1024;
const HEADER: usize = 49;
const TAG: usize = 16;
pub const MAX_ARTIFACT: u64 = 1024 * 1024 * 1024;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StreamError {
    Invalid,
    Io,
    Oversized,
    Authentication,
    Recovery,
    Exists,
    DurabilityUnknown,
}

fn key(bytes: &[u8; 32]) -> Result<LessSafeKey, StreamError> {
    if *bytes == [0; 32] {
        return Err(StreamError::Invalid);
    }
    UnboundKey::new(&AES_256_GCM, bytes)
        .map(LessSafeKey::new)
        .map_err(|_| StreamError::Authentication)
}

fn nonce(index: u64) -> Nonce {
    let mut bytes = [0; 12];
    bytes[4..].copy_from_slice(&index.to_be_bytes());
    Nonce::assume_unique_for_key(bytes)
}

fn aad(header: &[u8; HEADER], index: u64) -> [u8; HEADER + 8] {
    let mut bytes = [0; HEADER + 8];
    bytes[..HEADER].copy_from_slice(header);
    bytes[HEADER..].copy_from_slice(&index.to_be_bytes());
    bytes
}

fn ordinary_file(path: &Path) -> Result<File, StreamError> {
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
    let file = File::open(path).map_err(|_| StreamError::Io)?;
    let actual = file.metadata().map_err(|_| StreamError::Io)?;
    if !actual.is_file() || actual.len() != meta.len() {
        return Err(StreamError::Invalid);
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if actual.dev() != meta.dev() || actual.ino() != meta.ino() {
            return Err(StreamError::Invalid);
        }
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if actual.file_attributes() & 0x400 != 0 {
            return Err(StreamError::Invalid);
        }
    }
    Ok(file)
}

fn staging(destination: &Path) -> Result<tempfile::NamedTempFile, StreamError> {
    if !destination.is_absolute() {
        return Err(StreamError::Invalid);
    }
    match fs::symlink_metadata(destination) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        _ => return Err(StreamError::Exists),
    }
    let parent = destination.parent().ok_or(StreamError::Invalid)?;
    crate::private_root::require_backup_root(parent)?;
    tempfile::NamedTempFile::new_in(parent).map_err(|_| StreamError::Io)
}

/// On Unix, sync the directory entry after publication. A failure means
/// publication may already have occurred; never retry blindly.
pub(crate) fn sync_directory(path: &Path) -> Result<(), StreamError> {
    #[cfg(unix)]
    File::open(path)
        .and_then(|file| file.sync_all())
        .map_err(|_| StreamError::DurabilityUnknown)?;
    #[cfg(not(unix))]
    let _ = path;
    Ok(())
}

fn publish(staged: tempfile::NamedTempFile, destination: &Path) -> Result<(), StreamError> {
    staged.as_file().sync_all().map_err(|_| StreamError::Io)?;
    staged.persist_noclobber(destination).map_err(|e| {
        if e.error.kind() == std::io::ErrorKind::AlreadyExists {
            StreamError::Exists
        } else {
            StreamError::Io
        }
    })?;
    sync_directory(destination.parent().ok_or(StreamError::Invalid)?)
}

/// Encrypt one selected regular file with bounded memory. Fresh random key
/// for each invocation; counter nonces are unique under that key. Persist
/// and independently recover the key in the callback BEFORE publication.
/// Failure may leave an orphan recovery key, never a published partial file.
/// Not a crash-durable directory transaction; no secure erasure guarantee.
pub fn seal_file(
    source: &Path,
    destination: &Path,
    purpose: Purpose,
    context: &[u8; 32],
    save_and_verify_key: impl FnOnce(&[u8; 32]) -> Result<(), StreamError>,
) -> Result<(), StreamError> {
    seal_file_with_writer(
        source,
        destination,
        purpose,
        context,
        save_and_verify_key,
        |staged, bytes| staged.write_all(bytes),
    )
}

// Private injection seam exercises the same staging and publication path.
// The public API always uses real filesystem writes.
fn seal_file_with_writer(
    source: &Path,
    destination: &Path,
    purpose: Purpose,
    context: &[u8; 32],
    save_and_verify_key: impl FnOnce(&[u8; 32]) -> Result<(), StreamError>,
    mut write: impl FnMut(&mut tempfile::NamedTempFile, &[u8]) -> std::io::Result<()>,
) -> Result<(), StreamError> {
    if !source.is_absolute() || *context == [0; 32] {
        return Err(StreamError::Invalid);
    }
    let mut input = ordinary_file(source)?;
    let size = input.metadata().map_err(|_| StreamError::Io)?.len();
    if size > MAX_ARTIFACT {
        return Err(StreamError::Oversized);
    }
    let mut recovery = Zeroizing::new([0; 32]);
    SystemRandom::new()
        .fill(&mut *recovery)
        .map_err(|_| StreamError::Recovery)?;
    let cipher = key(&recovery)?;
    let mut header = [0; HEADER];
    header[..8].copy_from_slice(b"RTBAS001");
    header[8] = purpose as u8;
    header[9..41].copy_from_slice(context);
    header[41..].copy_from_slice(&size.to_be_bytes());
    let mut staged = staging(destination)?;
    write(&mut staged, &header).map_err(|_| StreamError::Io)?;
    let mut remaining = size;
    let frames = size.div_ceil(CHUNK as u64).max(1);
    let mut buf = Zeroizing::new(vec![0; CHUNK]);
    for index in 0..frames {
        let n = remaining.min(CHUNK as u64) as usize;
        input
            .read_exact(&mut buf[..n])
            .map_err(|_| StreamError::Io)?;
        let tag = cipher
            .seal_in_place_separate_tag(nonce(index), Aad::from(aad(&header, index)), &mut buf[..n])
            .map_err(|_| StreamError::Authentication)?;
        write(&mut staged, &buf[..n]).map_err(|_| StreamError::Io)?;
        write(&mut staged, tag.as_ref()).map_err(|_| StreamError::Io)?;
        remaining -= n as u64;
    }
    if input.read(&mut [0]).map_err(|_| StreamError::Io)? != 0 {
        return Err(StreamError::Invalid);
    }
    staged.as_file().sync_all().map_err(|_| StreamError::Io)?;
    save_and_verify_key(&recovery)?;
    publish(staged, destination)
}

/// Authenticate every chunk, exact declared length, order and EOF before
/// publishing any restored file. Partial plaintext exists only in private
/// staging; power loss may leave it behind. Caller must protect that directory.
pub fn restore_file(
    source: &Path,
    destination: &Path,
    purpose: Purpose,
    context: &[u8; 32],
    recovery: &[u8; 32],
) -> Result<(), StreamError> {
    restore_file_with_writer(
        source,
        destination,
        purpose,
        context,
        recovery,
        None,
        |staged, bytes| staged.write_all(bytes),
    )
}

/// Restore only the exact ciphertext declared by the authenticated manifest.
/// Hash the bytes consumed by AEAD, not an earlier read of the same path.
pub(crate) fn restore_file_verified(
    source: &Path,
    destination: &Path,
    purpose: Purpose,
    context: &[u8; 32],
    recovery: &[u8; 32],
    expected: &ArtifactDigest,
) -> Result<(), StreamError> {
    restore_file_with_writer(
        source,
        destination,
        purpose,
        context,
        recovery,
        Some(expected),
        |staged, bytes| staged.write_all(bytes),
    )
}

fn restore_file_with_writer(
    source: &Path,
    destination: &Path,
    purpose: Purpose,
    context: &[u8; 32],
    recovery: &[u8; 32],
    declared: Option<&ArtifactDigest>,
    mut write: impl FnMut(&mut tempfile::NamedTempFile, &[u8]) -> std::io::Result<()>,
) -> Result<(), StreamError> {
    if !source.is_absolute() || *context == [0; 32] {
        return Err(StreamError::Invalid);
    }
    let cipher = key(recovery)?;
    let mut input = ordinary_file(source)?;
    let mut header = [0; HEADER];
    input.read_exact(&mut header).map_err(|_| StreamError::Io)?;
    if &header[..8] != b"RTBAS001" || header[8] != purpose as u8 || &header[9..41] != context {
        return Err(StreamError::Invalid);
    }
    let size = u64::from_be_bytes(header[41..].try_into().map_err(|_| StreamError::Invalid)?);
    if size > MAX_ARTIFACT {
        return Err(StreamError::Oversized);
    }
    let frames = size.div_ceil(CHUNK as u64).max(1);
    let expected = HEADER as u64 + size + frames * TAG as u64;
    if input.metadata().map_err(|_| StreamError::Io)?.len() != expected {
        return Err(StreamError::Invalid);
    }
    if declared.is_some_and(|artifact| artifact.bytes != expected) {
        return Err(StreamError::Authentication);
    }
    let mut digest = ring::digest::Context::new(&ring::digest::SHA256);
    digest.update(&header);
    let mut staged = staging(destination)?;
    let mut buf = Zeroizing::new(vec![0; CHUNK + TAG]);
    let mut remaining = size;
    for index in 0..frames {
        let n = remaining.min(CHUNK as u64) as usize;
        input
            .read_exact(&mut buf[..n + TAG])
            .map_err(|_| StreamError::Io)?;
        digest.update(&buf[..n + TAG]);
        let plaintext = cipher
            .open_in_place(
                nonce(index),
                Aad::from(aad(&header, index)),
                &mut buf[..n + TAG],
            )
            .map_err(|_| StreamError::Authentication)?;
        write(&mut staged, plaintext).map_err(|_| StreamError::Io)?;
        remaining -= n as u64;
    }
    if input.read(&mut [0]).map_err(|_| StreamError::Io)? != 0 {
        return Err(StreamError::Invalid);
    }
    if let Some(artifact) = declared {
        let actual: String = digest
            .finish()
            .as_ref()
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
        if actual != artifact.sha256 {
            return Err(StreamError::Authentication);
        }
    }
    publish(staged, destination)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn authenticated_zero_key_stream_is_refused_before_staging() {
        let root = tempfile::tempdir().unwrap();
        let source = root.path().join("zero-key");
        let destination = root.path().join("restored");
        let context = [7; 32];
        let mut payload = b"synthetic".to_vec();
        let mut header = [0; HEADER];
        header[..8].copy_from_slice(b"RTBAS001");
        header[8] = Purpose::LocalState as u8;
        header[9..41].copy_from_slice(&context);
        header[41..].copy_from_slice(&(payload.len() as u64).to_be_bytes());
        let cipher = LessSafeKey::new(UnboundKey::new(&AES_256_GCM, &[0; 32]).unwrap());
        let tag = cipher
            .seal_in_place_separate_tag(nonce(0), Aad::from(aad(&header, 0)), &mut payload)
            .unwrap();
        let mut ciphertext = header.to_vec();
        ciphertext.extend_from_slice(&payload);
        ciphertext.extend_from_slice(tag.as_ref());
        fs::write(&source, &ciphertext).unwrap();
        assert_eq!(
            restore_file(
                &source,
                &destination,
                Purpose::LocalState,
                &context,
                &[0; 32],
            ),
            Err(StreamError::Invalid)
        );
        assert!(!destination.exists());
        assert_eq!(fs::read(&source).unwrap(), ciphertext);
        assert_eq!(fs::read_dir(root.path()).unwrap().count(), 1);
    }

    #[test]
    fn large_artifact_roundtrip_no_clobber_and_recovery_failure() {
        let root = tempfile::tempdir().unwrap();
        let source = root.path().join("source");
        let sealed = root.path().join("sealed");
        let restored = root.path().join("restored");
        let bytes = vec![42; 17 * CHUNK + 7];
        fs::write(&source, &bytes).unwrap();
        let context = [7; 32];
        assert_eq!(
            seal_file(&source, &sealed, Purpose::LocalState, &context, |_| {
                Err(StreamError::Recovery)
            }),
            Err(StreamError::Recovery)
        );
        assert!(!sealed.exists());
        let mut recovery = Zeroizing::new([0; 32]);
        seal_file(&source, &sealed, Purpose::LocalState, &context, |key| {
            recovery.copy_from_slice(key);
            Ok(())
        })
        .unwrap();
        assert!(restore_file(&sealed, &restored, Purpose::LocalState, &context, &[0; 32]).is_err());
        assert!(!restored.exists());
        restore_file(&sealed, &restored, Purpose::LocalState, &context, &recovery).unwrap();
        assert_eq!(fs::read(&restored).unwrap(), bytes);
        assert_eq!(
            restore_file(&sealed, &restored, Purpose::LocalState, &context, &recovery),
            Err(StreamError::Exists)
        );
        assert_eq!(fs::read(&restored).unwrap(), bytes);
    }

    #[test]
    fn injected_storage_full_during_sealing_never_publishes_or_persists_key() {
        let root = tempfile::tempdir().unwrap();
        let source = root.path().join("source");
        let prior = root.path().join("prior");
        let destination = root.path().join("failed");
        let bytes = vec![5; CHUNK + 7];
        fs::write(&source, &bytes).unwrap();
        seal_file(&source, &prior, Purpose::LocalState, &[1; 32], |_| Ok(())).unwrap();
        let original = fs::read(&prior).unwrap();

        // Header, first ciphertext, first tag, second ciphertext, second tag.
        for fail_at in 0..5 {
            let mut writes = 0;
            let result = seal_file_with_writer(
                &source,
                &destination,
                Purpose::LocalState,
                &[2; 32],
                |_| panic!("key must not be persisted after failed write"),
                |staged, data| {
                    let index = writes;
                    writes += 1;
                    if index == fail_at {
                        staged.write_all(&data[..data.len() / 2])?;
                        return Err(std::io::Error::from(std::io::ErrorKind::StorageFull));
                    }
                    staged.write_all(data)
                },
            );
            assert_eq!(result, Err(StreamError::Io));
            assert_eq!(writes, fail_at + 1);
            assert!(!destination.exists());
            assert_eq!(fs::read(&prior).unwrap(), original);
            assert_eq!(fs::read(&source).unwrap(), bytes);
            assert_eq!(fs::read_dir(root.path()).unwrap().count(), 2);
        }
    }

    #[test]
    fn injected_storage_full_during_restore_preserves_existing_files() {
        let root = tempfile::tempdir().unwrap();
        let source = root.path().join("source");
        let sealed = root.path().join("sealed");
        let destination = root.path().join("restored");
        let bytes = vec![7; CHUNK + 3];
        fs::write(&source, &bytes).unwrap();
        let mut recovery = Zeroizing::new([0; 32]);
        let context = [8; 32];
        seal_file(&source, &sealed, Purpose::LocalState, &context, |key| {
            recovery.copy_from_slice(key);
            Ok(())
        })
        .unwrap();
        let original = fs::read(&sealed).unwrap();
        for fail_at in 0..2 {
            let mut writes = 0;
            let result = restore_file_with_writer(
                &sealed,
                &destination,
                Purpose::LocalState,
                &context,
                &recovery,
                None,
                |staged, data| {
                    let index = writes;
                    writes += 1;
                    if index == fail_at {
                        staged.write_all(&data[..data.len() / 2])?;
                        return Err(std::io::Error::from(std::io::ErrorKind::StorageFull));
                    }
                    staged.write_all(data)
                },
            );
            assert_eq!(result, Err(StreamError::Io));
            assert_eq!(writes, fail_at + 1);
            assert!(!destination.exists());
            assert_eq!(fs::read(&sealed).unwrap(), original);
            assert_eq!(fs::read(&source).unwrap(), bytes);
            assert_eq!(fs::read_dir(root.path()).unwrap().count(), 2);
        }
        restore_file(
            &sealed,
            &destination,
            Purpose::LocalState,
            &context,
            &recovery,
        )
        .unwrap();
        assert_eq!(fs::read(destination).unwrap(), bytes);
    }

    #[test]
    fn authenticated_stream_must_match_declared_ciphertext_digest() {
        let root = tempfile::tempdir().unwrap();
        let source = root.path().join("source");
        let sealed = root.path().join("sealed");
        let restored = root.path().join("restored");
        let context = [7; 32];
        let mut recovery = Zeroizing::new([0; 32]);
        fs::write(&source, vec![5; CHUNK + 1]).unwrap();
        seal_file(&source, &sealed, Purpose::LocalState, &context, |key| {
            recovery.copy_from_slice(key);
            Ok(())
        })
        .unwrap();
        let expected = crate::backup::hash_artifact(&sealed, MAX_ARTIFACT).unwrap();
        let mut wrong = expected.clone();
        wrong.sha256 = "f".repeat(64);
        for mismatch in [
            wrong,
            ArtifactDigest {
                bytes: expected.bytes + 1,
                sha256: expected.sha256.clone(),
            },
        ] {
            assert_eq!(
                restore_file_verified(
                    &sealed,
                    &restored,
                    Purpose::LocalState,
                    &context,
                    &recovery,
                    &mismatch,
                ),
                Err(StreamError::Authentication)
            );
            assert!(!restored.exists());
            assert_eq!(fs::read_dir(root.path()).unwrap().count(), 2);
        }
        restore_file_verified(
            &sealed,
            &restored,
            Purpose::LocalState,
            &context,
            &recovery,
            &expected,
        )
        .unwrap();
        assert_eq!(fs::read(&restored).unwrap(), fs::read(&source).unwrap());
    }

    #[test]
    fn truncation_reordering_and_context_mismatch_never_publish() {
        let root = tempfile::tempdir().unwrap();
        let source = root.path().join("source");
        let sealed = root.path().join("sealed");
        let restored = root.path().join("restored");
        fs::write(&source, vec![1; CHUNK * 2]).unwrap();
        let context = [9; 32];
        let mut recovery = Zeroizing::new([0; 32]);
        seal_file(&source, &sealed, Purpose::GitBundle, &context, |key| {
            recovery.copy_from_slice(key);
            Ok(())
        })
        .unwrap();
        let original = fs::read(&sealed).unwrap();
        let frame = CHUNK + TAG;
        let mut swapped = original[..HEADER].to_vec();
        swapped.extend_from_slice(&original[HEADER + frame..]);
        swapped.extend_from_slice(&original[HEADER..HEADER + frame]);
        for damaged in [&swapped[..], &original[..original.len() - 1]] {
            fs::write(&sealed, damaged).unwrap();
            assert!(
                restore_file(&sealed, &restored, Purpose::GitBundle, &context, &recovery).is_err()
            );
            assert!(!restored.exists());
        }
        fs::write(&sealed, original).unwrap();
        assert!(restore_file(&sealed, &restored, Purpose::GitBundle, &[8; 32], &recovery).is_err());
        assert!(!restored.exists());
    }
}
