# Independent audit brief — 2026-12-22

Written for an outside reviewer (human or model) who has not seen this repository.
Every claim states what was actually observed and what was not. Where a number
comes from a document rather than a run I inspected, it says so.

Repository: `smresponsibilities/repotidy` (public, Rust). Branch under review:
`feat/complete-repotidy-product`, PR #14, still a draft, targeting `main`
(`ca918ff418b4ce237ec36fd91a1ca14a18e205d5`). 714 commits, 110 files changed.

## 1. What the product is

A local-first, read-only GitHub repository and contribution lifecycle tool. One
Rust workspace, two crates, no cloud service and no AI dependency:

- `crates/core` — 33 modules (`attention`, `backup*`, `credentials`, `deep_scan`,
  `discovery`, `forge_capture`, `git_capture`, `git_evidence`, `github`,
  `inventory`, `ledger`, `lfs_capture`, `local_archive`, `mcp`,
  `mutation_rehearsal`, `obligations`, `private_root`, `pull_evidence`, `pulls`,
  `recovery_export`, `registry`, `report`, `required_checks`, `retention`,
  `semantic_backup`, `snapshots`, `tui`, `winget`). `#![forbid(unsafe_code)]`.
- `crates/cli` — one binary, 2,820 lines, dispatching ~60 fixed command forms.
  Unknown arguments are rejected (`Invalid`, exit 4); there is no
  arbitrary-argument escape hatch and no shell interpolation.

Dependencies are pinned exactly (`ring 0.17.14`, `rusqlite 0.43.0` bundled +
backup, `reqwest 0.13.5` rustls, `keyring-core 1.1.0` with per-OS stores pinned
separately, `zeroize 1.9.2`, `ratatui 0.30.2`, `crossterm 0.29.0`, `semver`).
`publish = false`, `rust-version = "1.90"`.

Capability surface, all read-only against GitHub: bounded REST inventory and
fixed GraphQL personal/organization traversal; authored-PR attention with
exact-head checks, reviews, threads, stack and deployment observations; a local
SQLite ledger of upstream identity, immutable recipes and obligations, with
portable export/import; read-only observations of GitHub Releases, WinGet, Scoop,
Homebrew and the crates.io sparse index, with inert package-candidate generation;
explicit registered-root local discovery and imported Git evidence; selected
component encrypted capture with independent restore rehearsal and portable key
export; a 27-gate fail-closed retention preview; CLI, Ratatui TUI, fixed read-only
MCP stdio, and an offline HTML report.

Deliberately absent everywhere: automatic deletion, remote mutation transport,
package submission, and any claim of global inventory coverage or complete backup.
`review_eligible` returns true only when every supplied check is `Pass` and the
list is non-empty; `Outcome` exit codes are 0/2/3/4/5.

## 2. Test inventory (counted in the tree, not from a run)

395 `#[test]` functions across 39 files. Largest: `github.rs` (96),
`cli/tests/cli.rs` (51), `ledger.rs` (22), `obligations.rs` (20), `winget.rs` (18),
`backup_transaction.rs` (15), `tui.rs` (13), `tests/git_fixture.rs` (13),
`retention.rs` (11), `tests/inventory.rs` (11), `snapshots.rs` (10).

CI additionally enforces a *feature contract* (`ci/feature-contract.json`, 284
lines): `ci/coverage_contract.py` fails the build when a core module has no
mapped test, when a mapping is empty, duplicated or overlapping, or when a named
test did not execute. That contract, not the count above, is the real gate; the
most recent Linux candidate runs reported in the repository's own logs are 232,
234, 275, 290, 320, 362 and 388 ordinary tests at successive checkpoints, i.e.
several hundred executed assertions per run.

## 3. What is certified, with exact evidence

Fully green four-platform runs I did not re-execute but whose run IDs and job
counts are recorded in the repository: CI #630 (24/24 jobs, `ef8a4a3`), #480
(21/21), #435 (21/21), #425 (21/21), #412, #402, #386, #335, #333, #322, #321.
`docs/PRODUCTION_ACCEPTANCE_SCORECARD.md` states that 45 of 45 engineering
criteria are accepted inside the "locked synthetic V1 scope", with 5
owner/distribution criteria open and 8 deferred. **That disposition is the
repository's own claim; I verified the run references it cites, not each of the
58 rows behind them.**

Independently verified by me in this session: the job-by-job results of the last
five runs on this branch, read from the checks API and job logs.

## 4. Current head — exactly what ran

Head `0156b53` (workflow-only change; code last changed at `9d1e4c2`).

Full CI (20 passed, 3 cancelled, 1 failed aggregate):

