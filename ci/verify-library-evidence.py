#!/usr/bin/env python3
"""Offline verifier for the synthetic Git library comparison artifact."""
import argparse
import hashlib
import json
import re
import statistics
import zipfile

CASES = {"symbolic", "detached", "packed", "broken", "bare", "unborn"}
LIBRARIES = {"gix", "git2"}
PREFIX = "git-library-comparison"


def require(condition, message):
    if not condition:
        raise ValueError(message)


def sha(data):
    return hashlib.sha256(data).hexdigest()


def verify(path, expected_zip_hash):
    with open(path, "rb") as source:
        data = source.read(2 * 1024 * 1024 + 1)
    require(len(data) <= 2 * 1024 * 1024, "oversized archive")
    require(sha(data) == expected_zip_hash, "archive hash mismatch")
    import io
    with zipfile.ZipFile(io.BytesIO(data)) as archive:
        expected = {PREFIX + ".Cargo.lock", PREFIX + ".json"}
        infos = archive.infolist()
        require(len(infos) == 2 and {i.filename for i in infos} == expected, "unexpected entries")
        require(all(i.file_size <= 1024 * 1024 for i in infos), "oversized entry")
        lock = archive.read(PREFIX + ".Cargo.lock")
        report = json.loads(archive.read(PREFIX + ".json"))
    require(sha(lock) == report["lock_sha256"], "lock hash mismatch")
    require(report["versions"] == {"gix": "0.73.0", "git2": "0.20.2"}, "version mismatch")
    require(report["network_namespace_required"] is True, "isolation not required")
    require(report["product_equivalence"] is False and report["speed_superiority_claimed"] is False,
            "invalid scope claim")
    for key in ("source_sha256", "binary_sha256", "fixture_sha256_before_and_after"):
        require(re.fullmatch(r"[0-9a-f]{64}", report[key]) is not None, "invalid digest")
    rows = report["rows"]
    require(len(rows) == len(CASES) and {row["case"] for row in rows} == CASES, "case mismatch")
    result = {}
    for row in rows:
        require(row["all_results_match"] is True, "oracle mismatch")
        oracle = row["git_cli_oracle"]
        if row["case"] in {"broken", "unborn"}:
            require(oracle == ["-", "-"], "invalid refusal oracle")
        else:
            require(len(oracle) == 2 and all(re.fullmatch(r"[0-9a-f]{40}", s) for s in oracle),
                    "invalid Git identity")
        require(set(row["samples_ns"]) == LIBRARIES and set(row["median_ns"]) == LIBRARIES,
                "library mismatch")
        medians = {}
        for library, samples in row["samples_ns"].items():
            require(len(samples) == 30 and all(type(n) is int and n > 0 for n in samples),
                    "invalid timings")
            median = statistics.median(samples)
            require(median == row["median_ns"][library], "median mismatch")
            medians[library] = median
        result[row["case"]] = medians
    return {"archive_sha256": expected_zip_hash, "lock_sha256": sha(lock),
            "verified_samples": 360, "median_ns": result,
            "scope": "archive integrity and internal consistency only; not a replay"}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("archive")
    parser.add_argument("sha256", help="independently obtained GitHub artifact digest")
    args = parser.parse_args()
    print(json.dumps(verify(args.archive, args.sha256), indent=2))
