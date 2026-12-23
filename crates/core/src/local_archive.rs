//! Bounded portable regular-file tree archive, for explicitly selected,
//! quiescent trusted repositories only. No Git execution or live-tree writes.
//! Symlinks, reparse points, special files, ambiguous names and external
//! Git metadata dependencies are refused. ACLs, ownership, timestamps and
//! non-executable permission bits are not preserved.
#[cfg(test)]
use crate::backup::hash_artifact;
use crate::backup::ArtifactDigest;
use ring::digest::{Context, SHA256};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::fs::{self, File, Metadata};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

const MAGIC: &[u8; 8] = b"RTTREE01";
const MAX_ENTRIES: usize = 4096;
const MAX_MANIFEST: usize = 1024 * 1024;
const MAX_ARCHIVE: u64 = crate::backup_stream::MAX_ARTIFACT;
const EXTERNAL_GIT_PATHS: [&str; 4] = [
    "commondir",
    "worktrees",
    "objects/info/alternates",
    "objects/info/http-alternates",
];

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub enum TreeScope {
    WorkingTree,
    GitDirectory,
    GitCapturePair,
    LfsObjects,
    ReleaseAssets,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TreeError {
    Invalid,
    Io,
    Limit,
    Changed,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Row {
    path: String,
    artifact: Option<ArtifactDigest>,
    executable: bool,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    scope: TreeScope,
    entries: Vec<Row>,
}

fn portable(name: &str) -> bool {
    if name.is_empty()
        || name.len() > 200
        || name == "."
        || name == ".."
        || name.ends_with(['.', ' '])
        || name.eq_ignore_ascii_case(".git")
        || name
            .bytes()
            .any(|b| !(32..=126).contains(&b) || b"<>:\"/\\|?*".contains(&b))
    {
        return false;
    }
    let stem = name
        .split('.')
        .next()
        .unwrap_or("")
        .trim_end_matches(' ')
        .to_ascii_uppercase();
    !matches!(
        stem.as_str(),
        "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
    ) && !(stem.len() == 4
        && (stem.starts_with("COM") || stem.starts_with("LPT"))
        && stem.as_bytes()[3].is_ascii_digit())
}

fn ordinary(meta: &Metadata) -> bool {
    if meta.file_type().is_symlink() || !(meta.is_file() || meta.is_dir()) {
        return false;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if meta.is_file() && meta.nlink() != 1 {
            return false;
        }
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if meta.file_attributes() & 0x400 != 0 {
            return false;
        }
    }
    true
}

fn executable(meta: &Metadata) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        meta.permissions().mode() & 0o111 != 0
    }
    #[cfg(not(unix))]
    {
        let _ = meta;
        false
    }
}

// Compare the opened handle with the metadata observed before opening.
// This does not pin ancestor directories or prevent concurrent replacement.
fn check_opened_regular(file: &File, expected: &Metadata) -> Result<(), TreeError> {
    let actual = file.metadata().map_err(|_| TreeError::Io)?;
    if !ordinary(expected)
        || !expected.is_file()
        || !ordinary(&actual)
        || !actual.is_file()
        || actual.len() != expected.len()
        || executable(&actual) != executable(expected)
    {
        return Err(TreeError::Changed);
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if actual.dev() != expected.dev() || actual.ino() != expected.ino() {
            return Err(TreeError::Changed);
        }
    }
    Ok(())
}

fn open_regular(path: &Path, expected: &Metadata) -> Result<File, TreeError> {
    let file = File::open(path).map_err(|_| TreeError::Io)?;
    check_opened_regular(&file, expected)?;
    Ok(file)
}

