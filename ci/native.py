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

def interactive_terminal(binary):
    import fcntl, pty, select, signal, struct, termios, time
    binary = binary.resolve()
    evidence = out
    results = []
    with tempfile.TemporaryDirectory(prefix="repotidy-tty-") as tmp:
        env = {"HOME":tmp, "PATH":os.environ["PATH"], "TERM":"xterm-256color",
               "GITHUB_ACTIONS":"true"}
        for name, exit_key in (("quit", b"q"), ("interrupt", b"\x03")):
            master, slave = pty.openpty()
            process = None
            transcript = bytearray()
            try:
                fcntl.ioctl(slave, termios.TIOCSWINSZ, struct.pack("HHHH", 24, 100, 0, 0))
                original = termios.tcgetattr(slave)
                process = subprocess.Popen([str(binary), "tui", "--demo"],
                    stdin=slave, stdout=slave, stderr=slave, cwd=tmp, env=env)
                def expect(token, start=0):
                    deadline = time.monotonic() + 10
                    while token not in transcript[start:]:
                        if time.monotonic() >= deadline or process.poll() is not None:
                            raise AssertionError((name, token, bytes(transcript[-3000:])))
                        if select.select([master], [], [], 0.1)[0]:
                            transcript.extend(os.read(master, 65536))
                            assert len(transcript) < 1024 * 1024
                expect(b"HISTORICAL")
                assert b"\x1b[?1049h" in transcript
                assert termios.tcgetattr(slave) != original
                assert b"\x1b[?1004h" in transcript
                start = len(transcript)
                os.write(master, b"\x1b[O")
                expect(b"UNFOCUSED", start)
                start = len(transcript)
                os.write(master, b"\x1b[I")
                expect(b"READ ONLY", start)
                start = len(transcript)
                os.write(master, b"\t")
                expect(b"Changes", start)
                start = len(transcript)
                os.write(master, b"/zzzzzzzzzz\r")
                expect(b"not absence proof", start)
                # openpty does not establish a controlling terminal for this child.
                # Set the real PTY geometry and explicitly deliver its resize signal.
                start = len(transcript)
                fcntl.ioctl(slave, termios.TIOCSWINSZ, struct.pack("HHHH", 6, 100, 0, 0))
                process.send_signal(signal.SIGWINCH)
                expect(b"Resize terminal", start)
                start = len(transcript)
                fcntl.ioctl(slave, termios.TIOCSWINSZ, struct.pack("HHHH", 24, 100, 0, 0))
                process.send_signal(signal.SIGWINCH)
                expect(b"Changes", start)
                expect(b"not absence proof", start)
                os.write(master, exit_key)
                deadline = time.monotonic() + 10
                while process.poll() is None and time.monotonic() < deadline:
                    if select.select([master], [], [], 0.1)[0]:
                        transcript.extend(os.read(master, 65536))
                assert process.poll() == 2, (name, process.poll())
                while select.select([master], [], [], 0)[0]:
                    transcript.extend(os.read(master, 65536))
                assert b"\x1b[?1049l" in transcript
                assert b"\x1b[?25h" in transcript
                assert b"\x1b[?1004l" in transcript
                assert termios.tcgetattr(slave) == original
                results.append({"exit":name,"returncode":2,
                                "terminal_restored":True,"navigation":True,
                                "resize_preserved_selection_and_filter":True})
            finally:
                if process is not None and process.poll() is None:
                    process.kill()
                    process.wait(timeout=5)
                os.close(master)
                os.close(slave)
                (evidence / ("terminal-" + name + ".ansi")).write_bytes(transcript)
        assert not list(Path(tmp).iterdir()), "demo created unexpected files"
    (evidence / "terminal-lifecycle.json").write_text(json.dumps({
        "commit":os.environ["GITHUB_SHA"], "results":results,
        "binary_sha256":hashlib.sha256(binary.read_bytes()).hexdigest(),
        "target":os.environ["EXPECTED_TARGET"],
        "scope":"Native Unix PTY, offline synthetic demo; no live refresh claim"
    }, indent=2), encoding="utf-8")

