# V1 status — one page

Authoritative summary as of this branch tip. The long documents below are the
evidence trail; this page is what to read first. If they disagree with this page,
this page is newer and the others are history.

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

One thing, and it is not code: the two macOS arm64 jobs must acquire a hosted
runner. Every run since has lost them to capacity, which fails the aggregate and
skips `assemble`/`native-package-validation`:

- `87d20a3`: Linux, Windows, Intel macOS, security, browser, credentials and all
  six comparators passed; `build (macos-15, aarch64)`, `native (macos-15,
  aarch64)` and both ARM credential jobs were cancelled with "The job was not
  acquired by Runner of type hosted", so `certification` failed and the two
  rehearsal jobs were skipped.
- `655e9c2`: same pattern at 29m40s; `assemble` and
  `native-package-validation` never executed.

Nothing in the repository can create runner capacity, and substituting a
cross-compiled aarch64 binary would break the "built on its own host" property
the rehearsal checks (`rustc -vV` host equality). Re-run or push once
Apple-silicon capacity returns.

### What changed after the review (2026-12-22)

- A pull-request rehearsal now assembles only the target archives that built and
  records `targets_complete: false`, so a starved ARM runner can no longer stop
  Windows, WinGet, Scoop, Intel macOS or Homebrew from being exercised. A release
  path (`workflow_dispatch`/tag) still requires the exact four-target matrix and
  the manifest generator refuses an incomplete bundle unless the manifest says it is
  incomplete. The candidate generator emits only the channels whose archives are
  present and lists the rest as skipped; the native validation records a missing
  platform instead of failing on another platform's runner.
- WinGet: a "Schema header not found" warning is now refused as a defect in the
  generated manifest (the only warning the earlier log actually showed was that
  one); other warnings are tolerated, recorded in the evidence, and the gate still
  fails `0x8A150029` and any other code.
- Homebrew: the standard prefixes (`/opt/homebrew/bin`, `/usr/local/bin`,
  `/home/linuxbrew/.linuxbrew/bin`) are probed before Homebrew is called
  unavailable, and the PATH is extended when one runs; "not run" is still recorded
  visibly in the evidence.
- The rehearsal concurrency group is keyed by the PR's head commit, so a queued or
  re-run job for an older commit cannot pre-empt the current head.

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
