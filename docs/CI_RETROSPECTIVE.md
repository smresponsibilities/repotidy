# CI rehearsal retrospective

A one-page record of the CI tuning loop on PR #14: why the pushes happened,
what the gates caught, and what is still open. It replaces no status page;
[V1_STATUS.md](V1_STATUS.md) remains the current one.

## What the loop was really about

After the generator defects were fixed, every red gate traced either to a gate
that was too strict for a hosted runner outage, or to GitHub-hosted macOS ARM64
capacity: jobs end after 15 to 32 minutes with "The job was not acquired by
Runner of type hosted even after multiple attempts". No red gate since `532ed98`
has been a Rust, Python, or packaging failure.

## Defects the rehearsal caught and that were fixed

| Symptom | Cause | Fix | Evidence |
| --- | --- | --- | --- |
| `winget validate` aborted a valid manifest | exit `0x8A150028` means *validated with warnings*; the gate expected `0` | accept `0` or the documented warning code, require the "Manifest validation succeeded" text; later also require every `Manifest Warning:` line to match an explicit allowlist, empty today, and to be readable | `532ed98` `winget validate` and install passed on `windows-2025`; `0x8A150014` was a different failure (below) |
| A test could only pass | `verify_binary(binary, binary)` compared a binary with itself | removed, with a comment recording why | earlier commit `aac3504` in the summary, reworked since |
| "Homebrew present" meant "on PATH" | a stale shim returns non-zero; a standard prefix may be off PATH; `$SHELL` selects the syntax | probe `brew --version`, then the standard prefixes, then `brew shellenv sh`; record "not run" only locally and fail closed on hosted runners | `532ed98`: Homebrew installed and ran on Linux, Intel macOS and ARM macOS |
| One starved platform blocked every package channel | `assemble` required all four archives; `native-package-validation` waited for it | a PR rehearsal assembles the archives that built and records `targets_complete: false`, with a `::warning::` and step-summary table; a release path stays strict; candidates are emitted only for present archives | `532ed98` `assemble` passed and produced the full four-target bundle |
| Portable WinGet installed but `uninstall --id` found nothing | a portable install is keyed by a product code built from the package id and its source (`PortableFlow.cpp`) | locate the Apps and Features entry by `WinGetPackageIdentifier` and uninstall by `--product-code <key> --purge` | `532ed98`: install and binary verification passed; uninstall exited `0x8A150014` (`APPINSTALLER_CLI_ERROR_NO_APPLICATIONS_FOUND`) |
| `assemble` skipped when one build leg was cancelled | a matrix job's `needs` result for a cancelled leg did not evaluate as `'cancelled'` under either the `always()` or `!cancelled()` guard | not fixed: accepting `'failure'` on a PR would also run partial validation after a genuine compile failure | `cc9584b` and `994f651`: `assemble` skipped in both |

## What the runs showed

- `532ed98`: preflight, all four `build` jobs (including `macos-15` aarch64 in
  2m19s), `assemble` and `cargo-package-rehearsal` passed;
  `native-package-validation` passed on Linux, Intel macOS and ARM macOS with
  Homebrew installed and run on all three against the full multi-arch formula;
  Windows failed only at the product-code uninstall described above. Homebrew
  passed in the same job after Scoop (`run_channels` runs each channel
  independently and reports only failures).
- `cc9584b`: every job that ran passed. Five `macos-15` aarch64 jobs were
  cancelled (15m0s, 15m1s, 15m43s, 18m18s), so `certification` reported
  `native: abandoned`, `credentials: abandoned` and failed on its strict rule
  that a cancelled family does not certify.
- `994f651`: 26 passed; `build (macos-15, aarch64)` cancelled at 32m27s and
  `credentials / native-desktop (macos-15)` at 29m19s; `native (macos-15)` was
  still queued; `assemble` skipped again. One `macos-15` job did acquire a
  runner (`application-native`, 2m7s), so capacity is intermittent, not gone.
- Reruns of the cancelled ARM builds (`158041750283` on `cc9584b`,
  `158117051285` on `994f651`) were cancelled again with the same message.

## Lessons

- A run whose only cancels say "not acquired by Runner" reports capacity, not
  code. Read that before treating a red gate as a regression.
- Gates that cannot express "capacity-cancelled" stay red through such an
  outage: `certification` fails on a cancelled family and skips when all jobs
  ran but `assemble` was skipped.
- The fail-closed gates were worth their strictness: they found real defects in
  our own generators (schema header, self-comparison, missing product-code
  uninstall), which would otherwise have shipped as green.
- Docs-only commits under `docs/` that are not listed in the workflow path
  filters (`V1_STATUS.md`, this file) trigger no CI, so they are free.
- A retry job (`ci/retry_cancelled.py`) closes each pull-request run in both
  workflows: through the API it reruns each job cancelled on its first attempt,
  once. It never retries a failed job, never retries a job that already ran
  twice, and does nothing on dispatch or tag runs; a read-only token prints
  and exits 0. At `bdf75fe` both retry jobs ran and passed (7s each), with two
  defects visible in their logs: release-bundle decided `retry` for
  `158146541890` correctly and then got `403 Forbidden` on the rerun POST,
  and full-ci decided `failed` because `certification` (a derived summary)
  failed after its cancelled families. The follow-up prints the 403 response
  body and takes derived job names from `RETRY_IGNORED`
  (`certification,retry` and `provenance,draft-release,retry`). Why the
  GitHub token with `Actions: write` gets 403 on a job rerun is still unknown;
  its body will say.

## Still open (owner decisions)

- Accept `needs.build.result == 'failure'` on PRs (partial validation then
  also follows a real compile failure, which stays red on `build`), or leave the
  guard to a `needs`-free assembly.
- Whether `certification` should treat capacity-cancelled families as done.
- D1/D2/D3 owner dogfood, the license, the merge of PR #14, the `v0.1.0` tag,
  and publication.

## Evidence index

- `532ed98`: release-bundle run 51166222419 (Windows job 158027576408).
- `1ca2666`: release-bundle run 51165201601 (preflight job 158020538830).
- `cc9584b`: full-ci run 51171326564; release-bundle run 51171326595
  (attempt 2).
- `994f651`: full-ci run 51193110687; release-bundle run 51193110315.
