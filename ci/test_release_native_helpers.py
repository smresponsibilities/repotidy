"""Offline regression tests for native package rehearsal helpers."""
import hashlib
from pathlib import Path
import sys
import tempfile
import unittest

from channel_smoke import build_brew_formula
from owner_dogfood import run


class NativeRehearsalTests(unittest.TestCase):
    def test_utf8_subprocess_output(self):
        output = run(Path(sys.executable), "-c",
                     "import sys; sys.stdout.buffer.write(bytes.fromhex('e29490') + b' NOT LIVE AUTHORITY')",
                     expected=0)
        self.assertEqual(output, "\u2510 NOT LIVE AUTHORITY")

    def test_release_formula_without_default_fixture(self):
        with tempfile.TemporaryDirectory() as tmp:
            archive = Path(tmp) / "nonexistent-fixture.tar.gz"
            asset = "repotidy-0.1.0-x86_64-unknown-linux-gnu.tar.gz"
            release = ("class Repotidy < Formula\n"
                       f'  url "https://github.com/smresponsibilities/repotidy/releases/download/v0.1.0/{asset}"\n'
                       "end\n")
            formula = build_brew_formula("http://127.0.0.1:12345", archive,
                                         {asset: Path(tmp) / asset}, release)
            self.assertIn("class RepotidyCiFixture < Formula", formula)
            self.assertIn(f"http://127.0.0.1:12345/{asset}", formula)
            self.assertFalse(archive.exists())

    def test_default_formula_uses_real_fixture_hash(self):
        with tempfile.TemporaryDirectory() as tmp:
            archive = Path(tmp) / "fixture.tar.gz"
            archive.write_bytes(b"fixture")
            formula = build_brew_formula("http://127.0.0.1:12345", archive,
                                         {archive.name: archive}, None)
            self.assertIn(hashlib.sha256(b"fixture").hexdigest(), formula)
            self.assertIn(f"http://127.0.0.1:12345/{archive.name}", formula)


if __name__ == "__main__":
    unittest.main()