fn digest_regular(path: &Path, expected: &Metadata) -> Result<ArtifactDigest, TreeError> {
    let mut file = open_regular(path, expected)?;
    let mut ctx = Context::new(&SHA256);
    let mut remaining = expected.len();
    let mut buf = zeroize::Zeroizing::new(vec![0; 64 * 1024]);
    while remaining != 0 {
        let n = remaining.min(buf.len() as u64) as usize;
        file.read_exact(&mut buf[..n]).map_err(|_| TreeError::Io)?;
        ctx.update(&buf[..n]);
        remaining -= n as u64;
    }
    if file.read(&mut [0]).map_err(|_| TreeError::Io)? != 0 {
        return Err(TreeError::Changed);
    }
    check_opened_regular(&file, expected)?;
    Ok(ArtifactDigest {
        bytes: expected.len(),
        sha256: ctx
            .finish()
            .as_ref()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect(),
    })
}

fn inspect(root: &Path, scope: TreeScope) -> Result<Manifest, TreeError> {
    let mut entries = Vec::new();
    let mut total = 0u64;
    let mut pending = vec![(String::new(), root.to_path_buf())];
    while let Some((prefix, directory)) = pending.pop() {
        for entry in fs::read_dir(directory).map_err(|_| TreeError::Io)? {
            let entry = entry.map_err(|_| TreeError::Io)?;
            let name = entry
                .file_name()
                .into_string()
                .map_err(|_| TreeError::Invalid)?;
            let path = entry.path();
            let meta = fs::symlink_metadata(&path).map_err(|_| TreeError::Io)?;
            if prefix.is_empty() && scope == TreeScope::WorkingTree && name == ".git" {
                if !ordinary(&meta) || !meta.is_dir() {
                    return Err(TreeError::Invalid);
                }
                continue;
            }
            if entries.len() >= MAX_ENTRIES || !portable(&name) || !ordinary(&meta) {
                return Err(TreeError::Invalid);
            }
            let relative = if prefix.is_empty() {
                name
            } else {
                format!("{prefix}/{name}")
            };
            if relative.len() > 220 || relative.split('/').count() > 32 {
                return Err(TreeError::Limit);
            }
            let artifact = if meta.is_file() {
                total = total.checked_add(meta.len()).ok_or(TreeError::Limit)?;
                if total > MAX_ARCHIVE - MAX_MANIFEST as u64 - 12 {
                    return Err(TreeError::Limit);
                }
                Some(digest_regular(&path, &meta)?)
            } else {
                pending.push((relative.clone(), path));
                None
            };
            entries.push(Row {
                path: relative,
                artifact,
                executable: meta.is_file() && executable(&meta),
            });
        }
    }
    entries.sort_by(|a, b| a.path.cmp(&b.path));
    let manifest = Manifest { scope, entries };
    validate(&manifest)?;
    Ok(manifest)
}

