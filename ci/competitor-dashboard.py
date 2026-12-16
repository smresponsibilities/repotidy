"""Run pinned gh-dash's real PR rendering test on its recorded public fixture.

Dependency acquisition and compilation precede a network-disabled execution.
This measures a dashboard render/assert/quit journey, not human review time.
"""
import copy
import hashlib
import json
import os
from pathlib import Path
import subprocess
import tempfile
import time

COMMIT = "de2927422dc69c097f79e98b98d45dd9b936d772"
BLOBS = {
    "go.mod": "ff4223108f13400b63421584c8e8db4844435c27",
    "internal/tui/ui_test.go": "8d0a59177d8d226f4e266de197400982f92595b7",
    "internal/tui/testdata/searchPullRequests.json": "bfcca3f79fe168578629e9808dbac0602a2a7658",
}

def open_queue(fixture):
    """Controlled open-PR queue derived from the pinned upstream schema."""
    result = copy.deepcopy(fixture)
    search = result["data"]["search"]
    template = search["nodes"][0]
    rows = []
    for number, title, review, mergeable, merge_state, conclusion in (
        (901, "Fixture conflict", "REVIEW_REQUIRED", "CONFLICTING", "DIRTY", "SUCCESS"),
        (902, "Fixture changes", "CHANGES_REQUESTED", "MERGEABLE", "BLOCKED", "SUCCESS"),
        (903, "Fixture CI failure", "APPROVED", "MERGEABLE", "BLOCKED", "FAILURE"),
        (904, "Fixture review wait", "REVIEW_REQUIRED", "MERGEABLE", "BLOCKED", "SUCCESS"),
        (905, "Fixture draft", "REVIEW_REQUIRED", "MERGEABLE", "BLOCKED", "SUCCESS"),
        (906, "Fixture running checks", "APPROVED", "MERGEABLE", "BLOCKED", None),
        (907, "Fixture unknown mergeability", "APPROVED", "UNKNOWN", "UNKNOWN", "SUCCESS"),
        (908, "Fixture approved", "APPROVED", "MERGEABLE", "CLEAN", "SUCCESS"),
    ):
        row = copy.deepcopy(template)
        row.update(number=number, title=title, state="OPEN", reviewDecision=review,
                   mergeable=mergeable, mergeStateStatus=merge_state,
                   url=f"https://github.com/dlvhdr/gh-dash/pull/{number}",
                   headRefName=f"fixture-{number}", isDraft=number == 905)
        row["headRef"]["name"] = row["headRefName"]
        reviews = row["reviews"]
        if review == "REVIEW_REQUIRED":
            reviews.update(totalCount=0, nodes=[])
        else:
            reviews["nodes"][0]["state"] = review
        contexts = row["commits"]["nodes"][0]["commit"]["statusCheckRollup"]["contexts"]
        contexts["nodes"][0]["conclusion"] = conclusion
        contexts["nodes"][0]["status"] = "IN_PROGRESS" if conclusion is None else "COMPLETED"
        rows.append(row)
    search.update(nodes=rows, issueCount=len(rows),
                  pageInfo={"hasNextPage": False, "startCursor": "fixture-start",
                            "endCursor": "fixture-end"})
    return result


