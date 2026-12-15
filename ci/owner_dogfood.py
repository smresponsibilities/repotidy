#!/usr/bin/env python3
"""Offline owner smoke only. No live provider requests or credentials."""
import argparse
import json
import os
from pathlib import Path
import subprocess
import tempfile


def run(binary, *args, payload=None, expected=2, cwd=None, env=None):
    result = subprocess.run(
        [str(binary), *args],
        input=payload or "",
        text=True,
        encoding="utf-8",
        capture_output=True,
        timeout=30,
        check=False,
        cwd=cwd,
        env=env,
    )
    if result.returncode != expected:
        raise RuntimeError(f"{args[0]}: exit {result.returncode}, expected {expected}")
    return result.stdout


def require(condition, message):
    if not condition:
        raise RuntimeError(message)


def smoke(binary):
    # Keep child configuration and current directory independent of owner state.
    with tempfile.TemporaryDirectory(prefix="repotidy-smoke-home-") as directory:
        base = Path(directory).resolve()
        env = {key: os.environ[key] for key in
               ("SystemRoot", "WINDIR", "COMSPEC", "PATH", "TMP", "TEMP")
               if key in os.environ}
        for key in ("HOME", "USERPROFILE", "XDG_CONFIG_HOME", "XDG_DATA_HOME",
                    "XDG_CACHE_HOME", "APPDATA", "LOCALAPPDATA"):
            env[key] = str(base)
        execute_smoke(binary, base, env)


def execute_smoke(binary, base, env):
    def invoke(*args, **kwargs):
        return run(binary, *args, cwd=base, env=env, **kwargs)

    require("repotidy" in invoke("--version", expected=0).lower(), "version")
    require("release sync" in invoke("--help", expected=0), "sync help")
    for args in (("doctor", "--json"), ("demo", "--json"), ("release", "demo", "--json")):
        require(isinstance(json.loads(invoke(*args)), dict), "expected JSON object")
    with tempfile.TemporaryDirectory(prefix="repotidy-owner-") as directory:
        fixture = Path(directory).resolve()
        selected = fixture / "selected"
        selected.mkdir()
        (selected / ".git").mkdir()
        sentinel = selected / ".env"
        sentinel.write_bytes(b"fixture-private-canary")
        config = {
            "schema_version": 1,
            "selected_machine": "local",
            "machines": [
                {"id": "local", "roots": [str(selected)]},
                {"id": "offline", "roots": [str(fixture / "unavailable")]},
            ],
            "max_depth": 4,
            "max_entries": 100,
        }
        output = invoke("discover", "registered", "--stdin", "--json",
                     payload=json.dumps(config))
        report = json.loads(output)
        require(report["machines"][0]["roots"][0]["secret_name_warning"] is True,
                "secret-name warning")
        require(report["machines"][1]["state"] == "not_observed", "offline scope")
        require(report["retention_authorized"] is False, "retention authority")
        require("fixture-private-canary" not in output, "private output")
        require(sentinel.read_bytes() == b"fixture-private-canary", "fixture changed")
    rendered = invoke("tui", "--demo", "--render", "100", "18")
    require("NOT LIVE AUTHORITY" in rendered, "terminal authority warning")
    print("PASS: seven offline smoke commands; D1/D2/D3 not run.")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("executable", type=Path)
    args = parser.parse_args()
    if not args.executable.is_absolute() or not args.executable.is_file():
        parser.error("supply an absolute candidate executable path")
    smoke(args.executable)
