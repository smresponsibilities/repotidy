"""Synthetic positive and tampering tests for offline public-registry replay."""
import copy
import hashlib
import importlib.util
import json
from pathlib import Path
import tempfile
import unittest
import zipfile

spec = importlib.util.spec_from_file_location(
    "registry_verifier", Path(__file__).with_name("verify-public-registry-evidence.py"))
verifier = importlib.util.module_from_spec(spec)
spec.loader.exec_module(verifier)


def fixture():
    payloads = {
        "formula": {"tap": "homebrew/core", "name": "jq", "versions": {"stable": "1.0"},
                    "urls": {"stable": {"checksum": "a" * 64}}, "revision": 0},
        "cask": {"tap": "homebrew/cask", "token": "visual-studio-code", "version": "1.0",
                 "sha256": "no_check", "variations": {"arm64": {"sha256": "b" * 64}}},
        "crate": {"name": "semver", "vers": "1.0.28", "cksum": "c" * 64, "yanked": False},
    }
    files = {}
    rows = []
    for kind, payload in payloads.items():
        data = json.dumps(payload).encode()
        projection = verifier.comparator.independent(kind, data)
        for phase in ("before", "after"):
            files[f"public-registry-response-{kind}-{phase}.bin"] = data
        rows.append({"kind": kind, "url": verifier.URLS[kind], "status": "match",
                     "adapter_status": "observed", "before_response_sha256": verifier.digest(data),
                     "response_sha256": verifier.digest(data),
                     "before_independent_projection": copy.deepcopy(projection),
                     "independent_projection": copy.deepcopy(projection),
                     "adapter_projection": copy.deepcopy(projection)})
    return {"scope": verifier.SCOPE, "commit": "a" * 40, "status": "passed",
            "adapter_seconds": 0.1, "comparisons": rows}, files


class ReplayTests(unittest.TestCase):
    def check(self, report, files, *, raw_report=None, expected=None, duplicate=False):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "fixture.zip"
            with zipfile.ZipFile(path, "w") as archive:
                archive.writestr(verifier.REPORT, json.dumps(report) if raw_report is None else raw_report)
                for name, data in files.items():
                    archive.writestr(name, data)
                if duplicate:
                    archive.writestr(verifier.REPORT, json.dumps(report))
            digest = hashlib.sha256(path.read_bytes()).hexdigest()
            return verifier.verify(path, digest if expected is None else expected)

    def test_positive(self):
        report, files = fixture()
        result = self.check(report, files)
        self.assertEqual((result["providers"], result["responses"]), (3, 6))

    def test_tampering(self):
        for case in ("outer_digest", "response_digest", "projection", "adapter",
                     "missing_provider", "duplicate_provider", "missing_file",
                     "extra_file", "scope", "bool_timing", "duplicate_key",
                     "changed_bracket", "duplicate_crate_version", "duplicate_entry",
                     "wrong_formula_identity", "wrong_cask_tap"):
            with self.subTest(case=case):
                report, files = fixture()
                row = report["comparisons"][0]
                options = {}
                if case == "outer_digest":
                    options["expected"] = "0" * 64
                elif case == "response_digest":
                    row["response_sha256"] = "0" * 64
                elif case == "projection":
                    row["independent_projection"]["version"] = "tampered"
                elif case == "adapter":
                    row["adapter_projection"]["version"] = "tampered"
                elif case == "missing_provider":
                    report["comparisons"].pop()
                elif case == "duplicate_provider":
                    report["comparisons"][1] = copy.deepcopy(row)
                elif case == "missing_file":
                    files.pop(next(iter(files)))
                elif case == "extra_file":
                    files["unexpected"] = b"extra"
                elif case == "scope":
                    report["scope"] = "verified installation"
                elif case == "bool_timing":
                    report["adapter_seconds"] = True
                elif case == "duplicate_key":
                    options["raw_report"] = '{"scope":"duplicate",' + json.dumps(report)[1:]
                elif case == "changed_bracket":
                    name = "public-registry-response-formula-before.bin"
                    data = json.loads(files[name])
                    data["versions"]["stable"] = "2.0"
                    files[name] = json.dumps(data).encode()
                    row["before_response_sha256"] = verifier.digest(files[name])
                    row["before_independent_projection"] = verifier.comparator.independent("formula", files[name])
                elif case == "duplicate_crate_version":
                    name = "public-registry-response-crate-after.bin"
                    files[name] = files[name] + b"\n" + files[name]
                    report["comparisons"][2]["response_sha256"] = verifier.digest(files[name])
                elif case in ("wrong_formula_identity", "wrong_cask_tap"):
                    kind = "formula" if case == "wrong_formula_identity" else "cask"
                    row = next(r for r in report["comparisons"] if r["kind"] == kind)
                    data = json.loads(files[f"public-registry-response-{kind}-before.bin"])
                    data["name" if kind == "formula" else "tap"] = "other"
                    raw = json.dumps(data).encode()
                    for phase in ("before", "after"):
                        files[f"public-registry-response-{kind}-{phase}.bin"] = raw
                    row["before_response_sha256"] = row["response_sha256"] = verifier.digest(raw)
                    for key in ("before_independent_projection", "independent_projection", "adapter_projection"):
                        row[key] = verifier.comparator.independent(kind, raw)
                elif case == "duplicate_entry":
                    options["duplicate"] = True
                with self.assertRaises(ValueError):
                    self.check(report, files, **options)


if __name__ == "__main__":
    unittest.main(verbosity=2)
