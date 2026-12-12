"""Run pinned gh-dash's real PR rendering test on its recorded public fixture.

Dependency acquisition and compilation precede a network-disabled execution.
This measures a dashboard render/assert/quit journey, not human review time.
"""
import json
import os
from pathlib import Path
import subprocess
import tempfile
import time

COMMIT = "de2927422dc69c097f79e98b98d45dd9b936d772"
BLOBS = {
    "go.mod": "ff4223108f13400b63421584c8e8db4844435c27",
    "internal/tui/ui_test.go": "8d0a59177d8d226f4e266de197400982f92595b7",
    "internal/tui/testdata/searchPullRequests.json": "bfcca3f79fe168578629e9808dbac0602a2a7658",
}

def main():
    assert os.environ.get("GITHUB_ACTIONS") == "true"
    evidence = Path("evidence")
    evidence.mkdir(exist_ok=True)
    report = {
        "source_commit": COMMIT, "source_blobs": BLOBS,
        "scope": "upstream TestFullOutput; recorded public PR data, no live account; not a human task comparison",
        "runs": [],
    }
    try:
        with tempfile.TemporaryDirectory(prefix="repotidy-gh-dash-") as temp:
            root = Path(temp)
            source = root / "source"
            source.mkdir()
            home = root / "home"
            home.mkdir(mode=0o700)
            env = {
                "PATH": os.environ["PATH"], "HOME": str(home),
                "XDG_CONFIG_HOME": str(home / ".config"), "TERM": "xterm-256color",
                "LC_ALL": "C.UTF-8", "GIT_CONFIG_NOSYSTEM": "1",
                "GIT_CONFIG_GLOBAL": "/dev/null", "GIT_TERMINAL_PROMPT": "0",
                "GIT_ALLOW_PROTOCOL": "https", "GOTOOLCHAIN": "auto",
                "GOPROXY": "https://proxy.golang.org", "GOSUMDB": "sum.golang.org",
                "GOWORK": "off", "GOCACHE": str(root / "cache"),
                "GOMODCACHE": str(root / "modules"), "CGO_ENABLED": "0",
            }
            def run(args, cwd=source, timeout=120):
                return subprocess.run(args, cwd=cwd, env=env, capture_output=True,
                                      text=True, check=True, timeout=timeout).stdout
            run(["git", "init", "-q"])
            run(["git", "fetch", "--depth=1", "https://github.com/dlvhdr/gh-dash.git", COMMIT])
            assert run(["git", "rev-parse", "FETCH_HEAD"]).strip() == COMMIT
            run(["git", "-c", "core.hooksPath=/dev/null", "checkout", "--detach", "FETCH_HEAD"])
            for path, digest in BLOBS.items():
                assert run(["git", "hash-object", path]).strip() == digest
            fixture = json.loads((source / "internal/tui/testdata/searchPullRequests.json").read_text())
            nodes = fixture["data"]["search"]["nodes"]
            assert any(row["number"] == 635 and row["title"] == "style: make assignment brief"
                       for row in nodes)
            report["fixture_pr_count"] = len(nodes)
            binary = root / "gh-dash-tui-test"
            start = time.monotonic()
            run(["go", "test", "-mod=readonly", "-c", "-o", str(binary), "./internal/tui"], timeout=720)
            report["compile_seconds"] = time.monotonic() - start
            # A fresh network namespace, then immediately drop root privileges.
            # No real tokens, inherited environment, or outbound network at execution.
            offline_env = {**env, "GOPROXY": "off", "GOSUMDB": "off",
                           "GOTOOLCHAIN": "local", "GIT_ALLOW_PROTOCOL": "file",
                           "GH_TOKEN": "fixture-only", "GH_ENTERPRISE_TOKEN": "fixture-only"}
            command = ["sudo", "-n", "unshare", "--net", "--", "setpriv",
                       "--reuid=" + str(os.getuid()), "--regid=" + str(os.getgid()),
                       "--clear-groups", "--", "env", "-i"]
            command += [key + "=" + value for key, value in offline_env.items()]
            # Confirm isolation rather than fall back to a real provider.
            probe = subprocess.run(command + ["python3", "-c",
                "import socket; assert all(name == 'lo' for _, name in socket.if_nameindex())"],
                cwd=source, capture_output=True, text=True, timeout=15)
            assert probe.returncode == 0, probe.stderr
            report["isolated_network"] = True
            for repeat in range(3):
                start = time.monotonic()
                result = subprocess.run(command + [str(binary), "-test.run", "^TestFullOutput$",
                                       "-test.v", "-test.count=1", "-test.timeout=20s"],
                                       cwd=source / "internal/tui", capture_output=True,
                                       text=True, timeout=30)
                elapsed = time.monotonic() - start
                report["runs"].append({
                    "repeat": repeat, "seconds": elapsed, "exit": result.returncode,
                    "render_assertion_passed": "--- PASS: TestFullOutput" in result.stdout,
                    "output": (result.stdout + result.stderr)[-12000:],
                })
                assert result.returncode == 0, result.stdout + result.stderr
                assert report["runs"][-1]["render_assertion_passed"]
            report["status"] = "passed"
    except Exception as exc:
        report["status"] = "failed"
        report["error"] = str(exc)[:2000]
        raise
    finally:
        (evidence / "competitor-dashboard.json").write_text(json.dumps(report, indent=2))
        summary = {key: value for key, value in report.items() if key != "runs"}
        summary["runs"] = [{key: value for key, value in row.items() if key != "output"}
                           for row in report["runs"]]
        print(json.dumps(summary))

if __name__ == "__main__":
    main()
