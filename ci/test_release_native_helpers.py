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


    def test_formula_binding_refuses_digest_drift(self):
        from distribution_candidates import validate_homebrew_formula_bindings, generate
        from release_bundle import TARGETS, names, package, assemble, fixture_binary
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            incoming = root / "incoming"
            incoming.mkdir()
            for target in TARGETS:
                name, _ = names("0.1.0", target)
                binary = root / name
                binary.write_bytes(fixture_binary(target))
                package(binary, incoming / ("release-" + target), "0.1.0", target, "a" * 40)
            bundle = root / "bundle"
            assemble(incoming, bundle, "0.1.0", "a" * 40)
            out = root / "out"
            generate(bundle, out, "MIT", "Synthetic Publisher", "Synthetic.RepoTidy")
            manifest = json.loads((bundle / "release-manifest.json").read_text(encoding="utf-8"))
            formula = (out / "repotidy.rb").read_text(encoding="utf-8")
            self.assertTrue(validate_homebrew_formula_bindings(formula, manifest))
            with self.assertRaises(ValueError):
                validate_homebrew_formula_bindings(
                    formula.replace(manifest["assets"][0]["archive_sha256"], "0" * 64), manifest)


if __name__ == "__main__":
    unittest.main()
