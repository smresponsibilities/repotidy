"""Pinned GoReleaser vs manual local packaging: two synthetic versions, no publication."""
import hashlib
import json
import os
import shutil
import sqlite3
from pathlib import Path
import subprocess
import tarfile
from pathlib import PurePosixPath
import tempfile
import time

VERSION = "v2.20.6"
CHECKSUMS_SHA = "a54989a03321a952fa35e4905f5171e69170a3ba7b7861dc7f1ab68cf3022dea"
ASSET = "goreleaser_Linux_x86_64.tar.gz"

def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()

def observe_repotidy(root, offline_command, method, version, package, report):
    """Separate obligation workflow, using the actual generated archive digest."""
    binary = Path(__file__).resolve().parent.parent / "target/debug/repotidy"
    assert binary.is_file()
    db = root / (method + "-release-history.db")
    product = {"host": "github.com", "provider_id": 42}
    digest = sha(package)
    now = int(time.time())
    payload = {
        "schema_version": 1, "observed_now": now, "max_age": 3600,
        "mapping": {"product": product, "channel": "manual", "package": "fixture",
                    "arch": "x64", "stable_only": True, "automatic": False},
        "release": {"product": product, "version": version, "prerelease": False,
                    "artifact": {"arch": "x64", "sha256": digest}},
        "observation": {"channel": "manual", "package": "fixture", "observed_at": now,
                        "publication": "absent", "submission": "none_confirmed",
                        "install": None, "auto_wait_until": None, "manual_exception": False},
    }
    # Publication/submission values are synthetic assumptions, not provider facts.
    common = ["--db", str(db), "--actor", "9", "--selection", "1"]
    record = ["release", "record", *common, "--stdin", "--json"]
    queue = ["release", "queue", *common, "--json"]
    timings = {}

    def call(label, args, value=None, expected=2):
        start = time.monotonic()
        result = subprocess.run(
            offline_command([str(binary), *args], {"GITHUB_ACTIONS": "true"}),
            cwd=root, input=json.dumps(value) if value is not None else "",
            capture_output=True, text=True, timeout=30)
        timings[label] = time.monotonic() - start
        assert result.returncode == expected, (label, result.returncode, result.stderr)
        if expected == 2:
            data = json.loads(result.stdout)
            for flag in ("submission_authorized", "live_authority",
                         "installation_verified", "remote_mutation"):
                assert data[flag] is False
            return data

    decision = call("record", record, payload)["decision"]
    assert (decision["state"], decision["reason"], decision["next_action"]) == (
        "drift", "manual_update_needed", "prepare_manual_update")
    before = call("queue", queue)
    call("idempotent_retry", record, payload)
    conflicting = json.loads(json.dumps(payload))
    conflicting["release"]["artifact"]["sha256"] = (
        ("b" if digest[0] != "b" else "c") + digest[1:])
    call("conflicting_retry", record, conflicting, expected=5)
    call("corrected_retry", record, payload)
    after = call("reconciled_queue", queue)
    def stable_rows(data):
        return [{k: v for k, v in row.items() if k != "as_of"} for row in data["rows"]]
    assert stable_rows(before) == stable_rows(after)
    expected = {"1.0.0"} if version == "1.0.0" else {"1.0.0", "1.0.1"}
    assert len(after["rows"]) == len(expected)
    assert {row["version"] for row in after["rows"]} == expected
    conn = sqlite3.connect(db)
    try:
        rows = conn.execute("SELECT version,payload FROM release_observation").fetchall()
    finally:
        conn.close()
    assert len(rows) == len(expected)
    stored = {v: json.loads(data)["release"]["artifact"]["sha256"] for v, data in rows}
    assert stored[version] == digest
    for prior in report["repotidy_obligation_tasks"]:
        if prior["method"] == method:
            assert stored[prior["version"]] == prior["archive_sha256"]
    assert sha(package) == digest
    report["repotidy_obligation_tasks"].append({
        "method": method, "version": version, "archive_sha256": digest,
        "stored_archive_sha256": stored[version], "history_versions": sorted(stored),
        "decision": decision, "idempotent_retry": True, "conflict_refused": True,
        "corrected_retry": True, "archive_unchanged": True, "network_isolated": True,
        "process_invocations": len(timings), "seconds_by_operation": timings,
        "human_task_seconds": None, "product_equivalence": False,
    })


