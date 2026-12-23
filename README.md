# RepoTidy

Local-first GitHub repository and contribution lifecycle management. Rust, SQLite, Windows, macOS and Linux. **Development candidate; no public release.** A fork is a replaceable workspace, not the source of truth for contribution knowledge.

## What the V1 candidate does

| Area | Implemented scope |
|---|---|
| Inventory | Credential-visible repositories, bounded REST and fixed GraphQL queries, immutable scoped snapshots and comparisons |
| PR attention | Authored PR queue, exact-head checks and review/thread/stack observations; ambiguous actors remain unknown |
| Knowledge | Local upstream ledger, immutable recipes, eligibility rechecks, explicit portable import/export |
| Releases | Read-only observations of GitHub Releases, WinGet, Scoop, Homebrew and crates.io; historical reconciliation and inert package preparation |
| Local evidence | Explicit registered roots/devices, marker discovery, imported Git evidence, fail-closed retention preview |
| Recovery | Selected encrypted artifacts, independent rehearsal, portable key export, explicit missing coverage |
| Interfaces | CLI, native Ratatui TUI, fixed read-only MCP stdio; offline HTML report is a diagnostic export, not a hosted service |

No mandatory cloud service or AI. No automatic local deletion, remote mutation, package submission, global inventory proof, complete backup or installation authority. Historical observations are never current permission. Unknown and partial evidence remain visible.

## Build and try a disposable fixture

From a trusted checkout with the pinned Rust toolchain:

```sh
cargo build --workspace --release --locked
repotidy --help
repotidy demo --json
repotidy release demo --json
repotidy tui --demo --render 100 18
```

Invoke the executable by its actual absolute path (normally target/release/repotidy or repotidy.exe). Exit 2 means partial/no live authority, not a crash. Use [maintainer quickstart](docs/MAINTAINER_QUICKSTART.md) and [owner dogfood checklist](docs/OWNER_DOGFOOD.md) for private fixture use. Do not use unsigned CI packages as a public installer.

## Explicit read-only operations

```text
repotidy scan --token-stdin --json
repotidy attention LIMIT --token-stdin --json
repotidy discover registered --stdin --json
repotidy release sync CONFIG --db ABSOLUTE_DB --token-stdin --json
repotidy release queue --db PATH --actor ID --selection ID --json
repotidy tui --db PATH --actor ID --selection ID --releases PATH
repotidy mcp --db PATH --actor ID --selection ID --releases PATH
repotidy retention preview --stdin --json
```

The five-channel sync requires explicit product IDs, package identities, versions and independently selected artifact digests. A failed channel remains unknown; observations are not atomic and a historical success cannot substitute for a failed refresh. The registered discovery config touches only the selected local machine's paths; name-only secret warnings are not secret scanning or absence proof. See the [owner checklist](docs/OWNER_DOGFOOD.md) and executable help for input details.

Keep databases and capture scratch private. Never put a real token or wrapping key in command arguments, committed configuration, logs or CI. Use explicit noninteractive stdin and minimum read permissions. Backup preparation makes intentional local writes and may leave ciphertext, orphan keys or private staging after interruption; do not blindly retry. See [retention policy](docs/RETENTION_POLICY.md).

## Verification and release gates

[PR #14](https://github.com/smresponsibilities/repotidy/pull/14) · [CI](https://github.com/smresponsibilities/repotidy/actions) · [V1 status in one page](docs/V1_STATUS.md) · [production acceptance scorecard](docs/PRODUCTION_ACCEPTANCE_SCORECARD.md) · [RT regression evidence](docs/RT_REGRESSION_EVIDENCE.md).

[CI #630](https://github.com/smresponsibilities/repotidy/actions/runs/49629006647) passed 24/24 jobs at `ef8a4a36f743bebaa380fb3079cadd0d32d625a7` (four native targets, credentials, browser, security, six comparator jobs and aggregate certification). [Candidate logs](https://github.com/smresponsibilities/repotidy/actions/runs/49629006647/job/152936566989) confirm the feature contract, seven offline smoke commands and 75 refusal/offline cases with 5,552 syscall entries. D1/D2/D3 were explicitly NOT RUN. This documentation successor requires its own exact-head certification.

Release rehearsal hardening after #630: the native package rehearsal no longer
treats a `brew` PATH entry as a usable Homebrew, and it accepts WinGet's
documented validation-warning exit (`0x8A150028`) while still failing a validation
failure. `docs/V1_RELEASE_GATE.md` records both. The rehearsal is a PR-only
fixture and the tag-gated provenance/draft jobs remain skipped until the owner
dispatches them against a certified `main` tag; no release exists.

45/45 engineering criteria accepted within locked synthetic V1 scope; five owner/distribution criteria remain open and eight remain deferred. Historical 58-row grades remain unchanged. No release, live owner testing, automatic deletion, global completeness or publication authority is implied. See the [scorecard](docs/PRODUCTION_ACCEPTANCE_SCORECARD.md).

All four native targets, application credentials, browser, security and competitor fixture families must pass on the same candidate. Synthetic CI only; owner performs D1/D2/D3 locally. SHA-256 and build provenance attestation are distribution targets, not an assertion that attestation has been published. Paid signing/notarization and remote mutation are deferred. No merge, tag or public distribution without owner decision.

[Product specification](docs/PRODUCT_SPEC.md) · [Architecture](docs/ARCHITECTURE.md) · [Roadmap](ROADMAP.md) · [Handoff](docs/HANDOFF.md). Historical command-by-command development notes are retained in the [prior README revision](https://github.com/smresponsibilities/repotidy/blob/67d1af3c0b7edf72d99ce2fd7773c653c0c5549c/README.md).
