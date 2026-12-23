"""Exercise exact release bundle on disposable hosted native runners only."""
import argparse
import json
import os
from pathlib import Path
import shutil
import tempfile
import tarfile
import zipfile
from release_bundle import names, verify_archive, require, hash_file
from distribution_candidates import generate, validate_homebrew_formula_bindings
from channel_smoke import (WINGET_MANIFEST_WARNING, WINGET_TOLERATED_WARNINGS, Evidence,
                           require_hosted_runner, run_channels, scoop_fixture, brew_fixture,
                           serve_exact_files, homebrew_executable)
from owner_dogfood import smoke

def winget_validate(evidence, label, manifest_dir, env=None, tolerated=WINGET_TOLERATED_WARNINGS):
    """Accept a clean pass, or the warning exit only for allowlisted warning text."""
    output = evidence.run(label, ["winget", "validate", "--manifest", manifest_dir],
                          env=env, allowed=(0, WINGET_MANIFEST_WARNING))
    require("Manifest validation succeeded" in output, "unexpected WinGet validation output")
    warnings = [line.strip() for line in output.splitlines() if line.strip().startswith("Manifest Warning:")]
    # The warning code must be accompanied by readable warning text: an exit
    # code that says "warnings" with no parsed "Manifest Warning:" line (text
    # on stderr, say) fails closed instead of passing as a clean run.
    require(evidence.rows[-1]["exit"] != WINGET_MANIFEST_WARNING or warnings,
            "WinGet exited with the validation-warning code but no Manifest Warning line was read")
    unexpected = [w for w in warnings if not any(text in w for text in tolerated)]
    require(not unexpected, "WinGet validation warned beyond the allowlist: " + "; ".join(unexpected))
    evidence.info[label + "_warnings"] = warnings
    return "warnings" if evidence.rows[-1]["exit"] == WINGET_MANIFEST_WARNING else "clean"

def winget_portable_arp(package_id):
    """Apps and Features entries a portable manifest install wrote for this id."""
    import winreg
    path = r"Software\Microsoft\Windows\CurrentVersion\Uninstall"
    rows = []
    with winreg.OpenKey(winreg.HKEY_CURRENT_USER, path, 0,
                        winreg.KEY_READ | winreg.KEY_WOW64_64KEY) as key:
        for index in range(winreg.QueryInfoKey(key)[0]):
            name = winreg.EnumKey(key, index)
            with winreg.OpenKey(key, name) as item:
                try:
                    identifier = winreg.QueryValueEx(item, "WinGetPackageIdentifier")[0]
                except FileNotFoundError:
                    continue
                if identifier == package_id:
                    rows.append((name, winreg.QueryValueEx(item, "DisplayVersion")[0]))
    return rows

def winget_portable(root, binary, archive, candidates, evidence):
    # Fixture identity only; no registry submission or production package ID.
    manifest_dir = root / "manifests"
    manifest_dir.mkdir()
    originals = sorted(candidates.glob("*.yaml"))
    require(len(originals) == 3, "expected three WinGet files")
    for path in originals:
        shutil.copyfile(path, manifest_dir / path.name)
    evidence.run("winget-release-version", ["winget", "--version"])
    evidence.info["winget_release_validation"] = winget_validate(
        evidence, "winget-release-validate", manifest_dir)
    pkg = "RepoTidy.CIBundle"
    location = root / "installed"
    require(not location.exists(), "unexpected existing install path")
    env = {k: v for k, v in os.environ.items() if k not in ("GH_TOKEN", "GITHUB_TOKEN")}
    with serve_exact_files({archive.name: archive}) as (base, requests):
        installer = manifest_dir / (pkg + ".installer.yaml")
        original = installer.read_text(encoding="utf-8")
        expected_url = "https://github.com/smresponsibilities/repotidy/releases/download/"
        require(original.count(expected_url) == 1, "unexpected installer URL")
        import re
        local, count = re.subn(re.escape(expected_url) + r'v[0-9.]+/' + re.escape(archive.name),
                              base + "/" + archive.name, original)
        require(count == 1, "installer URL binding mismatch")
        installer.write_text(local, encoding="utf-8")
        enabled = attempted = False
        try:
            evidence.run("winget-release-local-enable", ["winget", "settings", "--enable", "LocalManifestFiles"], env=env)
            enabled = True
            evidence.info["winget_release_local_validation"] = winget_validate(
                evidence, "winget-release-local-validate", manifest_dir, env)
            attempted = True
            evidence.run("winget-release-install", ["winget", "install", "--manifest", manifest_dir,
                "--scope", "user", "--location", location, "--silent", "--disable-interactivity",
                "--accept-package-agreements"], env=env)
            installed = [p for p in location.rglob("repotidy.exe") if p.is_file()]
            require(len(installed) == 1, "portable executable not uniquely installed in selected location")
            evidence.verify_binary("winget-release-installed", installed[0], binary)
            require(any(x["method"] == "GET" and x["status"] in (200,206) for x in requests), "no archive download")
            entries = winget_portable_arp(pkg)
            require(len(entries) == 1, "portable Apps and Features entry missing or not unique")
            evidence.info["winget_release_product_code"] = entries[0][0]
            evidence.info["winget_release_arp_version"] = entries[0][1]
            # A portable install is keyed by a product code built from the package
            # id and its source; uninstalling by --id found no installed package.
            evidence.run("winget-release-uninstall", ["winget", "uninstall", "--product-code",
                entries[0][0], "--purge", "--silent", "--disable-interactivity"], env=env)
            attempted = False
            require(winget_portable_arp(pkg) == [] and not installed[0].exists(),
                    "portable package remains")
        finally:
            if attempted:
                # Best-effort exact fixture cleanup after a failed installation; original failure stays visible.
                import subprocess
                for name, _ in winget_portable_arp(pkg):
                    subprocess.run(["winget", "uninstall", "--product-code", name, "--purge",
                                    "--silent", "--disable-interactivity"],
                                   env=env, check=False, timeout=120)
            if enabled:
                evidence.run("winget-release-local-disable", ["winget", "settings", "--disable", "LocalManifestFiles"], env=env)
            evidence.info["winget_release_requests"] = requests