fn validate(manifest: &Manifest) -> Result<(), TreeError> {
    if manifest.entries.len() > MAX_ENTRIES {
        return Err(TreeError::Limit);
    }
    let mut folded = BTreeSet::new();
    let mut dirs = BTreeSet::new();
    let mut previous = "";
    let mut size = 0u64;
    for row in &manifest.entries {
        if row.path.as_str() <= previous
            || row.path.len() > 220
            || row.path.split('/').count() > 32
            || !row.path.split('/').all(portable)
            || !folded.insert(row.path.to_ascii_lowercase())
        {
            return Err(TreeError::Invalid);
        }
        previous = &row.path;
        if let Some((parent, _)) = row.path.rsplit_once('/') {
            if !dirs.contains(parent) {
                return Err(TreeError::Invalid);
            }
        }
        if let Some(artifact) = &row.artifact {
            if artifact.sha256.len() != 64
                || !artifact
                    .sha256
                    .bytes()
                    .all(|b| b.is_ascii_digit() || matches!(b, b'a'..=b'f'))
            {
                return Err(TreeError::Invalid);
            }
            size = size.checked_add(artifact.bytes).ok_or(TreeError::Limit)?;
            if size > MAX_ARCHIVE - MAX_MANIFEST as u64 - 12 {
                return Err(TreeError::Limit);
            }
        } else {
            if row.executable {
                return Err(TreeError::Invalid);
            }
            dirs.insert(row.path.as_str());
        }
    }
    match manifest.scope {
        TreeScope::GitDirectory => {
            if manifest.entries.iter().any(|row| {
                EXTERNAL_GIT_PATHS
                    .iter()
                    .any(|path| row.path.eq_ignore_ascii_case(path))
            }) {
                return Err(TreeError::Invalid);
            }
        }
        TreeScope::GitCapturePair => {
            if manifest.entries.len() != 2
                || manifest.entries[0].path != "capture.json"
                || manifest.entries[1].path != "repository.bundle"
                || manifest.entries.iter().any(|row| row.artifact.is_none())
            {
                return Err(TreeError::Invalid);
            }
        }
        TreeScope::LfsObjects => {
            for row in &manifest.entries {
                let parts: Vec<_> = row.path.split('/').collect();
                let lower_hex = |s: &str| {
                    s.bytes()
                        .all(|b| b.is_ascii_digit() || matches!(b, b'a'..=b'f'))
                };
                if parts.len() > 3
                    || parts[0].len() != 2
                    || !lower_hex(parts[0])
                    || (parts.len() >= 2 && (parts[1].len() != 2 || !lower_hex(parts[1])))
                {
                    return Err(TreeError::Invalid);
                }
                if parts.len() == 3 {
                    let artifact = row.artifact.as_ref().ok_or(TreeError::Invalid)?;
                    if parts[2].len() != 64
                        || !lower_hex(parts[2])
                        || !parts[2].starts_with(&format!("{}{}", parts[0], parts[1]))
                        || artifact.sha256 != parts[2]
                    {
                        return Err(TreeError::Invalid);
                    }
                } else if row.artifact.is_some() {
                    return Err(TreeError::Invalid);
                }
            }
        }
        _ => {}
    }
    Ok(())
}

fn copy_exact(
    input: &mut impl Read,
    output: &mut impl Write,
    expected: &ArtifactDigest,
) -> Result<(), TreeError> {
    let mut ctx = Context::new(&SHA256);
    let mut remaining = expected.bytes;
    let mut buf = zeroize::Zeroizing::new(vec![0; 64 * 1024]);
    while remaining != 0 {
        let n = remaining.min(buf.len() as u64) as usize;
        input.read_exact(&mut buf[..n]).map_err(|_| TreeError::Io)?;
        ctx.update(&buf[..n]);
        output.write_all(&buf[..n]).map_err(|_| TreeError::Io)?;
        remaining -= n as u64;
    }
    let actual: String = ctx
        .finish()
        .as_ref()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    if actual != expected.sha256 {
        return Err(TreeError::Changed);
    }
    Ok(())
}

fn reject_external_git(root: &Path) -> Result<(), TreeError> {
    for name in EXTERNAL_GIT_PATHS {
        match fs::symlink_metadata(root.join(name)) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            _ => return Err(TreeError::Invalid),
        }
    }
    Ok(())
}

