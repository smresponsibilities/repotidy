#!/usr/bin/env python3
"""Regression checks for offline library evidence parsing; no network or runtime claims."""
import importlib.util
import json
from pathlib import Path
import tempfile
import unittest
import zipfile

SPEC = importlib.util.spec_from_file_location(
    "verify_library_evidence", Path(__file__).with_name("verify-library-evidence.py")
)
verifier = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(verifier)


class EvidenceVerifierTests(unittest.TestCase):
    def test_duplicate_keys_and_nonfinite_constants(self):
        for payload in (
            b'{"a":1,"a":2}',
            b'{"row":{"a":1,"a":2}}',
            b'{"a":NaN}',
            b'{"a":Infinity}',
            b'{"a":-Infinity}',
        ):
            with self.subTest(payload=payload), self.assertRaises(ValueError):
                verifier.parse_report(payload)
        self.assertEqual(verifier.parse_report(b'{"a":{"b":1},"c":{"b":2}}'),
                         {"a": {"b": 1}, "c": {"b": 2}})

    def test_median_type(self):
        for value in (True, False, "1", float("nan"), float("inf"), 2):
            with self.subTest(value=value), self.assertRaises(ValueError):
                verifier.check_median(value, 1)
        verifier.check_median(1, 1.0)
        verifier.check_median(1.5, 1.5)

    def test_ambiguous_archive_rejected_even_with_matching_hash(self):
        lock = b"synthetic lock bytes"
        for prefix in ("git-library-comparison", "http-library-comparison"):
            with self.subTest(prefix=prefix), tempfile.TemporaryDirectory() as directory:
                path = Path(directory) / "evidence.zip"
                for payload in (
                    json.dumps({"lock_sha256": verifier.sha(lock)}).encode(),
                    ('{"lock_sha256":"%s","lock_sha256":"%s"}'
                     % (verifier.sha(lock), verifier.sha(lock))).encode(),
                ):
                    with zipfile.ZipFile(path, "w") as archive:
                        archive.writestr(prefix + ".Cargo.lock", lock)
                        archive.writestr(prefix + ".json", payload)
                    digest = verifier.sha(path.read_bytes())
                    if payload.count(b'"lock_sha256"') == 1:
                        self.assertEqual(verifier.read_artifact(path, digest, prefix)[0], lock)
                    else:
                        with self.assertRaisesRegex(ValueError, "duplicate JSON key"):
                            verifier.read_artifact(path, digest, prefix)


    def full_report(self, kind, lock):
        report = {
            "lock_sha256": verifier.sha(lock), "source_sha256": "a" * 64,
            "binary_sha256": "b" * 64, "network_namespace_required": True,
            "product_equivalence": False, "speed_superiority_claimed": False,
        }
        if kind == "git":
            report.update(versions={"gix": "0.73.0", "git2": "0.20.2"},
                          fixture_sha256_before_and_after="c" * 64)
            report["rows"] = [
                {"case": case, "all_results_match": True,
                 "git_cli_oracle": ["-", "-"] if case in ("broken", "unborn") else ["a" * 40, "b" * 40],
                 "samples_ns": {lib: [1] * 30 for lib in ("gix", "git2")},
                 "median_ns": {lib: 1 for lib in ("gix", "git2")}}
                for case in ("symbolic", "detached", "packed", "broken", "bare", "unborn")
            ]
        else:
            report.update(versions={"reqwest": "0.13.5", "octocrab": "0.44.0"},
                          oracle_calibration_requests=16)
            report["rows"] = [
                {"case": case, "library": lib, "requests": 22,
                 "samples_ns": [1] * 10, "median_ns": 1}
                for case in ("good", "forbidden", "malformed", "duplicate", "rate_limited",
                             "late_duplicate", "zero_id", "oversized_page")
                for lib in ("reqwest", "octocrab")
            ]
        return report

    def test_full_archive_contracts(self):
        lock = b"synthetic lock bytes"
        for kind in ("git", "http"):
            with self.subTest(kind=kind), tempfile.TemporaryDirectory() as directory:
                path = Path(directory) / "full.zip"
                prefix = kind + "-library-comparison"
                check = verifier.verify if kind == "git" else verifier.verify_http

                def write(report):
                    with zipfile.ZipFile(path, "w") as archive:
                        archive.writestr(prefix + ".Cargo.lock", lock)
                        archive.writestr(prefix + ".json", json.dumps(report))
                    return verifier.sha(path.read_bytes())

                report = self.full_report(kind, lock)
                digest = write(report)
                result = check(path, digest)
                self.assertEqual(result["verified_samples"], 360 if kind == "git" else 160)
                self.assertEqual(result["lock_sha256"], verifier.sha(lock))
                if kind == "http":
                    self.assertEqual(result["reported_requests"], 352)
                with self.assertRaisesRegex(ValueError, "archive hash mismatch"):
                    check(path, "0" * 64)
                mutations = [
                    ("lock", lambda r: r.update(lock_sha256="0" * 64)),
                    ("scope", lambda r: r.update(product_equivalence=True)),
                    ("isolation", lambda r: r.update(network_namespace_required=False)),
                    ("duplicate row", lambda r: r["rows"].__setitem__(1, r["rows"][0])),
                    ("missing row", lambda r: r["rows"].pop()),
                    ("object rows", lambda r: r.update(rows={"0": r["rows"][0]})),
                    ("scalar row", lambda r: r["rows"].__setitem__(0, 1)),
                ]
                if kind == "git":
                    mutations.extend([
                        ("boolean median", lambda r: r["rows"][0]["median_ns"].update(gix=True)),
                        ("boolean sample", lambda r: r["rows"][0]["samples_ns"]["gix"].__setitem__(0, True)),
                        ("oracle", lambda r: r["rows"][0].update(all_results_match=False)),
                        ("object oracle", lambda r: r["rows"][0].update(
                            git_cli_oracle={"a" * 40: False, "b" * 40: False})),
                        ("non-string oracle", lambda r: r["rows"][0].update(
                            git_cli_oracle=[True, "b" * 40])),
                        ("list library map", lambda r: r["rows"][0].update(samples_ns=["gix", "git2"])),
                        ("scalar samples", lambda r: r["rows"][0]["samples_ns"].update(gix=1)),
                    ])
                else:
                    mutations.extend([
                        ("boolean median", lambda r: r["rows"][0].update(median_ns=True)),
                        ("boolean sample", lambda r: r["rows"][0]["samples_ns"].__setitem__(0, True)),
                        ("requests", lambda r: r["rows"][0].update(requests=22.0)),
                        ("calibration", lambda r: r.update(oracle_calibration_requests=16.0)),
                        ("scalar samples", lambda r: r["rows"][0].update(samples_ns=1)),
                    ])
                for name, mutate in mutations:
                    with self.subTest(kind=kind, mutation=name):
                        report = self.full_report(kind, lock)
                        mutate(report)
                        with self.assertRaises(ValueError):
                            check(path, write(report))


if __name__ == "__main__":
    unittest.main()
