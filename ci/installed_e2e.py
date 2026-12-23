"""Installed CLI journeys and feature-to-executed-test contract. CI only."""
import hashlib
import json
import os
from pathlib import Path
import shutil
import sqlite3
import subprocess
import tempfile
import time
from coverage_contract import evaluate_contract, rt_case_contract

ROOT = Path(__file__).resolve().parent.parent

def require_coverage(log, target, out):
    contract = json.loads((ROOT / "ci/feature-contract.json").read_text())
    modules = {p.stem for p in (ROOT / "crates/core/src").glob("*.rs")}
    passed, rows = evaluate_contract(contract, modules, log)
    result = {"commit": os.environ["GITHUB_SHA"], "target": target,
              "passed_tests": len(passed), "features": rows,
              "scope": "implemented core/tested CLI; not live authority or remote mutation"}
    (out / "feature-coverage.json").write_text(json.dumps(result, indent=2))
    assert all(not row["missing"] for row in rows.values()), result
    cases = rt_case_contract((ROOT / "docs/RT_REGRESSION_EVIDENCE.md").read_text(encoding="utf-8"), passed)
    (out / "rt-case-coverage.json").write_text(json.dumps({
        "commit": os.environ["GITHUB_SHA"], "target": target,
        "scope": "original RT case test execution only; partial and blocked remain unchanged",
        "cases": cases}, indent=2), encoding="utf-8")
    assert all(not row["required_missing"] for row in cases.values()), cases

def terminal_pty_smoke(binary, root, out, name):
    """Interactive native terminal lifecycle on POSIX; never an emulated Windows console."""
    import fcntl
    import pty
    import select
    import struct
    import termios
    import time

    master, slave = pty.openpty()
    process = None
    transcript = bytearray()
    try:
        fcntl.ioctl(slave, termios.TIOCSWINSZ, struct.pack("HHHH", 18, 100, 0, 0))
        original = termios.tcgetattr(slave)
        process = subprocess.Popen(
            [str(binary), "tui", "--demo"], cwd=root,
            stdin=slave, stdout=slave, stderr=slave,
            env={**os.environ, "TERM": "xterm-256color"},
        )
        deadline = time.monotonic() + 15
        navigated = False
        sent = False
        while time.monotonic() < deadline:
            if select.select([master], [], [], 0.1)[0]:
                transcript.extend(os.read(master, 65536))
            if len(transcript) > 1024 * 1024:
                raise AssertionError("terminal output exceeds fixture budget")
            # Ratatui emits cursor moves over spaces, not contiguous prose.
            if not navigated and b"HISTORICAL" in transcript and b"fixture/active-fork" in transcript:
                os.write(master, b"\t")
                navigated = True
            if navigated and not sent and b"Changes" in transcript and b"UNKNOWN" in transcript:
                os.write(master, b"q")
                sent = True
            if process.poll() is not None and b"\x1b[?1049l" in transcript:
                break
        assert navigated and sent and process.poll() == 2, (process.poll(), bytes(transcript[-1000:]))
        assert b"\x1b[?1049h" in transcript and b"\x1b[?1049l" in transcript
        assert termios.tcgetattr(slave) == original, "terminal settings were not restored"
        (out / f"terminal-{name}.ansi").write_bytes(transcript)
    finally:
        if process is not None and process.poll() is None:
            process.kill()
            process.wait(timeout=5)
        os.close(master)
        os.close(slave)


def ledger_fixture_directory(path, broad=False):
    """Explicit fresh synthetic ACL, never modify an existing user directory."""
    if os.name != "nt":
        path.mkdir(mode=0o755 if broad else 0o700)
        path.chmod(0o755 if broad else 0o700)
        return
    env = {**os.environ, "REPOTIDY_LEDGER_FIXTURE": str(path)}
    shell = shutil.which("pwsh") or shutil.which("powershell.exe") or "pwsh"
    args = [shell, "-NoProfile", "-NonInteractive", "-File",
            str(ROOT / "ci/windows-ledger-fixture.ps1")]
    if broad:
        args.append("-Broad")
    subprocess.run(args, env=env, check=True, timeout=30)


def repeat_release_workflow(run, root, out, name):
    """Automated offline task comparison, not human timing or packaging speed."""
    import time

    now = int(time.time())
    db = root / "repeat-workflow.db"
    scope = ["--db", db, "--actor", "1", "--selection", "2"]
    record = ["release", "record", *scope, "--stdin", "--json"]
    queue_args = ["release", "queue", *scope, "--json"]
    report = {
        "scope": "synthetic two-product, two-release, three-channel checklist; no network, no human time, no packaging comparison",
        "phases": [],
    }
    expected = {}
    for index, version in enumerate(("1.0.0", "1.1.0")):
        start = time.perf_counter()
        inputs = []
        for product_id in (41, 42):
            product = {"host": "github.com", "provider_id": product_id}
            package = f"Fixture.Product{product_id}"
            for channel in ("win_get", "scoop", "manual"):
                old = {"arch": "x64", "sha256": "a" * 64}
                artifact = {"arch": "x64", "sha256": ("a" if index == 0 else "b") * 64}
                submission = "none_confirmed"
                if index == 1 and channel == "win_get":
                    submission = {"present": {"version": version, "artifact": artifact, "state": "open"}}
                # Independent fixed checklist: first release installed; second
                # WinGet has an existing PR, Scoop waits, manual needs update.
                if index == 0:
                    decision = ("verified", "none", "installation", "none", now - 2)
                elif channel == "win_get":
                    decision = ("awaiting_maintainer", "unknown", "submission", "inspect_existing_submission", now - 5)
                elif channel == "scoop":
                    decision = ("awaiting_automation", "automation", "automation_window", "wait_for_automation", now - 5)
                else:
                    decision = ("drift", "contributor", "publication_and_submission", "prepare_manual_update", now - 5)
                expected[(product_id, channel, version)] = decision
                inputs.append({
                    "schema_version": 1, "observed_now": now, "max_age": 1200,
                    "mapping": {"product": product, "channel": channel, "package": package,
                                "arch": "x64", "stable_only": True, "automatic": channel == "scoop"},
                    "release": {"product": product, "version": version, "prerelease": False, "artifact": artifact},
                    "observation": {
                        "channel": channel, "package": package, "observed_at": now - 5,
                        "publication": {"published": {"version": "1.0.0", "artifact": old}},
                        "submission": submission,
                        "install": {"version": "1.0.0", "artifact": old, "observed_at": now - 2, "succeeded": True},
                        "auto_wait_until": now + 600 if channel == "scoop" else None,
                        "manual_exception": False,
                    },
                })
        checklist_seconds = time.perf_counter() - start
        start = time.perf_counter()
        for i, row in enumerate(inputs):
            run(f"repeat_workflow_{index}_record_{i}", record, 2, json.dumps(row))
        record_seconds = time.perf_counter() - start
        start = time.perf_counter()
        queue = json.loads(run(f"repeat_workflow_{index}_queue", queue_args, 2))
        queue_seconds = time.perf_counter() - start
        assert queue["submission_authorized"] is False and queue["live_authority"] is False
        fields = ("state", "actor", "source", "next_action", "observed_at")
        actual = {
            (row["product"]["provider_id"], row["channel"], row["version"]):
                tuple(row["decision"][field] for field in fields)
            for row in queue["rows"]
        }
        assert len(queue["rows"]) == len(expected)
        assert actual == expected, (actual, expected)
        # Retry exactly the same release observations. No duplicate history.
        start = time.perf_counter()
        for i, row in enumerate(inputs):
            run(f"repeat_workflow_{index}_retry_{i}", record, 2, json.dumps(row))
        retry_seconds = time.perf_counter() - start
        conn = sqlite3.connect(db)
        try:
            count = conn.execute("SELECT count(*) FROM release_observation").fetchone()[0]
        finally:
            conn.close()
        assert count == len(expected)
        # An interrupted or conflicting re-import must not overwrite history.
        conflict = json.loads(json.dumps(inputs[0]))
        conflict["observation"]["manual_exception"] = True
        start = time.perf_counter()
        run(f"repeat_workflow_{index}_conflicting_retry", record, 5, json.dumps(conflict))
        conflict_seconds = time.perf_counter() - start
        start = time.perf_counter()
        run(f"repeat_workflow_{index}_corrected_retry", record, 2, json.dumps(inputs[0]))
        corrected_retry_seconds = time.perf_counter() - start
        after = json.loads(run(f"repeat_workflow_{index}_reconciled_queue", queue_args, 2))
        assert len(after["rows"]) == len(expected)
        assert {(row["product"]["provider_id"], row["channel"], row["version"]):
                tuple(row["decision"][field] for field in fields)
                for row in after["rows"]} == expected
        assert after["submission_authorized"] is False and after["live_authority"] is False
        report["phases"].append({
            "conflicting_retry_refused": True, "conflict_seconds": conflict_seconds,
            "corrected_retry_seconds": corrected_retry_seconds,
            "retained_history_after_conflict": len(after["rows"]),
            "version": version, "explicit_checklist_assignments": len(inputs),
            "checklist_construction_seconds": checklist_seconds,
            "repotidy_record_processes": len(inputs), "repotidy_record_seconds": record_seconds,
            "repotidy_queue_seconds": queue_seconds, "repotidy_retry_seconds": retry_seconds,
            "retry_rows_added": 0, "retained_rows": count, "decision_errors": 0,
        })
    (out / f"repeat-workflow-{name}.json").write_text(json.dumps(report, indent=2))
    print("RT_REPEAT_WORKFLOW " + json.dumps(report))


