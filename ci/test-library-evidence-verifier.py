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


if __name__ == "__main__":
    unittest.main()