| Result | Jobs |
|---|---|
| passed | dry-run candidate gate; `native` preflight; `native` ubuntu-24.04, windows-2025, macos-15-intel; `credentials` linux-native, windows-acl-preflight, application-native (linux/windows/intel), native-desktop (windows/intel); `browser`; `security` audit; all six `competitor` jobs |
| cancelled | `native` macos-15 aarch64; `credentials` application-native macos-15; `credentials` native-desktop macos-15 — all "The job was not acquired by Runner of type hosted" after 15–17 minutes |
| failed | `certification` (aggregate; it fails when any required family is cancelled) |

Release rehearsal (run for the same head): `preflight`, `cargo-package-rehearsal`,
and the ubuntu/windows/macos-15-intel archive builds passed; `build (macos-15,
aarch64)` was cancelled after 19m48s for the same runner reason; therefore
`assemble` and `native-package-validation` were skipped and `provenance` /
`draft-release` stayed skipped (they require a `v*` tag).

Consequence: the four-target release bundle, the native package lifecycle
fixtures (WinGet portable install, Scoop, Homebrew) and the Cargo source-archive
rehearsal have still never completed end-to-end. Three consecutive heads, and two
more before them, lost the same jobs to runner capacity.

## 5. What I changed in this session

Earlier commits on the branch, each with a stated reason:

1. `aac3504` — removed a self-comparing assertion in the no-Homebrew rehearsal
   path (`verify_binary(binary, binary)` can only pass) and recorded why.
