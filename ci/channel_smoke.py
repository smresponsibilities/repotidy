"""Native local package-channel fixtures; only on disposable GitHub-hosted runners."""
import contextlib
import datetime
import hashlib
import http.server
import json
import os
import re
import stat
from pathlib import Path
import shutil
import subprocess
import sys
import tarfile
import tempfile
import threading

SCOOP_SHA = "e6aa3b366bdee8ed138c1e0f7b85192ebdd35d0f"
SCOOP_TREE = "8373debc297cf9be96521a08737471c2744a6fda"
# https://github.com/microsoft/winget-cli/blob/master/doc/windows/package-manager/winget/returnCodes.md
# APPINSTALLER_CLI_ERROR_MANIFEST_VALIDATION_WARNING: the manifest validated and
# winget reported non-blocking warnings. Any other code, including
# APPINSTALLER_CLI_ERROR_MANIFEST_VALIDATION_FAILURE (0x8A150029), still fails.
WINGET_MANIFEST_WARNING = 0x8A150028 - (1 << 32)
# An explicit allowlist of the only validation warnings tolerated with that code.
# It is empty: any "Manifest Warning:" line fails the gate until the exact
# unavoidable text is observed and added here, so a new defect cannot be absorbed.
WINGET_TOLERATED_WARNINGS = ()


def digest(path):
    return hashlib.sha256(Path(path).read_bytes()).hexdigest()


@contextlib.contextmanager
def serve_exact_files(files):
    """Serve only generated fixture artifacts on loopback, no directory listing."""
    requests = []
    files = {"/" + name: Path(path) for name, path in files.items()}

    class Handler(http.server.BaseHTTPRequestHandler):
        def log_message(self, *_args):
            pass

        def respond(self, send_body):
            path = files.get(self.path)
            if path is None:
                self.send_error(404)
                return
            size = path.stat().st_size
            start, end = 0, size - 1
            status = 200
            raw_range = self.headers.get("Range")
            if raw_range is not None:
                match = re.fullmatch(r"bytes=(\d*)-(\d*)", raw_range)
                if match and (match[1] or match[2]) and size:
                    if match[1]:
                        start = int(match[1])
                        end = min(int(match[2]), size - 1) if match[2] else size - 1
                    else:
                        start = max(0, size - int(match[2]))
                    if 0 <= start <= end < size:
                        status = 206
                    else:
                        status = 416
                else:
                    status = 416
            requests.append({"method": self.command, "path": self.path,
                             "status": status, "range": raw_range})
            self.send_response(status)
            self.send_header("Content-Type", "application/octet-stream")
            self.send_header("Accept-Ranges", "bytes")
            if status == 416:
                self.send_header("Content-Range", f"bytes */{size}")
                self.send_header("Content-Length", "0")
                self.end_headers()
                return
            length = end - start + 1
            if status == 206:
                self.send_header("Content-Range", f"bytes {start}-{end}/{size}")
            self.send_header("Content-Length", str(length))
            self.end_headers()
            if send_body:
                try:
                    with path.open("rb") as stream:
                        stream.seek(start)
                        remaining = length
                        while remaining:
                            chunk = stream.read(min(remaining, 65536))
                            if not chunk:
                                raise RuntimeError("fixture changed while serving")
                            self.wfile.write(chunk)
                            remaining -= len(chunk)
                except (BrokenPipeError, ConnectionResetError, ConnectionAbortedError):
                    # Download managers can abandon probes; record this
                    # separately. Installed binary and checksum assertions
                    # still require a successful complete acquisition.
                    requests.append({"method": self.command, "path": self.path,
                                     "status": "client_disconnected"})

        def do_GET(self):
            self.respond(True)

        def do_HEAD(self):
            self.respond(False)

    server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Handler)
    worker = threading.Thread(target=server.serve_forever, daemon=True)
    worker.start()
    try:
        yield f"http://127.0.0.1:{server.server_port}", requests
    finally:
        server.shutdown()
        worker.join(timeout=5)
        server.server_close()


