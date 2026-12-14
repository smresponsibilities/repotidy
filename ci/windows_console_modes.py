"""Native Windows console mode evidence, separate from the ConPTY transcript."""
import ctypes
from ctypes import wintypes
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import time
import traceback


def worker(binary, result):
    import msvcrt

    kernel = ctypes.WinDLL("kernel32", use_last_error=True)
    kernel.GetConsoleMode.argtypes = [wintypes.HANDLE, ctypes.POINTER(wintypes.DWORD)]
    kernel.GetConsoleMode.restype = wintypes.BOOL
    kernel.SetConsoleMode.argtypes = [wintypes.HANDLE, wintypes.DWORD]
    kernel.SetConsoleMode.restype = wintypes.BOOL

    class KeyEvent(ctypes.Structure):
        _fields_ = [("down", wintypes.BOOL), ("repeat", wintypes.WORD),
                    ("vk", wintypes.WORD), ("scan", wintypes.WORD),
                    ("char", wintypes.WCHAR), ("control", wintypes.DWORD)]

    class Event(ctypes.Structure):
        # KEY_EVENT_RECORD occupies the 16-byte INPUT_RECORD union.
        _fields_ = [("kind", wintypes.WORD), ("key", KeyEvent)]

    assert ctypes.sizeof(KeyEvent) == 16 and ctypes.sizeof(Event) == 20
    kernel.WriteConsoleInputW.argtypes = [
        wintypes.HANDLE, ctypes.POINTER(Event), wintypes.DWORD,
        ctypes.POINTER(wintypes.DWORD)]
    kernel.WriteConsoleInputW.restype = wintypes.BOOL
    kernel.FlushConsoleInputBuffer.argtypes = [wintypes.HANDLE]
    kernel.FlushConsoleInputBuffer.restype = wintypes.BOOL

    def check(ok):
        if not ok:
            raise ctypes.WinError(ctypes.get_last_error())

    def mode(handle):
        value = wintypes.DWORD()
        check(kernel.GetConsoleMode(handle, ctypes.byref(value)))
        return value.value

    def send(handle, key, vk, control):
        event = Event(1, KeyEvent(True, 1, vk, 0, key, control))
        written = wintypes.DWORD()
        check(kernel.WriteConsoleInputW(handle, ctypes.byref(event), 1,
                                        ctypes.byref(written)))
        assert written.value == 1

    rows = []
    with tempfile.TemporaryDirectory(prefix="repotidy-console-") as tmp:
        env = {k: os.environ[k] for k in ("SystemRoot", "PATH") if k in os.environ}
        env.update(HOME=tmp, USERPROFILE=tmp, TEMP=tmp, TMP=tmp,
                   TERM="xterm-256color", GITHUB_ACTIONS="true")
        with open("CONIN$", "rb", buffering=0) as inp, open("CONOUT$", "wb", buffering=0) as out:
            ih = msvcrt.get_osfhandle(inp.fileno())
            oh = msvcrt.get_osfhandle(out.fileno())
            original_in, original_out = mode(ih), mode(oh)
            # Match an ordinary cooked console with VT output already enabled.
            # No assertion about restoring a legacy non-VT output mode.
            check(kernel.SetConsoleMode(ih, original_in | 7))
            check(kernel.SetConsoleMode(oh, original_out | 5))
            before = (mode(ih), mode(oh))
            try:
                for name, key, vk, control in (("quit", "q", 0x51, 0),
                                                ("interrupt", "\x03", 0x43, 8)):
                    check(kernel.FlushConsoleInputBuffer(ih))
                    child = subprocess.Popen([str(binary), "tui", "--demo"],
                                             stdin=inp, stdout=out, stderr=out,
                                             cwd=tmp, env=env)
                    try:
                        deadline = time.monotonic() + 20
                        while mode(ih) & 7:
                            assert child.poll() is None, (name, child.returncode)
                            assert time.monotonic() < deadline, (name, "raw mode timeout")
                            time.sleep(0.02)
                        during = (mode(ih), mode(oh))
                        assert during[0] != before[0]
                        send(ih, key, vk, control)
                        assert child.wait(timeout=20) == 2, (name, child.returncode)
                        after = (mode(ih), mode(oh))
                        assert after == before, (name, before, during, after)
                        rows.append({"exit": name, "returncode": 2,
                                     "before": list(before), "during": list(during),
                                     "after": list(after), "modes_restored": True})
                    finally:
                        if child.poll() is None:
                            child.kill()
                            child.wait(timeout=5)
            finally:
                check(kernel.SetConsoleMode(ih, original_in))
                check(kernel.SetConsoleMode(oh, original_out))
        assert not list(Path(tmp).iterdir())
    result.write_text(json.dumps({"results": rows}, indent=2), encoding="utf-8")


def main():
    if os.name != "nt" or os.environ.get("GITHUB_ACTIONS") != "true":
        raise SystemExit("Windows CI only")
    if sys.argv[1] == "--worker":
        try:
            worker(Path(sys.argv[2]), Path(sys.argv[3]))
        except Exception:
            Path(sys.argv[3]).write_text(traceback.format_exc(), encoding="utf-8")
            raise
        return
    binary, out = (Path(p).resolve() for p in sys.argv[1:3])
    with tempfile.TemporaryDirectory(prefix="repotidy-console-worker-") as tmp:
        result = Path(tmp) / "result.json"
        process = subprocess.run(
            [sys.executable, str(Path(__file__).resolve()), "--worker",
             str(binary), str(result)],
            creationflags=subprocess.CREATE_NEW_CONSOLE, timeout=110)
        assert process.returncode == 0, result.read_text(encoding="utf-8") if result.exists() else "no worker evidence"
        evidence = json.loads(result.read_text(encoding="utf-8"))
    assert len(evidence["results"]) == 2
    evidence.update(commit=os.environ["GITHUB_SHA"], target=os.environ["EXPECTED_TARGET"],
                    binary_sha256=hashlib.sha256(binary.read_bytes()).hexdigest(),
                    scope="New native console; cooked input and pre-enabled VT output; exact modes on quit and Ctrl+C")
    (out / "windows-console-modes.json").write_text(json.dumps(evidence, indent=2), encoding="utf-8")


if __name__ == "__main__":
    main()
