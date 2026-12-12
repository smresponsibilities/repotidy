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
        token = ["--token-stdin", "--json"]
        live = [["scan"], ["scan-graphql"], ["pulls"], ["attention", "5"], ["pull-threads", "fixture/repo", "42", "1"], ["pull-checks", "fixture/repo", "42", "1"], ["winget-manifest", "Fixture.Package", "1.0.0"], ["winget-presence", "Fixture.Package", "1.0.0"], ["winget-content", "Fixture.Package", "1.0.0"], ["scoop-manifest", "main", "fixture"], ["inspect", "fixture/repo", "42"], ["network", "fixture/repo", "42", "5"], ["transfer-preflight", "fixture/repo", "42", "target", "repo"], ["release", "inspect", "fixture/repo", "42", "1"]]
        package = ["package-target", "package-presence", "package-history", "package-first-add"]
        live.extend([[c, "fixture/tap", "42", "main", "Formula/fixture.rb"] for c in package])
        cases = [(c + token, 3) for c in live]
        cases += [(["crate-index", "fixture", "1.0.0", "--json"], 3), (["brew-info", "formula", "fixture", "--json"], 3), (["credential-save", "--actor", "1", "--selection", "1", "--token-stdin"], 3), (["credential-remove", "--actor", "1", "--selection", "1"], 3), (["scan", "--credential", "1", "1", "--json"], 3)]
        cases += [(["doctor", "--json"], 2), (["demo", "--json"], 2), (["release", "demo", "--json"], 2), (["tui", "--demo", "--render", "100", "18"], 2)]
        cases += [(["scoop-manifest", "fixture/bucket", "fixture"] + token, 4)]
        cases += [([c, "fixture/tap", "42", "main", "Formula/../fixture.rb"] + token, 4) for c in package]
        rows = []
        for command, expected in cases:
            result = subprocess.run([str(tracer), str(exe), *command], cwd=fixture, env=env, input=SENTINEL, capture_output=True, timeout=15)
            match = TRACE.search(result.stderr)
            if not match:
                raise RuntimeError(f"Missing tracer result: {command}")
            values = tuple(map(int, match.groups()))
            if result.returncode != expected or values[1:] != (0, 0, 0, 1, 0, expected) or SENTINEL.strip() in result.stdout + result.stderr:
                raise RuntimeError(f"Refusal regression: {command}: {values}, exit {result.returncode}")
            rows.append({"command": command, "expected_exit": expected, "syscall_entries": values[0], "network": 0, "spawn": 0, "fs_mutation_attempts": 0, "stdin_reads": 0})
        if {p.name for p in fixture.iterdir()} != {"repotidy"}:
            raise RuntimeError("Unexpected fixture files")
        # Positive control: unconnected socket, synthetic stdin and disposable file.
        control = subprocess.run([str(tracer), "/usr/bin/python3", "-c", 'import os,socket; s=socket.socket(); s.close(); os.read(0, 1); open("control", "w").write("fixture")'], cwd=fixture, env=env, input=b"x", capture_output=True, timeout=15)
        match = TRACE.search(control.stderr)
        values = tuple(map(int, match.groups())) if match else ()
        if control.returncode != 0 or not values or not (values[1] > 0 and values[3] > 0 and values[5] > 0) or (fixture / "control").read_text() != "fixture":
            raise RuntimeError("Positive control failed")
        # Fork detection is intentionally fail-closed, not descendant tracing.
        fork = subprocess.run([str(tracer), "/usr/bin/python3", "-c", "import os; os.fork()"], cwd=fixture, env=env, capture_output=True, timeout=15)
        if fork.returncode != 126:
            raise RuntimeError("Fork positive control failed")
        print(json.dumps({"scope": "Linux x86-64, synthetic CI guard/offline/malformed only; selected syscall classes, no live provider, not full security certification", "binary_sha256": args.sha256, "cases": rows, "positive_control": {"network": values[1], "fs_mutation_attempts": values[3], "stdin_reads": values[5], "fork_refusal_exit": fork.returncode}}, indent=2))


if __name__ == "__main__":
    main()
