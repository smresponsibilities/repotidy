"""Offline review-only distribution proposals from a verified release bundle."""
import argparse
import json
from pathlib import Path
import re
import tempfile
import unittest
from release_bundle import TARGETS, SHA, VERSION, names, package, assemble, verify_archive, require, fixture_binary

HOME = "https://github.com/smresponsibilities/repotidy"
DESC = "Local-first GitHub repository and contribution lifecycle management"
MANIFEST_VERSION = "1.9.0"

def q(text):
    return json.dumps(text, ensure_ascii=True)

def generate(bundle, out, license_id, publisher, winget_id):
    require(re.fullmatch(r"[A-Za-z0-9][A-Za-z0-9.+-]{0,63}", license_id), "explicit single SPDX identifier required")
    require(re.fullmatch(r"[A-Za-z0-9][A-Za-z0-9 ._-]{0,79}", publisher), "invalid publisher")
    require(re.fullmatch(r"[A-Za-z0-9-]+(?:\.[A-Za-z0-9-]+)+", winget_id), "invalid WinGet identity")
    require(len(winget_id) <= 128, "WinGet identity too long")
    path = bundle / "release-manifest.json"
    require(path.is_file() and not path.is_symlink() and path.stat().st_size <= 32768, "invalid manifest")
    m = json.loads(path.read_text(encoding="utf-8"))
    v, commit = m["version"], m["commit"]
    require(VERSION.fullmatch(v) and SHA.fullmatch(commit), "invalid release binding")
    receipts = m["assets"]
    present = {r["target"] for r in receipts}
    require(present <= set(TARGETS) and receipts, "incorrect target matrix")
    # A release requires the exact four-target matrix; a pull-request rehearsal may
    # carry only the platforms that built, and says so in its manifest.
    if not m.get("targets_complete", True):
        require(present < set(TARGETS), "incomplete manifest claims a complete matrix")
    else:
        require(len(receipts) == 4 and present == set(TARGETS), "incorrect target matrix")
    expected = {"release-manifest.json", "SHA256SUMS"}
    urls, hashes = {}, {}
    for r in receipts:
        target = r["target"]
        _, filename = names(v, target)
        require(r["version"] == v and r["commit"] == commit and r["archive"] == filename, "receipt identity mismatch")
        verify_archive(bundle / filename, r)
        expected.add(filename)
        urls[target] = f"{HOME}/releases/download/v{v}/{filename}"
        hashes[target] = r["archive_sha256"]
    require(set(p.name for p in bundle.iterdir()) == expected, "unexpected bundle contents")
    sums = bundle / "SHA256SUMS"
    require(not sums.is_symlink() and sums.stat().st_size <= 4096, "invalid checksums")
    require(sums.read_text(encoding="ascii") == "".join(
        f'{r["archive_sha256"]}  {r["archive"]}\n' for r in sorted(receipts, key=lambda x: x["archive"])), "checksum manifest mismatch")
    win, linux, arm, intel = TARGETS[1], TARGETS[0], TARGETS[2], TARGETS[3]
    out.mkdir(parents=True, exist_ok=False)
    generated, skipped = [], []
    if win in urls:
        scoop = {"version": v, "description": DESC, "homepage": HOME, "license": license_id,
                 "architecture": {"64bit": {"url": urls[win], "hash": hashes[win]}}, "bin": "repotidy.exe"}
        (out / "repotidy.json").write_text(json.dumps(scoop, indent=2) + "\n", encoding="utf-8")
        generated.append("scoop")
    else:
        skipped.append("scoop: windows archive absent from this bundle")
    unix = [t for t in (arm, intel, linux) if t in urls]
    if unix:
        # The formula declares only the Unix platforms present in this bundle, so an
        # Intel runner can install its formula while an ARM runner is unavailable.
        formula = ["class Repotidy < Formula", "  desc " + q(DESC), "  homepage " + q(HOME),
                   "  version " + q(v), "  license " + q(license_id)]
        if arm in urls or intel in urls:
            formula.append("  on_macos do")
            if arm in urls:
                formula += ["    on_arm do", "      url " + q(urls[arm]),
                            "      sha256 " + q(hashes[arm]), "    end"]
            if intel in urls:
                formula += ["    on_intel do", "      url " + q(urls[intel]),
                            "      sha256 " + q(hashes[intel]), "    end"]
            formula.append("  end")
        if linux in urls:
            formula += ["  on_linux do", "    depends_on arch: :x86_64",
                        "    url " + q(urls[linux]), "    sha256 " + q(hashes[linux]), "  end"]
        formula += ["  def install", '    bin.install "repotidy"', "  end", "  test do",
                    '    assert_match "repotidy #{version}", shell_output("#{bin}/repotidy --version")',
                    "  end", "end", ""]
        (out / "repotidy.rb").write_text("\n".join(formula), encoding="utf-8")
        generated.append("homebrew")
    else:
        skipped.append("homebrew: bundle has no Unix archive")
    if win in urls:
        common = f"PackageIdentifier: {q(winget_id)}\nPackageVersion: {q(v)}\n"
        def emit(suffix, kind, body):
            schema = f"https://aka.ms/winget-manifest.{kind}.{MANIFEST_VERSION}.schema.json"
            text = f"# yaml-language-server: $schema={schema}\n" + common + body + f"ManifestType: {kind}\nManifestVersion: {MANIFEST_VERSION}\n"
            (out / (winget_id + suffix + ".yaml")).write_text(text, encoding="utf-8")
        emit("", "version", "DefaultLocale: en-US\n")
        emit(".installer", "installer", "InstallerType: zip\nNestedInstallerType: portable\nNestedInstallerFiles:\n"
             "- RelativeFilePath: repotidy.exe\n  PortableCommandAlias: repotidy\n"
             "Installers:\n- Architecture: x64\n  InstallerUrl: " + q(urls[win]) +
             "\n  InstallerSha256: " + hashes[win].upper() + "\n")
        emit(".locale.en-US", "defaultLocale", "PackageLocale: en-US\nPublisher: " + q(publisher) +
             "\nPackageName: RepoTidy\nLicense: " + q(license_id) + "\nShortDescription: " + q(DESC) +
             "\nPackageUrl: " + q(HOME) + "\n")
        generated.append("winget")
    else:
        skipped.append("winget: windows archive absent from this bundle")
    (out / "review.json").write_text(json.dumps({"status": "offline_review_only", "version": v, "commit": commit,
        "license_input": license_id, "publisher_input": publisher, "winget_identity_input": winget_id,
        "public_release_verified": False, "provenance_verified": False, "native_install_verified": False,
        "submission_authorized": False, "targets_complete": bool(m.get("targets_complete", True)),
        "targets_present": sorted(urls), "generated": generated, "skipped": skipped,
        "sha256": hashes}, indent=2) + "\n", encoding="utf-8")

