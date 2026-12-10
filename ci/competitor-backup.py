"""Execute exact inspected competitor backup function with a synthetic scan type.

No competitor CLI/auth/network operations. Fetch pinned public source first,
then run only copied backup package under an empty environment and temporary HOME.
"""
import json
import os
from pathlib import Path
import subprocess
import tempfile

if os.environ.get("GITHUB_ACTIONS") != "true":
    raise SystemExit("CI only")
commit = "9b7b70e9a9f516484a1de3dcbeba79db8dae5f9b"
blob = "be96852529aaa18b73af5893580a3e35c8e174ce"
with tempfile.TemporaryDirectory(prefix="repotidy-competitor-") as tmp:
    root = Path(tmp)
    home = root / "home"
    home.mkdir()
    env = {
        "PATH": os.environ["PATH"], "HOME": str(home), "GIT_CONFIG_NOSYSTEM": "1",
        "GIT_CONFIG_GLOBAL": "/dev/null", "GIT_TERMINAL_PROMPT": "0",
        "GOPROXY": "off", "GOSUMDB": "off", "GOTOOLCHAIN": "local",
        "GOWORK": "off", "GIT_ALLOW_PROTOCOL": "https:file", "LC_ALL": "C",
    }
    def run(*args, cwd=root):
        return subprocess.run(args, cwd=cwd, env=env, check=True, capture_output=True,
                              text=True, timeout=120).stdout
    upstream = root / "upstream"
    upstream.mkdir()
    run("git", "init", "-q", cwd=upstream)
    run("git", "fetch", "--depth=1", "https://github.com/mariodrengner/gh-repo-cleanup.git", commit, cwd=upstream)
    assert run("git", "rev-parse", "FETCH_HEAD", cwd=upstream).strip() == commit
    assert run("git", "rev-parse", "FETCH_HEAD:internal/backup/backup.go", cwd=upstream).strip() == blob
    source = run("git", "show", "FETCH_HEAD:internal/backup/backup.go", cwd=upstream)
    # Only the inspected file is compiled; no external dependencies or competitor CLI.
    module = root / "module"
    (module / "internal/backup").mkdir(parents=True)
    (module / "internal/scan").mkdir()
    (module / "go.mod").write_text("module github.com/mariodrengner/gh-repo-cleanup\n\ngo 1.22\n")
    (module / "internal/backup/backup.go").write_text(source)
    assert run("git", "hash-object", str(module / "internal/backup/backup.go")).strip() == blob
    (module / "internal/scan/scan.go").write_text("""package scan
type Repo struct {
Name, NameWithOwner, Description, Homepage, Parent string
Topics []string
IsFork bool
}
""")
    (module / "internal/backup/probe_test.go").write_text("""package backup
import ("os"; "os/exec"; "path/filepath"; "testing"; "time")
func git(t *testing.T, dir string, args ...string) {
    t.Helper()
    c := exec.Command("git", append([]string{"-C",dir}, args...)...)
    if b,e := c.CombinedOutput(); e != nil { t.Fatalf("%v %s",e,b) }
}
func TestSameDayFailure(t *testing.T) {
    root := t.TempDir()
    repo := filepath.Join(root,"repo")
    if e := os.Mkdir(repo,0700); e != nil {t.Fatal(e)}
    git(t,repo,"init","-q","-b","main")
    git(t,repo,"-c","user.name=Fixture","-c","user.email=fixture@example.invalid","commit","--allow-empty","-qm","fixture")
    now := time.Date(2026,12,10,0,0,0,0,time.UTC)
    meta := Meta{Name:"fixture"}
    p,e := Bundle(repo,root,meta,now)
    if e != nil { t.Fatal(e) }
    git(t,repo,"bundle","verify",p)
    _, e = Bundle(filepath.Join(root,"missing-source"),root,meta,now)
    if e == nil { t.Fatal("expected failed second capture") }
    _, err := os.Stat(p)
    t.Logf("prior_bundle_exists_after_failed_same_day_retry=%t", err == nil)
}
""")
    env["GIT_ALLOW_PROTOCOL"] = "file"
    output = run("go", "test", "-v", "./internal/backup", cwd=module)
    print(output)
    assert "prior_bundle_exists_after_failed_same_day_retry=" in output
    report = {"source_commit": commit, "source_blob": blob, "scope": "exact backup function, synthetic scan type, not full CLI", "output": output}
Path("evidence").mkdir(exist_ok=True)
Path("evidence/competitor-backup.json").write_text(json.dumps(report, indent=2))