2. `cf9d72f` — `winget validate` exits `0x8A150028`
   (`APPINSTALLER_CLI_ERROR_MANIFEST_VALIDATION_WARNING`) for a manifest that
   validates *with warnings*, so the previous `expected=0` gate aborted on a
   valid manifest. The gate now accepts 0 or that one code, requires the
   "Manifest validation succeeded" text, records clean-vs-warnings, and still
   fails `0x8A150029` and anything else. Install/launch/uninstall assertions
   unchanged. Evidence: [job 153094012263](https://github.com/smresponsibilities/repotidy/actions/runs/49676855721/job/153094012263).
3. `977801c` — rewrote the accompanying test to exercise the allowed-exit gate
   instead of restating it.
4. `655e9c2` — documented both gate dispositions in `docs/V1_RELEASE_GATE.md`.
5. `9d1e4c2` — `brew` on `PATH` is not a working Homebrew: probe `brew --version`
   and fall back to formula-syntax plus URL/digest binding. Evidence:
   [job 153094012311](https://github.com/smresponsibilities/repotidy/actions/runs/49676855721/job/153094012311)
   failed with `FileNotFoundError` in `homebrew-release`.
6. `4f689d8`, `0156b53` — release-rehearsal concurrency: a PR rehearsal is keyed
   by its head commit, so a queued or rerun job for an older commit can neither
   pre-empt nor block the current head, and duplicates of one commit collapse.
   Manual and tag runs are never cancelled.
7. `87d20a3`, `e65729a` — `docs/V1_STATUS.md`, one authoritative page replacing
   a dozen disagreeing status documents, plus the runner-capacity record. PR #15
   (`feat/release-distribution-dispatch`) was closed as superseded.
8. `3f6a6be`, `46aa72f`, `92e48d6` (this review) — decoupled package validation
   from the four-target bundle: a PR rehearsal assembles only the target archives
   that built and records `targets_complete: false`, with a `::warning::` and a
   coverage table in the step summary; a release path stays strict and the
   generator refuses an incomplete bundle unless the manifest says so. WinGet
   passes `0x8A150028` only for warnings on an explicit allowlist (empty today)
   and refuses a warning exit with no readable warning line; Homebrew generates a
   formula for the present Unix platforms, reads its prefix variables from
   `brew shellenv` when unset (not an assumed layout), and fails closed on a
   hosted runner without a working Homebrew. Regressions added for each.
9. Next commit — removed `docs/index.html`, `docs/robots.txt` and
   `docs/sitemap.xml` from this repository and PR #14: they were added in
   `3f6a6be`, their canonical URL is `https://shivammahajan.com/repotidy/`, and
   `docs/` here is engineering documentation. The page lives in the RepoTidy Dry
   Run project.
10. `532ed98` (run evidence) — Linux, Intel macOS and ARM macOS native
    validation passed, including the partial formula and Homebrew installation;
    Windows failed only on `winget uninstall --id`, because a portable install is
    keyed by a product code derived from the package id and source. The fixture
    now resolves the installed entry by `WinGetPackageIdentifier` and uninstalls
    by product code with `--purge`. Scoop passed in the same job.
11. `cc9584b` (run evidence) — every job that ran passed; five `macos-15`
    aarch64 jobs were cancelled after 15–18 minutes for hosted runner capacity,
    so `release-bundle` skipped `assemble` and `native-package-validation` and
    `full-ci`'s `certification` failed on its own rule that a cancelled family
    does not certify. The WinGet product-code uninstall still has not run.
    `assemble` now runs under `!cancelled()` and accepts a cancelled build on a
    PR only; `native-package-validation` has its own `!cancelled()` guard; the
    rehearsal asks `brew shellenv sh`; the live Homebrew validation at
    `532ed98` used the full multi-arch formula, and the `on_intel`-only partial
    formula is unit-tested only.

None of items 2, 3, 5, 8 has been exercised by a run, because
`native-package-validation` had not executed since item 2. They are authored and
reviewed, not certified. Item 8 makes it possible for the Windows and Intel jobs
to run without the ARM runner.

`docs/index.html`, `docs/robots.txt` and `docs/sitemap.xml` (the dry-run page)
were written outside this session and were committed with `3f6a6be`; they were
removed again in item 9. No Pages workflow exists in this repository, so nothing
publishes that page from here.

## 6. What remains, separated by kind

**Engineering, blocked only by infrastructure.** The four `macos-15` aarch64 jobs
(build, native, two credential jobs). Nothing in the repository can create hosted
Apple-silicon capacity, and cross-compiling aarch64 on Intel would break the
rehearsal's own check that `rustc -vV` reports the target host. Until those jobs
run, the aggregate fails and the release bundle is incomplete; after item 8 the
Windows, WinGet, Scoop, Intel macOS and Homebrew paths no longer wait on them.

**Engineering, unverified.** The gates fixed in items 2, 3, 5 and 8 need one run
to be called verified.

**Owner/manual, not mine to do.** D1/D2/D3 dogfood on a real account with
recorded redacted results (`docs/OWNER_DOGFOOD.md`); the review and merge of PR
#14; the exact-head re-certification the repository requires after any commit.

**Distribution, explicitly out of scope for this request.** License selection
(the repository has no LICENSE file, which alone blocks crates.io and any public
distribution), the `v0.1.0` tag, draft creation, signed provenance verification,
publication and WinGet/Scoop/Homebrew submissions.

**Deferred by the project's own decision, not failed.** Real-account pilot,
comparator benchmarks beyond the fixture scope, controlled remote mutation,
paid signing/notarization.

## 7. Claims a reviewer should not take on trust

- "45/45 engineering criteria" is the repository's scoped disposition, not a
  proof. Each row cites a named test and a run; spot-check them.
- No live GitHub account has ever been exercised by CI. Every provider test is a
  loopback mock; the CLI refuses live commands under `GITHUB_ACTIONS` before
  reading credentials. "Read-only in practice" is therefore proven synthetically,
  not against the real API.
- The green runs at `0156b53` and `4f689d8` again cancelled the macOS arm64
  jobs, so `assemble` and `native-package-validation` were skipped there too.
- Test counts quoted from earlier runs are per-checkpoint, not current.
- The native DEB/MSI/PKG fixtures contain the same binary twice under two
  versions; they prove packaging lifecycle, not cross-version upgrade of two
  distinct builds.
- The scorecards and handoff contain superseded overlays. `docs/V1_STATUS.md` is
  the current page; treat older counts as history.

## 8. Suggested audit order

1. `docs/V1_STATUS.md` — scope and current state.
2. `docs/PRODUCTION_ACCEPTANCE_SCORECARD.md` — the 58-row register and its scoped
   dispositions.
3. `crates/core/src/lib.rs` and `crates/cli/src/main.rs` — the whole policy and
   command surface; both are short enough to read completely.
4. `crates/core/src/retention.rs` (27 gates) and `github.rs` (transport, pagination,
   partial-evidence rules) — the two places where a wrong default would matter.
5. `ci/feature-contract.json` and `ci/coverage_contract.py` — what CI refuses to
   accept.
6. `.github/workflows/full-ci.yml` and `release-bundle.yml` — the aggregate gate
   and the tag-gated release path.
7. The last five runs on the branch, to confirm the capacity pattern in §4 rather
   than trusting this document.

## 9. Reproduction, read-only

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo build --workspace --release --locked
target/release/repotidy demo --json          # exit 2 = partial, not a crash
target/release/repotidy retention preview --stdin --json
python ci/coverage_contract.py .             # feature-contract gate
```

No command above needs a token. Anything that does refuses to run in CI and
reads a token only from noninteractive stdin.
