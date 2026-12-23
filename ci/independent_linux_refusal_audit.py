"""Independent Linux x86-64 synthetic CI refusal audit; never uses real credentials.
Run against an independently verified disposable executable, not a live account.
Requires cc, ptrace permission and Linux x86-64. This is a limited syscall probe,
not an exhaustive security audit, egress sandbox, or production attestation.
"""
import argparse
import hashlib
import json
from pathlib import Path
import platform
import re
import shutil
import subprocess
import tempfile

TRACE = re.compile(rb"RTTRACE syscalls=(\d+) network=(\d+) spawn=(\d+) fs_mutation_attempts=(\d+) exec=(\d+) stdin_reads=(\d+) exit=(\d+)")
SENTINEL = b"FAKE_REPOTIDY_AUDIT_SENTINEL_47\n"
CREDENTIAL = re.compile(rb"RTCREDENTIAL opens=(\d+)")
CANARY = b"FAKE_FILE_ONLY_REPOTIDY_CANARY_91"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("sha256")
    args = parser.parse_args()
    if platform.system() != "Linux" or platform.machine() != "x86_64":
        raise SystemExit("Linux x86-64 only")
    data = args.binary.read_bytes()
    if hashlib.sha256(data).hexdigest() != args.sha256:
        raise SystemExit("Executable digest mismatch")
    with tempfile.TemporaryDirectory(prefix="repotidy-independent-refusal-") as tmp:
        root = Path(tmp)
        fixture = root / "fixture"
        fixture.mkdir()
        exe = fixture / "repotidy"
        exe.write_bytes(data)
        exe.chmod(0o700)
        tracer = root / "trace"
        subprocess.run([shutil.which("cc") or "cc", "-Wall", "-Wextra", "-Werror", "-O2", str(Path(__file__).with_name("linux_refusal_trace.c")), "-o", str(tracer)], check=True, timeout=30)
        env = {"HOME": str(fixture), "PATH": "/usr/bin:/bin", "TERM": "dumb", "GITHUB_ACTIONS": "true", "XDG_CONFIG_HOME": str(fixture / "config"), "XDG_DATA_HOME": str(fixture / "data")}
        config = fixture / "config" / "gh"
        config.mkdir(parents=True)
        canaries = [fixture / ".git-credentials", fixture / ".netrc", config / "hosts.yml"]
        for canary in canaries:
            canary.write_bytes(CANARY)
            canary.chmod(0o600)
        env["GH_TOKEN"] = "FAKE_ENV_ONLY_REPOTIDY_CANARY_92"
        env["GITHUB_TOKEN"] = env["GH_TOKEN"]
        token = ["--token-stdin", "--json"]
        live = [["scan"], ["scan-graphql"], ["pulls"], ["attention", "5"], ["pull-threads", "fixture/repo", "42", "1"], ["pull-checks", "fixture/repo", "42", "1"], ["winget-manifest", "Fixture.Package", "1.0.0"], ["winget-presence", "Fixture.Package", "1.0.0"], ["winget-content", "Fixture.Package", "1.0.0"], ["scoop-manifest", "main", "fixture"], ["inspect", "fixture/repo", "42"], ["network", "fixture/repo", "42", "5"], ["transfer-preflight", "fixture/repo", "42", "target", "repo"], ["release", "inspect", "fixture/repo", "42", "1"]]
        package = ["package-target", "package-presence", "package-history", "package-first-add"]
        live.extend([[c, "fixture/tap", "42", "main", "Formula/fixture.rb"] for c in package])
        cases = [(c + token, 3) for c in live]
        cases += [(["crate-index", "fixture", "1.0.0", "--json"], 3), (["brew-info", "formula", "fixture", "--json"], 3), (["credential-save", "--actor", "1", "--selection", "1", "--token-stdin"], 3), (["credential-remove", "--actor", "1", "--selection", "1"], 3), (["scan", "--credential", "1", "1", "--json"], 3)]
        cases += [(["doctor", "--json"], 2), (["demo", "--json"], 2), (["release", "demo", "--json"], 2), (["tui", "--demo", "--render", "100", "18"], 2)]
        cases += [(["scoop-manifest", "fixture/bucket", "fixture"] + token, 4)]
        cases += [([c, "fixture/tap", "42", "main", "Formula/../fixture.rb"] + token, 4) for c in package]
        # Preserve the original 32 cases and independently exercise routes
        # which accept absolute paths or alternate provider scan scopes.
        baseline_count = len(cases)
        snapshot = str(fixture / "missing-snapshot.db")
        cache = str(fixture / "missing-cache.db")
        artifact = str(fixture / "missing-artifact.zip")
        sums = str(fixture / "missing-checksums.txt")
        config = str(fixture / "missing-config.json")
        extended = [
            (["scan-graphql", "--org", "fixture", "42"] + token, 3),
            (["scan-graphql", "--organizations"] + token, 3),
            (["scan"] + token + ["--snapshot-db", snapshot], 3),
            (["scan"] + token + ["--cache", cache], 3),
            (["scan"] + token + ["--snapshot-db", snapshot, "--page-budget", "1"], 3),
            (["scan"] + token + ["--snapshot-db", snapshot, "--resume", "1"], 3),
            (["package-verify-multi", "1", sums, config] + token, 3),
            (["package-plan-multi", "1", sums, config] + token, 3),
            (["package-verify-preview", "scoop", "1", "2", artifact, sums, config] + token, 3),
            (["package-plan", "brew", "1", "2", artifact, sums, config] + token, 3),
            (["package-new-scoop", "1", "2", artifact, sums, config] + token, 3),
            (["package-new-brew", "1", "2", artifact, sums, config] + token, 3),
            (["knowledge", "guideline", "fixture/repo", "42", "a" * 40, "CONTRIBUTING.md"] + token, 3),
            (["scan-graphql", "--org", "fixture", "0"] + token, 4),
            (["scan"] + token + ["--cache", "relative.db"], 4),
            (["scan"] + token + ["--snapshot-db", snapshot, "--page-budget", "0"], 4),
            (["scan"] + token + ["--snapshot-db", snapshot, "--resume", "101"], 4),
        ]
        # Exercise every explicit remote backup entry point with no real inputs.
        view = root / "attention-view.json"
        view_bytes = json.dumps({"schema_version": 1, "scope": {"actor": {"host": "github.com", "provider_id": 1}, "selection": 1}, "actors": [], "upstream_ids": []}).encode()
        view.write_bytes(view_bytes)
        destination = str(fixture / "missing-capture")
        scratch = str(fixture / "missing-scratch")
        git = str(fixture / "never-execute-git")
        capture = ["a" * 64, destination, scratch, git, "fixture/repo", "42"]
        capture_flags = ["--token-stdin", "--trusted", "--json"]
        extended += [
            (["attention", "5", "--view", str(view)] + token, 3),
            (["release", "verify-asset", "fixture/repo", "42", "1", "2", "fixture.zip", artifact, sums] + token, 3),
            (["backup", "capture-release"] + capture + ["1"] + capture_flags, 3),
        ]
        extended += [(["backup", kind] + capture + capture_flags, 3) for kind in
                     ("capture-forge", "capture-remote-git", "capture-remote-wiki", "capture-remote-lfs")]
        extended += [
            (["attention", "5", "--view", "relative.json"] + token, 4),
            (["release", "verify-asset", "fixture/repo", "42", "1", "0", "fixture.zip", artifact, sums] + token, 4),
            (["backup", "capture-forge", "0" * 64] + capture[1:] + capture_flags, 4),
        ]
        extended += [
            (["reconcile-repository", "fork", "42", "target/source"] + token, 3),
            (["reconcile-repository", "transfer", "42", "target/source"] + token, 3),
            (["reconcile-repository", "fork", "0", "target/source"] + token, 4),
            (["reconcile-repository", "transfer", "42", "../source"] + token, 4),
        ]
        journal = str(fixture / "missing-external.db")
        extended += [
            (["reconcile-repository", kind, "42", "target/source", "--journal", journal, "1" * 64, "1"] + token, 3)
            for kind in ("fork", "transfer")
        ]
        extended += [
            (["reconcile-repository", "fork", "42", "target/source", "--journal", journal, "bad", "1"] + token, 4),
            (["reconcile-repository", "transfer", "42", "target/source", "--journal", "relative.db", "1" * 64, "1"] + token, 4),
        ]
        observe = ["release", "observe-github", "fixture/repo", "42", "7", "9", "fixture.zip", "v1", "x64", "a" * 64, "--db", journal]
        extended += [(observe + token, 3), (observe[:-1] + ["relative.db"] + token, 4)]
        scoop_observe = ["release", "observe-scoop", "fixture/repo", "42", "main", "fixture", "1", "x64", "a" * 64, "--db", journal]
        extended += [(scoop_observe + token, 3), (scoop_observe[:-1] + ["relative.db"] + token, 4)]
        winget_observe = ["release", "observe-winget", "fixture/repo", "42", "Fixture.Package", "1.0.0", "x64", "a" * 64, "--db", journal]
        extended += [(winget_observe + token, 3), (winget_observe[:-1] + ["relative.db"] + token, 4)]
        brew_observe = ["release", "observe-brew", "fixture/repo", "42", "fixture/tap", "43", "main", "Formula/fixture.rb", "1.0.0", "arm64", "a" * 64, "--db", journal]
        extended += [(brew_observe + token, 3), (brew_observe[:-1] + ["relative.db"] + token, 4)]
        cases.extend(extended)
        if baseline_count != 32 or len(extended) != 43 or len({tuple(c) for c, _ in cases}) != 75:
            raise RuntimeError("Unexpected synthetic audit case inventory")
        rows = []
        for command, expected in cases:
            result = subprocess.run([str(tracer), str(exe), *command], cwd=fixture, env=env, input=SENTINEL, capture_output=True, timeout=15)
            match = TRACE.search(result.stderr)
            credential = CREDENTIAL.search(result.stderr)
            if not match or not credential:
                raise RuntimeError(f"Missing tracer result: {command}")
            if int(credential.group(1)) != 0:
                raise RuntimeError(f"Credential canary open attempted: {command}")
            values = tuple(map(int, match.groups()))
            if result.returncode != expected or values[1:] != (0, 0, 0, 1, 0, expected) or any(secret in result.stdout + result.stderr for secret in (SENTINEL.strip(), CANARY, env["GH_TOKEN"].encode())):
                raise RuntimeError(f"Refusal regression: {command}: {values}, exit {result.returncode}")
            rows.append({"command": command, "expected_exit": expected, "syscall_entries": values[0], "network": 0, "spawn": 0, "fs_mutation_attempts": 0, "stdin_reads": 0, "credential_canary_opens": 0})
        if {p.relative_to(fixture).as_posix() for p in fixture.rglob("*")} != {"repotidy", ".git-credentials", ".netrc", "config", "config/gh", "config/gh/hosts.yml"}:
            raise RuntimeError("Unexpected fixture files")
        if any(path.read_bytes() != CANARY for path in canaries):
            raise RuntimeError("Credential canary changed")
        # Positive read-only routes are separate from refusal counts. Prepare
        # explicitly synthetic local state outside the traced executions.
        local = root / "local"
        local.mkdir()
        marker = local / ".git"
        marker.write_bytes(b"gitdir: /untrusted/remote-sentinel")
        db = root / "positive-release.db"
        product = {"host":"github.com","provider_id":42}
        manual = {
            "schema_version":1,"observed_now":100,"max_age":20,
            "mapping":{"product":product,"channel":"win_get","package":"Fixture.Package","arch":"x64","stable_only":True,"automatic":False},
            "release":{"product":product,"version":"1.0","prerelease":False,"artifact":{"arch":"x64","sha256":"a"*64}},
            "observation":{"channel":"win_get","package":"Fixture.Package","observed_at":95,"publication":"absent","submission":"none_confirmed","install":None,"auto_wait_until":None,"manual_exception":False}
        }
        record = subprocess.run([str(exe), "release", "record", "--db", str(db), "--actor", "1", "--selection", "2", "--stdin", "--json"],
                                cwd=fixture, env=env, input=json.dumps(manual).encode(), capture_output=True, timeout=15)
        if record.returncode != 2:
            raise RuntimeError("Cannot prepare synthetic positive release fixture")
        registry = {"schema_version":1,"selected_machine":"local","machines":[
            {"id":"local","roots":[str(local)]},{"id":"remote","roots":[str(root/"unobserved")]}],
            "max_depth":3,"max_entries":100}
        # Preserve actual bytes and file names, not just syscall counters.
        before = {str(path.relative_to(root)):hashlib.sha256(path.read_bytes()).hexdigest()
                  for path in root.rglob("*") if path.is_file()}
        positive_rows = []
        for name, command, stdin, needs_stdin in [
            ("discover", ["discover",str(local),"3","100","--json"], SENTINEL, False),
            ("registered_discovery", ["discover","registered","--stdin","--json"], json.dumps(registry).encode(), True),
            ("release_queue", ["release","queue","--db",str(db),"--actor","1","--selection","2","--json"], SENTINEL, False),
        ]:
            result = subprocess.run([str(tracer),str(exe),*command],cwd=fixture,env=env,input=stdin,capture_output=True,timeout=15)
            trace = TRACE.search(result.stderr)
            credential = CREDENTIAL.search(result.stderr)
            counts = tuple(map(int,trace.groups())) if trace else ()
            if (result.returncode != 2 or not counts or counts[0] <= 0 or
                counts[1:5] != (0,0,0,1) or (counts[5] > 0) != needs_stdin or
                counts[6] != 2 or not credential or int(credential.group(1)) != 0 or
                any(secret in result.stdout + result.stderr for secret in (SENTINEL.strip(),CANARY,env["GH_TOKEN"].encode()))):
                raise RuntimeError(f"Positive read-only trace regression: {name}: {counts}")
            report = json.loads(result.stdout)
            if report["remote_mutation"] is not False:
                raise RuntimeError(f"Unexpected authority: {name}")
            if name == "discover" and (len(report["candidates"]) != 1 or report["identity_verified"] is not False):
                raise RuntimeError("Missing marker observation")
            if name == "registered_discovery" and (report["unobserved_machine_count"] != 1 or report["registered_machine_coverage_verified"] is not False):
                raise RuntimeError("Missing unavailable-machine evidence")
            if name == "release_queue" and (len(report["rows"]) != 1 or report["live_authority"] is not False):
                raise RuntimeError("Missing historical release observation")
            positive_rows.append({"name":name,"syscall_entries":counts[0],"network":0,"spawn":0,
                                  "fs_mutation_attempts":0,"stdin_reads":counts[5],"credential_canary_opens":0})
        after = {str(path.relative_to(root)):hashlib.sha256(path.read_bytes()).hexdigest()
                 for path in root.rglob("*") if path.is_file()}
        if before != after:
            raise RuntimeError("Positive read-only trace changed fixture bytes or names")
        canary_probe = subprocess.run([str(tracer), "/usr/bin/python3", "-c",
                                       'from pathlib import Path; [p.read_bytes() for p in (Path(".git-credentials"),Path(".netrc"),Path("config/gh/hosts.yml"))]'],
                                      cwd=fixture, env=env, capture_output=True, timeout=15)
        match = CREDENTIAL.search(canary_probe.stderr)
        if canary_probe.returncode != 0 or not match or int(match.group(1)) != 3:
            raise RuntimeError("Credential path calibration failed")
        if view.read_bytes() != view_bytes:
            raise RuntimeError("Attention view changed during refusal audit")
        # Positive control: unconnected socket, synthetic stdin and disposable file.
        control = subprocess.run([str(tracer), "/usr/bin/python3", "-c", 'import os,socket; s=socket.socket(); s.close(); os.read(0, 1); open("control", "w").write("fixture")'], cwd=fixture, env=env, input=b"x", capture_output=True, timeout=15)
        match = TRACE.search(control.stderr)
        values = tuple(map(int, match.groups())) if match else ()
        if control.returncode != 0 or not values or not (values[1] > 0 and values[3] > 0 and values[5] > 0) or (fixture / "control").read_text() != "fixture":
            raise RuntimeError("Positive control failed")
        # Isolate each extra monitored class so the original positive control
        # cannot mask a missing new syscall classification.
        probes = {
            "clean": ("pass", (0, 0, 0)),
            "vectored_stdin": ("import os; os.readv(0,[bytearray(1)])", (0, 0, 1)),
            "metadata_write": ('import os; os.utime("control",(1,1))', (0, 1, 0)),
            "socket_option": ("import socket; s=socket.socket(); s.setsockopt(socket.SOL_SOCKET,socket.SO_REUSEADDR,1); s.close()", (2, 0, 0)),
        }
        probe_rows = {}
        for name, (script, expected_counts) in probes.items():
            probe = subprocess.run([str(tracer), "/usr/bin/python3", "-c", script], cwd=fixture, env=env, input=b"x", capture_output=True, timeout=15)
            probe_match = TRACE.search(probe.stderr)
            counts = tuple(map(int, probe_match.groups())) if probe_match else ()
            if probe.returncode != 0 or not counts or (counts[1], counts[3], counts[5]) != expected_counts or counts[2] != 0 or counts[4] != 1:
                raise RuntimeError(f"Tracer calibration failed: {name}: {counts}")
            probe_rows[name] = {"network": counts[1], "fs_mutation_attempts": counts[3], "stdin_reads": counts[5]}
        # Fork detection is intentionally fail-closed, not descendant tracing.
        fork = subprocess.run([str(tracer), "/usr/bin/python3", "-c", "import os; os.fork()"], cwd=fixture, env=env, capture_output=True, timeout=15)
        if fork.returncode != 126:
            raise RuntimeError("Fork positive control failed")
        print(json.dumps({"scope": "Linux x86-64, synthetic CI guard/offline/malformed and positive local read-only routes; selected syscall classes, no live provider, not full security certification", "binary_sha256": args.sha256, "cases": rows[:baseline_count], "extended_cases": rows[baseline_count:], "positive_control": {"network": values[1], "fs_mutation_attempts": values[3], "stdin_reads": values[5], "fork_refusal_exit": fork.returncode}, "calibration": probe_rows, "credential_canary_calibration": 3, "positive_read_only":positive_rows}, indent=2))


if __name__ == "__main__":
    main()
