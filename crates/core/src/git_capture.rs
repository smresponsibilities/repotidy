//! Explicit trusted-source Git bundle capture. Never call on automatically
//! discovered or untrusted repositories. A bundle is not a complete backup.
use crate::backup::{hash_artifact, verify_bundle_evidence, BundleEvidence, CaptureManifest};
use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const OUTPUT_LIMIT: u64 = 16 * 1024 * 1024;
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CaptureError {
    InvalidSelection,
    Io,
    Timeout,
    Oversized,
    GitFailed,
    Incomplete,
}

fn ordinary(path: &Path, dir: bool) -> bool {
    let Ok(m) = fs::symlink_metadata(path) else {
        return false;
    };
    if m.file_type().is_symlink() {
        return false;
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if m.file_attributes() & 0x400 != 0 {
            return false;
        }
    }
    if dir {
        m.is_dir()
    } else {
        m.is_file()
    }
}

struct Runner {
    git: PathBuf,
    scratch: PathBuf,
    deadline: Instant,
    max_bundle: u64,
}
impl Runner {
    fn run(
        &self,
        cwd: &Path,
        args: &[&str],
        watch: Option<&Path>,
    ) -> Result<Vec<u8>, CaptureError> {
        if Instant::now() >= self.deadline {
            return Err(CaptureError::Timeout);
        }
        let mut stdout = tempfile::tempfile_in(&self.scratch).map_err(|_| CaptureError::Io)?;
        let stderr = tempfile::tempfile_in(&self.scratch).map_err(|_| CaptureError::Io)?;
        let mut command = Command::new(&self.git);
        command
            .current_dir(cwd)
            .env_clear()
            .stdin(Stdio::null())
            .stdout(Stdio::from(
                stdout.try_clone().map_err(|_| CaptureError::Io)?,
            ))
            .stderr(Stdio::from(
                stderr.try_clone().map_err(|_| CaptureError::Io)?,
            ));
        // Git for Windows requires these host paths for native child startup.
        for key in ["SystemRoot", "WINDIR", "COMSPEC", "TEMP", "TMP"] {
            if let Some(value) = std::env::var_os(key) {
                command.env(key, value);
            }
        }
        command
            .env(
                "PATH",
                self.git.parent().ok_or(CaptureError::InvalidSelection)?,
            )
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", self.scratch.join("empty-config"))
            .env("GIT_TERMINAL_PROMPT", "0")
            .env("GIT_OPTIONAL_LOCKS", "0")
            .env("GIT_NO_LAZY_FETCH", "1")
            .env("GIT_ALLOW_PROTOCOL", "file")
            .env("LC_ALL", "C")
            .args([
                "--no-pager",
                "--no-replace-objects",
                "-c",
                "core.fsmonitor=false",
                "-c",
                "protocol.allow=never",
                "-c",
                "protocol.file.allow=always",
                "-c",
                "maintenance.auto=false",
                "-c",
                "gc.auto=0",
            ])
            .arg("-c")
            .arg(format!(
                "core.hooksPath={}",
                self.scratch.join("hooks").display()
            ))
            .args(args);
        let mut child = command.spawn().map_err(|_| CaptureError::Io)?;
        loop {
            let oversize = || -> std::io::Result<bool> {
                Ok(stdout.metadata()?.len() > OUTPUT_LIMIT
                    || stderr.metadata()?.len() > OUTPUT_LIMIT
                    || watch
                        .and_then(|p| fs::metadata(p).ok())
                        .is_some_and(|m| m.len() > self.max_bundle))
            };
            let error = match oversize() {
                Err(_) => Some(CaptureError::Io),
                Ok(true) => Some(CaptureError::Oversized),
                Ok(false) if Instant::now() >= self.deadline => Some(CaptureError::Timeout),
                Ok(false) => None,
            };
            if let Some(error) = error {
                let _ = child.kill();
                let _ = child.wait();
                return Err(error);
            }
            match child.try_wait() {
                Ok(Some(status)) => {
                    if !status.success() {
                        return Err(CaptureError::GitFailed);
                    }
                    if oversize().map_err(|_| CaptureError::Io)? {
                        return Err(CaptureError::Oversized);
                    }
                    break;
                }
                Ok(None) => std::thread::sleep(Duration::from_millis(10)),
                Err(_) => {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(CaptureError::Io);
                }
            }
        }
        stdout
            .seek(SeekFrom::Start(0))
            .map_err(|_| CaptureError::Io)?;
        let mut bytes = Vec::new();
        stdout
            .take(OUTPUT_LIMIT + 1)
            .read_to_end(&mut bytes)
            .map_err(|_| CaptureError::Io)?;
        if bytes.len() as u64 > OUTPUT_LIMIT {
            return Err(CaptureError::Oversized);
        }
        Ok(bytes)
    }
    fn refs(&self, repo: &Path) -> Result<Vec<u8>, CaptureError> {
        self.run(
            repo,
            &["for-each-ref", "--format=%(refname) %(objectname)"],
            None,
        )
    }
}