def validate_homebrew_formula_bindings(formula, manifest):
    """Check every Unix formula URL and digest against the certified release manifest."""
    receipts = {row["target"]: row for row in manifest["assets"]}
    targets = [t for t in ("x86_64-unknown-linux-gnu", "aarch64-apple-darwin", "x86_64-apple-darwin")
               if t in receipts]
    if not targets:
        raise ValueError("release bundle is missing a Homebrew target")
    for target in targets:
        row = receipts[target]
        url = f"{HOME}/releases/download/v{manifest['version']}/{row['archive']}"
        pattern = (r'url\s+"' + re.escape(url) +
                   r'"\s*\n\s*sha256\s+"' + re.escape(row["archive_sha256"]) + r'"')
        if re.search(pattern, formula) is None:
            raise ValueError(f"Homebrew URL/hash binding missing for {target}")
    if len(re.findall(r'^\s*url\s+"', formula, re.M)) != len(targets):
        raise ValueError("unexpected Homebrew URL count")
    if len(re.findall(r'^\s*sha256\s+"', formula, re.M)) != len(targets):
        raise ValueError("unexpected Homebrew SHA-256 count")
    return True


class Tests(unittest.TestCase):
    def test_candidates_and_refusals(self):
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
            self.assertEqual(len(list(out.iterdir())), 6)
            for suffix, manifest_type in (("", "version"), (".installer", "installer"),
                                          (".locale.en-US", "defaultLocale")):
                text = (out / ("Synthetic.RepoTidy" + suffix + ".yaml")).read_text()
                expected_schema = f"# yaml-language-server: $schema=https://aka.ms/winget-manifest.{manifest_type}.{MANIFEST_VERSION}.schema.json\n"
                self.assertTrue(text.startswith(expected_schema), text)
                self.assertEqual(text.count("$schema="), 1)
            self.assertFalse(json.loads((out / "review.json").read_text())["submission_authorized"])
            self.assertIn("PortableCommandAlias: repotidy", (out / "Synthetic.RepoTidy.installer.yaml").read_text())
            self.assertTrue(validate_homebrew_formula_bindings(
                (out / "repotidy.rb").read_text(encoding="utf-8"),
                json.loads((bundle / "release-manifest.json").read_text(encoding="utf-8"))))
            for license_id, publisher, package_id in (("", "Test", "Test.App"), ("MIT", "Test", "../evil"), ("MIT", "x\ny", "Test.App")):
                with self.assertRaises(ValueError):
                    generate(bundle, root / "bad", license_id, publisher, package_id)
            (bundle / "SHA256SUMS").write_text("bad")
            with self.assertRaises(ValueError):
                generate(bundle, root / "bad", "MIT", "Test", "Test.App")

    def test_partial_unix_formula_covers_only_present_platforms(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            incoming = root / "incoming"
            incoming.mkdir()
            for target in (TARGETS[0], TARGETS[3]):  # Linux and Intel macOS, no ARM
                name, _ = names("0.1.0", target)
                binary = root / name
                binary.write_bytes(fixture_binary(target))
                package(binary, incoming / ("release-" + target), "0.1.0", target, "a" * 40)
            bundle = root / "bundle"
            assemble(incoming, bundle, "0.1.0", "a" * 40, allow_partial=True, annotate=False)
            out = root / "out"
            generate(bundle, out, "MIT", "Synthetic Publisher", "Synthetic.RepoTidy")
            formula = (out / "repotidy.rb").read_text(encoding="utf-8")
            self.assertNotIn("on_arm", formula)
            self.assertIn("on_intel", formula)
            self.assertIn("on_linux", formula)
            manifest = json.loads((bundle / "release-manifest.json").read_text(encoding="utf-8"))
            self.assertTrue(validate_homebrew_formula_bindings(formula, manifest))
            self.assertFalse((out / "Synthetic.RepoTidy.installer.yaml").exists())
            self.assertFalse((out / "repotidy.json").exists())
            self.assertEqual({p.name for p in out.iterdir()}, {"repotidy.rb", "review.json"})
            review = json.loads((out / "review.json").read_text(encoding="utf-8"))
            self.assertEqual(review["generated"], ["homebrew"])
            self.assertEqual(review["skipped"], ["scoop: windows archive absent from this bundle",
                                                "winget: windows archive absent from this bundle"])

if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    sub = parser.add_subparsers(dest="command", required=True)
    sub.add_parser("test")
    g = sub.add_parser("generate")
    g.add_argument("bundle", type=Path)
    g.add_argument("output", type=Path)
    g.add_argument("--license", required=True)
    g.add_argument("--publisher", required=True)
    g.add_argument("--winget-id", required=True)
    a = parser.parse_args()
    if a.command == "test":
        if not unittest.TextTestRunner(verbosity=2).run(unittest.defaultTestLoader.loadTestsFromTestCase(Tests)).wasSuccessful():
            raise SystemExit(1)
    else:
        generate(a.bundle, a.output, a.license, a.publisher, a.winget_id)