/// Produce a private temporary plaintext archive for immediate encryption.
/// Caller must protect the scratch directory, prevent concurrent mutation,
/// and explicitly accept that Git config and ignored files may contain secrets.
pub fn pack_tree(
    source: &Path,
    private_scratch: &Path,
    scope: TreeScope,
) -> Result<tempfile::NamedTempFile, TreeError> {
    if !source.is_absolute() || !private_scratch.is_absolute() {
        return Err(TreeError::Invalid);
    }
    let meta = fs::symlink_metadata(source).map_err(|_| TreeError::Io)?;
    if !ordinary(&meta) || !meta.is_dir() {
        return Err(TreeError::Invalid);
    }
    if !crate::private_root::backup_root_allowed(private_scratch) {
        return Err(TreeError::Invalid);
    }
    let root = fs::canonicalize(source).map_err(|_| TreeError::Io)?;
    let scratch = fs::canonicalize(private_scratch).map_err(|_| TreeError::Io)?;
    if scratch.starts_with(&root) {
        return Err(TreeError::Invalid);
    }
    let git = match scope {
        TreeScope::WorkingTree => Some(root.join(".git")),
        TreeScope::GitDirectory => Some(root.clone()),
        TreeScope::GitCapturePair | TreeScope::LfsObjects | TreeScope::ReleaseAssets => None,
    };
    if let Some(git) = git {
        let meta = fs::symlink_metadata(&git).map_err(|_| TreeError::Invalid)?;
        if !ordinary(&meta) || !meta.is_dir() {
            return Err(TreeError::Invalid);
        }
        reject_external_git(&git)?;
    }
    let manifest = inspect(&root, scope)?;
    let bytes = serde_json::to_vec(&manifest).map_err(|_| TreeError::Invalid)?;
    if bytes.len() > MAX_MANIFEST {
        return Err(TreeError::Limit);
    }
    let mut output = tempfile::NamedTempFile::new_in(scratch).map_err(|_| TreeError::Io)?;
    output.write_all(MAGIC).map_err(|_| TreeError::Io)?;
    output
        .write_all(&(bytes.len() as u32).to_be_bytes())
        .map_err(|_| TreeError::Io)?;
    output.write_all(&bytes).map_err(|_| TreeError::Io)?;
    for row in &manifest.entries {
        if let Some(artifact) = &row.artifact {
            let path = root.join(PathBuf::from(&row.path));
            let meta = fs::symlink_metadata(&path).map_err(|_| TreeError::Io)?;
            if !ordinary(&meta) || !meta.is_file() || meta.len() != artifact.bytes {
                return Err(TreeError::Changed);
            }
            let mut input = open_regular(&path, &meta)?;
            copy_exact(&mut input, &mut output, artifact)?;
            if input.read(&mut [0]).map_err(|_| TreeError::Io)? != 0 {
                return Err(TreeError::Changed);
            }
            check_opened_regular(&input, &meta)?;
        }
    }
    if inspect(&root, scope)? != manifest {
        return Err(TreeError::Changed);
    }
    output.as_file().sync_all().map_err(|_| TreeError::Io)?;
    Ok(output)
}

