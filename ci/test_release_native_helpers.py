"""Offline regression tests for native package rehearsal helpers."""
import hashlib
import json
import os
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch

from channel_smoke import build_brew_formula, brew_fixture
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

    def test_homebrew_unavailable_does_not_claim_install(self):
        class StubEvidence:
            def __init__(self, out):
                self.out = out
                self.info = {}
                self.calls = []

            def run(self, label, args, expected=0, env=None, cwd=None):
                self.calls.append((label, [str(value) for value in args]))
                return "Syntax OK\\n" if label == "brew-formula-ruby-syntax" else ""

            def verify_binary(self, label, path, candidate):
                self.calls.append((label, [str(path), str(candidate)]))

        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            binary = root / "repotidy"
            binary.write_bytes(b"synthetic native executable")
            fixture = root / "fixture"
            fixture.mkdir()
            evidence = StubEvidence(root / "evidence")
            evidence.out.mkdir()
            with patch("channel_smoke.homebrew_executable", return_value=None):
                brew_fixture(fixture, binary, evidence)
            self.assertTrue(any(name == "brew-formula-ruby-syntax" for name, _ in evidence.calls))
            # No self-comparison row: the caller owns the binary digest binding.
            self.assertFalse(any(name == "brew-unavailable-binary" for name, _ in evidence.calls))
            self.assertFalse(any(args and args[0] == "brew" for _, args in evidence.calls))
            self.assertIn("not run", evidence.info["homebrew_installation"])


    def test_winget_validation_warning_is_distinct_from_failure(self):
        from channel_smoke import WINGET_MANIFEST_WARNING, Evidence
        # Documented as APPINSTALLER_CLI_ERROR_MANIFEST_VALIDATION_WARNING.
        self.assertEqual(WINGET_MANIFEST_WARNING, -1978335192)
        with tempfile.TemporaryDirectory() as tmp:
            out = Path(tmp)
            evidence = Evidence(out)
            # Only the allowed codes pass, and the row records the allowance.
            evidence.run("allowed-code", [sys.executable, "-c", "raise SystemExit(7)"],
                         allowed=(0, 7))
            self.assertEqual(evidence.rows[-1]["allowed"], [0, 7])
            # Any other non-zero code stays a failure.
            with self.assertRaises(RuntimeError):
                evidence.run("winget-validate-refusal",
                             [sys.executable, "-c", "raise SystemExit(3)"],
                             allowed=(0, WINGET_MANIFEST_WARNING))
            # The default remains a strict zero exit.
            with self.assertRaises(RuntimeError):
                evidence.run("strict-zero", [sys.executable, "-c", "raise SystemExit(1)"])


    def test_stale_homebrew_shim_counts_as_unavailable(self):
        from channel_smoke import homebrew_executable
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            if os.name == "nt":
                shim = root / "brew.bat"
                shim.write_text("@exit /b 1\n", encoding="ascii")
            else:
                shim = root / "brew"
                shim.write_text("#!/bin/sh\nexit 1\n", encoding="ascii")
                shim.chmod(0o755)
            # A path entry that fails on invocation is not a usable Homebrew.
            # The standard prefixes are hidden too, so the test does not depend on
            # whether the machine running it has Homebrew installed.
            with patch("channel_smoke.shutil.which", return_value=str(shim)), \
                    patch("channel_smoke.Path.is_file", return_value=False):
                self.assertIsNone(homebrew_executable())
            # Nothing on PATH is also unavailable.
            with patch("channel_smoke.shutil.which", return_value=None), \
                    patch("channel_smoke.Path.is_file", return_value=False):
                self.assertIsNone(homebrew_executable())


    def test_winget_validation_tolerates_only_allowlisted_warnings(self):
        from channel_smoke import WINGET_MANIFEST_WARNING, WINGET_TOLERATED_WARNINGS
        from release_native_validation import winget_validate

        class StubEvidence:
            def __init__(self, exit_code, output):
                self.info = {}
                self.rows = [{"case": "validate", "exit": exit_code}]
                self.output = output

            def run(self, label, args, expected=0, env=None, cwd=None, allowed=None):
                self.rows[-1] = {"case": label, "exit": self.rows[-1]["exit"]}
                return self.output

        # Nothing is allowlisted by default: any warning fails the gate.
        self.assertEqual(WINGET_TOLERATED_WARNINGS, ())
        clean = "Manifest validation succeeded.\n"
        self.assertEqual(winget_validate(StubEvidence(0, clean), "v", Path(".")), "clean")
        # The warning exit code alone is not a pass: readable warning text is required.
        with self.assertRaisesRegex(ValueError, "no Manifest Warning line"):
            winget_validate(StubEvidence(
                WINGET_MANIFEST_WARNING, "Manifest validation succeeded with warnings.\n"),
                "v", Path("."))
        with self.assertRaisesRegex(ValueError, "beyond the allowlist"):
            winget_validate(StubEvidence(
                WINGET_MANIFEST_WARNING,
                "Manifest validation succeeded with warnings.\n"
                "Manifest Warning: Schema header not found. File: RepoTidy.CIBundle.installer.yaml\n"),
                "v", Path("."))
        tolerated = StubEvidence(WINGET_MANIFEST_WARNING,
                                 "Manifest validation succeeded with warnings.\n"
                                 "Manifest Warning: Optional field PublisherUrl is absent.\n")
        self.assertEqual(winget_validate(tolerated, "v", Path("."),
                                         tolerated=("Optional field PublisherUrl is absent",)), "warnings")
        self.assertTrue(tolerated.info["v_warnings"])
        with self.assertRaisesRegex(ValueError, "beyond the allowlist"):
            winget_validate(StubEvidence(
                WINGET_MANIFEST_WARNING,
                "Manifest validation succeeded with warnings.\n"
                "Manifest Warning: Schema header not found. File: RepoTidy.CIBundle.installer.yaml\n"),
                "v", Path("."), tolerated=("Optional field PublisherUrl is absent",))

    def test_partial_rehearsal_is_visible(self):
        from release_bundle import assemble, coverage, names, package, fixture_binary
        from release_bundle import TARGETS
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            source = root / "in"
            source.mkdir()
            for target in TARGETS[:3]:
                name, _ = names("0.1.0", target)
                binary = root / name
                binary.write_bytes(fixture_binary(target))
                package(binary, source / ("release-" + target), "0.1.0", target, "a" * 40)
            assemble(source, root / "rehearsal", "0.1.0", "a" * 40, allow_partial=True, annotate=False)
            lines = coverage(root / "rehearsal")
            text = "\n".join(lines)
            self.assertIn("partial rehearsal", text)
            self.assertIn("not a full-matrix bundle", text)
            self.assertIn(TARGETS[3], text)

    def test_homebrew_unavailable_only_when_no_candidate_runs(self):
        from channel_smoke import homebrew_executable
        # An unusable PATH entry must not stop the standard prefixes being probed,
        # and the result is unavailable only when no candidate runs at all.
        with patch("channel_smoke.shutil.which", return_value=None):
            with patch("channel_smoke.Path.is_file", return_value=False):
                self.assertIsNone(homebrew_executable())

    @unittest.skipIf(os.name == "nt", "Homebrew runs on a POSIX prefix layout")
    def test_homebrew_environment_asks_shellenv_and_keeps_existing_values(self):
        from channel_smoke import homebrew_environment

        class Shellenv:
            returncode = 0
            stdout = ('export HOMEBREW_PREFIX="/opt/homebrew";\n'
                      'export HOMEBREW_CELLAR="/opt/homebrew/Cellar";\n'
                      'export HOMEBREW_REPOSITORY="/opt/homebrew";\n'
                      'export PATH="/opt/homebrew/bin:/opt/homebrew/sbin${PATH+:$PATH}";\n')

        cleared = {k: v for k, v in os.environ.items() if not k.startswith("HOMEBREW_")}
        with patch.dict(os.environ, cleared, clear=True), \
                patch("channel_smoke.subprocess.run", return_value=Shellenv()) as run:
            before = os.environ.get("PATH")
            homebrew_environment("/opt/homebrew/bin/brew")
            # The shell is named, so a fish or csh $SHELL cannot change the syntax.
            self.assertEqual(run.call_args.args[0], ["/opt/homebrew/bin/brew", "shellenv", "sh"])
            self.assertEqual(os.environ["HOMEBREW_PREFIX"], "/opt/homebrew")
            self.assertEqual(os.environ["HOMEBREW_CELLAR"], "/opt/homebrew/Cellar")
            # Apple Silicon's repository is the prefix itself, not prefix/Homebrew.
            self.assertEqual(os.environ["HOMEBREW_REPOSITORY"], "/opt/homebrew")
            # The shellenv PATH line uses ${PATH+:$PATH} and is left to the caller.
            self.assertEqual(os.environ.get("PATH"), before)
        # An already-set value is never overwritten.
        with patch.dict(os.environ, {"HOMEBREW_PREFIX": "/custom"}, clear=True), \
                patch("channel_smoke.subprocess.run", return_value=Shellenv()):
            homebrew_environment("/opt/homebrew/bin/brew")
            self.assertEqual(os.environ["HOMEBREW_PREFIX"], "/custom")
            self.assertEqual(os.environ["HOMEBREW_CELLAR"], "/opt/homebrew/Cellar")
        # A shellenv that fails sets nothing.
        class Failing:
            returncode = 1
            stdout = ""
        with patch.dict(os.environ, {}, clear=True), \
                patch("channel_smoke.subprocess.run", return_value=Failing()):
            homebrew_environment("/opt/homebrew/bin/brew")
            self.assertEqual(os.environ, {})


if __name__ == "__main__":
    unittest.main()