def installed_cli(binary, name, out):
    """Run actual installed executable; no live credentials or API traffic."""
    binary = Path(binary).resolve()
    rows = []
    with tempfile.TemporaryDirectory(prefix="repotidy-installed-e2e-") as tmp:
        root = Path(tmp)
        secret = "SYNTHETIC_CI_SECRET_NOT_A_REAL_TOKEN"
        def run(label, args, expected, stdin=""):
            p = subprocess.run([str(binary), *map(str,args)], cwd=root,
                               input=stdin, capture_output=True, encoding="utf-8", errors="strict", timeout=30)
            rows.append({"case": label, "exit": p.returncode, "expected": expected})
            assert p.returncode == expected, (label, p.returncode, p.stderr)
            assert secret not in p.stdout + p.stderr
            return p.stdout
        assert run("version", ["--version"], 0).startswith("repotidy ")
        assert "read-only" in run("help", ["--help"], 0)
        assert json.loads(run("doctor", ["doctor", "--json"], 2))["remote_mutation"] is False
        assert json.loads(run("demo", ["demo", "--json"], 2))["review_eligible"] is False
        db = root / "snapshot.db"
        conn = sqlite3.connect(db)
        conn.executescript("""
                    CREATE TABLE snapshot (
                        host TEXT NOT NULL, actor TEXT NOT NULL, selection TEXT NOT NULL,
                        observed_at INTEGER NOT NULL, payload TEXT NOT NULL,
                        PRIMARY KEY(host, actor, selection, observed_at)
                    );
                    PRAGMA application_id=1381255507;
                    PRAGMA user_version=1;
                """)
        payload = {"scope":{"actor":{"host":"github.com","provider_id":1},"selection":2},
                   "observed_at":123,"pages":1,"failure":None,
                   "repositories":[{"id":{"host":"github.com","provider_id":4},
                                    "path":"fixture/historical-repo","fork":False,"archived":False}]}
        conn.execute("INSERT INTO snapshot VALUES (?,?,?,?,?)", ("github.com","1","2",123,json.dumps(payload)))
        previous = json.loads(json.dumps(payload))
        previous["observed_at"] = 100
        previous["repositories"][0]["path"] = "fixture/old-name"
        conn.execute("INSERT INTO snapshot VALUES (?,?,?,?,?)", ("github.com","1","2",100,json.dumps(previous)))
        conn.commit()
        conn.close()
        before = hashlib.sha256(db.read_bytes()).hexdigest()
        history = json.loads(run("history", ["history","--db",db,"--actor","1","--selection","2","--json"],2))
        assert history["live_authority"] is False and history["repositories"][0]["path"] == "fixture/historical-repo"
        assert run("wrong_scope_history", ["history","--db",db,"--actor","9","--selection","2","--json"],2) == ""
        changes = json.loads(run("history_changes", ["history","--db",db,"--actor","1","--selection","2","--changes","--json"],2))
        assert changes["changed_count"] == 1 and changes["absence_proven"] is False
        assert changes["changed"][0]["before"]["path"] == "fixture/old-name"
        assert changes["changed"][0]["after"]["path"] == "fixture/historical-repo"
        assert run("wrong_scope_changes", ["history","--db",db,"--actor","9","--selection","2","--changes","--json"],2) == ""
        groups = json.loads(run("groups",["groups","--db",db,"--actor","1","--selection","2","--json"],2))
        assert groups["groups"][0]["owner_label"] == "fixture"
        assert groups["transfer_authorized"] is False
        messages = [
            {"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-11-25"}},
            {"jsonrpc":"2.0","method":"notifications/initialized"},
            {"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"inventory_summary"}},
            {"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"delete_repo"}},
            {"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"inventory_page","arguments":{"offset":0,"limit":1}}},
            {"jsonrpc":"2.0","id":5,"method":"tools/call","params":{"name":"inventory_page","arguments":{"offset":0,"limit":1,"db":"forbidden"}}},
        ]
        messages.append({"jsonrpc":"2.0","id":6,"method":"tools/call","params":{"name":"inventory_changes"}})
        messages.append({"jsonrpc":"2.0","id":7,"method":"tools/call","params":{"name":"inventory_changes","scope":9}})
        responses = [json.loads(line) for line in run("mcp",["mcp","--db",db,"--actor","1","--selection","2"],2,"".join(json.dumps(m)+"\n" for m in messages)).splitlines()]
        assert responses[1]["result"]["structuredContent"] == groups
        assert responses[2]["error"]["code"] == -32602
        page = responses[3]["result"]["structuredContent"]
        assert page["repositories"] == history["repositories"]
        assert page["live_authority"] is False and page["next_offset"] is None
        assert responses[4]["error"]["code"] == -32602
        assert responses[5]["result"]["structuredContent"] == changes
        assert responses[6]["error"]["code"] == -32602
        cli_page = json.loads(run("inventory_page",[
            "inventory-page","--db",db,"--actor","1","--selection","2","0","1","--json"],2))
        assert cli_page == page
        forks_offline = json.loads(run("forks_offline",[
            "forks","--db",db,"--actor","1","--selection","2","--json"],2))
        assert forks_offline["total_forks"] == 0 and forks_offline["retention_authorized"] is False
        run("forks_invalid_limit",[
            "forks","--db",db,"--actor","1","--selection","2","--offset","0","--limit","0","--json"],4)
        run("pulls_invalid_limit",[
            "pulls","--open","--limit","0","--token-stdin","--json"],4,secret)
        run("inventory_page_invalid_limit",[
            "inventory-page","--db",root/"missing-page.db","--actor","1","--selection","2","0","101","--json"],4)
        assert not (root/"missing-page.db").exists()
        modern_meta = {"io.modelcontextprotocol/protocolVersion":"2026-07-28",
                       "io.modelcontextprotocol/clientCapabilities":{}}
        modern_messages = [
            {"jsonrpc":"2.0","id":1,"method":"server/discover","params":{"_meta":modern_meta}},
            {"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"_meta":modern_meta,"name":"inventory_summary"}},
            {"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"_meta":modern_meta,"name":"inventory_page","arguments":{"offset":0,"limit":1}}},
        ]
        modern_messages.append({"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"_meta":modern_meta,"name":"inventory_changes"}})
        modern = [json.loads(line) for line in run("mcp_modern",["mcp","--db",db,"--actor","1","--selection","2"],2,"".join(json.dumps(m)+"\n" for m in modern_messages)).splitlines()]
        assert modern[0]["result"]["supportedVersions"][0] == "2026-07-28"
        assert modern[1]["result"]["structuredContent"] == groups
        assert modern[2]["result"]["structuredContent"] == page
        assert modern[3]["result"]["structuredContent"] == changes
        change_screen = run("tui_changes_parity",[
            "tui","--db",db,"--actor","1","--selection","2","--view","changes","--render","100","18"],2)
        assert f"Changed: {changes['changed_count']}" in change_screen
        assert f"Not observed: {changes['not_observed_count']}" in change_screen
        screen = run("tui_render",["tui","--db",db,"--actor","1","--selection","2","--render","100","18"],2)
        assert "fixture/historical-repo" in screen and "NOT LIVE AUTHORITY" in screen
        (out / f"terminal-{name}.txt").write_text(screen, encoding="utf-8")
        assert "Resize" in run("tui_small",["tui","--demo","--render","10","4"],2)
        theme_file = root / "terminal-theme.txt"
        theme_args = ["tui","--demo","--theme-file",theme_file.resolve(),"--render","100","18"]
        for theme, label in (("dark", "dark"), ("light", "lite"), ("auto", "auto")):
            theme_file.write_bytes((theme + "\n").encode())
            original = theme_file.read_bytes()
            for restart in range(2):
                themed = run(f"tui_theme_{theme}_{restart}",theme_args,2)
                assert f"theme: {label}" in themed and "NOT LIVE AUTHORITY" in themed
                assert theme_file.read_bytes() == original
        for i, invalid in enumerate((b"unknown", b"dark" * 10, b"\xff")):
            theme_file.write_bytes(invalid)
            run(f"tui_theme_invalid_{i}",theme_args,4)
            assert theme_file.read_bytes() == invalid
        run("tui_theme_relative_refused",["tui","--demo","--theme-file",
            "terminal-theme.txt","--render","100","18"],4)
        run("tui_noninteractive_refusal",["tui","--demo"],4)
        run("tui_demo_focus_refusal",["tui","--demo","--live-refresh-on-focus","--render","100","18"],4)
        absent = root / "never-created-refresh.db"
        for option in ("--live-refresh", "--live-refresh-on-focus"):
            run("tui_live_ci_refusal_" + option[2:],[
                "tui","--db",absent,"--actor","1","--selection","2",
                option,"--render","100","18"],3)
        assert not absent.exists()
        attention_file = root / "historical-attention.json"
        attention = {"schema_version":1,"scope":payload["scope"],"completeness":"partial",
                     "search_filter":"open_authored","remote_mutation":False,"absence_proven":False,
                     "rows":[{"pull":{"upstream_path":"fixture/repo","upstream":{"host":"github.com","provider_id":42},
                                      "author":payload["scope"]["actor"],"number":7,"provider_pr_id":71,
                                      "head_sha":"a"*40,"observed_at":10},
                              "actor":"contributor","action":"review_requested","merge_authorized":False,
                              "action_source":"review","action_observed_at_unix":11}]}
        waiting = json.loads(json.dumps(attention["rows"][0]))
        waiting["pull"].update({"number":8,"provider_pr_id":72})
        waiting.update({"actor":"unknown","action":"observed_head_deployment_waiting",
                        "action_source":"check","action_observed_at_unix":12})
        attention["rows"].append(waiting)
        # Provider/user content is inert. Valid historical rows intentionally
        # discard arbitrary titles, refs, body and unknown fields.
        hostile_title = "fixture-title-\x1b]52;c;SYNTHETIC_CLIPBOARD\x07\u202e"
        hostile_ref = "fixture-branch-$(echo_SYNTHETIC_NOT_A_COMMAND)"
        attention["rows"][0]["pull"]["title"] = hostile_title
        attention["rows"][0]["pull"]["stack_binding"] = {
            "base_ref": "main", "base_sha": "b"*40, "head_ref": hostile_ref}
        attention_file.write_text(json.dumps(attention))
        attention_args = ["tui","--db",db,"--actor","1","--selection","2","--attention",attention_file,
                          "--view","attention","--render","100","18"]
        screen = run("tui_attention_import",attention_args,2)
        assert "UNVERIFIED IMPORT" in screen and "current actor UNKNOWN" in screen
        assert "Historical contributor | review_requested" in screen
        assert "fixture/repo #7" in screen
        assert "review @11" in screen
        assert "observed_head_deployment_waiting" in screen
        assert "\x1b" not in screen and "\u202e" not in screen
        assert "fixture-title-" not in screen and "fixture-branch-" not in screen
        attention_db = root / "attention.db"
        record_attention = ["attention","record","--db",attention_db,"--actor","1","--selection","2","--revision","1","--stdin","--json"]
        persisted = json.loads(run("attention_record",record_attention,2,json.dumps(attention)))
        expected_attention = {
            "schema_version": 1, "scope": payload["scope"],
            "completeness": "historical", "provenance": "unverified_import",
            "rows": [{"path": "fixture/repo", "upstream": {"host": "github.com", "provider_id": 42},
                      "number": 7, "provider_pr_id": 71, "head": "a"*40,
                      "observed_at_unix": 10, "historical_actor": "contributor",
                      "historical_action": "review_requested", "current_actor": "unknown",
                      "historical_action_source": "review", "historical_action_observed_at_unix": 11,
                      "merge_authorized": False},
                     {"path": "fixture/repo", "upstream": {"host": "github.com", "provider_id": 42},
                      "number": 8, "provider_pr_id": 72, "head": "a"*40,
                      "observed_at_unix": 10, "historical_actor": "unknown",
                      "historical_action": "observed_head_deployment_waiting", "current_actor": "unknown",
                      "historical_action_source": "check", "historical_action_observed_at_unix": 12,
                      "merge_authorized": False}],
            "observed_count": 2, "live_authority": False, "absence_proven": False,
            "remote_mutation": False,
        }
        assert persisted == expected_attention
        run("attention_record_retry",record_attention,2,json.dumps(attention))
        attention_before = hashlib.sha256(attention_db.read_bytes()).hexdigest()
        invalid_attention = json.loads(json.dumps(attention))
        invalid_attention["rows"][0]["pull"]["upstream_path"] = "fixture/\x1b[2J"
        attention_file.write_text(json.dumps(invalid_attention))
        run("tui_hostile_attention_path_refused", attention_args, 4)
        next_revision = record_attention.copy()
        next_revision[next_revision.index("--revision")+1] = "2"
        rejected = run("attention_hostile_path_refused", next_revision, 4, json.dumps(invalid_attention))
        assert rejected == ""
        for label, field, value in (
            ("source", "action_source", hostile_ref),
            ("time", "action_observed_at_unix", 9),
            ("actor", "actor", "maintainer"),
        ):
            invalid_provenance = json.loads(json.dumps(attention))
            invalid_provenance["rows"][1][field] = value
            assert run("attention_invalid_provenance_" + label, next_revision, 4,
                       json.dumps(invalid_provenance)) == ""
        for label, fields in (
            ("missing_source", ("action_source",)),
            ("missing_time", ("action_observed_at_unix",)),
            ("missing_pair", ("action_source", "action_observed_at_unix")),
        ):
            invalid_provenance = json.loads(json.dumps(attention))
            for field in fields:
                del invalid_provenance["rows"][1][field]
            assert run("attention_invalid_provenance_" + label, next_revision, 4,
                       json.dumps(invalid_provenance)) == ""
            attention_file.write_text(json.dumps(invalid_provenance))
            run("tui_attention_invalid_provenance_" + label, attention_args, 4)
        for label, field, value in (
            ("duplicate_location", ("number",), 7),
            ("conflicting_repo_path", ("upstream_path",), "fixture/renamed"),
            ("conflicting_repo_id", ("upstream", "provider_id"), 43),
        ):
            invalid_identity = json.loads(json.dumps(attention))
            pull = invalid_identity["rows"][1]["pull"]
            if len(field) == 1:
                pull[field[0]] = value
            else:
                pull[field[0]][field[1]] = value
            assert run("attention_invalid_identity_" + label, next_revision, 4,
                       json.dumps(invalid_identity)) == ""
            attention_file.write_text(json.dumps(invalid_identity))
            run("tui_attention_invalid_identity_" + label, attention_args, 4)
        invalid_legacy = json.loads(json.dumps(attention))
        legacy_row = invalid_legacy["rows"][0]
        del legacy_row["action_source"]
        del legacy_row["action_observed_at_unix"]
        legacy_row["actor"] = "maintainer"
        assert run("attention_invalid_legacy_actor", next_revision, 4,
                   json.dumps(invalid_legacy)) == ""
        attention_file.write_text(json.dumps(invalid_legacy))
        run("tui_attention_invalid_legacy_actor", attention_args, 4)
        assert hashlib.sha256(attention_db.read_bytes()).hexdigest() == attention_before
        attention_file.write_text(json.dumps(attention))
        stored = json.loads(run("attention_history",["attention","history","--db",attention_db,"--actor","1","--selection","2","--json"],2))
        assert stored == persisted
        assert "fixture-title-" not in json.dumps(stored) and "fixture-branch-" not in json.dumps(stored)
        assert run("attention_history_other_scope",["attention","history","--db",attention_db,"--actor","1","--selection","3","--json"],2) == ""
        screen = run("tui_attention_db",["tui","--db",db,"--actor","1","--selection","2","--attention-db",attention_db,"--view","attention","--render","100","18"],2)
        assert "UNVERIFIED IMPORT" in screen
        attention["scope"]["selection"] = 3
        attention_file.write_text(json.dumps(attention))
        run("tui_attention_wrong_scope",attention_args,4)
        journal_snapshot = "08"*32
        journal_args = ["backup","journal",journal_snapshot,root,"--json"]
        assert json.loads(run("journal_missing",journal_args,2))["journal_state"] == "no_markers_observed"
        journal = root / ("repotidy-capture-"+journal_snapshot)
        journal.mkdir()
        for phase in ("staged","captured","verified"):
            (journal/phase).write_bytes(b"repotidy-capture-journal-v1\n")
        result = json.loads(run("journal_verified_marker",journal_args,2))
        assert result["journal_state"] == "verified_marker_observed" and result["retention_authorized"] is False
        screen = run("tui_journal",["tui","--db",db,"--actor","1","--selection","2","--journal",journal_snapshot,root,"--view","backup","--render","100","18"],2)
        assert "UNAUTHENTICATED JOURNAL" in screen and "restore UNKNOWN" in screen
        journal_request = {"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"_meta":modern_meta,"name":"backup_journal"}}
        journal_mcp = ["mcp","--db",db,"--actor","1","--selection","2"]
        pinned_journal = json.loads(run("mcp_journal",journal_mcp+["--journal",journal_snapshot,root],2,json.dumps(journal_request)+"\n"))["result"]["structuredContent"]
        assert pinned_journal["journal"] == result
        assert pinned_journal["journal_scope_authenticated"] is False
        assert pinned_journal["restore_rehearsed"] is False and pinned_journal["retry_authorized"] is False
        unknown_journal = json.loads(run("mcp_journal_unselected",journal_mcp,2,json.dumps(journal_request)+"\n"))["result"]["structuredContent"]
        assert unknown_journal["completeness"] == "unknown" and unknown_journal["journal"] is None
        journal_request["params"]["arguments"] = {"scratch":"forbidden"}
        denied_journal = json.loads(run("mcp_journal_override",journal_mcp+["--journal",journal_snapshot,root],2,json.dumps(journal_request)+"\n"))
        assert denied_journal["error"]["code"] == -32602
        run("mcp_journal_invalid",journal_mcp+["--journal","00"*32,root],4)
        if os.name == "posix":
            terminal_pty_smoke(binary, root, out, name)
            rows.append({"case":"tui_pty_lifecycle","exit":2,"expected":2})
        assert hashlib.sha256(db.read_bytes()).hexdigest() == before
        report = root / "historical.html"
        report_args = ["report","--db",db,"--actor","1","--selection","2","--output",report]
        run("historical_report",report_args,2)
        original = report.read_bytes()
        assert b"Not live authority" in original
        run("report_no_clobber",report_args,5)
        assert original == report.read_bytes()
        run("demo_report",["report","--demo","--output",root/"demo.html"],2)
        run("wrong_scope_report",["report","--db",db,"--actor","9","--selection","2","--output",root/"wrong.html"],2)
        assert not (root/"wrong.html").exists()
        assert hashlib.sha256(db.read_bytes()).hexdigest() == before
        ledger = root / "knowledge-fixture.db"
        conn = sqlite3.connect(ledger)
        conn.executescript("                    CREATE TABLE upstream(host TEXT NOT NULL, id TEXT NOT NULL, path TEXT NOT NULL, PRIMARY KEY(host,id));\n                    CREATE TABLE alias(host TEXT NOT NULL, upstream_id TEXT NOT NULL, path TEXT NOT NULL,\n                        PRIMARY KEY(host,upstream_id,path), FOREIGN KEY(host,upstream_id) REFERENCES upstream(host,id));\n                    CREATE TABLE workspace(host TEXT NOT NULL, id TEXT NOT NULL, upstream_host TEXT NOT NULL,\n                        upstream_id TEXT NOT NULL, retired INTEGER NOT NULL DEFAULT 0 CHECK(retired IN (0,1)),\n                        PRIMARY KEY(host,id), FOREIGN KEY(upstream_host,upstream_id) REFERENCES upstream(host,id));\n                    CREATE TABLE recipe(host TEXT NOT NULL, upstream_id TEXT NOT NULL, name TEXT NOT NULL,\n                        revision INTEGER NOT NULL CHECK(revision>0), body TEXT NOT NULL,\n                        PRIMARY KEY(host,upstream_id,name,revision), FOREIGN KEY(host,upstream_id) REFERENCES upstream(host,id));\n\n                    CREATE TABLE contribution(host TEXT NOT NULL, upstream_id TEXT NOT NULL, pr TEXT NOT NULL,\n                        project TEXT NOT NULL, workspace_host TEXT, workspace_id TEXT,\n                        PRIMARY KEY(host,upstream_id,pr),\n                        FOREIGN KEY(host,upstream_id) REFERENCES upstream(host,id),\n                        FOREIGN KEY(workspace_host,workspace_id) REFERENCES workspace(host,id),\n                        CHECK((workspace_host IS NULL) = (workspace_id IS NULL)));\n                    CREATE TABLE contribution_event(host TEXT NOT NULL, upstream_id TEXT NOT NULL, pr TEXT NOT NULL,\n                        event_id TEXT NOT NULL, kind TEXT NOT NULL, head TEXT, observed_at INTEGER NOT NULL,\n                        PRIMARY KEY(host,upstream_id,pr,event_id),\n                        FOREIGN KEY(host,upstream_id,pr) REFERENCES contribution(host,upstream_id,pr));\n                    PRAGMA application_id=1381256276;\n                    PRAGMA user_version=2;\n")
        conn.execute("INSERT INTO upstream VALUES (?,?,?)", ("github.com","42","fixture/upstream"))
        conn.execute("INSERT INTO alias VALUES (?,?,?)", ("github.com","42","fixture/upstream"))
        conn.execute("INSERT INTO recipe VALUES (?,?,?,?,?)", ("github.com","42","private",1,"fixture-private-recipe-body"))
        conn.commit()
        conn.close()
        if os.name == "posix":
            ledger.chmod(0o600)
        ledger_before = hashlib.sha256(ledger.read_bytes()).hexdigest()
        knowledge = json.loads(run("knowledge_index",["knowledge","list","--db",ledger,"--json"],2))
        assert knowledge == {
            "schema_version": 1, "scope": "selected_local_ledger",
            "completeness": "historical", "truncated": False,
            "upstreams": [{"id": {"host": "github.com", "provider_id": 42},
                           "path": "fixture/upstream"}],
            "live_authority": False, "remote_mutation": False,
        }
        recipe_args = ["knowledge", "show", "--db", ledger, "github.com", "42", "private", "1", "--json"]
        expected_recipe = {
            "schema_version": 1, "scope": "selected_local_ledger",
            "completeness": "historical", "upstream": {"host": "github.com", "provider_id": 42},
            "name": "private", "revision": 1, "body": "fixture-private-recipe-body",
            "live_authority": False, "remote_mutation": False,
        }
        assert json.loads(run("knowledge_recipe_golden", recipe_args, 2)) == expected_recipe
        recipe_args[-2] = "2"
        expected_recipe["revision"] = 2
        expected_recipe["body"] = None
        assert json.loads(run("knowledge_missing_revision_golden", recipe_args, 2)) == expected_recipe
        knowledge_request = {"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"_meta":modern_meta,"name":"knowledge_index"}}
        knowledge_mcp = ["mcp","--db",db,"--actor","1","--selection","2"]
        knowledge_result = json.loads(run("mcp_knowledge",knowledge_mcp+["--ledger",ledger],2,json.dumps(knowledge_request)+"\n"))["result"]["structuredContent"]
        assert knowledge_result["ledger"] == knowledge
        assert knowledge_result["ledger_scope_authenticated"] is False
        assert "fixture-private-recipe-body" not in json.dumps(knowledge_result)
        knowledge_screen = run("tui_knowledge",["tui","--db",db,"--actor","1","--selection","2","--ledger",ledger,"--view","knowledge","--render","100","18"],2)
        assert "fixture/upstream" in knowledge_screen
        assert "fixture-private-recipe-body" not in knowledge_screen
        assert hashlib.sha256(ledger.read_bytes()).hexdigest() == ledger_before
        private = root / "private-ledger-exchange"
        ledger_fixture_directory(private)
        broad = root / "broad-ledger-exchange"
        ledger_fixture_directory(broad, broad=True)
        refused = broad / "never-exported.json"
        run("ledger_export_broad_root_refused",
            ["knowledge","export-ledger","--db",ledger,"--output",refused,"--include-private"],5)
        assert not refused.exists()
        portable = private / "portable.json"
        export_args = ["knowledge","export-ledger","--db",ledger,"--output",portable]
        run("ledger_export_requires_private_opt_in",export_args,4)
        assert not portable.exists()
        assert "fixture-private-recipe-body" not in run("ledger_export_private",export_args+["--include-private"],0)
        original_portable = portable.read_bytes()
        assert json.loads(original_portable) == {
            "schema_version": 1,
            "upstreams": [["github.com", "42", "fixture/upstream"]],
            "aliases": [["github.com", "42", "fixture/upstream"]],
            "workspaces": [],
            "recipes": [["github.com", "42", "private", 1, "fixture-private-recipe-body"]],
            "contributions": [], "events": [],
        }
        run("ledger_export_no_overwrite",export_args+["--include-private"],5)
        assert portable.read_bytes() == original_portable
        restored = private / "restored.db"
        restore_args = ["knowledge","restore-ledger","--db",restored,"--stdin","--include-private"]
        run("ledger_restore_bad_json",restore_args,4,"{}")
        assert not restored.exists()
        # Valid schema, invalid domain rows and size limits must fail before
        # creating a destination or exposing any private body on stdout.
        portable_text = original_portable.decode("utf-8")
        def refused_ledger(label, payload):
            target = private / (label + ".db")
            stdout = run(label, ["knowledge","restore-ledger","--db",target,
                                "--stdin","--include-private"],4,payload)
            assert "fixture-private-recipe-body" not in stdout
            assert not target.exists()
            assert not any(Path(str(target) + suffix).exists()
                           for suffix in ("-wal", "-shm", "-journal"))
        tampered = json.loads(portable_text)
        tampered["upstreams"][0][2] = "../outside"
        refused_ledger("ledger_restore_invalid_repo_path", json.dumps(tampered))
        tampered = json.loads(portable_text)
        tampered["recipes"][0][4] = "x" * 65537
        refused_ledger("ledger_restore_oversized_recipe", json.dumps(tampered))
        tampered = json.loads(portable_text)
        tampered["token"] = "fixture-not-a-real-token"
        refused_ledger("ledger_restore_unknown_field", json.dumps(tampered))
        refused_ledger("ledger_restore_oversized_input",
                       portable_text + " " * (16 * 1024 * 1024))
        run("ledger_restore_relative_refused",
            ["knowledge","restore-ledger","--db","relative-restore.db",
             "--stdin","--include-private"],4,portable_text)
        assert not (root / "relative-restore.db").exists()
        broad_restore = broad / "never-restored.db"
        run("ledger_restore_broad_root_refused",
            ["knowledge","restore-ledger","--db",broad_restore,
             "--stdin","--include-private"],5,portable_text)
        assert not broad_restore.exists()
        sidecar_target = private / "sidecar-blocked.db"
        sidecar = Path(str(sidecar_target) + "-wal")
        sidecar.write_bytes(b"synthetic existing sidecar")
        run("ledger_restore_sidecar_refused",
            ["knowledge","restore-ledger","--db",sidecar_target,
             "--stdin","--include-private"],5,portable_text)
        assert not sidecar_target.exists()
        assert sidecar.read_bytes() == b"synthetic existing sidecar"
        assert hashlib.sha256(ledger.read_bytes()).hexdigest() == ledger_before
        run("ledger_restore_new",restore_args,0,portable_text)
        run("ledger_restore_no_overwrite",restore_args,5,original_portable.decode("utf-8"))
        second = private / "restored.json"
        run("ledger_reexport",["knowledge","export-ledger","--db",restored,"--output",second,"--include-private"],0)
        assert second.read_bytes() == original_portable
        assert hashlib.sha256(ledger.read_bytes()).hexdigest() == ledger_before
        run("mcp_knowledge_missing",knowledge_mcp+["--ledger",root/"missing-ledger.db"],5)
        assert not (root/"missing-ledger.db").exists()
        run("missing_ledger", ["knowledge","list","--db",root/"missing-ledger.db","--json"],5)
        assert not (root/"missing-ledger.db").exists()
        clone = root/"marker"
        (clone/".git").mkdir(parents=True)
        markers = json.loads(run("discover", ["discover",clone.resolve(),"3","50","--json"],2))
        assert markers["identity_verified"] is False and markers["retention_authorized"] is False
        assert len(markers["candidates"]) == 1
        # RT-U21: an explicit non-repository root must not be mistaken for
        # an invalid root or authenticated repository, or inherit cwd state.
        ordinary = root / "ordinary-directory"
        ordinary.mkdir()
        note = ordinary / "README.txt"
        note.write_bytes(b"not a repository")
        before = note.read_bytes()
        outside = json.loads(run("discover_outside_repo",
                                 ["discover",ordinary.resolve(),"3","50","--json"],2))
        assert outside["candidates"] == [] and outside["warnings"] == []
        assert outside["marker_traversal_complete"] is True
        assert outside["identity_verified"] is False
        assert outside["retention_authorized"] is False
        assert outside["remote_mutation"] is False
        missing_root = root / "missing-discovery-root"
        missing = json.loads(run("discover_missing_root",
                                 ["discover",missing_root,"3","50","--json"],2))
        assert missing["candidates"] == [] and "RootInvalid" in missing["warnings"]
        assert missing["marker_traversal_complete"] is False
        assert missing["identity_verified"] is False
        assert missing["retention_authorized"] is False
        assert missing["remote_mutation"] is False
        run("discover_relative_root",["discover","ordinary-directory","3","50","--json"],4)
        assert not missing_root.exists()
        assert list(ordinary.iterdir()) == [note] and note.read_bytes() == before
        releases = json.loads(run("repeat_release", ["release","demo","--json"],2))
        assert len(releases["rows"]) == 4 and releases["installation_verified"] is False
        assert [row["decision"]["state"] for row in releases["rows"]] == ["verified","awaiting_maintainer"]*2
        run("malformed_release", ["release","status","--stdin","--json"],4,"not json")
        repeat_release_workflow(run, root, out, name)
        run("invalid_recipe", ["knowledge","import","--db",root/"missing-ledger.db","--stdin"],4,"{}")
        assert not (root/"missing-ledger.db").exists()
        run("missing_backup", ["backup","verify-ledger",root/"missing-ledger.db","1","a"*64,"--json"],5)
        status = json.loads(run("local_status",["local","status","--stdin","--json"],2,"? fixture-private\x00! ignored\x00"))
        assert status["status"]["untracked"] == 1 and status["status"]["ignored"] == 1
        assert status["retention_authorized"] is False
        run("truncated_status",["local","status","--stdin","--json"],4,"? truncated")
        worktrees = json.loads(run("local_worktrees",["local","worktrees","--stdin","--json"],2,"worktree /fixture\x00HEAD "+"a"*40+"\x00detached\x00locked\x00\x00"))
        assert worktrees["detached"] == 1 and worktrees["locked"] == 1
        assert worktrees["retention_authorized"] is False
        run("untrusted_bundle",["backup","rehearse-bundle","git","capture","scratch","--json"],4)
        release_db = root / "release-history.db"
        release_input = {"schema_version":1,"observed_now":100,"max_age":20,
                         "mapping":{"product":{"host":"github.com","provider_id":42},"channel":"win_get","package":"Fixture.Package","arch":"x64","stable_only":True,"automatic":False},
                         "release":{"product":{"host":"github.com","provider_id":42},"version":"1.0","prerelease":False,"artifact":{"arch":"x64","sha256":"a"*64}},
                         "observation":{"channel":"win_get","package":"Fixture.Package","observed_at":95,"publication":"absent","submission":"none_confirmed","install":None,"auto_wait_until":None,"manual_exception":False}}
        record_args = ["release","record","--db",release_db,"--actor","1","--selection","2","--stdin","--json"]
        run("release_record",record_args,2,json.dumps(release_input))
        run("release_record_retry",record_args,2,json.dumps(release_input))
        queue = json.loads(run("release_queue",["release","queue","--db",release_db,"--actor","1","--selection","2","--json"],2))
        assert len(queue["rows"]) == 1 and queue["rows"][0]["decision"]["state"] == "unknown"
        assert queue["submission_authorized"] is False
        # Corrupt independent copies of a real recorded database. Refuse
        # malformed payloads and disagreement with persisted identity columns.
        original_release_db = release_db.read_bytes()
        corruptions = (
            ("invalid_json", "payload", "{bad"),
            ("oversize_payload", "payload", "x" * 100000),
            ("wrong_product", "product", "43"),
            ("wrong_package", "package", "Other.Package"),
            ("wrong_version", "version", "9.0"),
            ("wrong_arch", "architecture", '"arm64"'),
            ("wrong_time", "as_of", 101),
            ("binary_payload", "payload", sqlite3.Binary(b"\xff\x00")),
        )
        for label, column, value in corruptions:
            corrupt_db = root / f"release-corrupt-{label}.db"
            corrupt_db.write_bytes(original_release_db)
            conn = sqlite3.connect(corrupt_db)
            try:
                # Column names are fixed fixture literals, never user input.
                conn.execute(f"UPDATE release_observation SET {column}=?", (value,))
                conn.commit()
            finally:
                conn.close()
            corrupted_bytes = corrupt_db.read_bytes()
            output = run(f"release_corrupt_{label}", ["release", "queue", "--db",
                         corrupt_db, "--actor", "1", "--selection", "2", "--json"], 5)
            assert not output.strip()
            assert corrupt_db.read_bytes() == corrupted_bytes
        assert release_db.read_bytes() == original_release_db
        # A corrupt row must fail its entire queue, but cannot poison other
        # actor/selection scopes or modify any persisted history.
        mixed_db = root / "release-corrupt-mixed.db"
        for actor, selection, version in (("1", "2", "1.0"), ("1", "2", "1.1"),
                                          ("2", "2", "1.0"), ("1", "3", "1.0")):
            fixture = json.loads(json.dumps(release_input))
            fixture["release"]["version"] = version
            run(f"mixed_record_{actor}_{selection}_{version}",
                ["release", "record", "--db", mixed_db, "--actor", actor,
                 "--selection", selection, "--stdin", "--json"], 2, json.dumps(fixture))
        conn = sqlite3.connect(mixed_db)
        try:
            conn.execute("UPDATE release_observation SET payload=? WHERE actor=? "
                         "AND selection=? AND version=?", ("{bad", "1", "2", "1.1"))
            conn.commit()
        finally:
            conn.close()
        mixed_bytes = mixed_db.read_bytes()
        for actor, selection, expected_exit, expected_rows in (
            ("1", "2", 5, None), ("2", "2", 2, 1), ("1", "3", 2, 1), ("3", "2", 2, 0),
        ):
            output = run(f"mixed_queue_{actor}_{selection}",
                         ["release", "queue", "--db", mixed_db, "--actor", actor,
                          "--selection", selection, "--json"], expected_exit)
            if expected_rows is None:
                assert not output.strip()
            else:
                result = json.loads(output)
                assert len(result["rows"]) == expected_rows
                assert result["submission_authorized"] is False
                assert result["remote_mutation"] is False
            assert mixed_db.read_bytes() == mixed_bytes
        # Inject explicitly synthetic untrusted stored provider evidence, not
        # actual authentication. The authenticated acquisition tests are Rust
        # mock transports; this checks installed interface/storage parity.
        compact = lambda value: json.dumps(value, separators=(",", ":"))
        scope = {"actor":{"host":"github.com","provider_id":1},"selection":2}
        request = {"product":{"host":"github.com","provider_id":42},
                   "path":"fixture/repo","package":"Fixture.Winget","version":"1.0",
                   "expected":{"arch":"x64","sha256":"a"*64}}
        provider_fixture = {"scope":scope,"request":request,"observed_at":101,
                            "commit_sha":"b"*40,
                            "files":[["Fixture.Winget.installer.yaml","c"*40]]}
        crate_request = {"product":{"host":"github.com","provider_id":42},
                         "package":"fixture-crate","version":"1.0.0","expected_sha256":"a"*64}
        crate_at = int(time.time())
        crate_fixture = {"scope":scope,"request":crate_request,"observed_at":crate_at,
                         "declared_sha256":"a"*64,"yanked":True}
        conn = sqlite3.connect(release_db)
        try:
            conn.execute("INSERT INTO github_release_observation VALUES (?,?,?,?)",
                         (compact(scope),compact(request),101,compact(provider_fixture)))
            conn.execute("INSERT INTO github_release_observation VALUES (?,?,?,?)",
                         (compact(scope),compact(crate_request),crate_at,compact(crate_fixture)))
            conn.commit()
        finally:
            conn.close()
        queue = json.loads(run("release_queue_mixed",["release","queue","--db",release_db,"--actor","1","--selection","2","--json"],2))
        assert len(queue["rows"]) == 3
        crate_row, winget_row, manual_row = queue["rows"]
        assert crate_row["scope"] == "historical_crate_unverified_storage"
        assert crate_row["decision"]["state"] == "blocked"
        assert crate_row["decision"]["reason"] == "yanked_version"
        assert crate_row["decision"]["next_action"] == "review_yanked_version"
        assert crate_row["architecture"] is None
        assert crate_row["yanked"] is True
        assert crate_row["account_scope_authenticated"] is False
        assert winget_row["scope"] == "historical_winget_unverified_storage"
        assert winget_row["decision"]["state"] == "unknown"
        assert manual_row["scope"] == "manual_unverified_input"
        for row in queue["rows"]:
            assert row["live_authority"] is False
            assert row["installation_verified"] is False
            assert row["submission_authorized"] is False
        assert crate_row["publication_verified"] is False
        assert winget_row["publication_verified"] is False
        release_screen = run("tui_release_mixed",["tui","--db",db,"--actor","1","--selection","2","--releases",release_db,"--view","releases","--render","100","18"],2)
        assert "HISTORICAL blocked crates_io fixture-crate | 1.0.0 / yanked_version" in release_screen
        assert "HISTORICAL unknown win_get Fixture.Winget" in release_screen
        assert "HISTORICAL unknown win_get Fixture.Package" in release_screen
        selected_mcp = ["mcp","--db",db,"--actor","1","--selection","2",
                        "--attention-db",attention_db,"--releases",release_db]
        evidence_calls = [
            {"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"_meta":modern_meta,"name":"attention_history"}},
            {"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"_meta":modern_meta,"name":"release_queue"}},
            {"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"_meta":modern_meta,"name":"release_queue","arguments":{"db":"forbidden"}}},
        ]
        # A malformed tool name and scope override are inert even when they
        # carry the same hostile title/ref bytes as the provider fixture.
        evidence_calls.extend([
            {"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"_meta":modern_meta,"name":hostile_title}},
            {"jsonrpc":"2.0","id":5,"method":"tools/call","params":{"_meta":modern_meta,"name":"attention_history","arguments":{"db":hostile_ref}}},
            {"jsonrpc":"2.0","id":6,"method":"tools/call","params":{"_meta":modern_meta,"name":"attention_history"}},
        ])
        protected_dbs = (db, attention_db, release_db, ledger)
        protected_hashes = [hashlib.sha256(path.read_bytes()).hexdigest() for path in protected_dbs]
        evidence_input = "".join(json.dumps(m)+"\n" for m in evidence_calls)
        evidence = [json.loads(line) for line in run("mcp_selected_evidence",selected_mcp,2,evidence_input).splitlines()]
        assert evidence[0]["result"]["structuredContent"] == stored
        assert "fixture-title-" not in json.dumps(evidence[0])
        assert "fixture-branch-" not in json.dumps(evidence[0])
        selected_queue = evidence[1]["result"]["structuredContent"]
        # The independent CLI and MCP sessions may start in different seconds.
        assert selected_queue["scope"] == queue["scope"]
        assert selected_queue["rows"] == [
            dict(row, as_of=selected_queue["as_of"]) for row in queue["rows"]
        ]
        assert selected_queue["submission_authorized"] is False
        assert evidence[2]["error"]["code"] == -32602
        assert [row["id"] for row in evidence] == list(range(1, 7))
        for row in evidence[3:5]:
            assert row["error"]["code"] == -32602
            assert "fixture-title-" not in json.dumps(row)
            assert "fixture-branch-" not in json.dumps(row)
        assert evidence[5]["result"]["structuredContent"] == stored
        assert protected_hashes == [hashlib.sha256(path.read_bytes()).hexdigest() for path in protected_dbs]
        missing = [json.loads(line) for line in run("mcp_unselected_evidence",selected_mcp[:7],2,evidence_input).splitlines()]
        for row in missing[:2]:
            assert row["result"]["structuredContent"]["completeness"] == "unknown"
        absent_evidence = root / "never-created-attention.db"
        run("mcp_missing_evidence",selected_mcp[:7]+["--attention-db",absent_evidence],5)
        assert not absent_evidence.exists()
        other = json.loads(run("release_queue_other_scope",["release","queue","--db",release_db,"--actor","1","--selection","3","--json"],2))
        assert not other["rows"]
        pref_db = root / "preferences.db"
        pref_input = {"schema_version":1,"scope":{"actor":{"host":"github.com","provider_id":1},"selection":2},"revision":1,"entries":[]}
        pref_args = ["preferences","record","--db",pref_db,"--actor","1","--selection","2","--stdin","--json"]
        run("preferences_record",pref_args,2,json.dumps(pref_input))
        run("preferences_retry",pref_args,2,json.dumps(pref_input))
        pref_input["scope"]["selection"] = 3
        run("preferences_wrong_scope",pref_args,4,json.dumps(pref_input))
        preview = {"schema_version":1,"policy_version":2,"input":{"target":{"host":"github.com","provider_id":42},"scope":"fixture","head":"a"*40,"revision":"v1","protections":["ControlRepo"],"evidence":[]}}
        report = json.loads(run("retention_preview",["retention","preview","--stdin","--json"],2,json.dumps(preview)))
        assert len(report["gates"]) == 27
        assert report["hypothetical_classification"] == "Protected"
        assert report["plan_issued"] is False and report["retention_authorized"] is False
        run("invalid_preview",["retention","preview","--stdin","--json"],4,"{}")
        run("invalid_eligibility_identity",["knowledge","recheck","--db",root/"missing-ledger.db","github.com","0","eligibility","1","--stdin","--json"],4,"{}")
        assert not (root/"missing-ledger.db").exists()
        run("invalid_package_preview",["package-preview","scoop","fixture.zip","--stdin","--json"],4,"{}")
        run("invalid_brew_preview",["package-preview","brew","fixture.tar.gz","--stdin","--json"],4,"{}")
        run("invalid_winget_preview",["package-preview","winget","fixture.zip","--stdin","--json"],4,"{}")
        view_file = root / "attention-view.json"
        view = {"schema_version":1,"scope":{"actor":{"host":"github.com","provider_id":1},"selection":2},
                "actors":["contributor"],"upstream_ids":[]}
        view_file.write_text(json.dumps(view), encoding="utf-8")
        view_args = ["attention","10","--view",view_file,"--token-stdin","--json"]
        run("attention_view_blocked",view_args,3,secret)
        view["actors"] = ["unknown","unknown"]
        view_file.write_text(json.dumps(view), encoding="utf-8")
        run("attention_view_invalid",view_args,4,secret)
        run("attention_view_relative",["attention","10","--view","relative.json","--token-stdin","--json"],4,secret)
        checkpoint_db = root / "never-checkpoint.db"
        checkpoint_args = ["scan","--token-stdin","--json","--snapshot-db",checkpoint_db]
        run("checkpoint_invalid_budget",checkpoint_args+["--page-budget","0"],4,secret)
        run("checkpoint_invalid_resume",checkpoint_args+["--resume","101"],4,secret)
        run("checkpoint_relative_path",["scan","--token-stdin","--json","--snapshot-db","relative.db","--resume","1"],4,secret)
        run("checkpoint_blocked",checkpoint_args+["--page-budget","1"],3,secret)
        run("resume_blocked",checkpoint_args+["--resume","1"],3,secret)
        assert not checkpoint_db.exists()
        run("brew_multi_invalid",["package-preview","brew-multi","--stdin","--json"],4,"{}")
        run("multi_release_invalid",["package-verify-multi","0",root/"SHA256SUMS.txt",root/"config.json","--token-stdin","--json"],4,secret)
        blocked = [
            ("multi_release",["package-verify-multi","7",root/"SHA256SUMS.txt",root/"config.json","--token-stdin","--json"]),
            ("multi_plan",["package-plan-multi","7",root/"SHA256SUMS.txt",root/"config.json","--token-stdin","--json"]),
            ("transfer_preflight",["transfer-preflight","fixture/source","42","target","source","--token-stdin","--json"]),
            ("winget_plan",["package-plan","winget","7","9",root/"fixture.zip",root/"SHA256SUMS.txt",root/"config.json","--token-stdin","--json"]),
            ("winget_presence",["winget-presence","Fixture.Product","1.0.0","--token-stdin","--json"]),
            ("brew_first_add_plan",["package-new-brew","7","9",root/"fixture.zip",root/"SHA256SUMS.txt",root/"config.json","--token-stdin","--json"]),
            ("scoop_first_add_plan",["package-new-scoop","7","9",root/"fixture.zip",root/"SHA256SUMS.txt",root/"config.json","--token-stdin","--json"]),
            ("package_first_add",["package-first-add","fixture/tap","42","main","Formula/fixture.rb","--token-stdin","--json"]),
            ("package_history",["package-history","fixture/tap","42","main","Formula/fixture.rb","--token-stdin","--json"]),
            ("package_presence",["package-presence","fixture/tap","42","main","Formula/fixture.rb","--token-stdin","--json"]),
            ("package_plan",["package-plan","scoop","7","9",root/"fixture.zip",root/"SHA256SUMS.txt",root/"config.json","--token-stdin","--json"]),
            ("verified_preview",["package-verify-preview","scoop","7","9",root/"fixture.zip",root/"SHA256SUMS.txt",root/"config.json","--token-stdin","--json"]),
            ("release_asset",["release","verify-asset","fixture/repo","42","7","9","fixture.zip",root/"fixture.zip",root/"SHA256SUMS.txt","--token-stdin","--json"]),
            ("package_target",["package-target","fixture/tap","42","main","Formula/fixture.rb","--token-stdin","--json"]),
            ("guideline",["knowledge","guideline","fixture/upstream","42","a"*40,"CONTRIBUTING.md","--token-stdin","--json"]),
            ("capture_native",["backup","capture-native","09"*32,root/"never-capture",root/"scratch",root/"git","--stdin","--trusted","--json"]),
            ("portable_rehearsal",["backup","rehearse-portable","09"*32,root/"capture",root/"scratch",root/"git",root/"keys.sealed","--key-stdin","--trusted","--json"]),
            ("portable_export",["backup","export-portable","09"*32,root/"capture",root/"scratch",root/"git",root/"keys.sealed","--key-stdin","--trusted","--json"]),
            ("crate_index",["crate-index","fixture","1.0.0","--json"]),
            ("crate_release_history",["release","observe-crate","42","fixture","1.0.0","a"*64,"--db",root/"never-crate.db","--actor","9","--selection","1","--json"]),
            ("brew_info",["brew-info","formula","fixture","--json"]),
            ("winget_content",["winget-content","Fixture.Package","1.0","--token-stdin","--json"]),
            ("scoop_manifest",["scoop-manifest","main","fixture","--token-stdin","--json"]),
            ("pull_threads",["pull-threads","fixture/repo","42","7","--token-stdin","--json"]),
            ("attention",["attention","10","--token-stdin","--json"]),
            ("release_inspect",["release","inspect","fixture/repo","42","7","--token-stdin","--json"]),
            ("capture_forge",["backup","capture-forge","09"*32,root/"forge-capture",root,root,"fixture/repo","42","--token-stdin","--trusted","--json"]),
            ("capture_release",["backup","capture-release","08"*32,root/"release-capture",root,root,"fixture/repo","42","7","--token-stdin","--trusted","--json"]),
            ("scan_graphql",["scan-graphql","--token-stdin","--json"]),
            ("scan_graphql_organizations",["scan-graphql","--organizations","--token-stdin","--json"]),
            ("scan_graphql_org",["scan-graphql","--org","fixture-org","7","--token-stdin","--json"]),
            ("scan",["scan","--token-stdin","--json"]),
            ("scan_cache",["scan","--token-stdin","--json","--cache",root/"inventory-cache.db"]),
            ("scan_snapshot",["scan","--token-stdin","--json","--snapshot-db",root/"never.db"]),
            ("pulls",["pulls","--token-stdin","--json"]),
            ("pulls_open_bounded",["pulls","--open","--limit","10","--token-stdin","--json"]),
            ("forks_live",["forks","--db",db,"--actor","1","--selection","2","--token-stdin","--json"]),
            ("pull_checks",["pull-checks","fixture/repo","42","1","--token-stdin","--json"]),
            ("inspect",["inspect","fixture/repo","4","--token-stdin","--json"]),
            ("network",["network","fixture/repo","4","2","--token-stdin","--json"]),
            ("winget",["winget-manifest","Fixture.Package","1.0","--token-stdin","--json"]),
            ("credential_save",["credential-save","--actor","1","--selection","2","--token-stdin"]),
            ("credential_remove",["credential-remove","--actor","1","--selection","2"]),
            ("stored_scan",["scan","--credential","1","2","--json"]),
        ]
        for label, args in blocked:
            run(label,args,3,secret)
        assert not (root/"never.db").exists()
        assert not (root/"never-crate.db").exists()
        run("destructive_command_refused",["delete",secret],4)
        run("invalid_package",["winget-manifest","../bad","1","--token-stdin","--json"],4,secret)
    (out / f"installed-{name}-e2e.json").write_text(json.dumps({"target":os.environ["EXPECTED_TARGET"],"cases":rows},indent=2))