class Evidence:
    def __init__(self, out):
        self.out = out
        self.rows = []
        self.info = {}

    def run(self, label, args, expected=0, env=None, cwd=None, allowed=None):
        result = subprocess.run(
            [str(arg) for arg in args], env=env, cwd=cwd, capture_output=True,
            encoding="utf-8", errors="replace", timeout=240,
        )
        (self.out / f"channel-{label}.log").write_text(
            result.stdout + result.stderr, encoding="utf-8"
        )
        codes = (expected,) if allowed is None else tuple(allowed)
        row = {"case": label, "exit": result.returncode, "expected": expected}
        if allowed is not None:
            row["allowed"] = list(codes)
        self.rows.append(row)
        if result.returncode not in codes:
            # Keep the native exit status even on a legacy Windows console.
            print(label, f"exit={result.returncode} (0x{result.returncode & 0xffffffff:08x})",
                  "expected=", expected, flush=True)
            print(ascii(result.stdout), ascii(result.stderr), flush=True)
            raise RuntimeError(f"{label}: exit {result.returncode}, expected {expected}")
        return result.stdout

    def verify_binary(self, label, path, candidate):
        assert path.is_file() and digest(path) == digest(candidate)
        self.run(label + "-version", [path, "--version"])
        value = json.loads(self.run(label + "-demo", [path, "demo", "--json"], 2))
        assert value["remote_mutation"] is False and value["review_eligible"] is False

    def report(self):
        (self.out / "local-package-channel-results.json").write_text(
            json.dumps({"commit": os.environ["GITHUB_SHA"], "scope":
                        "disposable runner local package channel; no public submission",
                        "steps": self.rows, "observations": self.info}, indent=2),
            encoding="utf-8",
        )


@contextlib.contextmanager
def intel_brew_runner_directory(prefix, evidence):
    """Temporarily make only the Intel Homebrew libexec path writable on hosted CI."""
    path = Path("/usr/local/libexec")
    if (sys.platform != "darwin" or os.uname().machine != "x86_64"
            or prefix != "/usr/local" or os.access(path, os.W_OK)):
        yield
        return
    assert os.environ.get("GITHUB_ACTIONS") == "true"
    assert os.environ.get("RUNNER_ENVIRONMENT") == "github-hosted"

    parent = path.parent
    parent_info = parent.lstat()
    assert stat.S_ISDIR(parent_info.st_mode) and parent.resolve() == parent
    assert parent_info.st_uid == 0
    try:
        before = path.lstat()
    except FileNotFoundError:
        before = None
    created = before is None
    if created:
        # This hosted runner had /usr/local but lacked its usual libexec child.
        # Create exactly that child; never recursively alter the Homebrew prefix.
        evidence.run("brew-runner-create-libexec",
                     ["sudo", "-n", "mkdir", "-m", "755", path])
        evidence.run("brew-runner-set-libexec-owner",
                     ["sudo", "-n", "chown", f"{parent_info.st_uid}:{parent_info.st_gid}", path])
        before = path.lstat()
        mode = 0o755
    else:
        mode = stat.S_IMODE(before.st_mode)
    assert stat.S_ISDIR(before.st_mode) and path.resolve() == path
    assert before.st_uid == 0
    original = (before.st_uid, before.st_gid, mode)
    evidence.info["intel_brew_runner_directory_repair"] = (
        "created exact missing /usr/local/libexec directory" if created
        else "temporarily changed exact existing /usr/local/libexec directory"
    )
    changed = False
    try:
        evidence.run("brew-runner-owner", ["sudo", "-n", "chown", str(os.getuid()), path])
        changed = True
        evidence.run("brew-runner-write", ["chmod", "u+w", path])
        assert os.access(path, os.W_OK)
        yield
    finally:
        if changed:
            evidence.run("brew-runner-restore-mode",
                         ["sudo", "-n", "chmod", oct(mode)[2:], path])
            evidence.run("brew-runner-restore-owner",
                         ["sudo", "-n", "chown", f"{before.st_uid}:{before.st_gid}", path])
            after = path.lstat()
            assert (after.st_uid, after.st_gid, stat.S_IMODE(after.st_mode)) == original
            if created and not any(path.iterdir()):
                evidence.run("brew-runner-remove-empty-libexec",
                             ["sudo", "-n", "rmdir", path])



