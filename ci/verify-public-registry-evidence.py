"""Offline replay of a public registry comparator ZIP, with an external digest."""
import argparse
import hashlib
import importlib.util
import json
import math
import re
import stat
import zipfile
from pathlib import Path

spec = importlib.util.spec_from_file_location(
    "registry_comparator", Path(__file__).with_name("public-registry-comparison.py"))
comparator = importlib.util.module_from_spec(spec)
spec.loader.exec_module(comparator)
LIMIT = comparator.LIMIT
URLS = comparator.URLS
REPORT = "public-registry-comparison.json"
SCOPE = "public GET metadata only; no credentials, artifact downloads, installation, or publication"


def require(condition, message):
    if not condition:
        raise ValueError(message)


def unique_object(pairs):
    result = {}
    for key, value in pairs:
        require(key not in result, "duplicate JSON key")
        result[key] = value
    return result


def reject_constant(value):
    raise ValueError("non-finite JSON constant: " + value)


def parse(data):
    return json.loads(data, object_pairs_hook=unique_object, parse_constant=reject_constant)


def digest(data):
    return hashlib.sha256(data).hexdigest()


def canonical(value):
    return json.dumps(value, sort_keys=True, allow_nan=False, separators=(",", ":"))


def verify(path, expected_sha256):
    require(re.fullmatch(r"[0-9a-f]{64}", expected_sha256) is not None, "invalid expected digest")
    require(path.stat().st_size <= 8 * LIMIT, "oversized archive")
    with path.open("rb") as stream:
        raw = stream.read(8 * LIMIT + 1)
    require(len(raw) <= 8 * LIMIT and digest(raw) == expected_sha256, "archive digest mismatch")
    import io
    with zipfile.ZipFile(io.BytesIO(raw)) as archive:
        expected = {REPORT} | {
            f"public-registry-response-{kind}-{phase}.bin"
            for kind in URLS for phase in ("before", "after")
        }
        entries = archive.infolist()
        require(len(entries) == len(expected)
                and {i.filename for i in entries} == expected, "unexpected archive entries")
        for entry in entries:
            require(not entry.is_dir() and not stat.S_ISLNK(entry.external_attr >> 16)
                    and not entry.flag_bits & 1 and 0 < entry.file_size <= LIMIT,
                    "unsafe archive entry")
        require(archive.testzip() is None, "archive CRC mismatch")
        report = parse(archive.read(REPORT))
        require(report["scope"] == SCOPE and report["status"] == "passed", "unaccepted scope/status")
        require(re.fullmatch(r"[0-9a-f]{40}", report["commit"]) is not None, "invalid commit")
        seconds = report["adapter_seconds"]
        require(type(seconds) in (int, float) and math.isfinite(seconds) and seconds >= 0,
                "invalid adapter timing")
        rows = report["comparisons"]
        require(isinstance(rows, list) and len(rows) == len(URLS)
                and {row["kind"] for row in rows} == set(URLS), "provider coverage mismatch")
        for row in rows:
            kind = row["kind"]
            require(row["url"] == URLS[kind] and row["status"] == "match"
                    and row["adapter_status"] == "observed", "provider not matched")
            projections = []
            for phase, digest_key, projection_key in (
                ("before", "before_response_sha256", "before_independent_projection"),
                ("after", "response_sha256", "independent_projection"),
            ):
                data = archive.read(f"public-registry-response-{kind}-{phase}.bin")
                require(digest(data) == row[digest_key], "response digest mismatch")
                # Reject ambiguous JSON even if the runtime parser accepted it.
                if kind == "crate":
                    for line in data.splitlines():
                        parse(line)
                else:
                    parse(data)
                projection = comparator.independent(kind, data)
                if kind == "crate":
                    require(projection["package"] == "semver" and projection["version"] == "1.0.28",
                            "unexpected crate identity")
                else:
                    expected_package, expected_tap = {
                        "formula": ("jq", "homebrew/core"),
                        "cask": ("visual-studio-code", "homebrew/cask"),
                    }[kind]
                    require(projection["package"] == expected_package and projection["tap"] == expected_tap,
                            "unexpected Homebrew identity")
                require(canonical(projection) == canonical(row[projection_key]),
                        "recorded projection mismatch")
                projections.append(canonical(projection))
            require(projections[0] == projections[1] == canonical(row["adapter_projection"]),
                    "adapter or bracketing projection mismatch")
        return {"commit": report["commit"], "providers": len(rows), "responses": 2 * len(rows),
                "scope": "offline report consistency; no independent adapter execution or HTTP authenticity"}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("archive", type=Path)
    parser.add_argument("expected_sha256")
    args = parser.parse_args()
    try:
        print(json.dumps(verify(args.archive, args.expected_sha256), sort_keys=True))
    except (ValueError, OSError, KeyError, TypeError, AttributeError, zipfile.BadZipFile) as exc:
        parser.exit(1, f"Evidence refused: {exc}\n")