/// Restore only into a newly allocated private disposable directory. No
/// replacement of an existing tree. Caller must never execute restored Git
/// configuration or hooks without separate review.
pub fn rehearse_tree(
    archive: &Path,
    private_scratch: &Path,
    expected_scope: TreeScope,
) -> Result<tempfile::TempDir, TreeError> {
    let meta = fs::symlink_metadata(archive).map_err(|_| TreeError::Io)?;
    if !ordinary(&meta) || !meta.is_file() || meta.len() > MAX_ARCHIVE {
        return Err(TreeError::Invalid);
    }
    let mut input = open_regular(archive, &meta)?;
    let mut magic = [0; 8];
    input.read_exact(&mut magic).map_err(|_| TreeError::Io)?;
    if &magic != MAGIC {
        return Err(TreeError::Invalid);
    }
    let mut length = [0; 4];
    input.read_exact(&mut length).map_err(|_| TreeError::Io)?;
    let length = u32::from_be_bytes(length) as usize;
    if length > MAX_MANIFEST {
        return Err(TreeError::Limit);
    }
    let mut bytes = vec![0; length];
    input.read_exact(&mut bytes).map_err(|_| TreeError::Io)?;
    let manifest: Manifest = serde_json::from_slice(&bytes).map_err(|_| TreeError::Invalid)?;
    if manifest.scope != expected_scope {
        return Err(TreeError::Invalid);
    }
    validate(&manifest)?;
    // Validation bounds the total payload size before this sum.
    let expected_bytes = 12
        + length as u64
        + manifest
            .entries
            .iter()
            .filter_map(|row| row.artifact.as_ref())
            .map(|artifact| artifact.bytes)
            .sum::<u64>();
    if input.metadata().map_err(|_| TreeError::Io)?.len() != expected_bytes {
        return Err(TreeError::Invalid);
    }
    if !crate::private_root::backup_root_allowed(private_scratch) {
        return Err(TreeError::Invalid);
    }
    let output = tempfile::tempdir_in(private_scratch).map_err(|_| TreeError::Io)?;
    for row in &manifest.entries {
        let path = output.path().join(&row.path);
        if let Some(artifact) = &row.artifact {
            let mut options = fs::OpenOptions::new();
            options.write(true).create_new(true);
            #[cfg(unix)]
            {
                use std::os::unix::fs::OpenOptionsExt;
                options.mode(if row.executable { 0o700 } else { 0o600 });
            }
            let mut file = options.open(&path).map_err(|_| TreeError::Io)?;
            copy_exact(&mut input, &mut file, artifact)?;
            file.sync_all().map_err(|_| TreeError::Io)?;
        } else {
            fs::create_dir(path).map_err(|_| TreeError::Io)?;
        }
    }
    if input.read(&mut [0]).map_err(|_| TreeError::Io)? != 0 {
        return Err(TreeError::Invalid);
    }
    check_opened_regular(&input, &meta)?;
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn working_tree_and_git_directory_are_separate() {
        let root = tempfile::tempdir().unwrap();
        let repo = root.path().join("repo");
        fs::create_dir(&repo).unwrap();
        fs::create_dir(repo.join(".git")).unwrap();
        fs::write(repo.join(".git/config"), b"fixture config").unwrap();
        fs::write(repo.join("tracked"), b"changed file").unwrap();
        fs::write(repo.join("ignored"), b"ignored file").unwrap();
        fs::write(repo.join("empty"), []).unwrap();
        fs::create_dir(repo.join("empty-directory")).unwrap();
        let tree = pack_tree(&repo, root.path(), TreeScope::WorkingTree).unwrap();
        let git = pack_tree(&repo.join(".git"), root.path(), TreeScope::GitDirectory).unwrap();
        fs::rename(&repo, root.path().join("offline")).unwrap();
        let restored = rehearse_tree(tree.path(), root.path(), TreeScope::WorkingTree).unwrap();
        assert_eq!(
            fs::read(restored.path().join("tracked")).unwrap(),
            b"changed file"
        );
        assert_eq!(
            fs::read(restored.path().join("ignored")).unwrap(),
            b"ignored file"
        );
        assert!(restored.path().join("empty-directory").is_dir());
        assert_eq!(
            fs::metadata(restored.path().join("empty")).unwrap().len(),
            0
        );
        assert!(!restored.path().join(".git").exists());
        let restored = rehearse_tree(git.path(), root.path(), TreeScope::GitDirectory).unwrap();
        assert_eq!(
            fs::read(restored.path().join("config")).unwrap(),
            b"fixture config"
        );

        // Imported archives must obey the same external-dependency policy as
        // capture, including case variants that alias on other platforms.
        let scratch = root.path().join("scratch");
        fs::create_dir(&scratch).unwrap();
        let archive = root.path().join("external.bin");
        for name in EXTERNAL_GIT_PATHS {
            for name in [name.to_owned(), name.to_ascii_uppercase()] {
                let source = root.path().join("external-git");
                fs::create_dir_all(source.join(&name)).unwrap();
                assert!(pack_tree(&source, root.path(), TreeScope::GitDirectory).is_err());
                let mut paths = vec![name.as_str()];
                let mut parent = name.as_str();
                while let Some((prefix, _)) = parent.rsplit_once('/') {
                    paths.push(prefix);
                    parent = prefix;
                }
                paths.sort_unstable();
                let manifest = Manifest {
                    scope: TreeScope::GitDirectory,
                    entries: paths
                        .into_iter()
                        .map(|path| Row {
                            path: path.to_owned(),
                            artifact: None,
                            executable: false,
                        })
                        .collect(),
                };
                let bytes = serde_json::to_vec(&manifest).unwrap();
                let mut encoded = MAGIC.to_vec();
                encoded.extend_from_slice(&(bytes.len() as u32).to_be_bytes());
                encoded.extend_from_slice(&bytes);
                fs::write(&archive, &encoded).unwrap();
                assert!(matches!(
                    rehearse_tree(&archive, &scratch, TreeScope::GitDirectory),
                    Err(TreeError::Invalid)
                ));
                assert_eq!(fs::read(&archive).unwrap(), encoded);
                assert_eq!(fs::read_dir(&scratch).unwrap().count(), 0);
                fs::remove_dir_all(source).unwrap();
            }
        }
    }

    #[test]
    fn malformed_paths_and_case_collisions_refused() {
        for name in [
            "..",
            "CON.txt",
            "a/b",
            "x\\y",
            "trailing.",
            ".git",
            "a:stream",
        ] {
            assert!(!portable(name));
        }
        let manifest = Manifest {
            scope: TreeScope::WorkingTree,
            entries: vec![
                Row {
                    path: "A".into(),
                    artifact: None,
                    executable: false,
                },
                Row {
                    path: "a".into(),
                    artifact: None,
                    executable: false,
                },
            ],
        };
        assert_eq!(validate(&manifest), Err(TreeError::Invalid));
    }

    #[test]
    fn archive_rehearsal_rejects_length_mismatch_before_extraction() {
        let root = tempfile::tempdir().unwrap();
        let source = root.path().join("source");
        let scratch = root.path().join("scratch");
        fs::create_dir(&source).unwrap();
        fs::create_dir(&scratch).unwrap();
        fs::write(source.join("artifact"), b"fixture bytes").unwrap();
        let packed = pack_tree(&source, root.path(), TreeScope::ReleaseAssets).unwrap();
        let valid = fs::read(packed.path()).unwrap();

        // Use different paths to reproduce stale metadata without a timing race.
        let observed = source.join("artifact");
        let expected = fs::symlink_metadata(&observed).unwrap();
        let replacement = root.path().join("replacement");
        fs::write(&replacement, b"short").unwrap();
        assert!(matches!(
            open_regular(&replacement, &expected),
            Err(TreeError::Changed)
        ));
        #[cfg(unix)]
        {
            fs::write(&replacement, b"fixture bytes").unwrap();
            assert!(matches!(
                open_regular(&replacement, &expected),
                Err(TreeError::Changed)
            ));
        }
        assert!(open_regular(&observed, &expected).is_ok());

        let archive = root.path().join("tree.bin");
        let mut extra = valid.clone();
        extra.push(0);
        let manifest_len = u32::from_be_bytes(valid[8..12].try_into().unwrap()) as usize;
        let payload_offset = 12 + manifest_len;
        let mut manifest: Manifest = serde_json::from_slice(&valid[12..payload_offset]).unwrap();
        manifest.entries[0].artifact.as_mut().unwrap().bytes += 1;
        let declared = serde_json::to_vec(&manifest).unwrap();
        let mut wrong_length = MAGIC.to_vec();
        wrong_length.extend_from_slice(&(declared.len() as u32).to_be_bytes());
        wrong_length.extend_from_slice(&declared);
        wrong_length.extend_from_slice(&valid[payload_offset..]);
        for malformed in [
            &valid[..valid.len() - 1],
            extra.as_slice(),
            wrong_length.as_slice(),
        ] {
            fs::write(&archive, malformed).unwrap();
            assert!(matches!(
                rehearse_tree(&archive, &scratch, TreeScope::ReleaseAssets),
                Err(TreeError::Invalid)
            ));
            assert_eq!(fs::read_dir(&scratch).unwrap().count(), 0);
            assert_eq!(fs::read(&archive).unwrap(), malformed);
        }
        // A valid total length must not bypass streamed digest verification.
        let mut corrupt = valid.clone();
        *corrupt.last_mut().unwrap() ^= 1;
        fs::write(&archive, &corrupt).unwrap();
        assert!(matches!(
            rehearse_tree(&archive, &scratch, TreeScope::ReleaseAssets),
            Err(TreeError::Changed)
        ));
        assert_eq!(fs::read_dir(&scratch).unwrap().count(), 0);
        assert_eq!(fs::read(&archive).unwrap(), corrupt);
        fs::write(&archive, &valid).unwrap();
        let restored = rehearse_tree(&archive, &scratch, TreeScope::ReleaseAssets).unwrap();
        assert_eq!(
            fs::read(restored.path().join("artifact")).unwrap(),
            b"fixture bytes"
        );
    }

    #[test]
    fn archive_rehearsal_refuses_padded_device_names_before_materialization() {
        let root = tempfile::tempdir().unwrap();
        let scratch = root.path().join("scratch");
        fs::create_dir(&scratch).unwrap();
        let archive = root.path().join("tree.bin");
        for name in [
            "CON .txt",
            "prn  .log",
            "aux .data",
            "NUL .txt",
            "COM1 .bin",
            "lpt9 .txt",
            "CONIN$ .txt",
            "CONOUT$ .txt",
        ] {
            assert!(!portable(name), "{name}");
            let manifest = Manifest {
                scope: TreeScope::WorkingTree,
                entries: vec![Row {
                    path: name.into(),
                    artifact: None,
                    executable: false,
                }],
            };
            let bytes = serde_json::to_vec(&manifest).unwrap();
            let mut encoded = MAGIC.to_vec();
            encoded.extend_from_slice(&(bytes.len() as u32).to_be_bytes());
            encoded.extend_from_slice(&bytes);
            fs::write(&archive, &encoded).unwrap();
            assert!(matches!(
                rehearse_tree(&archive, &scratch, TreeScope::WorkingTree),
                Err(TreeError::Invalid)
            ));
            assert_eq!(fs::read_dir(&scratch).unwrap().count(), 0);
            assert_eq!(fs::read(&archive).unwrap(), encoded);
        }
        for name in ["CONSOLE .txt", "COM10 .txt", "auxiliary.txt"] {
            assert!(portable(name), "{name}");
        }
    }

    #[test]
    fn lfs_object_names_must_match_actual_sha256() {
        let root = tempfile::tempdir().unwrap();
        let source = root.path().join("objects");
        let fixture = root.path().join("fixture");
        fs::write(&fixture, b"lfs fixture").unwrap();
        let oid = hash_artifact(&fixture, 1024).unwrap().sha256;
        let dir = source.join(&oid[..2]).join(&oid[2..4]);
        fs::create_dir_all(&dir).unwrap();
        let object = dir.join(&oid);
        fs::copy(&fixture, &object).unwrap();
        let packed = pack_tree(&source, root.path(), TreeScope::LfsObjects).unwrap();
        let restored = rehearse_tree(packed.path(), root.path(), TreeScope::LfsObjects).unwrap();
        assert_eq!(
            fs::read(restored.path().join(&oid[..2]).join(&oid[2..4]).join(&oid)).unwrap(),
            b"lfs fixture"
        );
        fs::write(object, b"wrong contents").unwrap();
        assert!(pack_tree(&source, root.path(), TreeScope::LfsObjects).is_err());
    }

    #[cfg(unix)]
    #[test]
    fn refuses_symlink_without_reading_target() {
        let root = tempfile::tempdir().unwrap();
        let repo = root.path().join("repo");
        fs::create_dir(&repo).unwrap();
        fs::create_dir(repo.join(".git")).unwrap();
        std::os::unix::fs::symlink("/etc/passwd", repo.join("link")).unwrap();
        assert!(pack_tree(&repo, root.path(), TreeScope::WorkingTree).is_err());
    }
}
