"""Run only on GitHub Actions; record commands, results, and exact binary hashes."""
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile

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
    run("tests", ["cargo", "test", "--workspace", "--locked", "--", "--nocapture"])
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
                run("deb-version",["/usr/bin/repotidy","--version"])
                run("deb-doctor",["/usr/bin/repotidy","doctor","--json"],2)
            finally:
                run("deb-remove",["sudo","dpkg","-r","repotidy-ci-fixture"])
            assert not Path("/usr/bin/repotidy").exists()
    shutil.copy2(binary, out / name)
    (out / "build.json").write_text(json.dumps({
        "commit": sha, "target": os.environ["EXPECTED_TARGET"],
        "binary_sha256": digest(binary), "lock_sha256": digest("Cargo.lock"),
        "install": "portable ZIP extraction/launch/removal on all targets; Linux DEB install/launch/remove"
    }, indent=2), encoding="utf-8")
finally:
    (out / "results.json").write_text(json.dumps(records, indent=2), encoding="utf-8")
