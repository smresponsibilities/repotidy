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
    use repotidy_core::backup_transaction::{
        capture_selected, rehearse_selected, rehearse_selected_with_git,
    };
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
    capture_trusted_bundle(
        &git,
        &source,
        &captured,
        64 * 1024 * 1024,
        Duration::from_secs(60),
    )
    .unwrap();
    let archive = pack_tree(&captured, &root, TreeScope::GitCapturePair).unwrap();
    let dest = root.join("encrypted");
    let snapshot = [8; 32];
    let mut keys = BTreeMap::new();
    let manifest = capture_selected(
        snapshot,
        &dest,
        &[(Component::GitObjects, archive.path())],
        |id, key| {
            keys.insert(*id, Zeroizing::new(*key));
            Ok(())
        },
    )
    .unwrap();
    drop(archive);
    fs::rename(&source, root.join("offline-source")).unwrap();
    let load = |id: &[u8; 32]| {
        keys.get(id)
            .map(|key| Zeroizing::new(**key))
            .ok_or(StreamError::Recovery)
    };
    assert!(rehearse_selected(snapshot, &dest, &root, load).is_err());
    assert_eq!(
        rehearse_selected_with_git(snapshot, &dest, &root, &git, load).unwrap(),
        manifest
    );
}

/// Complete supported local backup journey using real Git, SQLite and archives.
/// Release and forge inputs are explicitly synthetic bytes, not remote exports.
#[test]
fn e2e_encrypted_repository_lifecycle() {
    use repotidy_core::backup::hash_artifact;
    use repotidy_core::backup_manifest::Component;
    use repotidy_core::backup_stream::StreamError;
    use repotidy_core::backup_transaction::{capture_selected, rehearse_selected_with_git};
    use repotidy_core::git_capture::capture_trusted_bundle;
    use repotidy_core::inventory::RepoId;
    use repotidy_core::ledger::{ContributionEvent, EventKind, Ledger};
    use repotidy_core::local_archive::{pack_tree, TreeScope};
    use repotidy_core::recovery_export::{export_keys, RecoveredKeys};
    use std::collections::BTreeMap;
    use std::time::Duration;
    use zeroize::Zeroizing;

    let fixture = Fixture::new();
    fixture.commit("base", "x=0\n");
    fixture.git(&fixture.repo, &["tag", "-am", "fixture", "v1"]);
    fixture.git(&fixture.repo, &["switch", "-qc", "feature"]);
    fixture.commit("feature", "x=1\n");
    fs::write(fixture.repo.join("code.txt"), "dirty").unwrap();
    fs::write(fixture.repo.join("untracked"), "local only").unwrap();
    let git = std::env::split_paths(&std::env::var_os("PATH").unwrap())
        .map(|p| p.join(if cfg!(windows) { "git.exe" } else { "git" }))
        .find(|p| p.is_file())
        .unwrap();
    let git = fs::canonicalize(git).unwrap();
    let root = fs::canonicalize(&fixture.root).unwrap();
    let source = fs::canonicalize(&fixture.repo).unwrap();
    let pair = root.join("pair");
    capture_trusted_bundle(
        &git,
        &source,
        &pair,
        64 * 1024 * 1024,
        Duration::from_secs(60),
    )
    .unwrap();
    let git_archive = pack_tree(&pair, &root, TreeScope::GitCapturePair).unwrap();
    let working = pack_tree(&source, &root, TreeScope::WorkingTree).unwrap();
    let git_dir = pack_tree(&source.join(".git"), &root, TreeScope::GitDirectory).unwrap();
    let lfs = root.join("lfs");
    let asset = root.join("asset");
    fs::write(&asset, b"synthetic asset").unwrap();
    let oid = hash_artifact(&asset, 1024).unwrap().sha256;
    let lfs_dir = lfs.join(&oid[..2]).join(&oid[2..4]);
    fs::create_dir_all(&lfs_dir).unwrap();
    fs::copy(&asset, lfs_dir.join(&oid)).unwrap();
    let lfs_archive = pack_tree(&lfs, &root, TreeScope::LfsObjects).unwrap();
    let ledger_file = root.join("ledger.db");
    let ledger_backup = root.join("ledger-backup.db");
    let mut ledger = Ledger::open(&ledger_file).unwrap();
    let upstream = RepoId::new("github.com", 1).unwrap();
    let workspace = RepoId::new("github.com", 2).unwrap();
    let project = RepoId::new("github.com", 3).unwrap();
    ledger
        .observe_upstream(&upstream, "fixture/upstream")
        .unwrap();
    ledger.attach_workspace(&workspace, &upstream).unwrap();
    ledger
        .record_contribution(&upstream, 7, &project, Some(&workspace))
        .unwrap();
    ledger
        .record_event(
            &upstream,
            7,
            &ContributionEvent {
                event_id: "fixture-merged".into(),
                kind: EventKind::Merged,
                head: None,
                observed_at: 1,
            },
        )
        .unwrap();
    ledger.retire_workspace(&workspace).unwrap();
    ledger.backup(&ledger_backup).unwrap();
    drop(ledger);
    let forge = root.join("forge.json");
    fs::write(&forge, br#"{"complete_backup":false,"scope":"synthetic"}"#).unwrap();
    let selected = [
        (Component::GitObjects, git_archive.path()),
        (Component::WorkingTree, working.path()),
        (Component::GitLocalState, git_dir.path()),
        (Component::Lfs, lfs_archive.path()),
        (Component::Ledger, ledger_backup.as_path()),
        (Component::ReleaseAssets, asset.as_path()),
        (Component::ForgeMetadata, forge.as_path()),
        (Component::Wiki, git_archive.path()),
    ];
    let interrupted = root.join("interrupted");
    let mut writes = 0;
    assert!(capture_selected([11; 32], &interrupted, &selected, |_, _| {
        writes += 1;
        if writes == 3 {
            Err(StreamError::Recovery)
        } else {
            Ok(())
        }
    })
    .is_err());
    assert!(!interrupted.join("manifest.sealed").exists());
    let destination = root.join("complete");
    let snapshot = [12; 32];
    let mut keys = BTreeMap::new();
    let manifest = capture_selected(snapshot, &destination, &selected, |id, key| {
        keys.insert(*id, Zeroizing::new(*key));
        Ok(())
    })
    .unwrap();
    assert!(manifest.missing(&snapshot).unwrap().is_empty());
    let load = |id: &[u8; 32]| {
        keys.get(id)
            .map(|key| Zeroizing::new(**key))
            .ok_or(StreamError::Recovery)
    };
    let package = export_keys(&manifest, load).unwrap();
    drop(keys);
    drop(git_archive);
    drop(working);
    drop(git_dir);
    drop(lfs_archive);
    fs::rename(&source, root.join("offline-source")).unwrap();
    fs::remove_file(ledger_backup).unwrap();
    fs::remove_file(asset).unwrap();
    fs::remove_file(forge).unwrap();
    let recovered =
        RecoveredKeys::bootstrap(&snapshot, &package.ciphertext, &package.recovery_key).unwrap();
    let load = |id: &[u8; 32]| recovered.load(id);
    let verified = rehearse_selected_with_git(snapshot, &destination, &root, &git, load).unwrap();
    recovered.validate_manifest(&verified).unwrap();
    assert_eq!(verified, manifest);
    let prior = fs::read(destination.join("manifest.sealed")).unwrap();
    assert!(capture_selected(
        snapshot,
        &destination,
        &[(Component::Ledger, ledger_file.as_path())],
        |_, _| Ok(())
    )
    .is_err());
    assert_eq!(
        fs::read(destination.join("manifest.sealed")).unwrap(),
        prior
    );
    let tampered = destination.join("working-tree.sealed");
    let mut bytes = fs::read(&tampered).unwrap();
    let last = bytes.len() - 1;
    bytes[last] ^= 1;
    fs::write(tampered, bytes).unwrap();
    assert!(rehearse_selected_with_git(snapshot, &destination, &root, &git, load).is_err());
}

#[test]
fn encrypted_bound_lfs_rehearses_without_source_and_refuses_missing_objects() {
    use repotidy_core::backup_manifest::Component;
    use repotidy_core::backup_stream::StreamError;
    use repotidy_core::backup_transaction::{capture_rehearsed_report, rehearse_selected_with_git};
    use std::cell::RefCell;
    use std::collections::BTreeMap;
    use zeroize::Zeroizing;

    let fixture = Fixture::new();
    let root = fs::canonicalize(&fixture.root).unwrap();
    let source = fs::canonicalize(&fixture.repo).unwrap();
    let git = std::env::split_paths(&std::env::var_os("PATH").unwrap())
        .map(|p| p.join(if cfg!(windows) { "git.exe" } else { "git" }))
        .find(|p| p.is_file())
        .unwrap();
    let git = fs::canonicalize(git).unwrap();
    let asset = root.join("asset");
    fs::write(&asset, b"lfs fixture").unwrap();
    let digest = repotidy_core::backup::hash_artifact(&asset, 1024).unwrap();
    let oid = digest.sha256;
    let pointer = format!(
        "version https://git-lfs.github.com/spec/v1\noid sha256:{oid}\nsize {}\n",
        digest.bytes
    );
    fixture.commit("pointer", &pointer);
    let objects = root.join("objects");
    let folder = objects.join(&oid[..2]).join(&oid[2..4]);
    fs::create_dir_all(&folder).unwrap();
    let file = folder.join(&oid);
    let keys = RefCell::new(BTreeMap::new());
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
    let plan = serde_json::json!({"schema_version":1,"artifacts":[
        {"component":"git_objects","path":source,"format":"git_bundle"},
        {"component":"lfs","path":objects,"format":"lfs_bound_objects"}
    ]})
    .to_string();
    let missing = root.join("missing");
    assert!(capture_rehearsed_report(
        [50; 32],
        (&missing, &root, &git),
        plan.as_bytes(),
        save,
        load,
    )
    .is_err());
    assert!(!missing.exists());
    assert!(keys.borrow().is_empty());
    fs::copy(&asset, &file).unwrap();
    let destination = root.join("bound");
    let snapshot = [54; 32];
    let report = capture_rehearsed_report(
        snapshot,
        (&destination, &root, &git),
        plan.as_bytes(),
        save,
        load,
    )
    .unwrap();
    assert_eq!(report["selected_git_lfs_pointer_set_verified"], true);
    assert_eq!(report["retention_authorized"], false);
    fs::rename(source, root.join("offline-source")).unwrap();
    fs::remove_dir_all(objects).unwrap();
    let recovered = rehearse_selected_with_git(snapshot, &destination, &root, &git, load).unwrap();
    assert!(recovered.semantic_components.contains(&Component::Lfs));
}

#[test]
fn real_partial_clone_and_promisor_config_refuse_complete_capture() {
    use repotidy_core::git_capture::{capture_trusted_bundle, CaptureError};
    use std::time::Duration;

    let fixture = Fixture::new();
    fixture.commit("base", "fixture blob\n");
    fixture.git(&fixture.repo, &["config", "uploadpack.allowFilter", "true"]);
    fixture.git(
        &fixture.repo,
        &["config", "uploadpack.allowAnySHA1InWant", "true"],
    );
    let clone = fixture.root.join("partial");
    let output = fixture
        .command(
            &fixture.root,
            &[
                "clone",
                "--no-local",
                "--filter=blob:none",
                "--no-checkout",
                fixture.repo.to_str().unwrap(),
                clone.to_str().unwrap(),
            ],
        )
        .env("GIT_ALLOW_PROTOCOL", "file")
        .output()
        .unwrap();
    assert!(output.status.success(), "{:?}", output.stderr);
    assert_eq!(
        fixture.git(
            &clone,
            &["config", "--local", "--get", "remote.origin.promisor"]
        ),
        b"true\n"
    );
    let missing = fixture
        .command(
            &clone,
            &["rev-list", "--objects", "--all", "--missing=print"],
        )
        .env("GIT_NO_LAZY_FETCH", "1")
        .output()
        .unwrap();
    assert!(missing.status.success());
    assert!(missing
        .stdout
        .split(|b| *b == b'\n')
        .any(|row| row.starts_with(b"?")));
    let git = std::env::split_paths(&std::env::var_os("PATH").unwrap())
        .map(|p| p.join(if cfg!(windows) { "git.exe" } else { "git" }))
        .find(|p| p.is_file())
        .unwrap();
    let git = fs::canonicalize(git).unwrap();
    let root = fs::canonicalize(&fixture.root).unwrap();
    let clone = fs::canonicalize(&clone).unwrap();
    let source = fs::canonicalize(&fixture.repo).unwrap();
    let limit = 64 * 1024 * 1024;
    let timeout = Duration::from_secs(60);
    let destination = root.join("partial-capture");
    let refs = fixture.refs(&clone);
    assert_eq!(
        capture_trusted_bundle(&git, &clone, &destination, limit, timeout),
        Err(CaptureError::Incomplete)
    );
    assert!(!destination.exists());
    assert_eq!(fixture.refs(&clone), refs);

    // Configuration-only partial selection must also fail, even if all
    // local objects happen to be available right now.
    fixture.git(
        &fixture.repo,
        &["config", "remote.fixture.promisor", "true"],
    );
    let destination = root.join("config-capture");
    assert_eq!(
        capture_trusted_bundle(&git, &source, &destination, limit, timeout),
        Err(CaptureError::Incomplete)
    );
    assert!(!destination.join("capture.json").exists());
    assert!(!destination.join("repository.bundle").exists());
}

#[test]
fn local_capture_refuses_external_config_and_integrity_overrides() {
    use repotidy_core::git_capture::{capture_trusted_bundle, CaptureError};
    use std::time::Duration;

    let fixture = Fixture::new();
    fixture.commit("base", "fixture blob\n");
    let git = std::env::split_paths(&std::env::var_os("PATH").unwrap())
        .map(|p| p.join(if cfg!(windows) { "git.exe" } else { "git" }))
        .find(|p| p.is_file())
        .unwrap();
    let git = fs::canonicalize(git).unwrap();
    let root = fs::canonicalize(&fixture.root).unwrap();
    let source = fs::canonicalize(&fixture.repo).unwrap();
    let config = source.join(".git/config");
    let original = fs::read(&config).unwrap();
    let refs = fixture.refs(&source);
    for (index, extra) in [
        "\n[include]\n path = missing-config\n",
        "\n[includeIf \"gitdir:*\"]\n path = missing-config\n",
        "\n[core]\n alternateRefsCommand = fixture-not-executed\n",
        "\n[core]\n alternateRefsPrefixes = refs/heads\n",
        "\n[core]\n worktree = missing-worktree\n",
        "\n[extensions]\n worktreeConfig = true\n",
        "\n[uploadpack]\n packObjectsHook = fixture-not-executed\n",
        "\n[fsck]\n skipList = missing-skip-list\n",
        "\n[fetch \"fsck\"]\n missingEmail = ignore\n",
        "\n[receive \"fsck\"]\n missingEmail = ignore\n",
    ]
    .into_iter()
    .enumerate()
    {
        let mut bytes = original.clone();
        bytes.extend_from_slice(extra.as_bytes());
        fs::write(&config, &bytes).unwrap();
        let destination = root.join(format!("blocked-config-{index}"));
        assert_eq!(
            capture_trusted_bundle(
                &git,
                &source,
                &destination,
                64 * 1024 * 1024,
                Duration::from_secs(60),
            ),
            Err(CaptureError::Incomplete)
        );
        assert_eq!(fs::read(&config).unwrap(), bytes);
        assert!(!destination.join("repository.bundle").exists());
        assert!(!destination.join("capture.json").exists());
        fs::write(&config, &original).unwrap();
    }
    assert_eq!(fixture.refs(&source), refs);
    assert!(capture_trusted_bundle(
        &git,
        &source,
        &root.join("clean-config"),
        64 * 1024 * 1024,
        Duration::from_secs(60),
    )
    .is_ok());
}

#[test]
fn unique_branch_and_tag_survive_capture_but_single_branch_is_local_only() {
    use repotidy_core::backup::{parse_refs, CaptureManifest};
    use repotidy_core::git_capture::capture_trusted_bundle;
    use std::time::Duration;

    let fixture = Fixture::new();
    let main = fixture.commit("base", "base\n");
    fixture.git(&fixture.repo, &["switch", "-qc", "unique"]);
    let unique = fixture.commit("unique work", "unique\n");
    assert_ne!(main, unique);
    fixture.git(&fixture.repo, &["tag", "-am", "unique tag", "unique-tag"]);
    fixture.git(&fixture.repo, &["switch", "-q", "main"]);
    let single = fixture.root.join("single");
    let source_arg = fixture.repo.to_str().unwrap();
    let single_arg = single.to_str().unwrap();
    let result = fixture
        .command(
            &fixture.root,
            &[
                "clone",
                "--no-local",
                "--single-branch",
                "--branch",
                "unique",
                "--no-tags",
                source_arg,
                single_arg,
            ],
        )
        .env("GIT_ALLOW_PROTOCOL", "file")
        .output()
        .unwrap();
    assert!(result.status.success(), "{:?}", result.stderr);
    fixture.git(
        &single,
        &[
            "remote",
            "set-url",
            "--push",
            "origin",
            "https://invalid.example/never-push",
        ],
    );
    let remote = fixture.git(&single, &["remote", "get-url", "origin"]);
    let push = fixture.git(&single, &["remote", "get-url", "--push", "origin"]);
    assert_ne!(remote, push);
    assert_eq!(push, b"https://invalid.example/never-push\n");
    let source_refs = parse_refs(&fixture.refs(&fixture.repo)).unwrap();
    let single_refs = parse_refs(&fixture.refs(&single)).unwrap();
    assert_eq!(source_refs.len(), 3);
    assert_eq!(source_refs[b"refs/heads/main".as_slice()], main);
    assert_eq!(source_refs[b"refs/heads/unique".as_slice()], unique);
    assert!(source_refs.contains_key(b"refs/tags/unique-tag".as_slice()));
    assert_eq!(single_refs.len(), 2);
    assert!(!single_refs.contains_key(b"refs/remotes/origin/main".as_slice()));
    assert!(!single_refs.contains_key(b"refs/tags/unique-tag".as_slice()));
    assert_eq!(single_refs[b"refs/heads/unique".as_slice()], unique);

    let git = std::env::split_paths(&std::env::var_os("PATH").unwrap())
        .map(|p| p.join(if cfg!(windows) { "git.exe" } else { "git" }))
        .find(|p| p.is_file())
        .unwrap();
    let git = fs::canonicalize(git).unwrap();
    let root = fs::canonicalize(&fixture.root).unwrap();
    let limit = 64 * 1024 * 1024;
    let timeout = Duration::from_secs(60);
    for (source, label, count) in [(&fixture.repo, "full", 3), (&single, "single-local", 2)] {
        let source = fs::canonicalize(source).unwrap();
        let dest = root.join(label);
        let before = fixture.refs(&source);
        let evidence = capture_trusted_bundle(&git, &source, &dest, limit, timeout).unwrap();
        assert!(evidence.git_objects_verified);
        assert_eq!(evidence.exact_refs, count);
        assert!(!evidence.complete_backup);
        assert!(!evidence.local_files_verified);
        assert!(!evidence.forge_metadata_verified);
        assert_eq!(fixture.refs(&source), before);
        let manifest = CaptureManifest::read(&dest.join("capture.json")).unwrap();
        assert_eq!(manifest.evidence, evidence);
    }
    assert_eq!(
        fixture.git(&single, &["remote", "get-url", "origin"]),
        remote
    );
    assert_eq!(
        fixture.git(&single, &["remote", "get-url", "--push", "origin"]),
        push
    );
}

// Real signing-tool fixture required on every supported native CI target.
// The private signing key is newly generated and never included in the repository.
#[test]
fn signed_commit_bundle_preserves_signature_and_exact_ref() {
    use repotidy_core::git_capture::capture_trusted_bundle;
    use std::time::Duration;

    let fixture = Fixture::new();
    let key = fixture.root.join("signing-fixture");
    let git = std::env::split_paths(&std::env::var_os("PATH").unwrap())
        .map(|p| p.join(if cfg!(windows) { "git.exe" } else { "git" }))
        .find(|p| p.is_file())
        .unwrap();
    // Git for Windows bundles OpenSSH; use the same executable for key
    // generation, signing and verification to avoid mixed implementations.
    let bundled = git
        .parent()
        .and_then(Path::parent)
        .map(|p| p.join("usr/bin/ssh-keygen.exe"));
    let ssh = bundled
        .filter(|p| cfg!(windows) && p.is_file())
        .or_else(|| {
            std::env::split_paths(&std::env::var_os("PATH").unwrap())
                .map(|p| {
                    p.join(if cfg!(windows) {
                        "ssh-keygen.exe"
                    } else {
                        "ssh-keygen"
                    })
                })
                .find(|p| p.is_file())
        })
        .expect("native CI requires SSH signing tools");
    let ssh = ssh.to_str().unwrap().replace('\\', "/");
    let status = Command::new(&ssh)
        .args(["-q", "-t", "ed25519", "-N", "", "-f"])
        .arg(&key)
        .status()
        .unwrap();
    assert!(status.success());
    let public = fs::read_to_string(key.with_extension("pub")).unwrap();
    let signers = fixture.root.join("allowed-signers");
    fs::write(
        &signers,
        format!("fixture@example.invalid {}", public.trim_end()),
    )
    .unwrap();
    fixture.git(&fixture.repo, &["config", "gpg.format", "ssh"]);
    fixture.git(&fixture.repo, &["config", "gpg.ssh.program", &ssh]);
    fixture.git(
        &fixture.repo,
        &["config", "user.signingkey", key.to_str().unwrap()],
    );
    fixture.git(
        &fixture.repo,
        &[
            "config",
            "gpg.ssh.allowedSignersFile",
            signers.to_str().unwrap(),
        ],
    );
    fs::write(fixture.repo.join("code.txt"), "signed fixture\n").unwrap();
    fixture.git(&fixture.repo, &["add", "code.txt"]);
    fixture.git(&fixture.repo, &["commit", "-q", "-S", "-m", "signed"]);
    let oid = fixture.oid("HEAD");
    fixture.git(&fixture.repo, &["verify-commit", &oid]);
    // Enable human signature decoration in local config. The product's
    // for-each-ref evidence must not depend on decorated log text.
    fixture.git(&fixture.repo, &["config", "log.showSignature", "true"]);

    let git = fs::canonicalize(git).unwrap();
    let root = fs::canonicalize(&fixture.root).unwrap();
    let source = fs::canonicalize(&fixture.repo).unwrap();
    let dest = root.join("capture");
    let evidence = capture_trusted_bundle(
        &git,
        &source,
        &dest,
        64 * 1024 * 1024,
        Duration::from_secs(60),
    )
    .unwrap();
    assert!(evidence.git_objects_verified);
    assert_eq!(evidence.exact_refs, 1);
    assert!(!evidence.complete_backup);
    // The fixture Git CLI receives ordinary native paths, not Windows
    // verbatim canonical path prefixes used by the filesystem boundary.
    let restored = fixture.root.join("restored");
    let bundle = fixture.root.join("capture").join("repository.bundle");
    let result = fixture
        .command(
            &fixture.root,
            &[
                "clone",
                "-q",
                "--mirror",
                bundle.to_str().unwrap(),
                restored.to_str().unwrap(),
            ],
        )
        .env("GIT_ALLOW_PROTOCOL", "file")
        .output()
        .unwrap();
    assert!(result.status.success(), "{:?}", result.stderr);
    assert_eq!(fixture.refs(&restored), fixture.refs(&source));
    let config = format!("gpg.ssh.allowedSignersFile={}", signers.display());
    let program = format!("gpg.ssh.program={ssh}");
    fixture.git(
        &restored,
        &[
            "-c",
            "gpg.format=ssh",
            "-c",
            &program,
            "-c",
            &config,
            "verify-commit",
            &oid,
        ],
    );
    let empty = fixture.root.join("empty-signers");
    fs::write(&empty, "").unwrap();
    let untrusted = format!("gpg.ssh.allowedSignersFile={}", empty.display());
    assert!(!fixture
        .output(
            &restored,
            &[
                "-c",
                "gpg.format=ssh",
                "-c",
                &program,
                "-c",
                &untrusted,
                "verify-commit",
                &oid,
            ],
        )
        .status
        .success());
    assert_eq!(
        fixture.git(&restored, &["cat-file", "commit", &oid]),
        fixture.git(&source, &["cat-file", "commit", &oid])
    );
}

#[test]
fn combined_selected_recovery_preserves_declared_scope_after_source_loss() {
    use repotidy_core::backup_crypto::Purpose;
    use repotidy_core::backup_manifest::{BackupManifest, Component};
    use repotidy_core::backup_stream::{restore_file, StreamError};
    use repotidy_core::backup_transaction::{capture_rehearsed_report, rehearse_selected_with_git};
    use repotidy_core::inventory::RepoId;
    use repotidy_core::ledger::Ledger;
    use repotidy_core::local_archive::{rehearse_tree, TreeScope};
    use repotidy_core::recovery_export::{export_keys, RecoveredKeys};
    use ring::digest::{Context, SHA256};
    use std::cell::RefCell;
    use std::collections::BTreeMap;
    use zeroize::Zeroizing;

    let fixture = Fixture::new();
    fixture.commit("base", "base\n");
    fixture.git(&fixture.repo, &["tag", "-am", "fixture", "v1"]);
    fs::write(fixture.repo.join("code.txt"), "stashed").unwrap();
    fixture.git(&fixture.repo, &["stash", "push", "-m", "fixture stash"]);
    fs::write(fixture.repo.join(".gitignore"), "ignored\n").unwrap();
    fs::write(fixture.repo.join("ignored"), "ignored bytes").unwrap();
    fs::write(fixture.repo.join("untracked"), "untracked bytes").unwrap();
    let root = fs::canonicalize(&fixture.root).unwrap();
    let source = fs::canonicalize(&fixture.repo).unwrap();
    let git = std::env::split_paths(&std::env::var_os("PATH").unwrap())
        .map(|path| path.join(if cfg!(windows) { "git.exe" } else { "git" }))
        .find(|path| path.is_file())
        .unwrap();
    let git = fs::canonicalize(git).unwrap();
    let wiki = Fixture::new();
    wiki.commit("wiki", "fixture wiki content\n");
    let wiki_source = fs::canonicalize(&wiki.repo).unwrap();
    let lfs_asset = root.join("combined-lfs.bin");
    fs::write(&lfs_asset, b"combined LFS fixture").unwrap();
    let lfs_digest = repotidy_core::backup::hash_artifact(&lfs_asset, 1024).unwrap();
    let oid = &lfs_digest.sha256;
    let pointer = format!(
        "version https://git-lfs.github.com/spec/v1\noid sha256:{oid}\nsize {}\n",
        lfs_digest.bytes
    );
    fixture.commit("LFS pointer", &pointer);
    let expected_refs = fixture.refs(&source);
    let expected_wiki_refs = wiki.refs(&wiki_source);
    let objects = root.join("combined-lfs-objects");
    let folder = objects.join(&oid[..2]).join(&oid[2..4]);
    fs::create_dir_all(&folder).unwrap();
    fs::copy(&lfs_asset, folder.join(oid)).unwrap();
    let forge = root.join("combined-forge.json");
    fs::write(
        &forge,
        serde_json::json!({
            "repository_id":42,"full_name":"fixture/repo","has_wiki":true,
            "releases":[],"issues_and_pulls":[],"observed_at":1,"complete_backup":false,
            "omitted":["release asset bytes","wiki Git objects","issue comments",
                "PR reviews and threads","permissions and settings","secrets",
                "actions artifacts","original forge identities"]
        })
        .to_string(),
    )
    .unwrap();
    let ledger = root.join("combined-ledger.db");
    let mut ledger_db = Ledger::in_memory().unwrap();
    let upstream = RepoId::new("github.com", 42).unwrap();
    ledger_db
        .observe_upstream(&upstream, "fixture/repo")
        .unwrap();
    let expected_ledger = ledger_db.knowledge_index().unwrap();
    ledger_db.backup(&ledger).unwrap();
    drop(ledger_db);
    let assets = root.join("combined-assets");
    fs::create_dir(&assets).unwrap();
    let asset = assets.join("asset-9.bin");
    fs::write(&asset, b"combined release fixture").unwrap();
    let digest = repotidy_core::backup::hash_artifact(&asset, 1024).unwrap();
    fs::write(
        assets.join("release-set.json"),
        serde_json::json!({
            "schema_version":1,"repository_id":42,"release_id":7,"tag_name":"v1",
            "assets":[{"id":9,"name":"fixture.zip","size":digest.bytes,
                "digest":format!("sha256:{}",digest.sha256),"state":"uploaded"}]
        })
        .to_string(),
    )
    .unwrap();
    let plan = serde_json::json!({"schema_version":1,"artifacts":[
        {"component":"git_objects","path":source,"format":"git_bundle"},
        {"component":"working_tree","path":source,"format":"working_tree"},
        {"component":"git_local_state","path":source.join(".git"),"format":"git_directory"},
        {"component":"ledger","path":ledger,"format":"ledger_online"},
        {"component":"release_assets","path":assets,"format":"release_set_v1"},
        {"component":"lfs","path":objects,"format":"lfs_bound_objects"},
        {"component":"forge_metadata","path":forge,"format":"forge_observation_v1"},
        {"component":"wiki","path":wiki_source,"format":"git_bundle"}
    ]});
    let keys = RefCell::new(BTreeMap::new());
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
    let snapshot = [67; 32];
    let destination = root.join("combined-capture");
    let report = capture_rehearsed_report(
        snapshot,
        (&destination, &root, &git),
        plan.to_string().as_bytes(),
        save,
        load,
    )
    .unwrap();
    assert_eq!(report["declared_count"], 8);
    assert_eq!(report["selected_release_asset_set_verified"], true);
    assert_eq!(report["selected_git_lfs_pointer_set_verified"], true);
    assert_eq!(report["selected_forge_metadata_structure_verified"], true);
    assert_eq!(report["provider_provenance_verified"], false);
    assert_eq!(report["complete_backup"], false);
    assert_eq!(report["retention_authorized"], false);
    let manifest: BackupManifest = serde_json::from_value(report["manifest"].clone()).unwrap();
    let package = export_keys(&manifest, load).unwrap();
    keys.borrow_mut().clear();
    assert!(keys.borrow().is_empty());
    let wrong_snapshot = [68; 32];
    let wrong_snapshot_result =
        RecoveredKeys::bootstrap(&wrong_snapshot, &package.ciphertext, &package.recovery_key);
    assert!(wrong_snapshot_result.is_err());
    let mut wrong_key = Zeroizing::new(*package.recovery_key);
    wrong_key[0] ^= 1;
    assert!(RecoveredKeys::bootstrap(&snapshot, &package.ciphertext, &wrong_key).is_err());
    let recovered =
        RecoveredKeys::bootstrap(&snapshot, &package.ciphertext, &package.recovery_key).unwrap();
    let load = |id: &[u8; 32]| recovered.load(id);
    fs::rename(source, root.join("combined-offline-source")).unwrap();
    fs::remove_file(ledger).unwrap();
    fs::remove_dir_all(assets).unwrap();
    fs::remove_dir_all(objects).unwrap();
    fs::remove_file(lfs_asset).unwrap();
    fs::remove_file(forge).unwrap();
    fs::rename(wiki_source, wiki.root.join("offline-wiki")).unwrap();
    let restored = rehearse_selected_with_git(snapshot, &destination, &root, &git, load).unwrap();
    recovered.validate_manifest(&restored).unwrap();
    assert!(restored.missing(&snapshot).unwrap().is_empty());
    assert_eq!(
        restored.semantic_components,
        vec![
            Component::ReleaseAssets,
            Component::ForgeMetadata,
            Component::Lfs
        ]
    );
    assert_eq!(report["manifest"], serde_json::to_value(restored).unwrap());

    // Independently inspect actual recovered bytes in disposable private
    // staging, not just the production report's manifest and flags.
    let inspect = tempfile::tempdir_in(&root).unwrap();
    let restore = |label: &str, purpose: Purpose| {
        let mut hash = Context::new(&SHA256);
        hash.update(b"repotidy/backup/transaction/v1");
        hash.update(&snapshot);
        hash.update(label.as_bytes());
        let id: [u8; 32] = hash.finish().as_ref().try_into().unwrap();
        let source = destination.join(format!("{label}.sealed"));
        let output = fs::canonicalize(inspect.path()).unwrap().join(label);
        let mut header = [0; 49];
        use std::io::Read;
        fs::File::open(&source)
            .unwrap()
            .read_exact(&mut header)
            .unwrap();
        assert_eq!(&header[..8], b"RTBAS001", "{label}: magic");
        assert_eq!(header[8], purpose as u8, "{label}: purpose");
        assert_eq!(&header[9..41], &id, "{label}: context");
        let size = u64::from_be_bytes(header[41..].try_into().unwrap());
        let frames = size.div_ceil(1024 * 1024).max(1);
        assert_eq!(
            fs::metadata(&source).unwrap().len(),
            49 + size + frames * 16,
            "{label}: ciphertext length"
        );
        assert!(source.is_absolute() && output.is_absolute());
        restore_file(
            &source,
            &output,
            purpose,
            &id,
            &recovered.load(&id).unwrap(),
        )
        .unwrap_or_else(|error| panic!("{label}: direct restore failed: {error:?}"));
        output
    };
    let worktree = rehearse_tree(
        &restore("working-tree", Purpose::LocalState),
        inspect.path(),
        TreeScope::WorkingTree,
    )
    .unwrap();
    assert_eq!(
        fs::read(worktree.path().join("ignored")).unwrap(),
        b"ignored bytes"
    );
    assert_eq!(
        fs::read(worktree.path().join("untracked")).unwrap(),
        b"untracked bytes"
    );
    assert_eq!(
        fs::read(worktree.path().join("code.txt")).unwrap(),
        pointer.as_bytes()
    );
    assert!(!worktree.path().join(".git").exists());
    let git_state = rehearse_tree(
        &restore("git-local-state", Purpose::LocalState),
        inspect.path(),
        TreeScope::GitDirectory,
    )
    .unwrap();
    fs::rename(git_state.path(), worktree.path().join(".git")).unwrap();
    assert_eq!(fixture.refs(worktree.path()), expected_refs);
    assert_eq!(
        fixture.git(worktree.path(), &["show", "refs/stash:code.txt"]),
        b"stashed"
    );
    fixture.git(worktree.path(), &["fsck", "--full"]);

    let ledger_db = Ledger::open_read_only(&restore("ledger", Purpose::Ledger)).unwrap();
    assert_eq!(ledger_db.knowledge_index().unwrap(), expected_ledger);
    drop(ledger_db);
    let release = rehearse_tree(
        &restore("release-assets", Purpose::LocalState),
        inspect.path(),
        TreeScope::ReleaseAssets,
    )
    .unwrap();
    assert_eq!(
        fs::read(release.path().join("asset-9.bin")).unwrap(),
        b"combined release fixture"
    );
    let lfs = rehearse_tree(
        &restore("lfs", Purpose::LocalState),
        inspect.path(),
        TreeScope::LfsObjects,
    )
    .unwrap();
    assert_eq!(
        fs::read(lfs.path().join(&oid[..2]).join(&oid[2..4]).join(oid)).unwrap(),
        b"combined LFS fixture"
    );
    let forge: serde_json::Value =
        serde_json::from_slice(&fs::read(restore("forge-metadata", Purpose::LocalState)).unwrap())
            .unwrap();
    assert_eq!(forge["repository_id"], 42);
    assert_eq!(forge["full_name"], "fixture/repo");
    assert_eq!(forge["complete_backup"], false);

    // Wiki uses the original LocalState envelope domain, even when its
    // authenticated payload is a semantic Git capture pair.
    for (label, purpose, expected) in [
        ("git-objects", Purpose::GitBundle, expected_refs),
        ("wiki", Purpose::LocalState, expected_wiki_refs),
    ] {
        let pair = rehearse_tree(
            &restore(label, purpose),
            inspect.path(),
            TreeScope::GitCapturePair,
        )
        .unwrap();
        let bundle = format!(
            "{}/repository.bundle",
            pair.path().file_name().unwrap().to_str().unwrap()
        );
        let mirror_name = format!("{label}-mirror");
        let mirror = inspect.path().join(&mirror_name);
        fixture.git(
            inspect.path(),
            &["clone", "--mirror", "--no-local", &bundle, &mirror_name],
        );
        assert_eq!(fixture.refs(&mirror), expected);
        fixture.git(&mirror, &["fsck", "--full"]);
    }
    let forge_ciphertext = destination.join("forge-metadata.sealed");
    let original = fs::read(&forge_ciphertext).unwrap();
    let mut changed = original.clone();
    changed[0] ^= 1;
    fs::write(&forge_ciphertext, changed).unwrap();
    assert!(rehearse_selected_with_git(snapshot, &destination, &root, &git, load).is_err());
    fs::write(&forge_ciphertext, original).unwrap();
    assert!(rehearse_selected_with_git(snapshot, &destination, &root, &git, load).is_ok());
}
