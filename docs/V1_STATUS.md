# V1 status — one page

Authoritative summary as of this branch tip. The long documents below are the
evidence trail; this page is what to read first. If they disagree with this page,
this page is newer and the others are history. The CI tuning loop has its own
[retrospective](CI_RETROSPECTIVE.md).

## What RepoTidy is in V1

Read-only against GitHub, local-first, no cloud and no AI dependency: bounded
inventory (REST and fixed GraphQL), authored-PR attention with exact-head
checks/reviews/threads/stacks, a local SQLite upstream ledger with immutable
recipes and portable exchange, read-only release observations across GitHub
Releases, WinGet, Scoop, Homebrew and crates.io, explicit registered-root local
discovery, selected-component encrypted capture with independent rehearsal,
fail-closed retention preview, and CLI, Ratatui TUI, fixed read-only MCP and an
offline HTML report.

Deliberately absent: any automatic deletion, any remote mutation transport, any
package submission, any global-coverage or complete-backup claim.

## Where the engineering gates stand

- [Production acceptance scorecard](PRODUCTION_ACCEPTANCE_SCORECARD.md) records
  45/45 engineering criteria accepted inside the locked synthetic V1 scope, with
  five owner/distribution criteria open and eight deferred outside V1. Those are
  the scorecard's scoped dispositions; no status above is inherited by a later
  revision without its own run.
- Five owner/distribution criteria (2.5, 7.3, 7.4, 13.2, 13.5) and the eight
  deferred ones (5.4, 7.2, 10.5, 12.1–12.5) are not engineering gaps. They need
  an owner decision, a licensed artifact, a consented pilot or separate
  authorization for controlled mutation.
- Every certification claim names an exact commit. A green run at one commit
  never certifies a later one, including a documentation-only successor.

## Release path

[V1 release gate](V1_RELEASE_GATE.md) is the procedure. The rehearsal
(`.github/workflows/release-bundle.yml`) builds four native archives, verifies
inner and outer hashes, assembles `SHA256SUMS` plus a manifest, then exercises the
exact archives and package channels on hosted runners. Provenance attestation and
draft creation run only on a manually dispatched `v<version>` tag whose commit is
the certified `main` commit, and draft creation additionally requires an explicit
`create_draft` input and a license file.

Two gates in that rehearsal are easy to get wrong, and both are now explicit:

- WinGet validation returns `0x8A150028`
  (`APPINSTALLER_CLI_ERROR_MANIFEST_VALIDATION_WARNING`) for a manifest that
  validates with warnings. Only 0 and that code are accepted, the
  "Manifest validation succeeded" text is required, and a validation *failure*
  still aborts. The install, launch and uninstall assertions are unchanged.
- A `brew` entry on `PATH` is not proof of a usable Homebrew. The rehearsal
  probes `brew --version` and, when it does not run, checks formula syntax and
  URL/digest binding instead of claiming an installation.

Never treat the CI fixture MSI/PKG/DEB or portable archives as release installers,
and never publish a draft without independently re-verifying `SHA256SUMS` and the
attestations.

## What is left on the engineering side

Only hosted macOS ARM64 runner capacity. Every code path that has run is green;
each red gate on `cc9584b` is a cancelled `macos-15` aarch64 job:

- `87d20a3`: Linux, Windows, Intel macOS, security, browser, credentials and all
  six comparators passed; `build (macos-15, aarch64)`, `native (macos-15,
  aarch64)` and both ARM credential jobs were cancelled with "The job was not
  acquired by Runner of type hosted", so `certification` failed and the two
  rehearsal jobs were skipped.
- `655e9c2`: same pattern at 29m40s; `assemble` and
  `native-package-validation` never executed.
- `532ed98`: capacity returned; see the run record below.
- `cc9584b`: `release-bundle`'s ARM64 build cancelled at 15m 0s; `full-ci`'s
  `native (macos-15)` and both `macos-15` credential jobs cancelled at 18m 18s,
  15m 43s and 15m 1s. `certification` then reported `native: abandoned`,
  `credentials: abandoned`, everything else `success`, and failed on its own
  rule that a cancelled family does not certify. Every job that ran passed. The
  WinGet product-code uninstall still has not executed.

### Second round after the review (2026-12-22, `46aa72f` onward)

- A partial rehearsal is now unmistakable: `assemble` emits a `::warning::`
  naming the missing targets, and both `assemble` and every
  `native-package-validation` job write a coverage table (status, targets
  present, targets absent) to the run's step summary. A green check on a partial
  bundle is not a full-matrix pass.
- WinGet is strict again: `0x8A150028` passes only when every
  `Manifest Warning:` line is readable and matches an explicit allowlist, which
  is empty today. Any unallowlisted warning, or a warning exit with no readable
  `Manifest Warning:` line, fails the gate and its text appears in the job log.
  If the rehearsal reports an unavoidable warning, add that exact text to
  `WINGET_TOLERATED_WARNINGS` in `ci/channel_smoke.py`.
