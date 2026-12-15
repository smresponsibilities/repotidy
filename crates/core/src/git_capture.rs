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
    GitFailed(GitStep, Option<i32>),
    Incomplete,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GitStep {
    Refs,
    HeadRef,
    Revision,
    BundleCreate,
    BundleVerify,
    Clone,
    Fsck,
    Other,
}

fn git_step(args: &[&str]) -> GitStep {
    match args {
        ["for-each-ref", ..] => GitStep::Refs,
        ["symbolic-ref", ..] => GitStep::HeadRef,
        ["rev-parse", ..] => GitStep::Revision,
        ["bundle", "create", ..] => GitStep::BundleCreate,
        ["bundle", "verify", ..] => GitStep::BundleVerify,
        ["clone", ..] => GitStep::Clone,
        ["fsck", ..] => GitStep::Fsck,
        _ => GitStep::Other,
    }
}

/// Keep canonical paths for native filesystem checks. At the Git boundary
/// Windows accepts ordinary drive paths; reject UNC/device/ambiguous paths
/// rather than silently changing their meaning.
fn git_path(path: &Path) -> Result<String, CaptureError> {
    let value = path.to_str().ok_or(CaptureError::InvalidSelection)?;
    #[cfg(windows)]
    {
        use std::path::{Component, Prefix};
        if !matches!(
            path.components().next(),
            Some(Component::Prefix(p))
                if matches!(p.kind(), Prefix::Disk(_) | Prefix::VerbatimDisk(_))
        ) || !path.is_absolute()
        {
            return Err(CaptureError::InvalidSelection);
        }
        let value = value.strip_prefix(r"\\?\").unwrap_or(value);
        if value.encode_utf16().count() >= 260
            || value
                .split(['\\', '/'])
                .any(|part| part.ends_with(['.', ' ']))
        {
            return Err(CaptureError::InvalidSelection);
        }
        Ok(value.to_owned())
    }
    #[cfg(not(windows))]
    Ok(value.to_owned())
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

// Authenticated subprocesses may only read fixed GitHub repository URLs.
// The destination of a clone is locally constructed by mirror_selected.
fn authenticated_read_args(args: &[&str]) -> bool {
    let url = match args {
        ["ls-remote", "--refs", "--", url]
        | ["ls-remote", "--symref", "--", url, "HEAD"]
        | ["clone", "--mirror", "--no-local", "--", url, _] => *url,
        _ => return false,
    };
    url.strip_prefix("https://github.com/")
        .and_then(|path| path.strip_suffix(".git"))
        .is_some_and(crate::inventory::valid_path)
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
        self.run_configured(cwd, args, watch, None)
    }

    fn run_configured(
        &self,
        cwd: &Path,
        args: &[&str],
        watch: Option<&Path>,
        authorization: Option<&str>,
    ) -> Result<Vec<u8>, CaptureError> {
        if authorization.is_some() {
            if cwd != self.scratch || !authenticated_read_args(args) {
                return Err(CaptureError::InvalidSelection);
            }
            if let ["clone", .., destination] = args {
                let expected = self.scratch.join("mirror.git");
                if *destination != git_path(&expected)? || watch != Some(expected.as_path()) {
                    return Err(CaptureError::InvalidSelection);
                }
            }
        }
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
        let git_parent = self.git.parent().ok_or(CaptureError::InvalidSelection)?;
        let config = git_path(&self.scratch.join("empty-config"))?;
        let hooks = git_path(&self.scratch.join("hooks"))?;
        command
            .env("PATH", git_path(git_parent)?)
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", config)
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
            .arg(format!("core.hooksPath={hooks}"))
            .args(args);
        if cwd == self.scratch {
            // Git otherwise discovers a parent repository even for ls-remote.
            // Never inherit its URL rewrites, HTTP headers or credential settings.
            let canonical = fs::canonicalize(cwd).map_err(|_| CaptureError::InvalidSelection)?;
            let parent = canonical.parent().ok_or(CaptureError::InvalidSelection)?;
            let ceiling = git_path(parent)?;
            if ceiling.contains(if cfg!(windows) { ';' } else { ':' }) {
                return Err(CaptureError::InvalidSelection);
            }
            command.env("GIT_CEILING_DIRECTORIES", ceiling);
        }
        if let Some(header) = authorization {
            // Scope credentials to the exact HTTPS origin. Environment-only
            // config does not persist in the clone or appear in arguments.
            command
                .env("GIT_ALLOW_PROTOCOL", "https")
                .env("GIT_CONFIG_COUNT", "6")
                .env("GIT_CONFIG_KEY_0", "http.https://github.com/.extraHeader")
                .env("GIT_CONFIG_VALUE_0", header)
                .env("GIT_CONFIG_KEY_1", "http.followRedirects")
                .env("GIT_CONFIG_VALUE_1", "false")
                .env("GIT_CONFIG_KEY_2", "http.proxy")
                .env("GIT_CONFIG_VALUE_2", "")
                .env("GIT_CONFIG_KEY_3", "protocol.https.allow")
                .env("GIT_CONFIG_VALUE_3", "always")
                .env("GIT_CONFIG_KEY_4", "credential.helper")
                .env("GIT_CONFIG_VALUE_4", "")
                .env("GIT_CONFIG_KEY_5", "http.sslVerify")
                .env("GIT_CONFIG_VALUE_5", "true");
        }
        let mut child = command.spawn().map_err(|_| CaptureError::Io)?;
        loop {
            let oversize = || -> std::io::Result<bool> {
                Ok(stdout.metadata()?.len() > OUTPUT_LIMIT
                    || stderr.metadata()?.len() > OUTPUT_LIMIT
                    || match watch {
                        Some(path) => exceeds_budget(path, self.max_bundle)?,
                        None => false,
                    })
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
                        return Err(CaptureError::GitFailed(git_step(args), status.code()));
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

// Best-effort cap on the isolated acquisition tree, including pack files.
// This is not a filesystem quota or descendant-process containment.
fn exceeds_budget(path: &Path, limit: u64) -> std::io::Result<bool> {
    let meta = match fs::symlink_metadata(path) {
        Ok(meta) => meta,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(false),
        Err(error) => return Err(error),
    };
    if meta.is_file() {
        return Ok(meta.len() > limit);
    }
    let mut pending = vec![path.to_path_buf()];
    let mut bytes = 0u64;
    let mut entries = 0usize;
    while let Some(directory) = pending.pop() {
        let children = match fs::read_dir(directory) {
            Ok(children) => children,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
            Err(error) => return Err(error),
        };
        for entry in children {
            let entry = entry?;
            let meta = match fs::symlink_metadata(entry.path()) {
                Ok(meta) => meta,
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
                Err(error) => return Err(error),
            };
            entries += 1;
            if entries > 100_000 || meta.file_type().is_symlink() {
                return Ok(true);
            }
            if meta.is_dir() {
                pending.push(entry.path());
            } else {
                bytes = bytes.saturating_add(meta.len());
                if bytes > limit {
                    return Ok(true);
                }
            }
        }
    }
    Ok(false)
}

#[derive(Debug, Eq, PartialEq)]
struct RemoteRefs {
    refs: std::collections::BTreeMap<Vec<u8>, String>,
    head_ref: Vec<u8>,
    head_oid: String,
}

fn remote_refs(
    runner: &Runner,
    url: &str,
    authorization: Option<&str>,
) -> Result<RemoteRefs, CaptureError> {
    let listing = runner.run_configured(
        &runner.scratch,
        &["ls-remote", "--refs", "--", url],
        None,
        authorization,
    )?;
    let mut normalized = Vec::new();
    for line in listing
        .split(|b| *b == b'\n')
        .filter(|line| !line.is_empty())
    {
        let line = line.strip_suffix(b"\r").unwrap_or(line);
        let (oid, name) = split_tab(line)?;
        normalized.extend_from_slice(name);
        normalized.push(b' ');
        normalized.extend_from_slice(oid);
        normalized.push(b'\n');
    }
    let refs = crate::backup::parse_refs(&normalized).map_err(|_| CaptureError::Incomplete)?;
    let head = runner.run_configured(
        &runner.scratch,
        &["ls-remote", "--symref", "--", url, "HEAD"],
        None,
        authorization,
    )?;
    let mut head_ref = None;
    let mut head_oid = None;
    for line in head.split(|b| *b == b'\n').filter(|line| !line.is_empty()) {
        let line = line.strip_suffix(b"\r").unwrap_or(line);
        let (value, label) = split_tab(line)?;
        if label != b"HEAD" {
            return Err(CaptureError::Incomplete);
        }
        if let Some(reference) = value.strip_prefix(b"ref: ") {
            if head_ref.replace(reference.to_vec()).is_some() {
                return Err(CaptureError::Incomplete);
            }
        } else if head_oid.replace(value.to_vec()).is_some() {
            return Err(CaptureError::Incomplete);
        }
    }
    let head_ref = head_ref.ok_or(CaptureError::Incomplete)?;
    let head_oid = String::from_utf8(head_oid.ok_or(CaptureError::Incomplete)?)
        .map_err(|_| CaptureError::Incomplete)?;
    if refs.get(&head_ref) != Some(&head_oid) {
        return Err(CaptureError::Incomplete);
    }
    Ok(RemoteRefs {
        refs,
        head_ref,
        head_oid,
    })
}

fn split_tab(line: &[u8]) -> Result<(&[u8], &[u8]), CaptureError> {
    let mut fields = line.split(|b| *b == b'\t');
    let first = fields.next().ok_or(CaptureError::Incomplete)?;
    let second = fields.next().ok_or(CaptureError::Incomplete)?;
    if fields.next().is_some() {
        return Err(CaptureError::Incomplete);
    }
    Ok((first, second))
}

// Shared acquisition path. Only the fixed-origin production wrapper or
// synthetic local-transport test can supply a remote endpoint.
fn mirror_selected(
    git: &Path,
    scratch: &Path,
    url: &str,
    authorization: Option<&str>,
    max_bundle: u64,
    timeout: Duration,
) -> Result<tempfile::TempDir, CaptureError> {
    if !git.is_absolute()
        || !scratch.is_absolute()
        || !ordinary(scratch, true)
        || max_bundle == 0
        || max_bundle > 1024 * 1024 * 1024
        || timeout.is_zero()
        || timeout > Duration::from_secs(300)
    {
        return Err(CaptureError::InvalidSelection);
    }
    let git = fs::canonicalize(git).map_err(|_| CaptureError::InvalidSelection)?;
    if !ordinary(&git, false) {
        return Err(CaptureError::InvalidSelection);
    }
    if !crate::private_root::backup_root_allowed(scratch) {
        return Err(CaptureError::InvalidSelection);
    }
    let stage = tempfile::Builder::new()
        .prefix("remote-mirror-")
        .tempdir_in(scratch)
        .map_err(|_| CaptureError::Io)?;
    File::create(stage.path().join("empty-config")).map_err(|_| CaptureError::Io)?;
    fs::create_dir(stage.path().join("hooks")).map_err(|_| CaptureError::Io)?;
    let runner = Runner {
        git,
        scratch: stage.path().to_path_buf(),
        deadline: Instant::now() + timeout,
        max_bundle,
    };
    let before = remote_refs(&runner, url, authorization)?;
    let mirror = stage.path().join("mirror.git");
    let mirror_arg = git_path(&mirror)?;
    runner.run_configured(
        stage.path(),
        &["clone", "--mirror", "--no-local", "--", url, &mirror_arg],
        Some(&mirror),
        authorization,
    )?;
    runner.run(&mirror, &["fsck", "--full"], None)?;
    let local =
        crate::backup::parse_refs(&runner.refs(&mirror)?).map_err(|_| CaptureError::Incomplete)?;
    let head = runner.run(&mirror, &["symbolic-ref", "-q", "HEAD"], None)?;
    let oid = runner.run(&mirror, &["rev-parse", "--verify", "HEAD"], None)?;
    let head = head.strip_suffix(b"\n").ok_or(CaptureError::Incomplete)?;
    let head = head.strip_suffix(b"\r").unwrap_or(head);
    let oid = std::str::from_utf8(&oid)
        .map_err(|_| CaptureError::Incomplete)?
        .trim_end_matches(['\r', '\n']);
    if local != before.refs
        || head != before.head_ref
        || oid != before.head_oid
        || remote_refs(&runner, url, authorization)? != before
    {
        return Err(CaptureError::Incomplete);
    }
    // The actual mirror configuration must not retain a credential.
    let config = fs::read(mirror.join("config")).map_err(|_| CaptureError::Io)?;
    if authorization.is_some_and(|header| {
        config
            .windows(header.len())
            .any(|window| window == header.as_bytes())
    }) {
        return Err(CaptureError::Incomplete);
    }
    Ok(stage)
}

pub(crate) fn acquire_github_mirror(
    git: &Path,
    scratch: &Path,
    path: &str,
    wiki: bool,
    authorization: &str,
) -> Result<tempfile::TempDir, CaptureError> {
    if !crate::inventory::valid_path(path) || !authorization.starts_with("Authorization: Basic ") {
        return Err(CaptureError::InvalidSelection);
    }
    let suffix = if wiki { ".wiki.git" } else { ".git" };
    mirror_selected(
        git,
        scratch,
        &format!("https://github.com/{path}{suffix}"),
        Some(authorization),
        1024 * 1024 * 1024,
        Duration::from_secs(120),
    )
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
    // A promisor pack may intentionally omit reachable objects. Never attempt
    // to turn a partial clone into a complete bundle by lazy acquisition.
    let packs = gitdir.join("objects/pack");
    match fs::symlink_metadata(&packs) {
        Ok(_) if ordinary(&packs, true) => {
            for (index, entry) in fs::read_dir(&packs)
                .map_err(|_| CaptureError::Incomplete)?
                .enumerate()
            {
                let entry = entry.map_err(|_| CaptureError::Incomplete)?;
                if index >= 100000
                    || entry
                        .path()
                        .extension()
                        .is_some_and(|ext| ext == "promisor")
                {
                    return Err(CaptureError::Incomplete);
                }
            }
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        _ => return Err(CaptureError::Incomplete),
    }
    let parent = destination.parent().ok_or(CaptureError::InvalidSelection)?;
    if !crate::private_root::backup_root_allowed(parent) {
        return Err(CaptureError::InvalidSelection);
    }
    let parent = fs::canonicalize(parent).map_err(|_| CaptureError::InvalidSelection)?;
    let dest = parent.join(
        destination
            .file_name()
            .ok_or(CaptureError::InvalidSelection)?,
    );
    if dest.starts_with(&source) || source.starts_with(&dest) {
        return Err(CaptureError::InvalidSelection);
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        fs::DirBuilder::new()
            .mode(0o700)
            .create(&dest)
            .map_err(|_| CaptureError::Io)?;
    }
    #[cfg(not(unix))]
    fs::create_dir(&dest).map_err(|_| CaptureError::Io)?;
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
    // Inspect the selected config as a file from isolated scratch, not as
    // a discovered repository. Do not follow includes or read values.
    let config_path = git_path(&gitdir.join("config"))?;
    let config_keys = runner.run(
        scratch.path(),
        &[
            "config",
            "--file",
            &config_path,
            "--no-includes",
            "--name-only",
            "--list",
            "-z",
        ],
        None,
    )?;
    if config_keys.split(|byte| *byte == 0).any(|key| {
        let key = key.to_ascii_lowercase();
        key == b"extensions.partialclone"
            || key == b"extensions.worktreeconfig"
            || key == b"core.worktree"
            || key == b"core.alternaterefscommand"
            || key == b"core.alternaterefsprefixes"
            || key == b"uploadpack.packobjectshook"
            || key.starts_with(b"include.")
            || key.starts_with(b"includeif.")
            || key.starts_with(b"fsck.")
            || key.starts_with(b"fetch.fsck.")
            || key.starts_with(b"receive.fsck.")
            || (key.starts_with(b"remote.")
                && (key.ends_with(b".promisor") || key.ends_with(b".partialclonefilter")))
    }) {
        return Err(CaptureError::Incomplete);
    }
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
    let bundle_arg = git_path(&bundle)?;
    runner.run(
        &source,
        &["bundle", "create", &bundle_arg, "--all"],
        Some(&bundle),
    )?;
    runner.run(&source, &["bundle", "verify", &bundle_arg], None)?;
    let digest = hash_artifact(&bundle, max_bundle).map_err(|_| CaptureError::Incomplete)?;
    let restore = scratch.path().join("restored.git");
    let restore_arg = git_path(&restore)?;
    runner.run(
        scratch.path(),
        &["clone", "--mirror", "--no-local", &bundle_arg, &restore_arg],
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

/// Rehearse a persisted, explicitly trusted bundle in a new private scratch
/// directory, without consulting the original repository. Never use an
/// untrusted archive or an unsigned manifest as mutation authorization.
/// The restored mirror is temporary; no existing repository is overwritten.
/// Time/size bounds do not constrain descendant processes or restored disk use.
pub fn rehearse_trusted_bundle(
    git: &Path,
    capture: &Path,
    private_scratch: &Path,
    max_bundle: u64,
    timeout: Duration,
) -> Result<BundleEvidence, CaptureError> {
    rehearse_bundle_inner(git, capture, private_scratch, max_bundle, timeout, false)
        .map(|(evidence, _)| evidence)
}

pub(crate) fn rehearse_bundle_lfs(
    git: &Path,
    capture: &Path,
    private_scratch: &Path,
) -> Result<std::collections::BTreeMap<String, u64>, CaptureError> {
    rehearse_bundle_inner(
        git,
        capture,
        private_scratch,
        1024 * 1024 * 1024,
        Duration::from_secs(120),
        true,
    )
    .map(|(_, pointers)| pointers)
}

type RehearsedBundle = (BundleEvidence, std::collections::BTreeMap<String, u64>);

fn rehearse_bundle_inner(
    git: &Path,
    capture: &Path,
    private_scratch: &Path,
    max_bundle: u64,
    timeout: Duration,
    scan_lfs: bool,
) -> Result<RehearsedBundle, CaptureError> {
    if !git.is_absolute()
        || !capture.is_absolute()
        || !private_scratch.is_absolute()
        || max_bundle == 0
        || max_bundle > 1024 * 1024 * 1024
        || timeout.is_zero()
        || timeout > Duration::from_secs(300)
        || !ordinary(capture, true)
        || !ordinary(private_scratch, true)
    {
        return Err(CaptureError::InvalidSelection);
    }
    let git = fs::canonicalize(git).map_err(|_| CaptureError::InvalidSelection)?;
    let capture = fs::canonicalize(capture).map_err(|_| CaptureError::InvalidSelection)?;
    let private_scratch =
        fs::canonicalize(private_scratch).map_err(|_| CaptureError::InvalidSelection)?;
    if !ordinary(&git, false) || private_scratch.starts_with(&capture) {
        return Err(CaptureError::InvalidSelection);
    }
    let manifest_path = capture.join("capture.json");
    let source_bundle = capture.join("repository.bundle");
    if !ordinary(&manifest_path, false) || !ordinary(&source_bundle, false) {
        return Err(CaptureError::InvalidSelection);
    }
    if !crate::private_root::backup_root_allowed(&private_scratch) {
        return Err(CaptureError::InvalidSelection);
    }
    let deadline = Instant::now() + timeout;
    let manifest = CaptureManifest::read(&manifest_path).map_err(|_| CaptureError::Incomplete)?;
    let scratch = tempfile::Builder::new()
        .prefix("rehearsal-")
        .tempdir_in(private_scratch)
        .map_err(|_| CaptureError::Io)?;
    File::create(scratch.path().join("empty-config")).map_err(|_| CaptureError::Io)?;
    fs::create_dir(scratch.path().join("hooks")).map_err(|_| CaptureError::Io)?;
    let bundle = scratch.path().join("repository.bundle");
    let mut input = File::open(source_bundle).map_err(|_| CaptureError::Io)?;
    let mut output = File::create(&bundle).map_err(|_| CaptureError::Io)?;
    let mut total = 0u64;
    let mut buf = [0u8; 64 * 1024];
    loop {
        if Instant::now() >= deadline {
            return Err(CaptureError::Timeout);
        }
        let n = input.read(&mut buf).map_err(|_| CaptureError::Io)?;
        if n == 0 {
            break;
        }
        total = total.checked_add(n as u64).ok_or(CaptureError::Oversized)?;
        if total > max_bundle {
            return Err(CaptureError::Oversized);
        }
        output.write_all(&buf[..n]).map_err(|_| CaptureError::Io)?;
    }
    output.sync_all().map_err(|_| CaptureError::Io)?;
    drop(output);
    manifest
        .verify_file(&bundle, max_bundle)
        .map_err(|_| CaptureError::Incomplete)?;
    let runner = Runner {
        git,
        scratch: scratch.path().to_path_buf(),
        deadline,
        max_bundle,
    };
    let restore = scratch.path().join("restored.git");
    let bundle_arg = git_path(&bundle)?;
    let restore_arg = git_path(&restore)?;
    runner.run(
        scratch.path(),
        &["clone", "--mirror", "--no-local", &bundle_arg, &restore_arg],
        None,
    )?;
    runner.run(&restore, &["bundle", "verify", &bundle_arg], None)?;
    runner.run(&restore, &["fsck", "--full"], None)?;
    let refs = runner.refs(&restore)?;
    let head_ref = runner.run(&restore, &["symbolic-ref", "-q", "HEAD"], None)?;
    let head_ref = head_ref
        .strip_suffix(b"\n")
        .ok_or(CaptureError::Incomplete)?;
    let head_ref = head_ref.strip_suffix(b"\r").unwrap_or(head_ref);
    let head_oid = runner.run(&restore, &["rev-parse", "--verify", "HEAD"], None)?;
    let head_oid = std::str::from_utf8(&head_oid)
        .map_err(|_| CaptureError::Incomplete)?
        .trim_end_matches(['\r', '\n']);
    manifest
        .verify_restored(&refs, head_ref, head_oid)
        .and_then(|()| manifest.verify_file(&bundle, max_bundle))
        .map_err(|_| CaptureError::Incomplete)?;
    let pointers = if scan_lfs {
        scan_lfs_pointers(&runner, &restore)?
    } else {
        std::collections::BTreeMap::new()
    };
    Ok((manifest.evidence, pointers))
}

/// Enumerate small Git blobs in the isolated mirror, not the working tree.
// Includes all locally present objects; no claim about hidden remote refs.
pub(crate) fn lfs_pointers(
    git: &Path,
    stage: &Path,
) -> Result<std::collections::BTreeMap<String, u64>, CaptureError> {
    let git = fs::canonicalize(git).map_err(|_| CaptureError::InvalidSelection)?;
    let runner = Runner {
        git,
        scratch: stage.to_path_buf(),
        deadline: Instant::now() + Duration::from_secs(120),
        max_bundle: 1024 * 1024 * 1024,
    };
    scan_lfs_pointers(&runner, &stage.join("mirror.git"))
}

fn scan_lfs_pointers(
    runner: &Runner,
    mirror: &Path,
) -> Result<std::collections::BTreeMap<String, u64>, CaptureError> {
    let listing = runner.run(
        mirror,
        &[
            "cat-file",
            "--batch-all-objects",
            "--batch-check=%(objectname) %(objecttype) %(objectsize)",
        ],
        None,
    )?;
    let listing = std::str::from_utf8(&listing).map_err(|_| CaptureError::Incomplete)?;
    let mut wanted = std::collections::BTreeMap::new();
    let mut candidates = 0usize;
    for line in listing.lines() {
        let fields: Vec<_> = line.split_ascii_whitespace().collect();
        if fields.len() != 3 {
            return Err(CaptureError::Incomplete);
        }
        let size = fields[2]
            .parse::<u64>()
            .map_err(|_| CaptureError::Incomplete)?;
        if fields[1] != "blob" || size > 1024 {
            continue;
        }
        candidates += 1;
        if candidates > 4096
            || !matches!(fields[0].len(), 40 | 64)
            || !fields[0]
                .bytes()
                .all(|b| b.is_ascii_digit() || matches!(b, b'a'..=b'f'))
        {
            return Err(CaptureError::Oversized);
        }
        let bytes = runner.run(mirror, &["cat-file", "blob", fields[0]], None)?;
        if bytes.len() as u64 != size {
            return Err(CaptureError::Incomplete);
        }
        if let Some(pointer) =
            crate::lfs_capture::parse_pointer(&bytes).map_err(|_| CaptureError::Incomplete)?
        {
            crate::lfs_capture::insert_pointer(&mut wanted, pointer)
                .map_err(|_| CaptureError::Incomplete)?;
        }
    }
    Ok(wanted)
}

/// Rehearse only caller-trusted persisted capture, never a live repository.
/// Returned bytes/ref checks do not authenticate the original capture.
pub fn rehearsal_report(
    git: &Path,
    capture: &Path,
    scratch: &Path,
) -> Result<serde_json::Value, CaptureError> {
    let evidence = rehearse_trusted_bundle(
        git,
        capture,
        scratch,
        1024 * 1024 * 1024,
        Duration::from_secs(120),
    )?;
    Ok(serde_json::json!({
        "schema_version":1,
        "evidence":evidence,
        "capture_authenticated":false,
        "complete_backup":false,
        "retention_authorized":false,
        "remote_mutation":false
    }))
}

#[cfg(test)]
mod remote_tests {
    use super::*;

    #[test]
    fn authenticated_git_boundary_rejects_writes_and_non_github_origins() {
        let url = "https://github.com/fixture/repo.git";
        assert!(authenticated_read_args(&["ls-remote", "--refs", "--", url]));
        assert!(authenticated_read_args(&[
            "clone",
            "--mirror",
            "--no-local",
            "--",
            url,
            "mirror.git"
        ]));
        assert!(!authenticated_read_args(&["push", "--mirror", url]));
        let scratch = tempfile::tempdir().unwrap();
        let runner = Runner {
            git: scratch.path().join("never-executed"),
            scratch: scratch.path().to_path_buf(),
            deadline: Instant::now() + Duration::from_secs(1),
            max_bundle: 1024,
        };
        assert!(matches!(
            runner.run_configured(
                scratch.path(),
                &["clone", "--mirror", "--no-local", "--", url, "outside.git"],
                None,
                Some("fixture-only"),
            ),
            Err(CaptureError::InvalidSelection)
        ));
        for hostile in [
            "https://github.com.evil.test/fixture/repo.git",
            "https://github.com@evil.test/fixture/repo.git",
            "https://github.com/fixture/../repo.git",
            "https://github.com/fixture/repo.git?query",
            "file:///fixture/repo.git",
        ] {
            assert!(!authenticated_read_args(&[
                "ls-remote",
                "--refs",
                "--",
                hostile
            ]));
        }
    }

    #[test]
    fn real_git_failed_clone_and_revision_preserve_step_and_exit_status() {
        let root = tempfile::tempdir().unwrap();
        let scratch = fs::canonicalize(root.path()).unwrap();
        let git = std::env::split_paths(&std::env::var_os("PATH").unwrap())
            .map(|p| p.join(if cfg!(windows) { "git.exe" } else { "git" }))
            .find(|p| p.is_file())
            .unwrap();
        File::create(scratch.join("empty-config")).unwrap();
        fs::create_dir(scratch.join("hooks")).unwrap();
        let runner = Runner {
            git: fs::canonicalize(git).unwrap(),
            scratch: scratch.clone(),
            deadline: Instant::now() + Duration::from_secs(60),
            max_bundle: 64 * 1024 * 1024,
        };
        let absent = git_path(&scratch.join("absent")).unwrap();
        let destination = scratch.join("never-cloned.git");
        let dest = git_path(&destination).unwrap();
        assert!(matches!(
            runner.run(&scratch, &["clone", "--mirror", &absent, &dest], None),
            Err(CaptureError::GitFailed(GitStep::Clone, Some(code))) if code != 0
        ));
        assert!(!destination.exists());
        let source = scratch.join("empty-repo");
        fs::create_dir(&source).unwrap();
        runner.run(&source, &["init", "-q"], None).unwrap();
        assert!(matches!(
            runner.run(&source, &["rev-parse", "--verify", "HEAD"], None),
            Err(CaptureError::GitFailed(GitStep::Revision, Some(code))) if code != 0
        ));
        assert!(source.join(".git").is_dir());
    }

    #[test]
    fn selected_remote_mirror_roundtrips_refs_and_head_without_source() {
        assert_eq!(std::env::var("GITHUB_ACTIONS").as_deref(), Ok("true"));
        let root = tempfile::tempdir().unwrap();
        let source = root.path().join("origin");
        fs::create_dir(&source).unwrap();
        let git = std::env::split_paths(&std::env::var_os("PATH").unwrap())
            .map(|p| p.join(if cfg!(windows) { "git.exe" } else { "git" }))
            .find(|p| p.is_file())
            .unwrap();
        let git = fs::canonicalize(git).unwrap();
        let run = |args: &[&str]| {
            let output = Command::new(&git)
                .current_dir(&source)
                .env("GIT_CONFIG_NOSYSTEM", "1")
                .env("GIT_CONFIG_GLOBAL", root.path().join("empty-config"))
                .args(args)
                .output()
                .unwrap();
            assert!(output.status.success());
        };
        File::create(root.path().join("empty-config")).unwrap();
        run(&["init", "-q", "-b", "main"]);
        run(&[
            "-c",
            "user.name=fixture",
            "-c",
            "user.email=fixture@example.invalid",
            "commit",
            "--allow-empty",
            "-qm",
            "initial",
        ]);
        run(&["tag", "v1"]);
        let scratch = fs::canonicalize(root.path()).unwrap();
        let url = git_path(&fs::canonicalize(&source).unwrap()).unwrap();
        // A parent repository must not rewrite the selected remote, even
        // when the user places scratch below that repository.
        let parent = scratch.join("parent");
        fs::create_dir(&parent).unwrap();
        let run_parent = |args: &[&str]| {
            let output = Command::new(&git)
                .current_dir(&parent)
                .env("GIT_CONFIG_NOSYSTEM", "1")
                .env("GIT_CONFIG_GLOBAL", root.path().join("empty-config"))
                .args(args)
                .output()
                .unwrap();
            assert!(output.status.success());
        };
        run_parent(&["init", "-q"]);
        let absent = git_path(&scratch.join("absent")).unwrap();
        let rewrite = format!("url.{absent}.insteadOf");
        run_parent(&["config", &rewrite, &url]);
        let stage = mirror_selected(
            &git,
            &parent,
            &url,
            None,
            64 * 1024 * 1024,
            Duration::from_secs(60),
        )
        .unwrap();
        let capture = scratch.join("capture");
        let evidence = capture_trusted_bundle(
            &git,
            &stage.path().join("mirror.git"),
            &capture,
            64 * 1024 * 1024,
            Duration::from_secs(60),
        )
        .unwrap();
        assert_eq!(evidence.exact_refs, 2);
        assert!(!evidence.complete_backup);
        drop(stage);
        fs::rename(source, scratch.join("offline")).unwrap();
        assert_eq!(
            rehearse_trusted_bundle(
                &git,
                &capture,
                &scratch,
                64 * 1024 * 1024,
                Duration::from_secs(60)
            )
            .unwrap(),
            evidence
        );
    }
}

#[cfg(all(test, windows))]
mod windows_tests {
    use super::*;

    #[test]
    fn git_boundary_refuses_device_and_ambiguous_paths() {
        assert_eq!(
            git_path(Path::new(r"\\?\C:\fixture\bundle")).unwrap(),
            r"C:\fixture\bundle"
        );
        assert!(git_path(Path::new(r"\\?\UNC\server\share\bundle")).is_err());
        assert!(git_path(Path::new(r"\\?\C:\fixture.\bundle")).is_err());
        assert!(git_path(Path::new(r"C:relative")).is_err());
    }
}