/// Explicitly trusted source and Git executable only. The destination must be
/// absent, outside the source, and in a caller-controlled private directory.
/// No recursive cleanup of caller paths. On failure the exclusive destination
/// remains incomplete and must not be treated as a verified backup.
/// Git subprocess limits are best-effort; descendant process containment and
/// hostile repository/config sandboxing are NOT provided.
pub fn capture_trusted_bundle(
    git: &Path,
    source: &Path,
    destination: &Path,
    max_bundle: u64,
    timeout: Duration,
) -> Result<BundleEvidence, CaptureError> {
    if !git.is_absolute()
        || !source.is_absolute()
        || !destination.is_absolute()
        || max_bundle == 0
        || max_bundle > 1024 * 1024 * 1024
        || timeout.is_zero()
        || timeout > Duration::from_secs(300)
    {
        return Err(CaptureError::InvalidSelection);
    }
    let git = fs::canonicalize(git).map_err(|_| CaptureError::InvalidSelection)?;
    let source = fs::canonicalize(source).map_err(|_| CaptureError::InvalidSelection)?;
    if !ordinary(&git, false) || !ordinary(&source, true) || source.parent().is_none() {
        return Err(CaptureError::InvalidSelection);
    }
    let dot = source.join(".git");
    let gitdir = if ordinary(&dot, true) {
        dot
    } else if !dot.exists() && ordinary(&source.join("HEAD"), false) {
        source.clone()
    } else {
        return Err(CaptureError::InvalidSelection);
    };
    if !ordinary(&gitdir.join("config"), false)
        || !ordinary(&gitdir.join("objects"), true)
        || !ordinary(&gitdir.join("refs"), true)
        || [
            "shallow",
            "objects/info/alternates",
            "objects/info/http-alternates",
            "commondir",
        ]
        .iter()
        .any(|name| fs::symlink_metadata(gitdir.join(name)).is_ok())
    {
        return Err(CaptureError::Incomplete);
    }
    let parent = fs::canonicalize(destination.parent().ok_or(CaptureError::InvalidSelection)?)
        .map_err(|_| CaptureError::InvalidSelection)?;
    let dest = parent.join(
        destination
            .file_name()
            .ok_or(CaptureError::InvalidSelection)?,
    );
    if dest.starts_with(&source) || source.starts_with(&dest) {
        return Err(CaptureError::InvalidSelection);
    }
    let mut builder = fs::DirBuilder::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    builder.create(&dest).map_err(|_| CaptureError::Io)?;
    let scratch = tempfile::Builder::new()
        .prefix("verification-")
        .tempdir_in(&dest)
        .map_err(|_| CaptureError::Io)?;
    File::create(scratch.path().join("empty-config")).map_err(|_| CaptureError::Io)?;
    fs::create_dir(scratch.path().join("hooks")).map_err(|_| CaptureError::Io)?;
    let runner = Runner {
        git,
        scratch: scratch.path().to_path_buf(),
        deadline: Instant::now() + timeout,
        max_bundle,
    };
    let before = runner.refs(&source)?;
    // Detached/unborn HEAD requires a separate preservation policy; refuse here.
    let head_ref = runner.run(&source, &["symbolic-ref", "-q", "HEAD"], None)?;
    let head_oid = runner.run(&source, &["rev-parse", "--verify", "HEAD"], None)?;
    let head_ref = head_ref
        .strip_suffix(b"\n")
        .ok_or(CaptureError::Incomplete)?;
    let head_ref = head_ref.strip_suffix(b"\r").unwrap_or(head_ref);
    let head_oid = std::str::from_utf8(&head_oid)
        .map_err(|_| CaptureError::Incomplete)?
        .trim_end_matches(['\r', '\n']);
    crate::backup::parse_refs(&before).map_err(|_| CaptureError::Incomplete)?;
    if runner.run(&source, &["rev-parse", "--is-shallow-repository"], None)? != b"false\n" {
        return Err(CaptureError::Incomplete);
    }
    let bundle = dest.join("repository.bundle");
    let bundle_arg = bundle.to_str().ok_or(CaptureError::InvalidSelection)?;
    runner.run(
        &source,
        &["bundle", "create", bundle_arg, "--all"],
        Some(&bundle),
    )?;
    runner.run(&source, &["bundle", "verify", bundle_arg], None)?;
    let digest = hash_artifact(&bundle, max_bundle).map_err(|_| CaptureError::Incomplete)?;
    let restore = scratch.path().join("restored.git");
    let restore_arg = restore.to_str().ok_or(CaptureError::InvalidSelection)?;
    runner.run(
        scratch.path(),
        &["clone", "--mirror", "--no-local", bundle_arg, restore_arg],
        None,
    )?;
    runner.run(&restore, &["fsck", "--full"], None)?;
    let restored = runner.refs(&restore)?;
    let after = runner.refs(&source)?;
    let check_head = |repo: &Path| -> Result<(), CaptureError> {
        let reference = runner.run(repo, &["symbolic-ref", "-q", "HEAD"], None)?;
        let reference = reference
            .strip_suffix(b"\n")
            .ok_or(CaptureError::Incomplete)?;
        let reference = reference.strip_suffix(b"\r").unwrap_or(reference);
        let oid = runner.run(repo, &["rev-parse", "--verify", "HEAD"], None)?;
        if reference != head_ref
            || std::str::from_utf8(&oid)
                .map_err(|_| CaptureError::Incomplete)?
                .trim_end_matches(['\r', '\n'])
                != head_oid
        {
            return Err(CaptureError::Incomplete);
        }
        Ok(())
    };
    check_head(&source)?;
    check_head(&restore)?;
    let evidence = verify_bundle_evidence(
        &bundle,
        &digest,
        max_bundle,
        &before,
        &after,
        &restored,
        [true, true],
    )
    .map_err(|_| CaptureError::Incomplete)?;
    let manifest = CaptureManifest::new(evidence.clone(), &before, head_ref, head_oid)
        .map_err(|_| CaptureError::Incomplete)?;
    let bytes = serde_json::to_vec_pretty(&manifest).map_err(|_| CaptureError::Incomplete)?;
    if bytes.len() > 32 * 1024 * 1024 {
        return Err(CaptureError::Oversized);
    }
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options
        .open(dest.join("capture.json"))
        .map_err(|_| CaptureError::Io)?;
    file.write_all(&bytes).map_err(|_| CaptureError::Io)?;
    file.sync_all().map_err(|_| CaptureError::Io)?;
    CaptureManifest::read(&dest.join("capture.json"))
        .and_then(|m| m.verify_file(&bundle, max_bundle))
        .map_err(|_| CaptureError::Incomplete)?;
    Ok(evidence)
}
