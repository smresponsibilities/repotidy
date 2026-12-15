#!/usr/bin/env python3
"""Offline owner smoke only. No live provider requests or credentials."""
import argparse
import json
from pathlib import Path
import subprocess
import tempfile


def run(binary, *args, payload=None, expected=2):
    result = subprocess.run(
        [str(binary), *args],
        input=payload or "",
        text=True,
        capture_output=True,
        timeout=30,
        check=False,
    )
    if result.returncode != expected:
        raise RuntimeError(f"{args[0]}: exit {result.returncode}, expected {expected}")
    return result.stdout


def require(condition, message):
    if not condition:
        raise RuntimeError(message)


def smoke(binary):
    require("repotidy" in run(binary, "--version", expected=0).lower(), "version")
    require("release sync" in run(binary, "--help", expected=0), "sync help")
    for args in (("doctor", "--json"), ("demo", "--json"), ("release", "demo", "--json")):
        require(isinstance(json.loads(run(binary, *args)), dict), "expected JSON object")
    with tempfile.TemporaryDirectory(prefix="repotidy-owner-") as directory:
        base = Path(directory).resolve()
        selected = base / "selected"
        selected.mkdir()
        (selected / ".git").mkdir()
        sentinel = selected / ".env"
        sentinel.write_bytes(b"fixture-private-canary")
        config = {
            "schema_version": 1,
            "selected_machine": "local",
            "machines": [
                {"id": "local", "roots": [str(selected)]},
                {"id": "offline", "roots": [str(base / "unavailable")]},
            ],
            "max_depth": 4,
            "max_entries": 100,
        }
        output = run(binary, "discover", "registered", "--stdin", "--json",
                     payload=json.dumps(config))
        report = json.loads(output)
        require(report["machines"][0]["roots"][0]["secret_name_warning"] is True,
                "secret-name warning")
        require(report["machines"][1]["state"] == "not_observed", "offline scope")
        require(report["retention_authorized"] is False, "retention authority")
        require("fixture-private-canary" not in output, "private output")
        require(sentinel.read_bytes() == b"fixture-private-canary", "fixture changed")
    rendered = run(binary, "tui", "--demo", "--render", "100", "18")
    require("NOT LIVE AUTHORITY" in rendered, "terminal authority warning")
    print("PASS: seven offline smoke commands; D1/D2/D3 not run.")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("executable", type=Path)
    args = parser.parse_args()
    if not args.executable.is_absolute() or not args.executable.is_file():
        parser.error("supply an absolute candidate executable path")
    smoke(args.executable)
