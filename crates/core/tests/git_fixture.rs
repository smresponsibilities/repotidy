//! Disposable local repositories created only by the CI test process.
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

struct Fixture {
    _directory: tempfile::TempDir,
    root: PathBuf,
    repo: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        assert_eq!(std::env::var("GITHUB_ACTIONS").as_deref(), Ok("true"));
        let directory = tempfile::Builder::new()
            .prefix("repotidy-git-")
            .tempdir()
            .unwrap();
        let root = directory.path().to_path_buf();
        let repo = root.join("repo");
        fs::create_dir(&repo).unwrap();
        fs::write(root.join("empty-config"), "").unwrap();
        fs::create_dir(root.join("hooks")).unwrap();
        let fixture = Self {
            _directory: directory,
            root,
            repo,
        };
        fixture.git(&fixture.repo, &["init", "-q", "-b", "main"]);
        fixture.git(&fixture.repo, &["config", "user.name", "Fixture"]);
        fixture.git(
            &fixture.repo,
            &["config", "user.email", "fixture@example.invalid"],
        );
        fixture
    }

    fn command(&self, cwd: &Path, args: &[&str]) -> Command {
        let mut command = Command::new("git");
        for (name, _) in std::env::vars_os() {
            if name.to_string_lossy().starts_with("GIT_") {
                command.env_remove(name);
            }
        }
        command
            .current_dir(cwd)
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", self.root.join("empty-config"))
            .env("GIT_TERMINAL_PROMPT", "0")
            .env("GIT_OPTIONAL_LOCKS", "0")
            .env("LC_ALL", "C")
            .args(["-c", "core.autocrlf=false", "-c", "core.fsmonitor=false"])
            .arg("-c")
            .arg(format!(
                "core.hooksPath={}",
                self.root.join("hooks").display()
            ))
            .args(args);
        command
    }

    fn output(&self, cwd: &Path, args: &[&str]) -> Output {
        self.command(cwd, args).output().expect("run fixture git")
    }

    fn git(&self, cwd: &Path, args: &[&str]) -> Vec<u8> {
        let output = self.output(cwd, args);
        assert!(
            output.status.success(),
            "fixture git {:?}: {}",
            args,
            String::from_utf8_lossy(&output.stderr)
        );
        output.stdout
    }

    fn oid(&self, reference: &str) -> String {
        String::from_utf8(self.git(&self.repo, &["rev-parse", reference]))
            .unwrap()
            .trim()
            .to_owned()
    }

    fn commit(&self, message: &str, contents: &str) -> String {
        fs::write(self.repo.join("code.txt"), contents).unwrap();
        self.git(&self.repo, &["add", "code.txt"]);
        self.git(&self.repo, &["commit", "-qm", message]);
        self.oid("HEAD")
    }

    fn patch_id(&self, oid: &str) -> String {
        let patch = self.git(&self.repo, &["show", "--format=", oid]);
        let mut child = self
            .command(&self.repo, &["patch-id", "--stable"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        child.stdin.take().unwrap().write_all(&patch).unwrap();
        let output = child.wait_with_output().unwrap();
        assert!(output.status.success());
        String::from_utf8(output.stdout)
            .unwrap()
            .split_whitespace()
            .next()
            .unwrap()
            .to_owned()
    }

    fn refs(&self, path: &Path) -> Vec<u8> {
        self.git(path, &["for-each-ref", "--format=%(refname) %(objectname)"])
    }
}

#[test]
fn squash_ancestry_tree_and_later_commit() {
    let fixture = Fixture::new();
    fixture.commit("base", "x=0\n");
    fixture.git(&fixture.repo, &["switch", "-qc", "feature"]);
    fixture.commit("one", "x=1\n");
    let head = fixture.commit("two", "x=2\n");
    fixture.git(&fixture.repo, &["switch", "-q", "main"]);
    fixture.git(&fixture.repo, &["merge", "--squash", "feature"]);
    fixture.git(&fixture.repo, &["commit", "-qm", "squash"]);
    assert_eq!(
        fixture
            .output(
                &fixture.repo,
                &["merge-base", "--is-ancestor", &head, "main"]
            )
            .status
            .code(),
        Some(1)
    );
    assert_eq!(fixture.oid("feature^{tree}"), fixture.oid("main^{tree}"));
    fixture.git(&fixture.repo, &["switch", "-q", "feature"]);
    fixture.commit("later", "x=3\n");
    assert_ne!(fixture.oid("feature^{tree}"), fixture.oid("main^{tree}"));
}

#[test]
fn patch_id_whitespace_is_not_tree_equivalence() {
    let fixture = Fixture::new();
    let base = fixture.commit("base", "x=0\n");
    fixture.git(&fixture.repo, &["switch", "-qc", "spacing-a", &base]);
    let a = fixture.commit("spacing a", "x= 1\n");
    fixture.git(&fixture.repo, &["switch", "-qc", "spacing-b", &base]);
    let b = fixture.commit("spacing b", "x=  1\n");
    assert_eq!(fixture.patch_id(&a), fixture.patch_id(&b));
    assert_ne!(
        fixture.oid("spacing-a^{tree}"),
        fixture.oid("spacing-b^{tree}")
    );
}

#[test]
fn locked_worktree_and_untracked_bundle_exclusion() {
    let fixture = Fixture::new();
    fixture.commit("base", "x=0\n");
    fixture.git(&fixture.repo, &["tag", "-am", "fixture tag", "v1"]);
    let linked = fixture.root.join("linked worktree");
    let linked_arg = linked.to_str().unwrap();
    fixture.git(
        &fixture.repo,
        &["worktree", "add", "-q", "-b", "linked", linked_arg],
    );
    fixture.git(
        &fixture.repo,
        &["worktree", "lock", "--reason", "fixture", linked_arg],
    );
    fs::write(linked.join("untracked file"), "local only").unwrap();
    let worktrees = fixture.git(&fixture.repo, &["worktree", "list", "--porcelain", "-z"]);
    assert!(worktrees.split(|b| *b == 0).any(|s| s == b"locked fixture"));
    let parsed = repotidy_core::git_evidence::parse_worktrees(&worktrees).unwrap();
    assert_eq!(parsed.len(), 2);
    assert!(parsed.iter().any(|tree| tree.locked));
    let status = fixture.git(&linked, &["status", "--porcelain=v2", "-z"]);
    assert!(status.split(|b| *b == 0).any(|s| s == b"? untracked file"));
    let parsed = repotidy_core::git_evidence::parse_status(&status).unwrap();
    assert_eq!(parsed.untracked, 1);
    assert!(!parsed.clean_observed());
    let refs_before = fixture.refs(&fixture.repo);
    let bundle = fixture.root.join("all.bundle");
    let bundle_arg = bundle.to_str().unwrap();
    fixture.git(&fixture.repo, &["bundle", "create", bundle_arg, "--all"]);
    fixture.git(&fixture.repo, &["bundle", "verify", bundle_arg]);
    let digest = repotidy_core::backup::hash_artifact(&bundle, 64 * 1024 * 1024).unwrap();
    let restored = fixture.root.join("restored.git");
    fixture.git(
        &fixture.root,
        &[
            "clone",
            "-q",
            "--mirror",
            bundle_arg,
            restored.to_str().unwrap(),
        ],
    );
    assert_eq!(fixture.refs(&fixture.repo), fixture.refs(&restored));
    fixture.git(&restored, &["fsck", "--full"]);
    let evidence = repotidy_core::backup::verify_bundle_evidence(
        &bundle,
        &digest,
        64 * 1024 * 1024,
        &refs_before,
        &fixture.refs(&fixture.repo),
        &fixture.refs(&restored),
        [true, true],
    )
    .unwrap();
    assert!(evidence.git_objects_verified);
    assert!(!evidence.complete_backup);
    let tree = fixture.git(&restored, &["ls-tree", "-r", "--name-only", "linked"]);
    assert!(!String::from_utf8_lossy(&tree).contains("untracked file"));
}

#[test]
fn production_capture_restores_exact_refs_without_claiming_local_file_backup() {
    let fixture = Fixture::new();
    fixture.commit("base", "x=0\n");
    fixture.git(&fixture.repo, &["tag", "-am", "unique tag", "unique"]);
    fs::write(fixture.repo.join("untracked"), "not in bundle").unwrap();
    let git = std::env::split_paths(&std::env::var_os("PATH").unwrap())
        .map(|p| p.join(if cfg!(windows) { "git.exe" } else { "git" }))
        .find(|p| p.is_file())
        .unwrap();
    let git = fs::canonicalize(git).unwrap();
    let source = fs::canonicalize(&fixture.repo).unwrap();
    let dest = fs::canonicalize(&fixture.root).unwrap().join("backup");
    let evidence = repotidy_core::git_capture::capture_trusted_bundle(
        &git,
        &source,
        &dest,
        64 * 1024 * 1024,
        std::time::Duration::from_secs(60),
    )
    .unwrap();
    assert!(evidence.git_objects_verified);
    assert_eq!(evidence.exact_refs, 2);
    assert!(!evidence.complete_backup);
    assert!(!evidence.local_files_verified);
    assert!(dest.join("repository.bundle").is_file());
    let manifest =
        repotidy_core::backup::CaptureManifest::read(&dest.join("capture.json")).unwrap();
    assert_eq!(manifest.evidence, evidence);
    manifest
        .verify_file(&dest.join("repository.bundle"), 64 * 1024 * 1024)
        .unwrap();
    let mut changed = manifest.clone();
    changed.evidence.complete_backup = true;
    assert!(changed
        .verify_file(&dest.join("repository.bundle"), 64 * 1024 * 1024)
        .is_err());
    assert!(repotidy_core::git_capture::capture_trusted_bundle(
        &git,
        &source,
        &dest,
        64 * 1024 * 1024,
        std::time::Duration::from_secs(60)
    )
    .is_err());
}

/// A later rehearsal must work from the persisted capture alone.
#[test]
fn persisted_bundle_rehearsal_rejects_tampering_and_missing_refs() {
    use repotidy_core::git_capture::{capture_trusted_bundle, rehearse_trusted_bundle};
    use std::time::Duration;

    let fixture = Fixture::new();
    fixture.commit("base", "x=0\n");
    fixture.git(&fixture.repo, &["tag", "-am", "unique tag", "unique"]);
    let git = std::env::split_paths(&std::env::var_os("PATH").unwrap())
        .map(|p| p.join(if cfg!(windows) { "git.exe" } else { "git" }))
        .find(|p| p.is_file())
        .unwrap();
    let git = fs::canonicalize(git).unwrap();
    let root = fs::canonicalize(&fixture.root).unwrap();
    let source = fs::canonicalize(&fixture.repo).unwrap();
    let dest = root.join("capture");
    let scratch = root.join("scratch");
    fs::create_dir(&scratch).unwrap();
    let limit = 64 * 1024 * 1024;
    let timeout = Duration::from_secs(60);
    let evidence = capture_trusted_bundle(&git, &source, &dest, limit, timeout).unwrap();
    fs::rename(&source, root.join("offline-source")).unwrap();
    assert_eq!(
        rehearse_trusted_bundle(&git, &dest, &scratch, limit, timeout).unwrap(),
        evidence
    );
    assert_eq!(fs::read_dir(&scratch).unwrap().count(), 0);
    let manifest_path = dest.join("capture.json");
    let original = fs::read(&manifest_path).unwrap();
    let mut changed = repotidy_core::backup::CaptureManifest::read(&manifest_path).unwrap();
    changed
        .refs
        .retain(|row| row.name_hex == changed.head_ref_hex);
    changed.evidence.exact_refs = 1;
    fs::write(&manifest_path, serde_json::to_vec(&changed).unwrap()).unwrap();
    assert!(rehearse_trusted_bundle(&git, &dest, &scratch, limit, timeout).is_err());
    fs::write(&manifest_path, original).unwrap();
    let bundle = dest.join("repository.bundle");
    let original = fs::read(&bundle).unwrap();
    let mut corrupted = original.clone();
    corrupted[0] ^= 1;
    fs::write(&bundle, corrupted).unwrap();
    assert!(rehearse_trusted_bundle(&git, &dest, &scratch, limit, timeout).is_err());
    fs::write(&bundle, original).unwrap();
    assert!(rehearse_trusted_bundle(&git, &dest, &scratch, 1, timeout).is_err());
    assert_eq!(fs::read_dir(&scratch).unwrap().count(), 0);
    assert_eq!(
        rehearse_trusted_bundle(&git, &dest, &scratch, limit, timeout).unwrap(),
        evidence
    );
}

/// Actual Git capture pair, encrypted, with source offline and independent fsck.
#[test]
fn encrypted_git_pair_rehearsal_requires_trusted_git() {
    use repotidy_core::backup_manifest::Component;
    use repotidy_core::backup_stream::StreamError;
    use repotidy_core::backup_transaction::{capture_selected, rehearse_selected, rehearse_selected_with_git};
    use repotidy_core::git_capture::capture_trusted_bundle;
    use repotidy_core::local_archive::{pack_tree, TreeScope};
    use std::collections::BTreeMap;
    use std::time::Duration;
    use zeroize::Zeroizing;

    let fixture = Fixture::new();
    fixture.commit("base", "x=0\n");
    let git = std::env::split_paths(&std::env::var_os("PATH").unwrap())
        .map(|p| p.join(if cfg!(windows) { "git.exe" } else { "git" }))
        .find(|p| p.is_file())
        .unwrap();
    let git = fs::canonicalize(git).unwrap();
    let root = fs::canonicalize(&fixture.root).unwrap();
    let source = fs::canonicalize(&fixture.repo).unwrap();
    let captured = root.join("capture-pair");
    capture_trusted_bundle(&git, &source, &captured, 64 * 1024 * 1024, Duration::from_secs(60)).unwrap();
    let archive = pack_tree(&captured, &root, TreeScope::GitCapturePair).unwrap();
    let dest = root.join("encrypted");
    let snapshot = [8; 32];
    let mut keys = BTreeMap::new();
    let manifest = capture_selected(snapshot, &dest, &[(Component::GitObjects, archive.path())], |id, key| {
        keys.insert(*id, Zeroizing::new(*key));
        Ok(())
    }).unwrap();
    drop(archive);
    fs::rename(&source, root.join("offline-source")).unwrap();
    let load = |id: &[u8; 32]| keys.get(id).map(|key| Zeroizing::new(**key)).ok_or(StreamError::Recovery);
    assert!(rehearse_selected(snapshot, &dest, &root, load).is_err());
    assert_eq!(rehearse_selected_with_git(snapshot, &dest, &root, &git, load).unwrap(), manifest);
}
