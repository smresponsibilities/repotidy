"""Windows ConPTY smoke test; isolated synthetic data, never a real account."""
import hashlib
import importlib.metadata
import json
import os
from pathlib import Path
import select
import sys
import tempfile
import time

from winpty import PtyProcess
from terminal_match import contains_text

if os.name != "nt" or os.environ.get("GITHUB_ACTIONS") != "true":
    raise SystemExit("Windows CI only")
assert importlib.metadata.version("pywinpty") == "3.1.2"
# The wrapper treats numeric zero as false; force its backend via the environment.
os.environ["PYWINPTY_BACKEND"] = "0"
binary = Path(sys.argv[1]).resolve()
out = Path(sys.argv[2]).resolve()
results = []

with tempfile.TemporaryDirectory(prefix="repotidy-conpty-") as tmp:
    env = {key: os.environ[key] for key in ("SystemRoot", "PATH") if key in os.environ}
    env.update({"HOME":tmp, "USERPROFILE":tmp, "TEMP":tmp, "TMP":tmp,
                "TERM":"xterm-256color", "GITHUB_ACTIONS":"true"})
    for name, exit_key in (("quit", "q"), ("interrupt", "\x03")):
        child = None
        transcript = ""
        try:
            child = PtyProcess.spawn([str(binary), "tui", "--demo"],
                cwd=tmp, env=env, dimensions=(24,100))
            child.fileobj.settimeout(2)
            def pump():
                global transcript
                if select.select([child.fileobj], [], [], 0.1)[0]:
                    try:
                        transcript += child.read(65536)
                    except EOFError:
                        return False
                    assert len(transcript) < 1024 * 1024
                return True

            def expect(token, start=0):
                deadline = time.monotonic() + 15
                while not contains_text(transcript, token, start):
                    assert time.monotonic() < deadline, (name, token, transcript[-3000:])
                    assert pump(), (name, token, "unexpected EOF")
                    assert child.isalive() or contains_text(transcript, token, start)
            expect("HISTORICAL")
            start = len(transcript)
            child.write("\t")
            expect("Changes", start)
            start = len(transcript)
            child.write("/z")
            expect("not absence proof", start)
            start = len(transcript)
            child.write("\r")
            expect("READ ONLY", start)
            start = len(transcript)
            child.setwinsize(6, 100)
            expect("Resize terminal. q: quit", start)
            start = len(transcript)
            child.setwinsize(24, 100)
            expect("Changes", start)
            expect("not absence proof", start)
            expect("search: z", start)
            expect("NOT LIVE AUTHORITY", start)
            for mode in ("dark", "lite", "auto"):
                child.write("h")
                start = len(transcript)
                child.setwinsize(6, 100)
                expect("Resize terminal. q: quit", start)
                start = len(transcript)
                child.setwinsize(24, 100)
                expect("theme: " + mode, start)
                expect("search: z", start)
                expect("NOT LIVE AUTHORITY", start)
            child.write(exit_key)
            deadline = time.monotonic() + 15
            while child.isalive():
                assert time.monotonic() < deadline, (name, "exit timeout")
                pump()
            assert child.exitstatus == 2, (name, child.exitstatus)
            results.append({"exit":name,"returncode":2,"navigation":True,
                            "resize_preserved_selection_and_filter":True,
                            "contrast_cycle_preserved_filter":True})
        finally:
            if child is not None:
                if child.isalive():
                    child.close(force=True)
                else:
                    child.fileobj.close()
                    child._server.close()
            (out / ("conpty-" + name + ".ansi")).write_text(transcript, encoding="utf-8")
    assert not list(Path(tmp).iterdir()), "demo created unexpected files"
(out / "conpty-lifecycle.json").write_text(json.dumps({
    "commit":os.environ["GITHUB_SHA"], "target":os.environ["EXPECTED_TARGET"],
    "sdk":"pywinpty==3.1.2", "backend":"ConPTY",
    "binary_sha256":hashlib.sha256(binary.read_bytes()).hexdigest(),
    "results":results,
    "scope":"Synthetic interactive Windows console; host console mode restoration and focus not measured"
}, indent=2), encoding="utf-8")
