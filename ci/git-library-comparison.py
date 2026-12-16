#!/usr/bin/env python3
"""Isolated gix/libgit2 comparison; identity only, not product equivalence."""
import hashlib
import json
import os
from pathlib import Path
import shutil
import statistics
import subprocess
import tempfile

MANIFEST = """[package]
name = "repotidy-git-identity-probe"
version = "0.0.0"
edition = "2021"
rust-version = "1.90"
publish = false
[dependencies]
gix = { version = "=0.73.0", default-features = false }
git2 = { version = "=0.20.2", default-features = false }
[workspace]
"""
SOURCE = r'''
use std::{path::Path, time::Instant};

type Identity = (String, String);
type Probe = fn(&Path) -> Option<Identity>;

fn gix_probe(path: &Path) -> Option<Identity> {
    let repo = gix::open(path).ok()?;
    let commit = repo.head_commit().ok()?;
    Some((commit.id.to_string(), commit.tree_id().ok()?.to_string()))
}

fn git2_probe(path: &Path) -> Option<Identity> {
    let repo = git2::Repository::open(path).ok()?;
    let commit = repo.head().ok()?.peel_to_commit().ok()?;
    Some((commit.id().to_string(), commit.tree_id().to_string()))
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    assert_eq!(args.len(), 4);
    let path = Path::new(&args[1]);
    let expected = if args[2] == "-" {
        None
    } else {
        Some((args[2].clone(), args[3].clone()))
    };
    let probes: [(&str, Probe); 2] = [("gix", gix_probe), ("git2", git2_probe)];
    for round in 0..31 {
        for index in 0..2 {
            let (name, probe) = probes[(round + index) % 2];
            let start = Instant::now();
            let value = probe(path);
            let elapsed = start.elapsed().as_nanos();
            assert_eq!(value, expected, "{name}");
            if round > 0 {
                println!("{name} {elapsed}");
            }
        }
    }
}
'''


def run(args, *, cwd, env, timeout=90, check=True):
    return subprocess.run(args, cwd=cwd, env=env, check=check, timeout=timeout,
                          text=True, stdout=subprocess.PIPE, stderr=subprocess.PIPE)


def sha(data):
    return hashlib.sha256(data).hexdigest()


def digest_tree(root):
    entries = []
    for path in sorted(root.rglob("*")):
        if path.is_symlink():
            raise AssertionError("unexpected symlink in fixture")
        if path.is_file():
            entries.append((path.relative_to(root).as_posix(), sha(path.read_bytes())))
    return sha(json.dumps(entries, separators=(",", ":")).encode())


def fixtures(root, env):
    def git(path, *args, check=True):
        return run(["git", "-C", str(path), *args], cwd=root, env=env, check=check)

    cases = []
    work = root / "symbolic"
    work.mkdir()
    git(work, "init", "-q", "--object-format=sha1", "-b", "main")
    (work / "file.txt").write_text("first\n", encoding="utf-8")
    git(work, "add", "file.txt")
    git(work, "commit", "-qm", "first")
    first = git(work, "rev-parse", "HEAD").stdout.strip()
    (work / "file.txt").write_text("second\n", encoding="utf-8")
    git(work, "commit", "-qam", "second")
    cases.append(("symbolic", work))
    for name in ("detached", "packed", "broken"):
        dst = root / name
        shutil.copytree(work, dst)
        if name == "detached":
            git(dst, "checkout", "-q", "--detach", first)
        elif name == "packed":
            git(dst, "pack-refs", "--all", "--prune")
            assert not (dst / ".git/refs/heads/main").exists()
        else:
            (dst / ".git/refs/heads/main").write_text("f" * 40 + "\n", encoding="ascii")
        cases.append((name, dst))
    bare = root / "bare"
    git(root, "clone", "-q", "--bare", str(work), str(bare))
    cases.append(("bare", bare))
    unborn = root / "unborn"
    unborn.mkdir()
    git(unborn, "init", "-q", "--object-format=sha1", "-b", "main")
    cases.append(("unborn", unborn))

    results = []
    for name, path in cases:
        commit = git(path, "rev-parse", "--verify", "HEAD^{commit}", check=False)
        tree = git(path, "rev-parse", "--verify", "HEAD^{tree}", check=False)
        if name in ("unborn", "broken"):
            assert commit.returncode != 0 and tree.returncode != 0
            expected = ("-", "-")
        else:
            assert commit.returncode == 0 and tree.returncode == 0
            expected = (commit.stdout.strip(), tree.stdout.strip())
            assert all(len(value) == 40 for value in expected)
        results.append((name, path, expected))
    return results