def main(bundle, target, out):
    require_hosted_runner()
    bundle = bundle.resolve()
    out = out.resolve()
    out.mkdir(exist_ok=False)
    evidence = Evidence(out)
    try:
        with tempfile.TemporaryDirectory(prefix="repotidy-release-", dir=os.environ["RUNNER_TEMP"]) as tmp:
            root = Path(tmp)
            candidates = root / "candidates"
            manifest = json.loads((bundle / "release-manifest.json").read_text(encoding="utf-8"))
            require(manifest["commit"] == os.environ["GITHUB_SHA"], "wrong candidate commit")
            r = next((row for row in manifest["assets"] if row["target"] == target), None)
            if r is None:
                # A partial rehearsal assembles only the platforms that built;
                # record the absence instead of failing for someone else's runner.
                evidence.info["skipped"] = f"{target} archive absent from this rehearsal bundle"
                evidence.info["target"] = target
                return
            generate(bundle, candidates, "MIT", "RepoTidy CI Fixture", "RepoTidy.CIBundle")
            name, filename = names(manifest["version"], target)
            archive = bundle / filename
            verify_archive(archive, r)
            binary = root / name
            if name.endswith(".exe"):
                with zipfile.ZipFile(archive) as z:
                    binary.write_bytes(z.read(name))
            else:
                with tarfile.open(archive, "r:gz") as t:
                    with t.extractfile(t.next()) as stream:
                        binary.write_bytes(stream.read(r["binary_size"] + 1))
                binary.chmod(0o755)
            require(hash_file(binary) == r["binary_sha256"], "extracted binary digest mismatch")
            smoke(binary)
            evidence.info["release_archive_sha256"] = r["archive_sha256"]
            evidence.info["release_binary_sha256"] = r["binary_sha256"]
            evidence.info["offline_smoke"] = "passed"
            if os.name == "nt":
                scoop = json.loads((candidates / "repotidy.json").read_text(encoding="utf-8"))
                run_channels(root, evidence, [
                    ("scoop-release", lambda path: scoop_fixture(path, binary, archive, evidence, scoop)),
                    ("winget-portable-release", lambda path: winget_portable(path, binary, archive, candidates, evidence)),
                ])
            else:
                formula_path = candidates / "repotidy.rb"
                if not formula_path.is_file():
                    # The formula declares three Unix platforms, so a partial
                    # rehearsal without one of them cannot produce or install it.
                    evidence.info["homebrew_installation"] = (
                        "not run: this rehearsal bundle is missing a Unix archive the formula declares")
                else:
                    formula = formula_path.read_text(encoding="utf-8")
                    require(validate_homebrew_formula_bindings(formula, manifest),
                            "Homebrew formula URLs or hashes do not match the exact release bundle")
                    evidence.info["homebrew_formula_bindings"] = (
                        "Linux, Intel macOS and ARM macOS URLs and digests match exact bundle")
                    if homebrew_executable() is None:
                        # Homebrew is preinstalled on GitHub-hosted macOS and Linux
                        # runners: on CI this is a runner or subprocess defect, not
                        # grounds for a quieter pass. Locally it is recorded as not run.
                        require(os.environ.get("GITHUB_ACTIONS") != "true",
                                "Homebrew is expected on a hosted runner but none runs")
                        evidence.run("homebrew-formula-ruby-syntax", ["ruby", "-c", formula_path])
                        evidence.info["homebrew_installation"] = (
                            "not run: no working Homebrew on this local machine; local fallback checks "
                            "formula Ruby syntax and URL/hash binding, which CI exercises with Homebrew"
                        )
                    else:
                        archives = [bundle / a["archive"] for a in manifest["assets"]
                                    if a["archive"].endswith(".tar.gz")]
                        run_channels(root, evidence, [("homebrew-release", lambda path: brew_fixture(
                            path, binary, evidence, formula, archives))])
            evidence.info["target"] = target
    finally:
        evidence.report()

if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("bundle", type=Path)
    p.add_argument("target")
    p.add_argument("output", type=Path)
    a = p.parse_args()
    main(a.bundle, a.target, a.output)