def compare(report):
    assert os.environ.get("GITHUB_ACTIONS") == "true"
    evidence = Path("evidence")
    evidence.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="repotidy-release-compare-") as tmp:
        root = Path(tmp)
        home = root / "home"
        home.mkdir(mode=0o700)
        env = {
            "PATH": os.environ["PATH"], "HOME": str(home), "LC_ALL": "C",
            "GIT_CONFIG_NOSYSTEM": "1", "GIT_CONFIG_GLOBAL": "/dev/null",
            "GIT_TERMINAL_PROMPT": "0", "GOPROXY": "off", "GOSUMDB": "off",
            "GOTOOLCHAIN": "local", "GOWORK": "off", "CGO_ENABLED": "0",
            "GOCACHE": str(root / "cache"), "GOMODCACHE": str(root / "modules"),
            "GIT_ALLOW_PROTOCOL": "file",
        }
        # Public, hash-pinned tool acquisition is the only network-enabled phase.
        def download(*args):
            return subprocess.run(args, cwd=root, env=env, check=True,
                                  capture_output=True, text=True, timeout=180).stdout

        namespace = ["sudo", "-n", "unshare", "--net", "--", "setpriv",
                     "--reuid=" + str(os.getuid()), "--regid=" + str(os.getgid()),
                     "--clear-groups", "--", "env", "-i"]

        def offline_command(args, extra=None):
            selected = {**env, **(extra or {})}
            return namespace + [key + "=" + value for key, value in selected.items()] + list(args)

        def run(*args, cwd=root, extra=None):
            return subprocess.run(offline_command(args, extra), cwd=cwd, env=env,
                                  check=True, capture_output=True, text=True, timeout=180).stdout
        base = "https://github.com/goreleaser/goreleaser/releases/download/" + VERSION + "/"
        for name in ("checksums.txt", ASSET):
            download("curl", "--fail", "--silent", "--show-error", "--location",
                "--proto", "=https", "--proto-redir", "=https", "--max-time", "90",
                "--max-filesize", "100000000", "--output", str(root / name), base + name)
        assert sha(root / "checksums.txt") == CHECKSUMS_SHA
        expected = [line.split()[0] for line in (root / "checksums.txt").read_text().splitlines()
                    if len(line.split()) == 2 and line.split()[1].lstrip("*") == ASSET]
        assert len(expected) == 1 and sha(root / ASSET) == expected[0]
        tool = root / "bin" / "goreleaser"
        tool.parent.mkdir()
        with tarfile.open(root / ASSET) as archive:
            members = [m for m in archive.getmembers() if m.name in ("goreleaser", "./goreleaser")]
            assert len(members) == 1 and members[0].isfile() and members[0].size < 200_000_000
            tool.write_bytes(archive.extractfile(members[0]).read())
        tool.chmod(0o700)
        probe_code = (
            "import os,socket; "
            "assert {name for _,name in socket.if_nameindex()} == {'lo'}; "
            "assert os.getuid() == " + str(os.getuid()) + "; "
            "assert os.getgid() == " + str(os.getgid()) + "; "
            "assert not any(k in os.environ for k in "
            "('GH_TOKEN','GITHUB_TOKEN','GH_ENTERPRISE_TOKEN','SSH_AUTH_SOCK'))"
        )
        run("python3", "-c", probe_code)
        report["execution_network_namespace_verified"] = True
        report["execution_credentials_inherited"] = False
        report["tool_binary_sha256"] = sha(tool)
        version_output = run(str(tool), "--version")
        assert VERSION[1:] in version_output
        rows = report["rows"]
        report["tool_version"] = version_output
        report["tool_archive_sha256"] = expected[0]
        report["checksums_manifest_sha256"] = CHECKSUMS_SHA
        config = """version: 2
project_name: fixture
builds:
  - binary: fixture
    goos: [linux]
    goarch: [amd64]
    env: [CGO_ENABLED=0]
archives:
  - formats: [tar.gz]
checksum:
  name_template: checksums.txt
"""
        report["failure_recovery"] = []
        report["repotidy_obligation_tasks"] = []
        for method in ("manual", "goreleaser"):
            project = root / method
            project.mkdir()
            (project / "go.mod").write_text("module example.invalid/fixture\n\ngo 1.22\n")
            (project / ".goreleaser.yaml").write_text(config)
            (project / ".gitignore").write_text("/dist/\n")
            run("git", "init", "-q", "-b", "main", cwd=project)
            run("git", "remote", "add", "origin", "https://github.com/fixture/fixture.git", cwd=project)
            # Separate caches avoid giving the second method the first one's warm cache.
            method_env = {"GOCACHE": str(root / (method + "-cache")),
                          "GOOS": "linux", "GOARCH": "amd64"}
            prior_package = None
            prior_digest = None
            for version in ("1.0.0", "1.0.1"):
                if prior_package is not None:
                    # Commit a deliberately uncompilable intermediate source, without
                    # tagging it as a release. Both methods encounter the same fault.
                    (project / "main.go").write_text(
                        "package main\nfunc main(){repotidyMissingSymbol()}\n"
                    )
                    run("git", "add", "main.go", cwd=project)
                    run("git", "-c", "user.name=Fixture", "-c", "user.email=fixture@example.invalid",
                        "commit", "-qm", "injected compiler failure", cwd=project)
                    dist = project / "dist"
                    # Remove previous staging output, not the separately retained artifact.
                    if dist.exists():
                        shutil.rmtree(dist)
                    dist.mkdir()
                    failure_command = (
                        ["go", "build", "-trimpath", "-o", str(dist / "fixture"), "."]
                        if method == "manual"
                        else [str(tool), "release", "--snapshot", "--clean", "--skip=publish"]
                    )
                    failure_started = time.monotonic()
                    failed = subprocess.run(
                        offline_command(failure_command, method_env), cwd=project, env=env,
                        capture_output=True, text=True, timeout=180,
                    )
                    failure_seconds = time.monotonic() - failure_started
                    assert failed.returncode != 0, "broken source unexpectedly built"
                    assert "repotidyMissingSymbol" in failed.stdout + failed.stderr, (
                        failed.stdout + failed.stderr
                    )[-8000:]
                    assert not list(dist.rglob("*.tar.gz")), "failed build produced a release archive"
                    assert sha(prior_package) == prior_digest
                    report["failure_recovery"].append({
                        "method": method, "attempted_version": version,
                        "failure_seconds": failure_seconds, "failure_exit": failed.returncode,
                        "compiler_fault_observed": True, "failed_archive_absent": True,
                        "retained_prior_checksum_verified": True,
                        "failed_invocations": 1, "retry_verified": False,
                    })
                    # Do not mistake files left by the failed attempt for new evidence.
                    if dist.exists():
                        shutil.rmtree(dist)
                (project / "main.go").write_text('package main\nimport "fmt"\nfunc main(){fmt.Println("' + version + '")}\n')
                run("git", "add", ".", cwd=project)
                run("git", "-c", "user.name=Fixture", "-c", "user.email=fixture@example.invalid",
                    "commit", "-qm", version, cwd=project)
                run("git", "tag", "v" + version, cwd=project)
                started = time.monotonic()
                dist = project / "dist"
                if method == "manual":
                    dist.mkdir(exist_ok=True)
                    binary = dist / "fixture"
                    run("go", "build", "-trimpath", "-o", str(binary), ".", cwd=project, extra=method_env)
                    package = dist / ("fixture_" + version + "_linux_amd64.tar.gz")
                    with tarfile.open(package, "w:gz") as archive:
                        archive.add(binary, arcname="fixture")
                    (dist / "checksums.txt").write_text(sha(package) + "  " + package.name + "\n")
                    operations = 3
                else:
                    run(str(tool), "release", "--snapshot", "--clean", "--skip=publish",
                        cwd=project, extra=method_env)
                    packages = list(dist.glob("*.tar.gz"))
                    assert len(packages) == 1
                    package = packages[0]
                    operations = 1
                elapsed = time.monotonic() - started
                checks = [line.split()[0] for line in (dist / "checksums.txt").read_text().splitlines()
                          if len(line.split()) == 2 and line.split()[1].lstrip("*") == package.name]
                assert checks == [sha(package)]
                with tarfile.open(package) as archive:
                    members = archive.getmembers()
                    assert members and all(
                        not PurePosixPath(m.name).is_absolute()
                        and ".." not in PurePosixPath(m.name).parts
                        and (m.isfile() or m.isdir()) for m in members
                    )
                    contents = [{"name": m.name, "bytes": m.size} for m in members]
                    binaries = [m for m in archive.getmembers() if m.isfile() and Path(m.name).name == "fixture"]
                    assert len(binaries) == 1
                    probe = root / "probe"
                    probe.write_bytes(archive.extractfile(binaries[0]).read())
                    probe.chmod(0o700)
                assert run(str(probe)).strip() == version
                observe_repotidy(root, offline_command, method, version, package, report)
                rows.append({"method": method, "version": version, "seconds": elapsed,
                             "packaging_operations": operations, "archive_bytes": package.stat().st_size,
                             "checksum_verified": True, "binary_version_verified": True,
                             "archive_sha256": sha(package), "binary_sha256": sha(probe),
                             "archive_name": package.name, "archive_contents": contents})
                if prior_package is None:
                    retained = root / (method + "-retained")
                    retained.mkdir()
                    prior_package = retained / package.name
                    shutil.copyfile(package, prior_package)
                    prior_digest = sha(package)
                    assert sha(prior_package) == prior_digest
                else:
                    recovery = report["failure_recovery"][-1]
                    assert recovery["method"] == method
                    assert sha(prior_package) == prior_digest
                    recovery.update({
                        "retry_verified": True, "retry_seconds": elapsed,
                        "retry_packaging_operations": operations,
                        "configuration_reused": (project / ".goreleaser.yaml").read_text() == config,
                        "prior_checksum_after_retry_verified": True,
                    })
        assert len(rows) == 4
        assert len(report["repotidy_obligation_tasks"]) == 4
        assert len(report["failure_recovery"]) == 2
        assert all(row["retry_verified"] and row["configuration_reused"]
                   for row in report["failure_recovery"])


def main():
    assert os.environ.get("GITHUB_ACTIONS") == "true"
    evidence = Path("evidence")
    evidence.mkdir(exist_ok=True)
    report = {"scope": "synthetic Go packaging and compiler-failure recovery in isolated execution; public pinned tool acquisition precedes isolation; separate RepoTidy local obligation timing using actual archive hashes; no registry, signing, equivalent product or human time comparison",
              "rows": []}
    try:
        compare(report)
        report["status"] = "passed"
    except Exception as exc:
        report["status"] = "failed"
        report["error"] = str(exc)[:2000]
        if isinstance(exc, subprocess.CalledProcessError):
            report["exit"] = exc.returncode
            report["stdout"] = (exc.stdout or "")[-8000:]
            report["stderr"] = (exc.stderr or "")[-8000:]
        raise
    finally:
        (evidence / "competitor-release.json").write_text(json.dumps(report, indent=2))
        print(json.dumps(report, indent=2))

if __name__ == "__main__":
    main()