- Homebrew: the formula now declares only the Unix platforms present in the
  bundle, so an Intel runner can install its own formula while the ARM runner is
  starved. When a Homebrew is found, `HOMEBREW_PREFIX`, `HOMEBREW_CELLAR` and
  `HOMEBREW_REPOSITORY` are taken from its own `brew shellenv` if unset, since
  the hosted Linux image does not evaluate `brew shellenv`; the layout is not
  assumed (`HOMEBREW_REPOSITORY` is the prefix itself on Apple Silicon, but
  prefix/Homebrew on Intel and Linux). Missing Homebrew on a GitHub-hosted runner
  (`GITHUB_ACTIONS=true`) is a hard failure instead of a quieter pass; only a
  local run records "not run".
- The dry-run page (`docs/index.html`, `docs/robots.txt`, `docs/sitemap.xml`) was
  removed from this repository and from PR #14. Its canonical URL is
  `https://shivammahajan.com/repotidy/`, so it belongs to the site repository;
  `docs/` here is engineering documentation, not a webroot. It was added in
  `3f6a6be` and removed in the next commit; the page itself lives in the
  RepoTidy Dry Run project.
- `1ca2666` failed its preflight in 6 s on the new partial-bundle test, which
  wrongly expected WinGet files in a bundle with no Windows archive; the
  generator itself was correct. Fixed in the next commit, which also moves the
  Homebrew prefix variables to `brew shellenv` output.
- `532ed98`: preflight, all four `build` jobs (including `macos-15` aarch64),
  `assemble`, `cargo-package-rehearsal` and `native-package-validation` on
  Linux, Intel macOS and ARM macOS all passed — Homebrew installed and ran on
  all three Unix platforms, against the **full** multi-arch formula, because all
  four archives were present. The `on_intel`-only partial formula is covered by
  the preflight unit test only, not by a live Homebrew install. Only
  `native-package-validation` on `windows-2025` failed: `winget uninstall
  --id RepoTidy.CIBundle --exact --source winget` exited `0x8A150014`
  (`APPINSTALLER_CLI_ERROR_NO_APPLICATIONS_FOUND`) after the install and the
  binary verification had passed; `scoop-release` had already passed in the
  same job. The fixture now finds the installed package's Apps and Features
  entry by `WinGetPackageIdentifier` and uninstalls by its product code with
  `--purge`, which is the key winget itself records for a portable install.
  `provenance` and `draft-release` are skipped on a PR.
- Next commit — a cancellation-aware guard and `shellenv sh`: `assemble` now
  runs under `!cancelled()` with `needs.preflight.result == 'success'` and
  accepts a PR build result of `success` or `cancelled`, so a starved ARM64
  runner produces a partial rehearsal instead of skipping it, while a failed
  build still skips. `native-package-validation` has its own
  `!cancelled() && needs.assemble.result == 'success'` guard, because without
  a status check function its implicit `success()` walks the whole needs chain.
  The rehearsal now asks `brew shellenv sh` explicitly (valid shells per the
  man page: `bash|csh|fish|pwsh|sh|tcsh|zsh`), so a fish or csh `$SHELL` cannot
  change the syntax the parser reads. `provenance` and `draft-release` keep
  their strict conditions.

## What the owner still has to decide or do

1. Select the project license. The repository is unlicensed today, and that alone
   blocks crates.io and any public distribution. Dependency licenses are not a
   project license.
2. Run D1/D2/D3 locally per [owner dogfood](OWNER_DOGFOOD.md) and record only
   redacted results. CI substitutes for none of it.
3. Review and merge on a green exact-head run, then confirm the post-merge `main`
   push run passes.
4. Tag `v<version>` at that certified commit and dispatch the release workflow,
   optionally with draft creation; verify the published assets before publishing
   the draft.
5. Decide separately whether to submit WinGet/Scoop/Homebrew proposals, and
   whether any mutation capability ever ships. Both stay blocked otherwise.

## Superseded statements

These are historical registers, not current status: [product completion
acceptance](PRODUCT_COMPLETION_ACCEPTANCE.md) (the initial per-checkbox pass),
[engineering status](ENGINEERING_STATUS.md) (chronological run log), and the
dated overlays inside the scorecard and the [handoff](HANDOFF.md). Do not quote a
count from them without checking the newer disposition in the scorecard.

## Outgoing branch note

`feat/release-distribution-dispatch` (PR #15) was closed on 2026-12-22: it
predates the tag-gated release design and would revert parts of it if merged, and
its three failing checks were the two rehearsal defects described above. The
closing comment records both. Reopen only to redo that design on the current base.