try:
    sha = run("commit", ["git", "rev-parse", "HEAD"]).strip()
    assert sha == os.environ["GITHUB_SHA"], "Unexpected checked-out commit"
    tree = run("source-tree", ["git", "rev-parse", "HEAD^{tree}"]).strip()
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
    if os.name != "nt":
        interactive_terminal(binary)
    else:
        import sys
        with tempfile.TemporaryDirectory(prefix="repotidy-conpty-sdk-") as root:
            venv = Path(root) / "venv"
            run("conpty-venv", [sys.executable, "-m", "venv", venv])
            python = venv / "Scripts" / "python.exe"
            run("conpty-install", [python, "-m", "pip", "--isolated", "install",
                "--disable-pip-version-check", "--only-binary=:all:",
                "--report", out / "conpty-install.json", "pywinpty==3.1.2"])
            run("conpty-pip-check", [python, "-m", "pip", "check"])
            run("conpty-lifecycle", [python, "ci/windows_terminal.py", binary, out])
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
    packages = [package]
    upgrade_versions = []
    if os.environ["EXPECTED_TARGET"] == "x86_64-unknown-linux-gnu":
        # Only the disposable hosted runner: actual Debian package lifecycle.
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
            upgraded = out/"repotidy-ci-fixture_0.1.1_amd64.deb"
            control = staging/"DEBIAN/control"
            control.write_text(control.read_text(encoding="utf-8").replace(
                "Version: 0.1.0\n", "Version: 0.1.1\n"), encoding="utf-8")
            run("deb-build-upgrade",["dpkg-deb","--build","--root-owner-group",staging,upgraded])
            packages.extend([deb, upgraded])
            try:
                run("deb-install",["sudo","dpkg","-i",deb])
                assert run("deb-installed-receipt",["dpkg-query","-W","-f=${Status}\t${Version}","repotidy-ci-fixture"]).strip() == "install ok installed\t0.1.0"
                assert digest("/usr/bin/repotidy")==digest(binary)
                installed_cli("/usr/bin/repotidy", "deb", out)
                run("deb-version",["/usr/bin/repotidy","--version"])
                run("deb-doctor",["/usr/bin/repotidy","doctor","--json"],2)
                run("deb-upgrade",["sudo","dpkg","-i",upgraded])
                assert run("deb-upgraded-receipt",["dpkg-query","-W","-f=${Status}\t${Version}","repotidy-ci-fixture"]).strip() == "install ok installed\t0.1.1"
                assert digest("/usr/bin/repotidy")==digest(binary)
                installed_cli("/usr/bin/repotidy", "deb-upgrade", out)
                # Exercise an actual package-manager downgrade in the disposable VM.
                run("deb-rollback",["sudo","dpkg","-i",deb])
                assert run("deb-rollback-receipt",["dpkg-query","-W","-f=${Status}\t${Version}","repotidy-ci-fixture"]).strip() == "install ok installed\t0.1.0"
                assert digest("/usr/bin/repotidy")==digest(binary)
                installed_cli("/usr/bin/repotidy", "deb-rollback", out)
                upgrade_versions = ["0.1.0", "0.1.1"]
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
            import plistlib
            upgraded = out/f"repotidy-ci-fixture-{os.environ['EXPECTED_ARCH']}-upgrade.pkg"
            run("pkg-build-upgrade",["pkgbuild","--root",staging,"--identifier",receipt,"--version","0.1.1","--install-location",installed.parent,upgraded])
            packages.extend([pkg, upgraded])
            try:
                run("pkg-install",["sudo","installer","-pkg",pkg,"-target","/"])
                assert digest(installed)==digest(binary)
                installed_cli(installed, "pkg", out)
                run("pkg-version",[installed,"--version"])
                run("pkg-doctor",[installed,"doctor","--json"],2)
                first_receipt = plistlib.loads(run("pkg-receipt",["pkgutil","--pkg-info-plist",receipt]).encode("utf-8"))
                assert first_receipt["pkg-version"] == "0.1.0"
                run("pkg-upgrade",["sudo","installer","-pkg",upgraded,"-target","/"])
                second_receipt = plistlib.loads(run("pkg-upgraded-receipt",["pkgutil","--pkg-info-plist",receipt]).encode("utf-8"))
                assert second_receipt["pkg-version"] == "0.1.1"
                assert digest(installed)==digest(binary)
                installed_cli(installed, "pkg-upgrade", out)
                upgrade_versions = ["0.1.0", "0.1.1"]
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
        import winreg
        def installed_msi_versions(label):
            versions = []
            key_path = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall"
            access = winreg.KEY_READ | winreg.KEY_WOW64_64KEY
            with winreg.OpenKey(winreg.HKEY_LOCAL_MACHINE, key_path, 0, access) as key:
                for index in range(winreg.QueryInfoKey(key)[0]):
                    child_name = winreg.EnumKey(key, index)
                    with winreg.OpenKey(key, child_name) as child:
                        try:
                            display_name = winreg.QueryValueEx(child, "DisplayName")[0]
                        except FileNotFoundError:
                            continue
                        if display_name == "RepoTidy CI Fixture":
                            versions.append(winreg.QueryValueEx(child, "DisplayVersion")[0])
            versions.sort()
            (out/f"{label}.json").write_text(json.dumps(versions), encoding="utf-8")
            return versions
        assert installed_msi_versions("msi-before") == []
        with tempfile.TemporaryDirectory(prefix="repotidy-msi-") as root:
            obj=Path(root)/"fixture.wixobj"
            msi=(out/"repotidy-ci-fixture-x64.msi").resolve()
            upgraded=(out/"repotidy-ci-fixture-x64-upgrade.msi").resolve()
            run("msi-candle",[candle,"-nologo","-arch","x64",f"-dBinaryPath={binary.resolve()}","-dFixtureVersion=0.1.0","-out",obj,"ci/package-fixture.wxs"])
            run("msi-light",[light,"-nologo","-out",msi,obj])
            upgrade_obj=Path(root)/"upgrade.wixobj"
            run("msi-candle-upgrade",[candle,"-nologo","-arch","x64",f"-dBinaryPath={binary.resolve()}","-dFixtureVersion=0.1.1","-out",upgrade_obj,"ci/package-fixture.wxs"])
            run("msi-light-upgrade",[light,"-nologo","-out",upgraded,upgrade_obj])
            packages.extend([msi, upgraded])
            try:
                run("msi-install",["msiexec.exe","/i",msi,"/qn","/norestart","/l*v",(out/"msi-install-verbose.log").resolve()])
                assert installed_msi_versions("msi-installed") == ["0.1.0"]
                assert digest(installed)==digest(binary)
                installed_cli(installed, "msi", out)
                run("msi-version",[installed,"--version"])
                run("msi-doctor",[installed,"doctor","--json"],2)
                run("msi-upgrade",["msiexec.exe","/i",upgraded,"/qn","/norestart","/l*v",(out/"msi-upgrade-verbose.log").resolve()])
                assert installed_msi_versions("msi-upgraded") == ["0.1.1"]
                assert digest(installed)==digest(binary)
                installed_cli(installed, "msi-upgrade", out)
                upgrade_versions = ["0.1.0", "0.1.1"]
            finally:
                remaining = installed_msi_versions("msi-before-remove")
                for version, installer in [("0.1.1", upgraded), ("0.1.0", msi)]:
                    if version in remaining:
                        run("msi-uninstall-"+version,["msiexec.exe","/x",installer,"/qn","/norestart","/l*v",(out/f"msi-uninstall-{version}-verbose.log").resolve()])
            assert not installed.exists()
            assert installed_msi_versions("msi-removed") == []
            # Validate real MSI metadata locally; no network installer, no package submission.
            manifest = Path(root) / "RepoTidy.CIFixture.yaml"
            manifest.write_text(
                "PackageIdentifier: RepoTidy.CIFixture\n"
                "PackageVersion: 0.1.1\n"
                "PackageLocale: en-US\n"
                "Publisher: RepoTidy CI\n"
                "PackageName: RepoTidy CI Fixture\n"
                "License: Unlicensed fixture\n"
                "ShortDescription: Disposable CI package fixture\n"
                "Installers:\n"
                "- Architecture: x64\n"
                "  InstallerType: msi\n"
                "  InstallerUrl: https://example.invalid/repotidy-ci-fixture-x64-upgrade.msi\n"
                "  InstallerSha256: " + digest(upgraded).upper() + "\n"
                "ManifestType: singleton\n"
                "ManifestVersion: 1.6.0\n", encoding="utf-8")
            run("winget-version", ["winget", "--version"])
            run("winget-validate-fixture", ["winget", "validate", "--manifest", manifest])
            shutil.copy2(manifest, out / manifest.name)
    assert upgrade_versions == ["0.1.0", "0.1.1"], "Native upgrade was not exercised"
    run("source-clean", ["git", "diff", "--exit-code"])
    shutil.copy2(binary, out / name)
    packages.append(out / name)
    checksums = "".join(f"{digest(p)}  {p.name}\n" for p in sorted(packages, key=lambda p: p.name))
    (out / "SHA256SUMS.txt").write_text(checksums, encoding="utf-8")
    build = {
        "commit": sha, "source_tree": tree, "target": os.environ["EXPECTED_TARGET"],
        "rustc": rust, "binary_sha256": digest(binary), "lock_sha256": digest("Cargo.lock"),
        "package_versions": upgrade_versions,
        "rollback": "0.1.1 to 0.1.0 package receipt and installed journey" if os.environ["EXPECTED_TARGET"] == "x86_64-unknown-linux-gnu" else "not exercised",
        "install": "portable ZIP plus native DEB, PKG or MSI fixture install/upgrade/launch/remove; unsigned, not release",
        "upgrade_scope": "package metadata version changes; both packages contain the same exact candidate executable"
    }
    (out / "build.json").write_text(json.dumps(build, indent=2), encoding="utf-8")
    print(json.dumps(build, indent=2), flush=True)
    print(checksums, flush=True)
finally:
    (out / "results.json").write_text(json.dumps(records, indent=2), encoding="utf-8")
