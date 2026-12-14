#!/usr/bin/env python3
"""Offline verifier for the synthetic Git and HTTP library comparison artifacts."""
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


def unique_object(pairs):
    result = {}
    for key, value in pairs:
        require(key not in result, "duplicate JSON key")
        result[key] = value
    return result


def reject_constant(value):
    raise ValueError("non-finite JSON constant")


def parse_report(data):
    return json.loads(data, object_pairs_hook=unique_object, parse_constant=reject_constant)


def check_median(value, expected):
    require(type(value) in (int, float) and value == expected, "median mismatch")


def read_artifact(path, expected_zip_hash, prefix):
    with open(path, "rb") as source:
        data = source.read(2 * 1024 * 1024 + 1)
    require(len(data) <= 2 * 1024 * 1024, "oversized archive")
    require(sha(data) == expected_zip_hash, "archive hash mismatch")
    import io
    with zipfile.ZipFile(io.BytesIO(data)) as archive:
        expected = {prefix + ".Cargo.lock", prefix + ".json"}
        infos = archive.infolist()
        require(len(infos) == 2 and {i.filename for i in infos} == expected, "unexpected entries")
        require(all(i.file_size <= 1024 * 1024 for i in infos), "oversized entry")
        lock = archive.read(prefix + ".Cargo.lock")
        report = parse_report(archive.read(prefix + ".json"))
    require(isinstance(report, dict), "report must be an object")
    require(sha(lock) == report.get("lock_sha256"), "lock hash mismatch")
    return lock, report


def verify(path, expected_zip_hash):
    lock, report = read_artifact(path, expected_zip_hash, PREFIX)
    require(report["versions"] == {"gix": "0.73.0", "git2": "0.20.2"}, "version mismatch")
    require(report["network_namespace_required"] is True, "isolation not required")
    require(report["product_equivalence"] is False and report["speed_superiority_claimed"] is False,
            "invalid scope claim")
    for key in ("source_sha256", "binary_sha256", "fixture_sha256_before_and_after"):
        require(re.fullmatch(r"[0-9a-f]{64}", report[key]) is not None, "invalid digest")
    rows = report["rows"]
    require(isinstance(rows, list) and all(isinstance(row, dict) for row in rows),
            "invalid row shape")
    require(len(rows) == len(CASES) and {row["case"] for row in rows} == CASES, "case mismatch")
    result = {}
    for row in rows:
        require(row["all_results_match"] is True, "oracle mismatch")
        oracle = row["git_cli_oracle"]
        require(isinstance(oracle, list), "invalid Git oracle shape")
        if row["case"] in {"broken", "unborn"}:
            require(oracle == ["-", "-"], "invalid refusal oracle")
        else:
            require(len(oracle) == 2 and all(isinstance(s, str) and re.fullmatch(r"[0-9a-f]{40}", s)
                                              for s in oracle),
                    "invalid Git identity")
        require(isinstance(row["samples_ns"], dict) and isinstance(row["median_ns"], dict),
                "invalid library map shape")
        require(set(row["samples_ns"]) == LIBRARIES and set(row["median_ns"]) == LIBRARIES,
                "library mismatch")
        medians = {}
        for library, samples in row["samples_ns"].items():
            require(isinstance(samples, list) and len(samples) == 30
                    and all(type(n) is int and n > 0 for n in samples),
                    "invalid timings")
            median = statistics.median(samples)
            check_median(row["median_ns"][library], median)
            medians[library] = median
        result[row["case"]] = medians
    return {"archive_sha256": expected_zip_hash, "lock_sha256": sha(lock),
            "verified_samples": 360, "median_ns": result,
            "scope": "archive integrity and internal consistency only; not a replay"}


def verify_http(path, expected_zip_hash):
    lock, report = read_artifact(path, expected_zip_hash, "http-library-comparison")
    cases = {
        "good", "forbidden", "malformed", "duplicate", "rate_limited",
        "late_duplicate", "zero_id", "oversized_page",
    }
    libraries = {"reqwest", "octocrab"}
    require(report["versions"] == {"reqwest": "0.13.5", "octocrab": "0.44.0"},
            "version mismatch")
    require(report["network_namespace_required"] is True, "isolation not required")
    require(report["product_equivalence"] is False and report["speed_superiority_claimed"] is False,
            "invalid scope claim")
    require(type(report["oracle_calibration_requests"]) is int
            and report["oracle_calibration_requests"] == 16, "oracle calibration mismatch")
    for key in ("source_sha256", "binary_sha256"):
        require(re.fullmatch(r"[0-9a-f]{64}", report[key]) is not None, "invalid digest")
    rows = report["rows"]
    require(isinstance(rows, list) and all(isinstance(row, dict) for row in rows),
            "invalid row shape")
    expected = {(case, library) for case in cases for library in libraries}
    require(len(rows) == len(expected)
            and {(row["case"], row["library"]) for row in rows} == expected,
            "case/library mismatch")
    medians = {}
    requests = 0
    samples_count = 0
    for row in rows:
        samples = row["samples_ns"]
        require(type(row["requests"]) is int and row["requests"] == 22,
                "request count mismatch")
        require(isinstance(samples, list) and len(samples) == 10
                and all(type(n) is int and n > 0 for n in samples),
                "invalid timings")
        median = statistics.median(samples)
        check_median(row["median_ns"], median)
        requests += row["requests"]
        samples_count += len(samples)
        medians.setdefault(row["case"], {})[row["library"]] = median
    return {"archive_sha256": expected_zip_hash, "lock_sha256": sha(lock),
            "verified_samples": samples_count, "reported_requests": requests,
            "median_ns": medians,
            "scope": "archive integrity and internal consistency only; not a replay"}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("archive")
    parser.add_argument("sha256", help="independently obtained GitHub artifact digest")
    parser.add_argument("--kind", choices=("git", "http"), default="git")
    args = parser.parse_args()
    verifier = verify_http if args.kind == "http" else verify
    print(json.dumps(verifier(args.archive, args.sha256), indent=2))
