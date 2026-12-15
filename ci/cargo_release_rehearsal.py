"""Isolated Cargo packaging rehearsal, never publishes or changes the actual manifests."""
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import tarfile
import tempfile
import tomllib

def run():
    if os.environ.get("GITHUB_ACTIONS") != "true" or os.environ.get("RUNNER_ENVIRONMENT") != "github-hosted":
        raise SystemExit("Hosted CI only")
    source = Path.cwd()
    out = source / "cargo-release-evidence"
    out.mkdir(exist_ok=False)
    with tempfile.TemporaryDirectory(prefix="repotidy-crate-") as tmp:
        root = Path(tmp)
        shutil.copytree(source / "crates", root / "crates")
        for name in ("Cargo.toml", "Cargo.lock"):
            shutil.copyfile(source / name, root / name)
        manifest = root / "Cargo.toml"
        value = manifest.read_text(encoding="utf-8")
        version = tomllib.loads(value)["workspace"]["package"]["version"]
        assert value.count("publish = false") == 1
        manifest.write_text(value.replace("publish = false", 'publish = ["crates-io"]'), encoding="utf-8")
        for member in ("core", "cli"):
            path = root / "crates" / member / "Cargo.toml"
            text = path.read_text(encoding="utf-8")
            assert text.count("publish.workspace = true") == 1
            text = text.replace("publish.workspace = true", 'publish.workspace = true\nlicense = "MIT"\n'
                                'description = "Disposable packaging metadata rehearsal, not a license decision"\n'
                                'repository = "https://github.com/smresponsibilities/repotidy"')
            if member == "cli":
                old = 'repotidy-core = { path = "../core" }'
                assert text.count(old) == 1
                text = text.replace(old, f'repotidy-core = {{ path = "../core", version = "={version}" }}')
            path.write_text(text, encoding="utf-8")
        env = {k: v for k, v in os.environ.items() if not k.startswith("CARGO_REGISTRIES_")
               and k not in ("CARGO_REGISTRY_TOKEN", "GH_TOKEN", "GITHUB_TOKEN", "CARGO_TARGET_DIR")}
        # Cargo package only: no publish or token. Workspace packaging resolves the local core together with CLI.
        cmd = ["cargo", "package", "--workspace", "--allow-dirty", "--no-verify", "--locked"]
        result = subprocess.run(cmd, cwd=root, env=env, text=True, encoding="utf-8",
                                errors="replace", capture_output=True, timeout=600)
        (out / "cargo-package.log").write_text(result.stdout + result.stderr, encoding="utf-8")
        print(result.stdout + result.stderr)
        result.check_returncode()
        records = []
        for crate in ("repotidy-core", "repotidy"):
            archive = root / "target" / "package" / f"{crate}-{version}.crate"
            assert archive.is_file()
            with tarfile.open(archive, "r:gz") as t:
                names = t.getnames()
                prefix = f"{crate}-{version}/"
                assert prefix + "Cargo.toml" in names
                assert prefix + ("src/lib.rs" if crate.endswith("-core") else "src/main.rs") in names
                assert all(name.startswith(prefix) for name in names)
            with archive.open("rb") as stream:
                digest = hashlib.file_digest(stream, "sha256").hexdigest()
            records.append({"crate": crate, "version": version, "sha256": digest, "files": len(names)})
        (out / "result.json").write_text(json.dumps({"scope": "fixture metadata, package creation only; no registry upload",
            "commit": os.environ["GITHUB_SHA"], "actual_license_selected": False, "archives": records}, indent=2), encoding="utf-8")
    subprocess.run(["git", "diff", "--exit-code", "HEAD", "--", "Cargo.toml", "Cargo.lock", "crates"], check=True)

if __name__ == "__main__":
    run()