def homebrew_environment(path):
    """Export Homebrew's prefix variables when they are not already set.

    Ask `brew shellenv` rather than assuming a layout: HOMEBREW_REPOSITORY is
    the prefix itself on Apple Silicon but prefix/Homebrew on Intel and Linux,
    and an installation may use a custom prefix. A value that is already set is
    kept. Only the three prefix variables are read; PATH is the caller's.
    """
    try:
        # Ask for POSIX `sh` syntax explicitly: a bare shellenv adapts to $SHELL
        # (fish and csh use a different syntax), and the parser reads export lines.
        result = subprocess.run([path, "shellenv", "sh"], capture_output=True, encoding="utf-8",
                                errors="replace", timeout=120)
    except (OSError, subprocess.SubprocessError):
        return
    if result.returncode != 0:
        return
    for line in result.stdout.splitlines():
        match = re.fullmatch(r'export (HOMEBREW_(?:PREFIX|CELLAR|REPOSITORY))="([^"]*)";?', line.strip())
        if match:
            os.environ.setdefault(match.group(1), match.group(2))


def homebrew_executable():
    """Return a Homebrew that actually runs, else None.

    A PATH entry is not proof of a usable Homebrew, and its absence is not proof
    that there is none: hosted runners have been observed with a stale shim that
    fails on invocation, and with Homebrew installed at a prefix missing from
    PATH. Probe the standard prefixes before concluding it is unavailable.
    """
    candidates = []
    found = shutil.which("brew")
    if found is not None:
        candidates.append(found)
    for prefix in ("/opt/homebrew/bin/brew", "/usr/local/bin/brew",
                   "/home/linuxbrew/.linuxbrew/bin/brew"):
        path = Path(prefix)
        if path.is_file() and prefix not in candidates:
            candidates.append(prefix)
    for candidate in candidates:
        try:
            result = subprocess.run([candidate, "--version"], capture_output=True, timeout=120)
        except (OSError, subprocess.SubprocessError):
            continue
        if result.returncode == 0:
            directory = str(Path(candidate).parent)
            if directory not in os.environ.get("PATH", "").split(os.pathsep):
                os.environ["PATH"] = directory + os.pathsep + os.environ.get("PATH", "")
            homebrew_environment(candidate)
            return candidate
    return None


def build_brew_formula(base, archive, files, release_formula):
    if release_formula is None:
        formula = (
            "class RepotidyCiFixture < Formula\n"
            '  desc "Disposable RepoTidy CI fixture"\n'
            '  homepage "https://example.invalid/"\n'
            f'  url "{base}/{archive.name}"\n'
            '  version "0.1.0"\n'
            f'  sha256 "{digest(archive)}"\n'
            "  def install\n"
            '    bin.install "repotidy"\n'
            "  end\n"
            "  test do\n"
            '    system bin/"repotidy", "--version"\n'
            "  end\nend\n"
        )
    else:
            formula = release_formula.replace("class Repotidy < Formula", "class RepotidyCiFixture < Formula")
            assert formula != release_formula
            for filename in files:
                pattern = r'https://github\.com/smresponsibilities/repotidy/releases/download/v[0-9.]+/' + re.escape(filename)
                formula, count = re.subn(pattern, base + "/" + filename, formula)
                assert count == 1
            assert "/releases/download/" not in formula
    return formula


