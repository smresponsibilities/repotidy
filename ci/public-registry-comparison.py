"""Compare real read-only registry adapters with an independent bounded HTTP reader."""
import hashlib
import json
import os
from pathlib import Path
import subprocess
import tempfile
import time
import urllib.error
import urllib.request

LIMIT = 4 * 1024 * 1024
URLS = {
    "formula": "https://formulae.brew.sh/api/formula/jq.json",
    "cask": "https://formulae.brew.sh/api/cask/visual-studio-code.json",
    "crate": "https://index.crates.io/se/mv/semver",
}


class NoRedirect(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, req, fp, code, msg, headers, newurl):
        return None


def fetch(url):
    opener = urllib.request.build_opener(urllib.request.ProxyHandler({}), NoRedirect())
    request = urllib.request.Request(url, method="GET", headers={"User-Agent": "RepoTidy-public-evidence/1"})
    with opener.open(request, timeout=20) as response:
        if response.status != 200 or response.geturl() != url:
            raise ValueError("unexpected status or origin")
        payload = response.read(LIMIT + 1)
        if len(payload) > LIMIT:
            raise ValueError("oversized metadata")
    return payload


def independent(kind, payload):
    if kind == "crate":
        rows = [json.loads(line) for line in payload.splitlines()]
        selected = [row for row in rows if row["name"] == "semver" and row["vers"] == "1.0.28"]
        if len(selected) != 1:
            raise ValueError("missing or duplicate exact version")
        row = selected[0]
        return {"package": row["name"], "version": row["vers"], "yanked": row["yanked"],
                "declared_archive_sha256": row["cksum"]}
    data = json.loads(payload)
    formula = kind == "formula"
    checksum = data["urls"]["stable"]["checksum"] if formula else data["sha256"]
    if checksum == "no_check":
        checksum = None
    bottle = data.get("bottle", {}).get("stable", {}) if formula else {}
    return {
        "kind": kind,
        "tap": data["tap"],
        "package": data["name"] if formula else data["token"],
        "version": data["versions"]["stable"] if formula else data["version"],
        "revision": data.get("revision"),
        "bottle_rebuild": bottle.get("rebuild"),
        "disabled": data.get("disabled"),
        "deprecated": data.get("deprecated"),
        "declared_source_sha256": checksum,
        "bottles": [
            {"platform": key, "declared_sha256": value["sha256"]}
            for key, value in sorted(bottle.get("files", {}).items())
        ],
        "declared_platform_variations": [
            {"platform": key, "version_override_present": "version" in value,
             "declared_version_override": value.get("version"),
             "checksum_override_present": "sha256" in value,
             "declared_checksum_override": None if value.get("sha256") == "no_check" else value.get("sha256"),
             "artifact_bytes_verified": False}
            for key, value in sorted((data.get("variations") or {}).items())
        ] if not formula else [],
    }


def main():
    assert os.environ.get("GITHUB_ACTIONS") == "true"
    evidence = Path("evidence")
    evidence.mkdir(exist_ok=True)
    result = {"scope": "public GET metadata only; no credentials, artifact downloads, installation, or publication",
              "commit": os.environ["GITHUB_SHA"], "comparisons": []}
    try:
        binary = Path("target/debug/examples/ci_public_registry").resolve(strict=True)
        with tempfile.TemporaryDirectory(prefix="repotidy-public-registry-") as home:
            before = {}
            before_digests = {}
            after = {}
            for kind, url in URLS.items():
                try:
                    raw = fetch(url)
                    # Public, bounded metadata only; retain both bracketing responses
                    # so an offline reviewer can rehash and repeat the projections.
                    (evidence / f"public-registry-response-{kind}-before.bin").write_bytes(raw)
                    before_digests[kind] = hashlib.sha256(raw).hexdigest()
                    before[kind] = independent(kind, raw)
                except (OSError, ValueError, KeyError, TypeError):
                    before[kind] = None
            start = time.monotonic()
            proc = subprocess.run([str(binary)], env={"PATH": os.environ["PATH"], "HOME": home,
                                  "XDG_CONFIG_HOME": home, "GITHUB_ACTIONS": "true"},
                                  cwd=home, capture_output=True, text=True, timeout=90, check=True)
            result["adapter_seconds"] = time.monotonic() - start
            adapter = json.loads(proc.stdout)
            assert adapter["remote_mutation"] is False
            for kind, url in URLS.items():
                row = {"kind": kind, "url": url, "adapter_status": adapter[kind]["status"],
                       "status": "unknown"}
                result["comparisons"].append(row)
                if kind in before_digests:
                    row["before_response_sha256"] = before_digests[kind]
                    row["before_independent_projection"] = before[kind]
                try:
                    raw = fetch(url)
                    (evidence / f"public-registry-response-{kind}-after.bin").write_bytes(raw)
                    row["response_sha256"] = hashlib.sha256(raw).hexdigest()
                    after[kind] = independent(kind, raw)
                    row["independent_projection"] = after[kind]
                except (OSError, ValueError, KeyError, TypeError):
                    continue
                if before[kind] is None or before[kind] != after[kind]:
                    row["reason"] = "independent_metadata_unavailable_or_changed"
                    continue
                if adapter[kind]["status"] != "observed":
                    row["reason"] = "adapter_observation_unknown"
                    row["adapter_failure"] = adapter[kind]["failure"]
                    continue
                report = adapter[kind]["report"]
                assert report["remote_mutation"] is False
                assert report["installation_verified"] is False
                assert report["completeness"] == "partial"
                projection = {key: report[key] for key in after[kind]}
                row["adapter_projection"] = projection
                row["status"] = "match" if projection == after[kind] else "mismatch"
            result["status"] = "passed" if (
                len(result["comparisons"]) == len(URLS)
                and all(r["status"] == "match" for r in result["comparisons"])
            ) else "incomplete"
            assert result["status"] == "passed", "public metadata comparison incomplete; inspect per-provider evidence"
    finally:
        (evidence / "public-registry-comparison.json").write_text(json.dumps(result, indent=2))
        print(json.dumps(result, indent=2))


if __name__ == "__main__":
    main()
