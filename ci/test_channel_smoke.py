"""Test loopback package fixture infrastructure without installing any packages."""
import tempfile
import unittest
import io
import contextlib
import sys
from unittest.mock import patch
from pathlib import Path
from urllib.error import HTTPError
from urllib.request import Request, build_opener, ProxyHandler

from channel_smoke import Evidence, main, require_hosted_runner, run_channels, serve_exact_files


class ChannelInfrastructureTests(unittest.TestCase):
    def test_exact_loopback_allowlist_and_range(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "artifact"
            path.write_bytes(b"0123456789")
            with serve_exact_files({"artifact": path}) as (base, seen):
                opener = build_opener(ProxyHandler({}))
                def request(suffix="/artifact", **kwargs):
                    return opener.open(Request(base + suffix, **kwargs), timeout=5)
                with request() as response:
                    self.assertEqual(response.read(), b"0123456789")
                with request(method="HEAD") as response:
                    self.assertEqual(response.headers["Content-Length"], "10")
                    self.assertEqual(response.read(), b"")
                for header, expected, content_range in [
                    ("bytes=2-5", b"2345", "bytes 2-5/10"),
                    ("bytes=8-", b"89", "bytes 8-9/10"),
                    ("bytes=-3", b"789", "bytes 7-9/10"),
                ]:
                    with request(headers={"Range": header}) as response:
                        self.assertEqual(response.status, 206)
                        self.assertEqual(response.read(), expected)
                        self.assertEqual(response.headers["Content-Range"], content_range)
                for header in ("bytes=20-", "bytes=-0", "bytes=1-0", "bytes=0-1,3-4"):
                    with self.assertRaises(HTTPError) as error:
                        request(headers={"Range": header})
                    self.assertEqual(error.exception.code, 416)
                    error.exception.close()
                for suffix in ("/", "/missing", "/%2e%2e/artifact", "/artifact?x=1"):
                    with self.assertRaises(HTTPError) as error:
                        request(suffix)
                    self.assertEqual(error.exception.code, 404)
                    error.exception.close()
                self.assertEqual([row["status"] for row in seen],
                                 [200, 200, 206, 206, 206, 416, 416, 416, 416])

    def test_non_ascii_failure_preserves_native_status_on_legacy_console(self):
        with tempfile.TemporaryDirectory() as tmp:
            evidence = Evidence(Path(tmp))
            raw = io.BytesIO()
            console = io.TextIOWrapper(raw, encoding="cp1252", errors="strict")
            with contextlib.redirect_stdout(console):
                with self.assertRaisesRegex(RuntimeError, "exit 23, expected 0"):
                    evidence.run("non-ascii", [sys.executable, "-c",
                        "import sys; sys.stdout.buffer.write(bytes.fromhex('e29883')); sys.exit(23)"])
            console.flush()
            self.assertIn(b"exit=23", raw.getvalue())
            self.assertEqual(evidence.rows[0]["exit"], 23)
            self.assertIn("\u2603", (Path(tmp) / "channel-non-ascii.log").read_text(encoding="utf-8"))
            console.detach()

    def test_hosted_runner_required_before_evidence_or_install(self):
        valid = {"GITHUB_ACTIONS": "true", "RUNNER_ENVIRONMENT": "github-hosted",
                 "RUNNER_TEMP": "/fixture"}
        with patch.dict("os.environ", valid, clear=True):
            require_hosted_runner()
        rejected = [{k: v for k, v in valid.items() if k != missing}
                    for missing in valid]
        rejected.extend([
            dict(valid, RUNNER_ENVIRONMENT="self-hosted"),
            dict(valid, GITHUB_ACTIONS="false"),
            dict(valid, RUNNER_TEMP=""),
        ])
        for env in rejected:
            with self.subTest(env=env), patch.dict("os.environ", env, clear=True):
                with patch("channel_smoke.Path") as path:
                    with self.assertRaisesRegex(SystemExit, "Disposable hosted CI only"):
                        main()
                    path.assert_not_called()

    def test_unicode_channel_exception_does_not_abort_later_channels(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            evidence = Evidence(root)
            raw = io.BytesIO()
            console = io.TextIOWrapper(raw, encoding="cp1252", errors="strict")
            visited = []

            def fail(path):
                visited.append(path.name)
                raise RuntimeError("synthetic fixture failure \u2603")

            def succeed(path):
                visited.append(path.name)

            try:
                with contextlib.redirect_stdout(console):
                    with self.assertRaisesRegex(RuntimeError, "failed: first"):
                        run_channels(root, evidence, [("first", fail), ("second", succeed)])
                console.flush()
                self.assertIn(b"\\u2603", raw.getvalue())
            finally:
                console.detach()
            self.assertEqual(visited, ["first", "second"])
            results = evidence.info["channel_results"]
            self.assertEqual(results["first"]["status"], "failed")
            self.assertIn("\u2603", results["first"]["error"])
            self.assertEqual(results["second"]["status"], "passed")

    def test_failed_channel_does_not_hide_independent_results(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            evidence = Evidence(root)
            visited = []
            def fail(path):
                visited.append(path.name)
                raise RuntimeError("synthetic fixture failure")
            def succeed(path):
                self.assertTrue(path.is_dir())
                visited.append(path.name)
            with self.assertRaisesRegex(RuntimeError, "failed: first"):
                run_channels(root, evidence, [("first", fail), ("second", succeed)])
            self.assertEqual(visited, ["first", "second"])
            self.assertEqual(evidence.info["channel_results"]["first"]["status"], "failed")
            self.assertEqual(evidence.info["channel_results"]["second"]["status"], "passed")


if __name__ == "__main__":
    unittest.main()