def brew_fixture(root, binary, evidence, release_formula=None, release_archives=None):
    name = "repotidy-ci-fixture"
    tap = "repotidy-ci/fixture"
    full = tap + "/" + name
    source = root / "tap"
    (source / "Formula").mkdir(parents=True)
    archive = root / "repotidy-0.1.0.tar.gz"
    if release_archives is None:
        with tarfile.open(archive, "w:gz") as stream:
            stream.add(binary, arcname="repotidy")
        files = {archive.name: archive}
    else:
        files = {path.name: path for path in release_archives}
    if homebrew_executable() is None:
        # Do not claim a Homebrew installation on a runner without a working Homebrew.
        # The caller has already bound the native binary digest and executed it,
        # so only the formula syntax is checked here; no install is claimed.
        with serve_exact_files(files) as (base, requests):
            formula = build_brew_formula(base, archive, files, release_formula)
            formula_path = evidence.out / "local-formula.rb"
            formula_path.write_text(formula, encoding="utf-8")
            evidence.run("brew-formula-ruby-syntax", ["ruby", "-c", formula_path])
            evidence.info["homebrew_installation"] = (
                "not run: this hosted runner has no Homebrew executable; "
                "Ruby formula syntax passed and the caller already verified the native binary digest"
            )
            evidence.info["homebrew_local_requests"] = list(requests)
        return
    env = dict(os.environ, HOMEBREW_NO_AUTO_UPDATE="1", HOMEBREW_NO_ANALYTICS="1",
               HOMEBREW_NO_INSTALL_CLEANUP="1", HOMEBREW_NO_ENV_HINTS="1",
               HOMEBREW_CACHE=str(root / "brew-cache"))
    for key in ("HOMEBREW_GITHUB_API_TOKEN", "GH_TOKEN", "GITHUB_TOKEN"):
        env.pop(key, None)

    def brew(label, args, expected=0):
        return evidence.run("brew-" + label, ["brew", *args], expected, env=env)

    evidence.info["homebrew_version"] = brew("version", ["--version"]).strip()
    commands = brew("commands", ["commands", "--quiet"]).split()
    assert tap not in brew("initial-taps", ["tap"]).splitlines()
    cellar = Path(brew("cellar", ["--cellar"]).strip())
    brew_prefix = brew("base-prefix", ["--prefix"]).strip()
    assert not (cellar / name).exists()
    with intel_brew_runner_directory(brew_prefix, evidence), serve_exact_files(
            files) as (base, requests):
        formula = build_brew_formula(base, archive, files, release_formula)
        (source / "Formula" / (name + ".rb")).write_text(formula, encoding="utf-8")
        (evidence.out / "local-formula.rb").write_text(formula, encoding="utf-8")
        evidence.run("brew-tap-init", ["git", "init", "-q", "-b", "main", source])
        evidence.run("brew-tap-add", ["git", "-C", source, "add", "Formula"])
        evidence.run("brew-tap-commit", ["git", "-C", source, "-c", "user.name=CI",
                     "-c", "user.email=ci@example.invalid", "-c", "commit.gpgsign=false",
                     "commit", "-qm", "Synthetic local formula"])
        tapped = trusted = False
        try:
            brew("tap", ["tap", tap, source.as_uri()])
            tapped = True
            # Older pre-trust Homebrew versions lack the trust subcommand;
            # do not disable trust on versions that implement it.
            if "trust" in commands:
                brew("trust", ["trust", "--formula", full])
                trusted = True
            evidence.info["homebrew_formula_trust_command"] = trusted
            brew("install", ["install", "--formula", full])
            prefix = Path(brew("prefix", ["--prefix", full]).strip())
            evidence.verify_binary("brew-installed", prefix / "bin" / "repotidy", binary)
            brew("test", ["test", full])
            assert any(row["method"] == "GET" for row in requests), requests
            brew("uninstall", ["uninstall", "--formula", full])
            assert not (cellar / name).exists()
        finally:
            if (cellar / name).exists():
                brew("cleanup-install", ["uninstall", "--formula", full])
            if trusted:
                brew("untrust", ["untrust", "--formula", full])
            if tapped:
                brew("untap", ["untap", tap])
            evidence.info["homebrew_local_requests"] = list(requests)
    assert tap not in brew("final-taps", ["tap"]).splitlines()