def main():
    destination = Path("evidence").resolve()
    destination.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="repotidy-library-") as temp:
        root = Path(temp)
        crate = root / "probe"
        (crate / "src").mkdir(parents=True)
        (crate / "Cargo.toml").write_text(MANIFEST, encoding="utf-8")
        (crate / "src/main.rs").write_text(SOURCE, encoding="utf-8")
        # Only dependency acquisition has network access. The lock is isolated
        # from the production workspace and recorded, not yet precommitted.
        build_env = os.environ.copy()
        build_env["CARGO_RESOLVER_INCOMPATIBLE_RUST_VERSIONS"] = "fallback"
        run(["cargo", "+1.90.0", "generate-lockfile"], cwd=crate, env=build_env, timeout=180)
        run(["cargo", "+1.90.0", "build", "--release", "--locked"], cwd=crate,
            env=build_env, timeout=900)
        binary = crate / "target/release/repotidy-git-identity-probe"
        lock = (crate / "Cargo.lock").read_bytes()
        (destination / "git-library-comparison.Cargo.lock").write_bytes(lock)
        home = root / "home"
        home.mkdir()
        fixture_root = root / "fixtures"
        fixture_root.mkdir()
        runtime_env = {
            "PATH": "/usr/bin:/bin",
            "HOME": str(home),
            "XDG_CONFIG_HOME": str(home),
            "GIT_CONFIG_NOSYSTEM": "1",
            "GIT_CONFIG_GLOBAL": "/dev/null",
            "GIT_AUTHOR_NAME": "Synthetic fixture",
            "GIT_AUTHOR_EMAIL": "fixture@example.invalid",
            "GIT_COMMITTER_NAME": "Synthetic fixture",
            "GIT_COMMITTER_EMAIL": "fixture@example.invalid",
            "GIT_AUTHOR_DATE": "2024-01-01T00:00:00Z",
            "GIT_COMMITTER_DATE": "2024-01-01T00:00:00Z",
            "LC_ALL": "C",
        }
        cases = fixtures(fixture_root, runtime_env)
        before = digest_tree(fixture_root)
        rows = []
        for name, path, expected in cases:
            # Require an empty network namespace rather than assuming no egress.
            result = run(["sudo", "-n", "unshare", "--net", "--",
                          "setpriv", "--reuid", str(os.getuid()), "--regid", str(os.getgid()),
                          "--clear-groups", "--", "env", "-i",
                          *[f"{key}={value}" for key, value in runtime_env.items()],
                          str(binary), str(path), *expected],
                         cwd=root, env=runtime_env)
            samples = {"gix": [], "git2": []}
            for line in result.stdout.splitlines():
                library, elapsed = line.split()
                samples[library].append(int(elapsed))
            assert all(len(values) == 30 for values in samples.values())
            rows.append({"case": name, "git_cli_oracle": list(expected),
                         "all_results_match": True, "samples_ns": samples,
                         "median_ns": {k: statistics.median(v) for k, v in samples.items()}})
        assert digest_tree(fixture_root) == before
        report = {
            "scope": "synthetic SHA-1 repository HEAD commit/tree identity only",
            "versions": {"gix": "0.73.0", "git2": "0.20.2"},
            "compiler": run(["rustc", "+1.90.0", "-vV"], cwd=root, env=build_env).stdout,
            "git": run(["git", "--version"], cwd=root, env=runtime_env).stdout.strip(),
            "source_sha256": sha(SOURCE.encode()),
            "lock_sha256": sha(lock),
            "binary_sha256": sha(binary.read_bytes()),
            "fixture_sha256_before_and_after": before,
            "network_namespace_required": True,
            "rows": rows,
            "product_equivalence": False,
            "speed_superiority_claimed": False,
        }
        (destination / "git-library-comparison.json").write_text(
            json.dumps(report, indent=2) + "\n", encoding="utf-8")
        print("six Git identity cases matched independent Git CLI; 360 timed observations")


if __name__ == "__main__":
    main()
