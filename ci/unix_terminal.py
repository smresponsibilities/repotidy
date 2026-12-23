"""Shared native POSIX PTY lifecycle, used by candidate and matrix."""
import hashlib
import json
import os
from pathlib import Path
import subprocess
import tempfile
from terminal_match import contains_text


def interactive_terminal(binary, evidence):
    import fcntl, pty, select, struct, termios, time
    binary = binary.resolve()
    assert os.environ.get("GITHUB_ACTIONS") == "true"
    results = []
    with tempfile.TemporaryDirectory(prefix="repotidy-tty-") as tmp:
        env = {"HOME":tmp, "PATH":os.environ["PATH"], "TERM":"xterm-256color",
               "GITHUB_ACTIONS":"true"}
        for name, exit_key in (("quit", b"q"), ("interrupt", b"\x03")):
            master, slave = pty.openpty()
            process = None
            transcript = bytearray()
            try:
                fcntl.ioctl(slave, termios.TIOCSWINSZ, struct.pack("HHHH", 24, 100, 0, 0))
                original = termios.tcgetattr(slave)
                process = subprocess.Popen([str(binary), "tui", "--demo"],
                    stdin=slave, stdout=slave, stderr=slave, cwd=tmp, env=env)
                def expect(token, start=0):
                    deadline = time.monotonic() + 10
                    while not contains_text(bytes(transcript[start:]).decode("utf-8", errors="replace"), token.decode("ascii")):
                        if time.monotonic() >= deadline or process.poll() is not None:
                            raise AssertionError((name, token, bytes(transcript[-3000:])))
                        if select.select([master], [], [], 0.1)[0]:
                            transcript.extend(os.read(master, 65536))
                            assert len(transcript) < 1024 * 1024
                expect(b"HISTORICAL")
                assert b"\x1b[?1049h" in transcript
                assert termios.tcgetattr(slave) != original
                assert b"\x1b[?1004h" in transcript
                start = len(transcript)
                os.write(master, b"\x1b[O")
                expect(b"UNFOCUSED", start)
                start = len(transcript)
                os.write(master, b"\x1b[I")
                expect(b"READ ONLY", start)
                start = len(transcript)
                os.write(master, b"\t")
                expect(b"Changes", start)
                start = len(transcript)
                os.write(master, b"/z")
                expect(b"not absence proof", start)
                start = len(transcript)
                os.write(master, b"\r")
                expect(b"READ ONLY", start)
                # No artificial input or SIGWINCH is needed: the app polls geometry.
                start = len(transcript)
                fcntl.ioctl(slave, termios.TIOCSWINSZ, struct.pack("HHHH", 6, 100, 0, 0))
                assert struct.unpack("HHHH", fcntl.ioctl(slave, termios.TIOCGWINSZ, bytes(8)))[:2] == (6, 100)
                expect(b"Resize terminal. q: quit", start)
                start = len(transcript)
                fcntl.ioctl(slave, termios.TIOCSWINSZ, struct.pack("HHHH", 24, 100, 0, 0))
                assert struct.unpack("HHHH", fcntl.ioctl(slave, termios.TIOCGWINSZ, bytes(8)))[:2] == (24, 100)
                expect(b"Changes", start)
                expect(b"not absence proof", start)
                expect(b"search: z", start)
                expect(b"NOT LIVE AUTHORITY", start)
                for mode in (b"dark", b"lite", b"auto"):
                    os.write(master, b"h")
                    # Resize forces a full redraw, independent of diff/SGR optimization.
                    start = len(transcript)
                    fcntl.ioctl(slave, termios.TIOCSWINSZ, struct.pack("HHHH", 6, 100, 0, 0))
                    expect(b"Resize terminal. q: quit", start)
                    start = len(transcript)
                    fcntl.ioctl(slave, termios.TIOCSWINSZ, struct.pack("HHHH", 24, 100, 0, 0))
                    expect(b"theme: " + mode, start)
                    expect(b"search: z", start)
                    expect(b"NOT LIVE AUTHORITY", start)
                os.write(master, exit_key)
                deadline = time.monotonic() + 10
                while process.poll() is None and time.monotonic() < deadline:
                    if select.select([master], [], [], 0.1)[0]:
                        transcript.extend(os.read(master, 65536))
                assert process.poll() == 2, (name, process.poll())
                while select.select([master], [], [], 0)[0]:
                    transcript.extend(os.read(master, 65536))
                assert b"\x1b[?1049l" in transcript
                assert b"\x1b[?25h" in transcript
                assert b"\x1b[?1004l" in transcript
                assert termios.tcgetattr(slave) == original
                results.append({"exit":name,"returncode":2,
                                "terminal_restored":True,"navigation":True,
                                "resize_preserved_selection_and_filter":True,
                                "contrast_cycle_preserved_filter":True})
            finally:
                if process is not None and process.poll() is None:
                    process.kill()
                    process.wait(timeout=5)
                os.close(master)
                os.close(slave)
                (evidence / ("terminal-" + name + ".ansi")).write_bytes(transcript)
        assert not list(Path(tmp).iterdir()), "demo created unexpected files"
    (evidence / "terminal-lifecycle.json").write_text(json.dumps({
        "commit":os.environ["GITHUB_SHA"], "results":results,
        "binary_sha256":hashlib.sha256(binary.read_bytes()).hexdigest(),
        "target":os.environ["EXPECTED_TARGET"],
        "scope":"Native Unix PTY, offline synthetic demo; no live refresh claim"
    }, indent=2), encoding="utf-8")
