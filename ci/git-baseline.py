"""Independent native Git baselines; no credentials or remote targets."""
import hashlib
import json
import os
from pathlib import Path
import subprocess
import tempfile
import time

if os.environ.get("GITHUB_ACTIONS") != "true":
    raise SystemExit("CI only")

rows = []
with tempfile.TemporaryDirectory(prefix="repotidy-bench-") as tmp:
    root = Path(tmp)
    home = root / "home"
    home.mkdir()
    env = {
        "PATH": os.environ["PATH"], "HOME": str(home),
        "GIT_CONFIG_NOSYSTEM": "1", "GIT_CONFIG_GLOBAL": str(home / "config"),
        "GIT_TERMINAL_PROMPT": "0", "GIT_ALLOW_PROTOCOL": "file",
        "LC_ALL": "C", "GIT_AUTHOR_NAME": "Fixture", "GIT_AUTHOR_EMAIL": "fixture@example.invalid",
        "GIT_COMMITTER_NAME": "Fixture", "GIT_COMMITTER_EMAIL": "fixture@example.invalid",
    }
    (home / "config").touch()
    def git(cwd, *args):
        start = time.perf_counter()
        result = subprocess.run(["git", "-c", "core.hooksPath=/dev/null",
                                 "-c", "protocol.allow=never", "-c", "protocol.file.allow=always",
                                 *map(str, args)], cwd=cwd, env=env, capture_output=True,
                                check=True, timeout=120)
        return result.stdout, time.perf_counter() - start

    version = git(root, "--version")[0].decode().strip()
    for count in (10, 100, 1000):
        source = root / f"source-{count}"
        source.mkdir()
        git(source, "init", "-q", "-b", "main")
        (source / "fixture").write_text("synthetic fixture", encoding="utf-8")
        git(source, "add", "fixture")
        git(source, "commit", "-qm", "fixture")
        oid = git(source, "rev-parse", "HEAD")[0].decode().strip()
        updates = "".join(f"create refs/heads/fixture-{i} {oid}\n" for i in range(count))
        subprocess.run(["git", "update-ref", "--stdin"], cwd=source, env=env,
                       input=updates.encode(), capture_output=True, check=True, timeout=120)
        refs = git(source, "for-each-ref", "--format=%(refname) %(objectname)")[0]
        for repeat in range(3):
            bundle = root / f"{count}-{repeat}.bundle"
            mirror = root / f"{count}-{repeat}-mirror.git"
            restored = root / f"{count}-{repeat}-restored.git"
            _, capture = git(source, "bundle", "create", bundle, "--all")
            _, restore = git(root, "clone", "--mirror", "--no-local", bundle, restored)
            _, clone = git(root, "clone", "--mirror", "--no-local", source, mirror)
            for target in (restored, mirror):
                assert git(target, "for-each-ref", "--format=%(refname) %(objectname)")[0] == refs
                git(target, "fsck", "--full")
            rows.append({"refs": count + 1, "repeat": repeat, "bundle_seconds": capture,
                         "restore_seconds": restore, "mirror_seconds": clone,
                         "bundle_bytes": bundle.stat().st_size,
                         "refs_sha256": hashlib.sha256(refs).hexdigest()})
report = {"commit": os.environ["GITHUB_SHA"], "git": version, "rows": rows,
          "scope": "native Git bundle vs mirror clone; synthetic refs, not direct product competitors"}
Path("evidence").mkdir(exist_ok=True)
Path("evidence/git-baseline.json").write_text(json.dumps(report, indent=2), encoding="utf-8")
print(json.dumps(report))