def scoop_fixture(root, binary, archive, evidence, release_manifest=None):
    scoop_root = root / "scoop"
    checkout = scoop_root / "apps" / "scoop" / "current"
    checkout.mkdir(parents=True)
    for directory in ("shims", "buckets", "cache", "persist"):
        (scoop_root / directory).mkdir()
    config_home = root / "config"
    (config_home / "scoop").mkdir(parents=True)
    config = {
        "last_update": datetime.datetime.now(datetime.timezone.utc).isoformat(),
        "aria2_enabled": False, "use_sqlite_cache": False,
        "use_isolated_path": "REPOTIDY_SCOOP_FIXTURE_PATH",
    }
    (config_home / "scoop" / "config.json").write_text(json.dumps(config), encoding="utf-8")
    empty = root / "empty-git-config"
    empty.write_text("", encoding="utf-8")
    env = dict(os.environ, SCOOP=str(scoop_root), SCOOP_GLOBAL=str(root / "global"),
               SCOOP_CACHE=str(scoop_root / "cache"), XDG_CONFIG_HOME=str(config_home),
               GIT_CONFIG_NOSYSTEM="1", GIT_CONFIG_GLOBAL=str(empty),
               GIT_CONFIG_COUNT="0", GIT_TERMINAL_PROMPT="0")
    for key in ("GH_TOKEN", "GITHUB_TOKEN"):
        env.pop(key, None)
    evidence.run("scoop-init", ["git", "init", "-q", checkout], env=env)
    evidence.run("scoop-fetch", ["git", "-C", checkout, "fetch", "--depth=1", "--no-tags",
                 "https://github.com/ScoopInstaller/Scoop.git", SCOOP_SHA], env=env)
    evidence.run("scoop-checkout", ["git", "-C", checkout, "checkout", "--detach", "FETCH_HEAD"], env=env)
    assert evidence.run("scoop-commit", ["git", "-C", checkout, "rev-parse", "HEAD"], env=env).strip() == SCOOP_SHA
    assert evidence.run("scoop-tree", ["git", "-C", checkout, "rev-parse", "HEAD^{tree}"], env=env).strip() == SCOOP_TREE
    evidence.info["scoop_commit"] = SCOOP_SHA
    name = "repotidy-ci-fixture"
    manifest_path = root / (name + ".json")
    prefix = scoop_root / "apps" / name
    assert not prefix.exists()

    def scoop(label, args):
        return evidence.run("scoop-" + label, ["pwsh", "-NoProfile", "-NonInteractive",
                            "-File", checkout / "bin" / "scoop.ps1", *args], env=env)

    with serve_exact_files({"repotidy.zip": archive}) as (base, requests):
        manifest = {"version": "0.1.0", "description": "Disposable RepoTidy CI fixture",
                    "homepage": "https://example.invalid/", "license": "Unlicense",
                    "architecture": {"64bit": {"url": base + "/repotidy.zip",
                                               "hash": digest(archive)}},
                    "bin": "repotidy.exe"}
        if release_manifest is not None:
            manifest = json.loads(json.dumps(release_manifest))
            assert manifest["architecture"]["64bit"]["hash"] == digest(archive)
            manifest["architecture"]["64bit"]["url"] = base + "/repotidy.zip"
        manifest_path.write_text(json.dumps(manifest), encoding="utf-8")
        (evidence.out / "local-scoop-manifest.json").write_text(json.dumps(manifest, indent=2), encoding="utf-8")
        try:
            scoop("version", ["--version"])
            scoop("install", ["install", "--no-update-scoop", "--independent", "--arch", "64bit", manifest_path])
            evidence.verify_binary("scoop-installed", prefix / "current" / "repotidy.exe", binary)
            assert (prefix / manifest["version"] / "repotidy.exe").is_file()
            assert any(row["method"] == "GET" for row in requests), requests
            scoop("uninstall", ["uninstall", name, "--purge"])
            assert not (prefix / "current").exists()
            assert not (prefix / manifest["version"]).exists()
            assert not (scoop_root / "shims" / "repotidy.exe").exists()
        finally:
            if (prefix / "current").exists():
                scoop("cleanup-install", ["uninstall", name, "--purge"])
            evidence.info["scoop_local_requests"] = list(requests)


