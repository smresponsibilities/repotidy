# Implementation evidence

Issue #2 / PR #1: retain the research branch for traceability; no main changes or publishing. Initial dependency-free Rust core/CLI spike, provisional Rust 1.90.0 pin and minimal version-4 lockfile (CI must verify). The CLI intentionally has no account access or remote mutation. Doctor and demo report partial evidence. Native matrix: ubuntu-24.04, windows-2025, macos-15, macos-15-intel, with actual host and execution checks. CI-only native validation, synthetic commands, JSON logs, hashes, and isolated binary copy/removal (not package upgrade proof). Full-SHA action pins, contents read, no persisted checkout credentials. Official references: https://docs.github.com/en/actions/reference/runners/github-hosted-runners ; https://docs.github.com/en/actions/reference/security/secure-use ; https://doc.rust-lang.org/cargo/commands/cargo-generate-lockfile.html ; https://blog.rust-lang.org/2025/09/18/Rust-1.90.0/ .

No tests claimed passed at authoring. Dependency graph check currently rejects external crates; external advisory database and final license review pending. Real inventory/HTTP, SQLite, credential storage, Git/SQLite probe port, extended workflows, competitor comparisons and native packages are pending. Keep all epics open.

## Foundation run verified

Commit 1d62ff844b458c4339083baf65258fc5c2ac8396: [native run 48530848621](https://github.com/smresponsibilities/repotidy/actions/runs/48530848621) completed successfully on all four native targets. All validation steps and uploads succeeded. Artifact IDs: Windows 16399216045, Linux 16399165911, macOS Intel 16398610719, macOS ARM64 16396469867. Job logs retrieved; individual test stdout captured inside artifacts rather than printed. Subsequent runs print synthetic test logs. Still no release/package install, database, competitor or HTTP evidence.

## Issue #3 initial identity/pagination domain

Typed host-qualified IDs, account selection scope, bounded cursor loop, duplicate/invalid path/wrong-host rejection, partial failure preservation. Tests cover synthetic page counts 0/1/100/101/1000, interruption, missing/repeated cursor, budget and scope isolation. This is an in-memory typed mock, not HTTP transport; no real credentials, provider response parsing, persistence, alias history, ETags, timestamps or cache yet. CI pending at authoring. No issue closed.

Run 48531300049 failed all four jobs at rustfmt, before Clippy/tests/build. Actual Linux job 149099108305 logs identified one wrapping change in the mock provider. Applied formatting correction; use is_multiple_of rather than manual modulo to avoid Clippy warning. Rerun required; no pass claimed for that commit.

## Rust primitive validation extension

The formatting failure was corrected at 849709fb986b9451d813b4bb209294990ff4df04; run 48531499682 has successful Windows, Linux and Intel macOS results (15 distinct Rust tests each including one doctest, repeated doc-test command separately); ARM64 was queued at this snapshot. New CI-only disposable Git fixture ports the eight Git assertions and includes an annotated tag. The isolated candidate workspace under ci/spike pins reqwest 0.13.5 and rusqlite 0.43.0, resolves a candidate lock on Linux CI and runs SQLite and loopback HTTP fixtures; candidate does not enter production dependency graph. Lock artifact must be reviewed and committed before calling this a repeatable dependency gate. Native candidate matrix, cargo-deny/advisory check, competing transports and HTTP pagination still outstanding. Action pins upgraded using official release tag commits (checkout v7.0.1 and upload-artifact v7.0.2) to address Node 20 warning. CI pending for new commit.

## Subsequent CI corrections

The ARM64 job from run 48531499682 was cancelled by the following push, not passed. Run 48531978052 failed all four at rustfmt before tests; Linux job 149101428150 identified two formatting corrections in Git fixture. Corrected at 4045448c13bf4df33aac8c0ade6a4bbf5bca2d96. [Native rerun 48532206490](https://github.com/smresponsibilities/repotidy/actions/runs/48532206490): Linux passed as observed; Windows and Intel macOS running, ARM64 queued. [Independent dependency spike 48531978394](https://github.com/smresponsibilities/repotidy/actions/runs/48531978394) resolved candidate dependencies successfully and is executing fixtures; no test pass or reviewed lock yet. Issue #2, #3 and PR #1 updated with evidence comments. No issue closed. Remaining checks must be verified at exact code SHA.

## Native and dependency results confirmed

Run 48532206490 passed all four native platforms at 4045448c13bf4df33aac8c0ade6a4bbf5bca2d96. Run 48531978394 passed all five candidate tests and release build. Artifact 16399830960 lock SHA-256 a07a3b38d2ad424dad2894cbaee6d370fd60f16eb7c3f6357f3679af4570c8d7 independently verified. Prior 14 primitive assertions passed across Rust Linux suites.

## Production dependency integration candidate

Added narrow GitHub.com session-only GET transport (owned repositories, no global coverage claim), actor verification, fixed origin and query pagination, redirect/proxy refusal, bounded response, typed errors and real loopback fixture tests. API version 2026-03-10; see official REST repository and pagination docs. Added first local SQLite schema, workspace tombstones and immutable recipes. No account credential persistence or remote writes. Ledger currently library-only, explicit paths, no secure default path, export or full contribution/obligation schema. Dependency resolution and formatting happen only in CI; bootstrap exports the exact prior spike lock plus derived root lock and formatted files for a follow-up reviewed commit. Normal native CI has a Linux preflight to avoid four identical early failures. Until committed locked validation passes, this is unverified implementation, not a release.

CI bootstrap 48535223655 retrieved the verified spike lock and emitted root Cargo.lock (SHA-256 9106705a7189d7312c2e3498637a1714e32ab6bf9db650db51d264801dcd4f5d) and Rustfmt output. Clippy failed on nested if at github.rs:156; corrected in follow-up without weakening lint. Native preflight on 48535223232 rejected unformatted bootstrap commit; matrix skipped intentionally. Commit exact CI-generated lockfiles and formatting, rerun native validation. No test result claimed for bootstrap. Retain lock export script for provenance; no automatic write credentials or secret logging.
