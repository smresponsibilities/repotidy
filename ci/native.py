"""Run only on GitHub Actions; record commands, results, and exact binary hashes."""
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
from installed_e2e import installed_cli, require_coverage

if os.environ.get("GITHUB_ACTIONS") != "true":
    raise SystemExit("CI only")
out = Path("evidence")
out.mkdir(exist_ok=True)
records = []

def run(name, argv, expected=0):
    p = subprocess.run([str(a) for a in argv], capture_output=True, text=True,
                       encoding="utf-8", errors="replace", timeout=600)
    (out / f"{name}.log").write_text(p.stdout + p.stderr, encoding="utf-8")
    records.append({"name": name, "argv": [str(a) for a in argv],
                    "exit": p.returncode, "expected": expected})
    if name in {"tests", "doc-tests"} or p.returncode != expected:
        print(f"{name}: {p.stdout}{p.stderr}", flush=True)
    if p.returncode != expected:
        raise RuntimeError(f"{name}: exit {p.returncode}, expected {expected}")
    return p.stdout

def digest(path):
    return hashlib.sha256(Path(path).read_bytes()).hexdigest()

try:
    sha = run("commit", ["git", "rev-parse", "HEAD"]).strip()
    rust = run("rust", ["rustc", "-vV"])
    assert "host: " + os.environ["EXPECTED_TARGET"] in rust
    run("cargo", ["cargo", "--version"])
    run("git", ["git", "--version"])
    run("fmt", ["cargo", "fmt", "--all", "--", "--check"])
    metadata = json.loads(run("metadata", ["cargo", "metadata", "--locked", "--format-version", "1"]))
    external = [p["name"] for p in metadata["packages"] if p["source"] is not None]
    assert external, "Expected locked reviewed candidate dependencies"
    (out / "dependency-review.json").write_text(json.dumps({
        "external_packages": external, "scope": "locked dependency inventory; separate advisory/license gate pending",
        "project_license": "undecided", "advisory_database_checked": False
    }), encoding="utf-8")
    run("clippy", ["cargo", "clippy", "--workspace", "--all-targets", "--locked", "--", "-D", "warnings"])
    tests = run("tests", ["cargo", "test", "--workspace", "--locked", "--", "--nocapture"])
    require_coverage(tests, os.environ["EXPECTED_TARGET"], out)
    for attempt in range(3):
        run(f"git-fixture-stress-{attempt}", ["cargo", "test", "-p", "repotidy-core", "--test", "git_fixture", "--locked", "--", "--test-threads=8"])
    run("doc-tests", ["cargo", "test", "--workspace", "--doc", "--locked"])
    run("build", ["cargo", "build", "--workspace", "--release", "--locked"])
    name = "repotidy.exe" if os.name == "nt" else "repotidy"
    binary = Path("target/release") / name
    with tempfile.TemporaryDirectory(prefix="repotidy-ci-") as root:
        installed = Path(root) / name
        shutil.copy2(binary, installed)
        assert digest(installed) == digest(binary)
        run("version", [installed, "--version"])
        run("help", [installed, "--help"])
        doctor = json.loads(run("doctor", [installed, "doctor", "--json"], 2))
        assert doctor["arch"] == os.environ["EXPECTED_ARCH"]
        assert doctor["remote_mutation"] is False
        demo = json.loads(run("demo", [installed, "demo", "--json"], 2))
        assert demo["review_eligible"] is False
        run("invalid", [installed, "delete"], 4)
        installed.unlink()
        assert not installed.exists()
    # Real archive packaging, extraction, isolated launch and uninstall.
    package = out / (f"repotidy-{os.environ['EXPECTED_TARGET']}.zip")
    import zipfile
    with zipfile.ZipFile(package, "w", compression=zipfile.ZIP_DEFLATED) as archive:
        archive.write(binary, arcname=name)
    with tempfile.TemporaryDirectory(prefix="repotidy-package-") as root:
        with zipfile.ZipFile(package) as archive:
            assert archive.namelist() == [name]
            archive.extract(name, root)
        installed=Path(root)/name
        if os.name != "nt":
            installed.chmod(0o755)
        assert digest(installed)==digest(binary)
        installed_cli(installed, "zip", out)
        run("package-version", [installed, "--version"])
        run("package-doctor", [installed, "doctor", "--json"], 2)
        report=Path(root)/"report.html"
        run("package-report", [installed, "report", "--demo", "--output", report], 2)
        assert "Not live authority" in report.read_text(encoding="utf-8")
        run("package-report-no-overwrite", [installed, "report", "--demo", "--output", report], 5)
        report.unlink()
        installed.unlink()
        assert not installed.exists()
    if os.environ["EXPECTED_TARGET"] == "x86_64-unknown-linux-gnu":
        # Only the disposable hosted runner: actual Debian package installation/removal.
        version = "0.1.0"
        assert not Path("/usr/bin/repotidy").exists()
        with tempfile.TemporaryDirectory(prefix="repotidy-deb-") as root:
            staging=Path(root)/"pkg"
            (staging/"DEBIAN").mkdir(parents=True)
            (staging/"usr/bin").mkdir(parents=True)
            (staging/"DEBIAN/control").write_text("Package: repotidy-ci-fixture\nVersion: "+version+"\nArchitecture: amd64\nMaintainer: RepoTidy CI\nDescription: Disposable RepoTidy CI package\n",encoding="utf-8")
            shutil.copy2(binary,staging/"usr/bin/repotidy")
            deb=out/"repotidy-ci-fixture_0.1.0_amd64.deb"
            run("deb-build",["dpkg-deb","--build","--root-owner-group",staging,deb])
            try:
                run("deb-install",["sudo","dpkg","-i",deb])
                assert digest("/usr/bin/repotidy")==digest(binary)
                installed_cli("/usr/bin/repotidy", "deb", out)
                run("deb-version",["/usr/bin/repotidy","--version"])
                run("deb-doctor",["/usr/bin/repotidy","doctor","--json"],2)
            finally:
                run("deb-remove",["sudo","dpkg","-r","repotidy-ci-fixture"])
            assert not Path("/usr/bin/repotidy").exists()
    elif os.environ["EXPECTED_TARGET"].endswith("apple-darwin"):
        receipt="com.repotidy.ci.fixture"
        installed=Path("/usr/local/libexec/repotidy-ci-fixture/repotidy")
        assert not installed.parent.exists()
        with tempfile.TemporaryDirectory(prefix="repotidy-pkg-") as root:
            staging=Path(root)/"payload"
            staging.mkdir()
            shutil.copy2(binary,staging/"repotidy")
            pkg=out/f"repotidy-ci-fixture-{os.environ['EXPECTED_ARCH']}.pkg"
            run("pkg-build",["pkgbuild","--root",staging,"--identifier",receipt,"--version","0.1.0","--install-location",installed.parent,pkg])
            try:
                run("pkg-install",["sudo","installer","-pkg",pkg,"-target","/"])
                assert digest(installed)==digest(binary)
                installed_cli(installed, "pkg", out)
                run("pkg-version",[installed,"--version"])
                run("pkg-doctor",[installed,"doctor","--json"],2)
                run("pkg-receipt",["pkgutil","--pkg-info",receipt])
            finally:
                if installed.exists():
                    run("pkg-remove-binary",["sudo","rm","--",installed])
                if installed.parent.exists():
                    run("pkg-remove-dir",["sudo","rmdir",installed.parent])
                if subprocess.run(["pkgutil","--pkg-info",receipt],capture_output=True).returncode==0:
                    run("pkg-forget",["sudo","pkgutil","--forget",receipt])
            assert not installed.exists()
            assert subprocess.run(["pkgutil","--pkg-info",receipt],capture_output=True).returncode!=0
    elif os.name == "nt":
        # The Windows 2025 hosted image provides WiX 3.14.1.
        wix=Path(os.environ.get("WIX",r"C:\Program Files (x86)\WiX Toolset v3.14"))/"bin"
        candle=shutil.which("candle.exe") or str(wix/"candle.exe")
        light=shutil.which("light.exe") or str(wix/"light.exe")
        installed=Path(os.environ.get("ProgramW6432",os.environ["ProgramFiles"]))/"RepoTidy CI Fixture"/name
        assert not installed.parent.exists()
        with tempfile.TemporaryDirectory(prefix="repotidy-msi-") as root:
            obj=Path(root)/"fixture.wixobj"
            msi=(out/"repotidy-ci-fixture-x64.msi").resolve()
            run("msi-candle",[candle,"-nologo","-arch","x64",f"-dBinaryPath={binary.resolve()}","-out",obj,"ci/package-fixture.wxs"])
            run("msi-light",[light,"-nologo","-out",msi,obj])
            try:
                run("msi-install",["msiexec.exe","/i",msi,"/qn","/norestart","/l*v",(out/"msi-install-verbose.log").resolve()])
                assert digest(installed)==digest(binary)
                installed_cli(installed, "msi", out)
                run("msi-version",[installed,"--version"])
                run("msi-doctor",[installed,"doctor","--json"],2)
            finally:
                if installed.exists():
                    run("msi-uninstall",["msiexec.exe","/x",msi,"/qn","/norestart","/l*v",(out/"msi-uninstall-verbose.log").resolve()])
            assert not installed.exists()
            # Validate real MSI metadata locally; no network installer, no package submission.
            manifest = Path(root) / "RepoTidy.CIFixture.yaml"
            manifest.write_text(
                "PackageIdentifier: RepoTidy.CIFixture\n"
                "PackageVersion: 0.1.0\n"
                "PackageLocale: en-US\n"
                "Publisher: RepoTidy CI\n"
                "PackageName: RepoTidy CI Fixture\n"
                "License: Unlicensed fixture\n"
                "ShortDescription: Disposable CI package fixture\n"
                "Installers:\n"
                "- Architecture: x64\n"
                "  InstallerType: msi\n"
                "  InstallerUrl: https://example.invalid/repotidy-fixture.msi\n"
                "  InstallerSha256: " + digest(msi).upper() + "\n"
                "ManifestType: singleton\n"
                "ManifestVersion: 1.6.0\n", encoding="utf-8")
            run("winget-version", ["winget", "--version"])
            run("winget-validate-fixture", ["winget", "validate", "--manifest", manifest])
            shutil.copy2(manifest, out / manifest.name)
    shutil.copy2(binary, out / name)
    (out / "build.json").write_text(json.dumps({
        "commit": sha, "target": os.environ["EXPECTED_TARGET"],
        "binary_sha256": digest(binary), "lock_sha256": digest("Cargo.lock"),
        "install": "portable ZIP plus native DEB, PKG or MSI fixture install/launch/remove; unsigned, not release"
    }, indent=2), encoding="utf-8")
finally:
    (out / "results.json").write_text(json.dumps(records, indent=2), encoding="utf-8")