def winget_fixture(root, binary, msi, evidence):
    import winreg
    installed = Path(os.environ.get("ProgramW6432", os.environ["ProgramFiles"])) / "RepoTidy CI Fixture" / "repotidy.exe"

    def products():
        rows = []
        key_path = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall"
        with winreg.OpenKey(winreg.HKEY_LOCAL_MACHINE, key_path, 0,
                            winreg.KEY_READ | winreg.KEY_WOW64_64KEY) as key:
            for index in range(winreg.QueryInfoKey(key)[0]):
                name = winreg.EnumKey(key, index)
                with winreg.OpenKey(key, name) as item:
                    try:
                        display = winreg.QueryValueEx(item, "DisplayName")[0]
                    except FileNotFoundError:
                        continue
                    if display == "RepoTidy CI Fixture":
                        assert winreg.QueryValueEx(item, "Publisher")[0] == "RepoTidy CI"
                        rows.append((name, winreg.QueryValueEx(item, "DisplayVersion")[0]))
        return rows

    assert products() == [] and not installed.exists()
    manifest = root / "RepoTidy.CIFixture.yaml"
    with serve_exact_files({"repotidy.msi": msi}) as (base, requests):
        contents = (
            "PackageIdentifier: RepoTidy.CIFixture\n"
            "PackageVersion: 0.1.0\nPackageLocale: en-US\n"
            "Publisher: RepoTidy CI\nPackageName: RepoTidy CI Fixture\n"
            "License: Unlicensed fixture\nShortDescription: Disposable RepoTidy CI fixture\n"
            "Installers:\n- Architecture: x64\n  InstallerType: msi\n  Scope: machine\n"
            f"  InstallerUrl: {base}/repotidy.msi\n  InstallerSha256: {digest(msi).upper()}\n"
            "ManifestType: singleton\nManifestVersion: 1.6.0\n"
        )
        manifest.write_text(contents, encoding="utf-8")
        (evidence.out / "local-winget-manifest.yaml").write_text(contents, encoding="utf-8")
        evidence.info["winget_version"] = evidence.run("winget-version", ["winget", "--version"]).strip()
        enabled = False
        try:
            # Explicit local-manifest mode on disposable hosted runner only.
            # Never bypass installer hash/security validation.
            evidence.run("winget-local-enable", ["winget", "settings", "--enable", "LocalManifestFiles"])
            enabled = True
            evidence.run("winget-local-validate", ["winget", "validate", "--manifest", manifest])
            evidence.run("winget-local-install", ["winget", "install", "--manifest", manifest,
                         "--silent", "--disable-interactivity", "--accept-package-agreements"])
            entries = products()
            assert len(entries) == 1 and entries[0][1] == "0.1.0", entries
            evidence.verify_binary("winget-installed", installed, binary)
            assert any(row["method"] == "GET" for row in requests), requests
            evidence.run("winget-local-uninstall", ["winget", "uninstall", "--product-code",
                         entries[0][0], "--source", "winget", "--silent", "--disable-interactivity"])
            assert products() == [] and not installed.exists()
        finally:
            # Cleanup only this exact generated fixture on failure, never a
            # different installed app or a remote repository.
            if products():
                evidence.run("winget-cleanup-msi", ["msiexec.exe", "/x", msi, "/qn", "/norestart"])
            if enabled:
                evidence.run("winget-local-disable", ["winget", "settings", "--disable", "LocalManifestFiles"])
            evidence.info["winget_local_requests"] = list(requests)



def run_channels(root, evidence, channels):
    """Attempt independent channels even after one fails; fail the overall gate."""
    results = {}
    for name, execute in channels:
        try:
            channel_root = root / name
            channel_root.mkdir()
            execute(channel_root)
        except Exception as error:
            results[name] = {"status": "failed", "error": repr(error)}
            # Do not let a legacy console encoding abort independent channels.
            print(name, ascii(error), flush=True)
        else:
            results[name] = {"status": "passed"}
    evidence.info["channel_results"] = results
    failures = [name for name, row in results.items() if row["status"] != "passed"]
    if failures:
        raise RuntimeError("local package channels failed: " + ", ".join(failures))


def require_hosted_runner():
    if (os.environ.get("GITHUB_ACTIONS") != "true"
            or os.environ.get("RUNNER_ENVIRONMENT") != "github-hosted"
            or not os.environ.get("RUNNER_TEMP")):
        raise SystemExit("Disposable hosted CI only")


def main():
    require_hosted_runner()
    if os.name != "nt" and sys.platform != "darwin":
        raise SystemExit("Native Windows or macOS runner required")
    out = Path("evidence").resolve()
    build = json.loads((out / "build.json").read_text(encoding="utf-8"))
    assert build["commit"] == os.environ["GITHUB_SHA"]
    binary = out / ("repotidy.exe" if os.name == "nt" else "repotidy")
    assert digest(binary) == build["binary_sha256"]
    evidence = Evidence(out)
    try:
        with tempfile.TemporaryDirectory(prefix="repotidy-channel-", dir=os.environ["RUNNER_TEMP"]) as tmp:
            root = Path(tmp)
            if os.name == "nt":
                zip_path = out / ("repotidy-" + build["target"] + ".zip")
                msi_path = out / "repotidy-ci-fixture-x64.msi"
                assert zip_path.is_file() and msi_path.is_file()
                run_channels(root, evidence, [
                    ("scoop", lambda isolated: scoop_fixture(isolated, binary, zip_path, evidence)),
                    ("winget", lambda isolated: winget_fixture(isolated, binary, msi_path, evidence)),
                ])
            else:
                channel_name = "homebrew" if homebrew_executable() is not None else "homebrew-static-no-install"
                run_channels(root, evidence, [
                    (channel_name, lambda isolated: brew_fixture(isolated, binary, evidence)),
                ])
        evidence.run("clean-source", ["git", "diff", "--exit-code"])
    finally:
        evidence.report()


if __name__ == "__main__":
    main()
