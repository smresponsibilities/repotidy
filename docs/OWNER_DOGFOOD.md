# Owner-only V1 dogfood

This is a procedure, not executed owner evidence. Use an isolated local environment, private test databases, synthetic products first, and an explicitly selected read-only account only when you are ready. Never share tokens, keys, private outputs or real account data with CI.

## 1. Offline smoke

Run from the repository with Python 3 and an exact candidate executable:

```text
python ci/owner_dogfood.py ABSOLUTE_EXECUTABLE
```

The script checks exit codes, JSON decoding, the registered-root unknown/secret warning boundary, and TUI rendering in a disposable home and working directory with a restricted child environment. Candidate CI invokes the same smoke on the Linux release binary; this is not owner acceptance. It makes only disposable fixture writes and does not request credentials, use real repositories, install packages, or authorize retention. It does not certify D1/D2/D3. A failed case stops the run.

## 2. Owner walkthroughs (record separately)

| Gate | Task | Required evidence |
|---|---|---|
| D1 | Reuse one upstream recipe across two products; review old merged contribution and tombstone/recreation history in a private ledger. | Stable upstream identity; rules and old decisions retained; new workspace identity; duplicate review. Do not actually delete a fork. |
| D2 | Refresh two release versions with five explicit mappings. Compare current, lagging and unknown channels. | Per-channel actor/reason/time, exact product/version, overlap blocks candidate, failure remains unknown, no submission or install inferred. |
| D3 | Open authored PR attention queue and historical TUI/MCP view. Review a stale head, maintainer wait and unresolved request. | Correct actor/action/provenance; stale or ambiguous states unknown; presentation filters do not erase evidence; no writes. |

Use a private test configuration; confirm exact candidate digest and timestamp, record PASS/FAIL/UNKNOWN for each task, elapsed time, errors and whether the user could complete the task without help. Redact account and repository identifiers before sharing evidence. Do not substitute CI fixtures for owner completion.

## 3. Input contracts

Registered discovery example (replace paths with actual absolute private test paths):

```json
{"schema_version":1,"selected_machine":"local","machines":[{"id":"local","roots":["/private/test/repos"],"protected":["/private/test/protected"]},{"id":"offline","roots":["/offline/repos"]}],"max_depth":4,"max_entries":100}
```

Only selected roots are traversed; unavailable roots remain partial. Metadata-only warnings do not read secret contents or establish absence.

Five-channel sync example schema (all IDs, versions and SHA-256 strings must be independently selected, not invented; consult ReleaseSyncRequest in crates/core/src/obligations.rs):

- github: product {host,provider_id}, path, release_id, asset_id, asset_name, tag, expected {arch,sha256}.
- scoop: product, path, bucket, package, version, expected.
- winget: product, path, package, version, expected.
- brew: product, path, tap {host,provider_id}, tap_path, branch, file, version, expected.
- crates_io: product, package, version, expected_sha256.

The product and version must agree across all five mappings; arch is x64, arm64 or universal subject to adapter validation. Use an absolute private config and database. The app receives a read-only token only through secure noninteractive stdin, never a command-line argument. The report is partial and does not prove global publication, installation, submission or backup completeness.

## 4. Go/no-go

Record the exact CI run and commit, host, executable checksum, task results and unresolved limitations. Do not approve a release if any required certification family is failed/skipped/cancelled, owner gates are incomplete, or checksum/provenance evidence is unavailable. Do not publish, merge or create tags from this procedure.