def main():
    assert os.environ.get("GITHUB_ACTIONS") == "true"
    evidence = Path("evidence")
    evidence.mkdir(exist_ok=True)
    report = {
        "source_commit": COMMIT, "source_blobs": BLOBS,
        "scope": "pinned gh-dash TestFullOutput with original and synthetic open-PR queue; mock search requests only, no live account, action correctness or human task comparison",
        "runs": [],
    }
    try:
        with tempfile.TemporaryDirectory(prefix="repotidy-gh-dash-") as temp:
            root = Path(temp)
            source = root / "source"
            source.mkdir()
            home = root / "home"
            home.mkdir(mode=0o700)
            env = {
                "PATH": os.environ["PATH"], "HOME": str(home),
                "XDG_CONFIG_HOME": str(home / ".config"), "TERM": "xterm-256color",
                "LC_ALL": "C.UTF-8", "GIT_CONFIG_NOSYSTEM": "1",
                "GIT_CONFIG_GLOBAL": "/dev/null", "GIT_TERMINAL_PROMPT": "0",
                "GIT_ALLOW_PROTOCOL": "https", "GOTOOLCHAIN": "auto",
                "GOPROXY": "https://proxy.golang.org", "GOSUMDB": "sum.golang.org",
                "GOWORK": "off", "GOCACHE": str(root / "cache"),
                "GOMODCACHE": str(root / "modules"), "CGO_ENABLED": "0",
            }
            def run(args, cwd=source, timeout=120):
                return subprocess.run(args, cwd=cwd, env=env, capture_output=True,
                                      text=True, check=True, timeout=timeout).stdout
            run(["git", "init", "-q"])
            run(["git", "fetch", "--depth=1", "https://github.com/dlvhdr/gh-dash.git", COMMIT])
            assert run(["git", "rev-parse", "FETCH_HEAD"]).strip() == COMMIT
            run(["git", "-c", "core.hooksPath=/dev/null", "checkout", "--detach", "FETCH_HEAD"])
            for path, digest in BLOBS.items():
                assert run(["git", "hash-object", path]).strip() == digest
            fixture = json.loads((source / "internal/tui/testdata/searchPullRequests.json").read_text())
            nodes = fixture["data"]["search"]["nodes"]
            assert any(row["number"] == 635 and row["title"] == "style: make assignment brief"
                       for row in nodes)
            report["fixture_pr_count"] = len(nodes)
            # Instrument only the disposable, already hash-verified upstream test.
            # Preserve its original behavior when no override is set.
            test_path = source / "internal/tui/ui_test.go"
            test_source = test_path.read_text()
            expected_anchor = 'testutils.WaitForText(t, tm, "style: make assignment brief", teatest.WithDuration(6*time.Second))'
            request_anchor = 'case strings.Contains(body, "query SearchPullRequests"):'
            assert test_source.count(expected_anchor) == test_source.count(request_anchor) == 1
            test_source = test_source.replace(expected_anchor, '''expected := os.Getenv("REPOTIDY_EXPECT_TITLE")
	if expected == "" {
		expected = "style: make assignment brief"
	}
	testutils.WaitForText(t, tm, expected, teatest.WithDuration(6*time.Second))''')
            test_source = test_source.replace(request_anchor, request_anchor +
                                              '\n\t\t\tfmt.Println("REPOTIDY_FIXTURE_SEARCH_REQUEST")')
            test_path.write_text(test_source)
            report["instrumented_test_sha256"] = hashlib.sha256(test_path.read_bytes()).hexdigest()
            binary = root / "gh-dash-tui-test"
            start = time.monotonic()
            run(["go", "test", "-mod=readonly", "-c", "-o", str(binary), "./internal/tui"], timeout=720)
            report["compile_seconds"] = time.monotonic() - start
            # A fresh network namespace, then immediately drop root privileges.
            # No real tokens, inherited environment, or outbound network at execution.
            offline_env = {**env, "GOPROXY": "off", "GOSUMDB": "off",
                           "GOTOOLCHAIN": "local", "GIT_ALLOW_PROTOCOL": "file",
                           "GH_TOKEN": "fixture-only", "GH_ENTERPRISE_TOKEN": "fixture-only"}
            command = ["sudo", "-n", "unshare", "--net", "--", "setpriv",
                       "--reuid=" + str(os.getuid()), "--regid=" + str(os.getgid()),
                       "--clear-groups", "--", "env", "-i"]
            command += [key + "=" + value for key, value in offline_env.items()]
            # Confirm isolation rather than fall back to a real provider.
            probe = subprocess.run(command + ["python3", "-c",
                "import socket; assert all(name == 'lo' for _, name in socket.if_nameindex())"],
                cwd=source, capture_output=True, text=True, timeout=15)
            assert probe.returncode == 0, probe.stderr
            report["isolated_network"] = True
            queue = open_queue(fixture)
            queue_path = source / "internal/tui/testdata/searchPullRequests.json"
            open_rows = queue["data"]["search"]["nodes"]
            scenarios = [(repeat, None) for repeat in range(3)] + [
                (index, row["title"]) for index, row in enumerate(open_rows)
            ]
            for repeat, title in scenarios:
                if title is not None:
                    encoded = json.dumps(queue, sort_keys=True).encode()
                    queue_path.write_bytes(encoded)
                    report["open_queue_sha256"] = hashlib.sha256(encoded).hexdigest()
                    report["open_queue_pr_count"] = len(open_rows)
                scenario_command = command + (
                    ["REPOTIDY_EXPECT_TITLE=" + title] if title is not None else []
                )
                start = time.monotonic()
                result = subprocess.run(scenario_command + [str(binary), "-test.run", "^TestFullOutput$",
                                       "-test.v", "-test.count=1", "-test.timeout=20s"],
                                       cwd=source / "internal/tui", capture_output=True,
                                       text=True, timeout=30)
                elapsed = time.monotonic() - start
                report["runs"].append({
                    "repeat": repeat, "seconds": elapsed, "exit": result.returncode,
                    "fixture": "open_queue" if title is not None else "upstream_original",
                    "target_title": title or "style: make assignment brief",
                    "mock_search_requests": result.stdout.count("REPOTIDY_FIXTURE_SEARCH_REQUEST"),
                    "automated_steps": ["render", "assert target title", "quit"],
                    "recommendation_correctness": None,
                    "human_task_seconds": None,
                    "render_assertion_passed": "--- PASS: TestFullOutput" in result.stdout,
                    "output": (result.stdout + result.stderr)[-12000:],
                })
                assert result.returncode == 0, result.stdout + result.stderr
                assert report["runs"][-1]["render_assertion_passed"]
                assert report["runs"][-1]["mock_search_requests"] > 0
            # Same input, separate measurement: RepoTidy pure classifier,
            # not an equivalent live acquisition or human dashboard journey.
            workspace = Path(__file__).resolve().parent.parent
            subprocess.run(["cargo", "build", "--locked", "-p", "repotidy-core",
                            "--example", "ci_dashboard_compare"],
                           cwd=workspace, check=True, timeout=720)
            classifier = workspace / "target/debug/examples/ci_dashboard_compare"
            encoded = json.dumps(queue, sort_keys=True).encode()
            assert hashlib.sha256(encoded).hexdigest() == report["open_queue_sha256"]
            start = time.monotonic()
            projected = subprocess.run(command + [str(classifier)], input=encoded,
                                       capture_output=True, check=True, timeout=30)
            elapsed = time.monotonic() - start
            observed = json.loads(projected.stdout)
            assert observed["live_authority"] is False
            expected = {
                901: ("Contributor", "Conflict", "Pull"),
                902: ("Contributor", "ReviewRequested", "Review"),
                903: ("Unknown", "ExactHeadCheckFailed", "Check"),
                904: ("Maintainer", "AwaitingReview", "Review"),
                905: ("Unknown", "Draft", "Pull"),
                906: ("Automation", "ExactHeadCheckRunning", "Check"),
                907: ("Unknown", "ConflictUnknown", "Pull"),
                908: ("None", "Approved", "Review"),
            }
            actual = {}
            for row in observed["rows"]:
                assert row["strict_actor"] == "Unknown"
                assert row["strict_reason"] == ("Draft" if row["number"] == 905 else "StackUnknown")
                assert row["remote_mutation"] is False
                actual[row["number"]] = (row["controlled_actor"], row["controlled_reason"],
                                         row["controlled_source"])
            assert len(observed["rows"]) == len(expected) and actual == expected
            report["repotidy_classifier"] = {
                "seconds": elapsed, "input_sha256": report["open_queue_sha256"],
                "controlled_correct": len(actual), "strict_unknown": len(actual),
                "rows": observed["rows"], "network_requests": 0,
                "scope": "synthetic classifier; controlled stack/thread coverage supplied; not equivalent UI timing",
            }
            report["status"] = "passed"
    except Exception as exc:
        report["status"] = "failed"
        report["error"] = str(exc)[:2000]
        raise
    finally:
        (evidence / "competitor-dashboard.json").write_text(json.dumps(report, indent=2))
        summary = {key: value for key, value in report.items() if key != "runs"}
        summary["runs"] = [{key: value for key, value in row.items() if key != "output"}
                           for row in report["runs"]]
        print(json.dumps(summary))

if __name__ == "__main__":
    main()
