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

## Read-only CLI and next-action domain candidate

Added explicit noninteractive session-token scan CLI with JSON, safe scope/failure output and CI live-scan hard block. Real loopback test coverage expanded for 0/1/100/101/1000 repos, repeated pages and duplicate links; invalid continuation preserves accepted rows. 304 is cache miss, oversized response distinct. Added pure exact-head PR action classifier (no provider discovery yet), evidence source, age and actor distinctions. New dependency security workflow uses verified cargo-deny 0.22.2 archive digest, strict advisories, licenses and sources. Project license remains undecided; publish=false. Removed temporary lock bootstrap trigger after committing generated lockfiles. Native preflight emits formatted source on failure for review; no write access. [preserve-ci] push permits outstanding native dependency validation to finish rather than cancelling completed work. New tests pending.

## Release obligation policy candidate (#6)

Pure typed release/channel/asset state evaluator separates observed publication, external submission and native installation; validates identity, architecture, exact SHA-256, freshness, stable vs prerelease policy and duplicate uncertainty. Manual and automatic update decisions preserve unknowns, explicit exception and previous rejection. Exact non-semver version strings are supported; no inferred ordering. This is a policy engine only: WinGet adapter, persistence, release API, CLI and real package validation remain pending. Five fixture tests added. Earlier native dependency run 48535586484 passed Linux and ARM64 with 26 distinct tests each, zero failed/ignored; other two native jobs still executing at last observation. Security run 48536344010 passed advisory, license and source policy, artifact 16400749234; two unused license allowances warned (not advisory findings). No release or external submission.

Native run 48535586484 passed all four targets at fbba3b7e3a4e40248879d08397958e45770e9df0: 26 distinct tests each, zero failed or ignored, release binary and smoke artifacts. Artifacts Windows 16401595651, Linux 16400773551, Intel macOS 16400309712, ARM64 16400059471. Subsequent feature commits failed only preflight rustfmt (48536343885 and 48536855018); full native matrix intentionally skipped at those commits. Apply exact formatted source exports from latest CI preflight, rerun locked checks. Security gate succeeded independently at same dependency lock. No test pass claimed for later feature code until rerun.

Run 48537088477 passed locked preflight, then Linux Clippy failed at attention.rs:207 (nonminimal_bool). Apply equivalent is_none_or predicate, retain strict lint. No runtime test failure was observed; tests did not execute on that Linux job. Subsequent native rerun required.

Run 48537420019 failed rustfmt only after the Clippy predicate fix: brace placement at attention.rs:207. Applied exact CI diff; rerun required. No tests executed in the skipped matrix.

## Incremental observation candidate (#3)

Added in-memory ETag cache confined to a single authenticated provider object (never persisted or reused across sessions); validates entity tags, reuses only matching 304 pages, clears cache on HTTP/transport failure, preserves explicit partial errors. SQLite historical snapshots use a distinct application ID and account/selection/timestamp keys; immutable records, idempotence, conflict and corruption rejection. Historical rows never prove current authorization or deletion. Explicit local path only, no secure default path yet; no CLI snapshot wiring or persisted ETag reuse. Native CI tests pending. Existing contributor ledger is separate; contribution event schema remains to be implemented.

## Contribution history candidate (#4)

Ledger schema v2 adds stable upstream PR/product/workspace association and immutable typed contribution events. Repeated same event is idempotent, conflicting identity rejected, head SHA validated, old workspaces retained and two products reuse independent upstream recipe. New databases get v2 with application ID; legacy v1 databases are explicitly refused with MigrationRequired until an independently verified backup/migration path is implemented. No silent migration or deletion. Two new tests; native CI validation pending. Full provenance, secure path, export/import, rule revision/rejection schema remain open.

Added bounded 128-page session cache and canonical identity deserialization; malformed IDs rejected even when loaded from JSON. Added CI-only candidate workflow, which exports actual rustfmt output and runs strict lint plus tests on formatted candidate even if lint fails. This is not a native release gate: exact formatted files must be reviewed/committed and normal native CI rerun. Latest earlier code dfc29ce passed Linux (39 unique tests, zero failed/ignored; artifact 16403231443); other platforms pending at this observation.

## Candidate and native verification

Native run 48537859053 passed all four targets at dfc29ce (39 distinct tests per target, zero failed/ignored). Candidate 48538568730 passed strict Clippy and tests on CI-formatted cfb39bf source; native preflight 48538568724 failed rustfmt only and skipped matrix. Commit exact CI-exported formatted source and rerun normal native checks; candidate result is not an exact committed native result.

## Backup and explicit migration candidate (#4, #9)

Added exclusive-destination online SQLite backup with bounded backup steps, integrity and foreign-key checks, schema verification and read-only reopen. Explicit v1 migration uses an immediate writer transaction plus separate read connection for consistent committed backup; exact legacy schema comparison, no automatic migration, no destination overwrite. Failure rolls back source transaction; a failed backup may leave a partial file and is not marked valid. Caller chooses private destination directory; hardened no-follow/path race and platform ACL management remain open. Three fixture tests for WAL preservation, refusal, and contribution restore. Candidate CI only until exact native validation. No real user database touched.

## Explicit historical inventory CLI (#3)

Added opt-in snapshot persistence after a live scan and separate read-only historical retrieval scoped by explicit GitHub actor/selection. Historical JSON always reports historical completeness and live_authority=false; exit is partial rather than success. Missing database is never created by history. CI live scan is blocked before opening a snapshot path. Explicit caller-controlled database path only; no automatic credential store or private default directory. Candidate validation pending.

## Authored external PR discovery (#5)

Added real read-only GitHub search and PR detail adapter, including external upstreams whose fork/head repository is deleted. Stable upstream/PR/author IDs, canonical GitHub API path validation, fixed GET endpoints, search 1,000-result cap and incomplete/unstable count detection, independent detail budget, duplicate refusal, null mergeability, preservation of already observed PRs. Search-index traversal never proves absence. Official references https://docs.github.com/en/rest/search/search and https://docs.github.com/en/rest/pulls/pulls . Four loopback tests authored; candidate CI pending. No live account requests in CI, no checks/review/thread reconciliation or CLI wiring yet.

## WinGet manifest provenance adapter (#6)

Implemented read-only exact package/version directory observation pinned to microsoft/winget-pkgs master commit; validates safe path, canonical case, file names, duplicate identities and Git blob SHA. Separates manifest file presence from publication and installation; 404 remains an error, not proof of absence. No installer execution or YAML parsing, no registry publication or install evidence, no PR submission. Official Microsoft authoring layout and GitHub contents limits checked; inspected actual public repo at 65f2e41fda09ccfbff98f8592cd6e162518d1ca2, Microsoft.WindowsTerminal parent had 69 entries including nested Preview. Three fixture tests authored. References https://learn.microsoft.com/en-us/windows/package-manager/package/repository and https://docs.github.com/en/rest/repos/contents . Candidate CI pending.

## Native and candidate verification

Native run 48541681050 completed successfully on all four targets at 949bd92 (47 distinct tests per target). Linux candidate runs: 48541896495 backup/migration (50 tests), 48542135284 historical CLI (53 tests), 48542498775 authored PR discovery (57 tests), 48542809101 WinGet provenance (60 tests). All four passed strict Clippy and tests, no failed/ignored tests. All candidates use CI-formatted source; this commit applies the exact exported source from final candidate. Exact native rerun still required. Issues #3, #4, #5, #6 and #9 updated. No release, account scans, installer downloads or real database migrations.

Native run 48543209945: Linux passed; ARM64 failed one Git fixture before executing that fixture body, because concurrent tests produced the same PID/time-based temp path (AlreadyExists at git_fixture.rs:24). Replaced timestamp directories with already-locked tempfile random exclusive directories and RAII cleanup; added three repeated parallel Git fixture runs on every native target. No weakened assertion. Other two native jobs were still running when inspected.

## Exact-head PR evidence candidate (#5)

Added bounded REST check runs, combined commit status and review observations, canonical paths, stable identity and final PR-head revalidation. Failure ownership stays unknown; all-green observed checks cannot establish required checks. Latest decisive per-reviewer state considered; current-head collaborator/member/owner change requests retained; dismissals and stale reviews cannot produce readiness. Truncated responses fail closed; resolved thread and branch protection/required check coverage deliberately remain unknown. Three loopback tests. Candidate CI pending. No GraphQL or remote mutation.

## Preliminary retention decision candidate (#8)

Added typed 27-gate fail-closed retention policy, explicit hard/positive protection precedence, four-state verdicts, strict optional N/A justification, scope/freshness/duplicate checks and order-independent structural evidence binding. Any changed head, revision, evidence or expired decision invalidates matching; no cryptographic plan digest or mutation approval yet. Four tests cover every gate independently, protection precedence, invalid scope/duplicates/N/A and invalidation. Actual local/remote deep-scan producers, machine registry, signed plan and backup artifacts remain open. No deletion or local pruning code.

## Local Git evidence parsers (#8)

Added bounded byte-oriented parsers for Git status porcelain v2 -z and worktree list porcelain -z, preserving opaque paths, untracked/ignored records, staged/unstaged/conflicts, rename source, submodule change and lock/prune/detached flags. Malformed/truncated/duplicate evidence fails closed. Real existing Git fixture now feeds production parsers; three new synthetic parser tests. No arbitrary repository process execution or machine registry yet; clean observed status is not proof of comprehensive local safety. Candidate CI pending.

## Candidate verification and native correction

Linux candidate runs 48544154727 (63 distinct tests), 48544378871 (67), and 48544652142 (70) passed strict Clippy and all tests, no failed/ignored. Final run includes production porcelain parsers applied to actual disposable Git output, alongside exact-head and retention fixtures. Apply exact CI-exported Rustfmt source and rerun normal native validation. Previous 60-test native run 48543209945 passed Linux and Windows, failed ARM64 due fixture directory collision (fixed 94b5514), Intel still running when inspected. New native matrix must demonstrate the three repeated parallel Git fixture runs. Intermediate pending native runs may have been superseded under concurrency; do not count them as passes. No remote mutation, local user repository execution or deletion authority.

## Repository backup evidence (#9)

Added streaming SHA-256 artifact verification using already-locked ring 0.17.14 (direct dependency, no new package version), bounded exact all-ref parsing and source-before/source-after/restored equality checks. Disposable Git fixture invokes actual bundle create/verify, mirror restore and fsck; production evidence verifier is fed those outcomes. Untracked, LFS and forge metadata coverage deliberately remain false. This is not yet a production capture orchestration, authenticated encrypted archive or restore of user repositories. Caller-provided Git check results are not trusted process attestation; path race hardening and private staging remain pending. Three tests authored. CI candidate and dependency security recheck required.

## Registered-root discovery candidate (#8)

Added opt-in bounded filesystem marker discovery, explicit absolute existing root, protected subtree exclusions, symlink/reparse-point refusal, path containment, recursion/entry budget, deterministic result ordering and partial warnings. Detects ordinary .git, linked-worktree marker file and bare repository marker without reading config or executing Git. Stops at candidate worktree boundaries; nested clones require explicitly registered roots. Marker detection is not verified Git identity. Network mount detection, race-safe descriptors, Windows ACL and full machine registry remain pending. Three test functions (symlink fixture Unix-only, explicitly platform-scoped), actual Git identity validation not claimed. Candidate CI pending.

## Read-only observation CLI integration (#5 #6)

Exposed authored PR discovery and pinned WinGet manifest observation via explicit session-token stdin commands, shared authentication helper, strict package/version prevalidation and redacted failures. All live commands blocked in CI before credential reading. Manifest output always partial, not publication/install proof. Two CLI integration tests. Real account execution, native credential storage, PR evidence CLI and persistent obligation reconciliation still open. Candidate CI pending.

## Verified native and candidate results

Native run 48544998097 at 86dd012 passed all four platforms with 70 distinct tests each plus three repeated Git fixture stress runs; ARM64 collision fixed. Artifacts Intel macOS 16405653098, ARM64 16405288284, Windows 16405283326, Linux 16404443397. Linux candidate runs 48545601086 (73 tests), 48545826687 (76), and 48546006136 (78) all passed strict Clippy and tests. Unix-only symlink test explicitly platform scoped; Windows expected one fewer applicable test. Security run 48545601060 passed after adding already-locked ring direct dependency. Exact CI-exported formatted sources committed; native rerun required. No license selected: public repository currently unlicensed, publish=false until explicit owner choice. No token, real user repository scan or mutation.

## Remote deep observation (#8)

Added bounded credential-visible repository identity and ownership verification, branch/tag refs, release/fork/deployment/workflow IDs, Pages metadata, open PR observations (all authors on own/parent/source repositories), final identity revalidation. One page per family; full page or Link is partial, accepted positive rows remain even on subsequent failure. No absence claim, no network-wide coverage, no proof of unique work or required scope. Three loopback tests authored. Native and candidate CI pending. References: https://docs.github.com/en/rest/pulls/pulls and https://docs.github.com/en/rest/repos/repos .

## Evidence-bound plan digest (#8)

Retention policy v2 binds each observation to stable target ID, exact head, scope and revision. Mismatched evidence blocks; canonical sorted input SHA-256 includes policy version and domain separation. Only preliminary candidates receive digest; matching requires exact input/digest and freshness. Positive remote observations add hard protection despite partial coverage, never mark an absence gate as pass. Digest is not a signature or approval; trusted producer attestation still pending. Two additional tests. Candidate validation pending.

## Synthetic scale regression (#8)

Added CI-only measured 10/100/1000 synthetic inventory + retention workloads, exact page request counts, per-workload microsecond measurements, plan digest generation and protection assertions. Fourth-request rate-limit fixture retains 300 of 1000 rows and marks partial. Synthetic only, no real GitHub request latency or competitor performance claim; no arbitrary timing threshold. Two tests authored. Candidate CI pending.

## Verified native and candidate evidence

Native 48546372037 passed all four platforms at 07383df (78 distinct tests on Linux/macOS, 77 on Windows because Unix-only symlink fixture; zero failed/ignored); artifacts Linux 16406530021, Windows 16407120202, ARM64 16405579569, Intel 16406265572. Earlier native 48544998097 passed 70 tests on all four and stress runs. New Linux candidates 48548295224 (81), 48548465806 (83), 48548815233 (85) passed strict Clippy and tests, zero failed/ignored. Exact CI-formatted files applied; native rerun required.

Measured Linux candidate workload (debug synthetic only; no provider latency):
```json
RT_SCALE_PARTIAL {"requested":1000,"retained":300,"requests":4,"complete":false}
RT_SCALE {"size":10,"requests":1,"scan_us":38,"retention_us":3607,"preliminary":9,"protected":1,"scope":"synthetic"}
RT_SCALE {"size":100,"requests":1,"scan_us":434,"retention_us":32944,"preliminary":90,"protected":10,"scope":"synthetic"}
RT_SCALE {"size":1000,"requests":10,"scan_us":3868,"retention_us":329055,"preliminary":900,"protected":100,"scope":"synthetic"}
```

Remote observation only first page per family, full page/Link partial; no global coverage, no proof of deletion safety. Retention digest is not approval. No real account scans or mutation.

## Bounded remote pagination (#8)

Replaced first-page-only remote dependency enumeration with up to ten pages per family including workflows. Validate next Link origin, canonical path or verified numeric repository alias, exact query and page; reconstruct request rather than following server URL. Full page without Link probes next page. Preserve accepted rows on errors, reject duplicates across pages, detect changed workflow totals; never infer network-wide absence. Tests cover alias, later-page rate limit, duplicates and later-page refs. No global wall-clock budget or wider fork-network traversal yet. Candidate pending.

## Wider fork-network evidence (#8)

Added explicit bounded expansion of up to 20 source-listed visible sibling forks, verifying target owner, stable source and each sibling's identity/source relation before querying all-author open pulls. Retain positive cross-fork PR evidence, expose member budget and partial warnings, never claim network absence. Also added fixed-origin credential transport validation at endpoint and request boundaries. Three loopback tests authored. Nested/private/unlisted forks, whole-operation time budget, rate-limit scheduling and persistent evidence producers remain open. Candidate CI pending.

## Verified continuation

Native run 48549214580 completed 4/4 at 48eca9f. Linux candidate 48550933717 passed strict Clippy and 90 distinct tests, zero failed/ignored, covering pagination and sibling fork observations. Native preflight 48550933740 failed only formatting; matrix skipped. Applied exact candidate CI-exported formatted files; full native regression required.

## Shared session budgets and quota stop

Added configurable transport-wide request and monotonic deadline budget, default 256 attempts/120 seconds (authentication included), maximum 2048/900 seconds. Every adapter shares the same budget, request timeout bounded by remaining duration. Rate-limit responses (429, explicit 403 Retry-After or exhausted remaining header, including 200) stop the session without sleeping or retrying; accepted rows preserved. Deep/network request counts now derive from actual transport attempt deltas. Generic 403 without headers remains Forbidden (secondary-limit body is not read). No persistent cross-session rate-limit state; caller must follow provider reset/retry guidance before creating another session. Tests include shared budget, successful last quota, expired deadline and changed pagination rate-limit fixture. Candidate pending. Reference https://docs.github.com/en/rest/using-the-rest-api/rate-limits-for-the-rest-api .

## Explicit dependency CLI (#8)

Added inspect OWNER/REPO ID and network OWNER/REPO ID MEMBERS commands, explicit stable IDs and bounded selection, shared input validation before reading session credentials; all live commands remain blocked in CI. Successful observation always returns partial (not global absence), includes request progress; existing scan/pulls/manifest successful outputs expose request progress. One CLI integration test exercises invalid input and CI refusal. No destructive commands. Candidate pending.

## Transport retry and cooldown evidence

Disabled reqwest 0.13.5 default protocol-NACK retries with explicit never policy so request accounting is not bypassed by the library. Added only numeric single-valued Retry-After seconds and X-RateLimit-Reset epoch hints in session progress JSON, never server error bodies; no auto retry/resume. A completed body received beyond the session deadline is refused. Blocking I/O cancellation is not a hard real-time guarantee; a timed-out read remains unavailable. Generic headerless 403 stays Forbidden, and no cross-process cooldown persistence exists. One regression test. References https://docs.rs/reqwest/0.13.5/reqwest/retry/fn.never.html and https://docs.github.com/en/rest/using-the-rest-api/rate-limits-for-the-rest-api . Candidate pending.

## Verified transport candidate

Candidate 48554040640 passed strict Clippy and 95 distinct Linux tests, zero failed/ignored. Exact formatted files recovered from CI export. Prior native run 48553184059 at 8404d4f passed Linux and Windows; macOS Intel running and ARM64 queued. New exact native regression required. No live account scans or mutations.

## SQLite schema and explicit-path hardening (#4)

Shared DB guard rejects linked/reparse-point database and journal sidecars, Unix hard links, opens SQLite with NOFOLLOW, reserves new Unix files mode 0600 without overwriting, disables trusted_schema, and validates exact known schema objects for v2 ledger and v1 snapshot read/write opens. Ledger integrity and snapshot quick-check performed before use. Canonicalizes explicitly selected parent; caller must still control parent, Windows ACL/Unix ownership checks and race-free sidecar handling not established. Existing broad-mode files not silently chmodded. Four new test functions (one Unix-only). Candidate pending. References https://sqlite.org/pragma.html and https://docs.rs/rusqlite/latest/rusqlite/struct.OpenFlags.html .

## Credential boundary and bounded secret input (#3)

Directly use already-locked zeroize 1.9.2 (no new dependency version) for owned token input and temporary authorization construction. Bounded 4096-byte ASCII token, optional single LF/CRLF, no Debug/Clone/serialization; read failures block. Added explicit stable actor/selection credential slot and source trait, authenticated actor match before binding selection, no plaintext/alternate-account fallback. Four tests (bounded input, slot isolation, identity binding, locked source). HeaderValue/HTTP/TLS copies are not guaranteed zeroized. Native backend not implemented or tested; reviewed keyring 4.2 v1 versus 3.6.3 feature defaults, must explicitly select OS store and test isolated real store without mock fallback before adoption. References https://docs.rs/crate/keyring/latest and https://docs.rs/crate/keyring/3.6.3 . Candidate and dependency security recheck pending.

## Isolated native credential dependency feasibility (#3)

Separate non-publishable workspace pins keyring 4.2.0 v1 and existing zeroize 1.9.2, Rust 1.90. Linux CI resolves candidate lock and runs independent processes against a private D-Bus/gnome-keyring fixture (separate HOME and XDG_RUNTIME_DIR), absent/write/read/account isolation/delete/absent with synthetic fixture only. No application dependency change or OS user secret access. This tests real persistence rather than in-process mock fallback. If Linux passes, capture exact lock/security review, then Windows and macOS isolated native gates; unsupported/unavailable store must fail closed. No native integration claimed until tested. Candidate lock not yet committed; CI-generated evidence required.

## Verified database and credential candidate results

Linux CI 48554986436 passed 99 distinct tests and strict Clippy. Linux CI 48555331100 passed 103 distinct tests and strict Clippy, no failed/ignored; dependency security 48555331047 succeeded. Exact CI-formatted Rust source applied from 48555331100; intervening commit 369cbd1 only adds isolated credential spike and docs, no application source changes. Older native run 48553184059 passed Linux and Windows but both macOS jobs cancelled; do not count as four-platform pass. Latest exact native regression required. Separate real Secret Service feasibility run 48555716620 in progress; not part of app dependency graph or certification. No native store integration, real account tests, or release.

## Native credential feasibility: Linux passed

Run 48555716620 at 369cbd1 completed successfully. Actual logs show 130 packages resolved to Rust 1.90 compatible versions, keyring 4.2.0 compiled, five separate fixture process step markers and RT_NATIVE_CREDENTIAL_ROUNDTRIP_OK. Artifact 16410647052 includes lock, metadata, build/native logs. This establishes disposable real Secret Service persistence and account separation, not app integration. Capture exact candidate lock and review 130-package graph before adoption; native Windows/macOS isolated tests pending. Root dependency security 48555331047 does NOT cover this separate workspace. Native app regression 48555878164 pending. No live credentials used.

## Offline browser-readable product report

User requested browser testing comparable to other products. RepoTidy is currently a CLI, so added an actual offline HTML report command for synthetic and historical inventory; no fake desktop screenshot. Escaped untrusted content, restrictive CSP, no scripts/network or remote mutation, historical/partial authority banner, create-new output with private Unix mode. Browser CI will execute the release binary to generate and inspect the report. Two tests authored. No live dashboard or browser credential access.

## Full CI expansion requested

Browser workflow uses Playwright 1.56.0 and actual release CLI generated report across Chromium/Firefox/WebKit desktop and mobile viewport, assertions for partial authority, content, no external requests/script/page errors, and screenshot artifacts. Native workflow now verifies portable ZIP extraction/hash/launch/report/removal on all four platforms, and real disposable Linux DEB build/install/launch/remove. Exact-SHA concurrency avoids cross-commit native cancellations. Credential spike expanded to Windows and both macOS targets, separate private macOS Keychain, numeric run-specific synthetic fixture, separate Linux cargo-deny audit and exact lock export. All newly authored checks pending; browser report is offline CLI output, not a desktop GUI. Native Windows installer/macOS pkg and integration still pending. No release or real user credentials.

Report candidate 48560310334 passed strict Clippy and 105 distinct tests, zero failed/ignored. Exact CI formatted source applied; rerun native and browser at exact SHA. Native run 48555878164 (103 tests) passed Linux/Windows/Intel macOS, ARM64 cancelled; not full certification. New workflows bcbc559 running; credential spike separate graph and browser not yet passed.

## Credential matrix runtime evidence

Run 48560632883: actual Linux, Windows, macOS ARM64 and Intel separate process roundtrip markers all passed. Linux job failed separate cargo-deny invocation due to config option placement; no audit pass claimed. Fixed option placement per cargo-deny CLI documentation, and committed exact CI-generated separate lock (SHA-256 d6dfbb20affe34cce069d758534578e9966f433e23452dedab31b5b192f0d109). Rerun separate graph audit and native credential matrix; no root integration until passing. Triggered application security audit as part of full CI expansion. Browser and exact native runs still pending.

## Credential dependency audit found an actual policy blocker

Run 48561058290 Linux roundtrip passed, but separate cargo-deny audit correctly rejected RUSTSEC-2026-0370/0371/0372 (unmaintained zvariant, zbus_names, zvariant_derive via zbus 5 and keyring v1). No suppression. Replaced convenience keyring wrapper in the isolated spike with explicitly selected keyring-core 1.1.0, dbus-secret-service-keyring-store 1.0.1 (crypto-rust, vendored), Windows native 1.1.0 and Apple native 1.0.3 keychain. Removed obsolete candidate lock for CI resolution and separate audit. New graph must pass real four-target roundtrip and cargo-deny before root integration. References https://docs.rs/crate/dbus-secret-service-keyring-store/latest and https://docs.rs/keyring/latest/aarch64-apple-darwin/src/keyring/v1.rs.html .

## Native installers and historical browser journeys

Added actual CI-only unsigned fixture macOS PKG (pkgbuild, installer, receipt/hash/launch, precise cleanup) and Windows x64 MSI (host WiX Candle/Light, msiexec install/uninstall, exact installed binary hash/launch), alongside Linux DEB and portable ZIP. Added browser historical report journey seeded with disposable SQLite canonical schema, scope isolation, wrong actor refusal, and six more screenshots across engines/viewport. No signing, notarization, public package feed or upgrade/downgrade certification. Candidate runs pending. Runner WiX reference https://github.com/actions/runner-images/blob/main/images/windows/Windows2025-Readme.md .

## Explicit native credential backend integration candidate

Replacement spike Linux 48561532468 passed runtime and strict independent advisory/license/source checks; 66 external packages, no zbus, exact lock exported and committed (SHA-256 63e75d182093496cceebd1b4711f15428e795741eae284b1f1b8078451a45d4f). Windows job succeeded; macOS jobs queued at inspection. Root integrates direct platform stores using per-instance CredentialStore build, no global default or fallback. Explicit credential-save validates actor against session then refuses existing slot; credential-remove targets only specified native slot; scan --credential revalidates actor. All real account/credential CLI paths blocked in CI. Synthetic separate process example intended for hosted runner native fixture only. Root candidate lock must be resolved by CI, exported and committed, then strict root audit and native roundtrip required. Non-atomic save-new concurrent process race, native store errors redacted, no plaintext fallback. No real credentials used. References https://docs.rs/keyring-core/latest/keyring_core/api/trait.CredentialStoreApi.html and https://docs.rs/crate/dbus-secret-service-keyring-store/latest .

## Application credential native CI

Extended credential workflow with actual production-code example executable running in isolated native stores on Linux, Windows, Intel and ARM64 Mac, with independent absent/write/read/duplicate-refusal/account separation/delete/absent steps. No live token or user slot in CI. Require committed lock for spike validation. Added workflow_call to native/security/browser/credential components in preparation for aggregate full CI. All application fixture native jobs require exact locked root graph, pending candidate export. Prior historical browser run 48561810166 passed all 12 journeys (artifact 16413437082), zero external requests/page errors.

## Locked native backend candidate and unified full CI

Root Linux candidate 48562485743 passed strict Clippy and tests on CI-formatted source, including explicit native credential CLI refusal in CI. Applied exact root lock SHA-256 c531e89e4b30cf697ad52a77713bbf8bb06007809dd1af248063253e45b3e6d1, 217 total packages, and formatted sources. Candidate graph has no zbus. Standalone component workflows now reusable/manual; full-ci.yml orchestrates four required families (native, security, browser, credential) at identical SHA with final always-run gate refusing skipped/cancelled/failed jobs. Automatic push/PR paths cover code, locks, CI and dependency policies; exact SHA concurrency no cancel. Separate credential spike lock required. Full certification pending; no claim of signed distribution, real account scans or production readiness.

## Trusted-source bundle capture (#9)

Added actual bounded Git command orchestration with explicit trusted absolute source and executable, exclusive private backup directory, cleared inherited environment, no network protocols except local file, fixed command set, best-effort deadline/output limits, pre/post source ref comparison, bundle verify, independent mirror restore/fsck and exact restored refs/hash evidence. Reject shallow/alternate/linked-worktree source, refuse overwrite. No CLI exposure or automatic discovery execution; hostile repo config sandboxing, process-tree containment, fully race-safe path handling, complete local-file/LFS/forge backup and disk hard quotas remain unimplemented. One actual disposable Git integration fixture; candidate pending. Existing tempfile dependency moved to runtime without new version. No real account scans or mutation.

## Persisted verified Git capture evidence (#9)

Capture now refuses detached/unborn HEAD, verifies symbolic HEAD and exact OID before/after and independently restored HEAD, writes exclusive capture.json only after bundle verification and restore, with schema version, artifact hash/bytes, exact ref names encoded as bytes/hex, and explicit incomplete full-backup flags. Read validates size/structure/duplicate refs and head mapping, independently rehashes bundle. Unsigned manifest is not trusted attestation; later restoration still required, and partial output may remain on error. Disposable integration fixture checks persisted read and rejects tampered completeness. Candidate pending.

## Verified full CI progress and capture candidate

Unified full run 48563238681 at 8fc8587: browser 12/12 passed (artifact 16414700859), root security and separate Linux credential audit passed, actual application native credential roundtrips Linux and Windows passed, Linux DEB/ZIP native and Windows MSI/ZIP native jobs passed (artifacts 16414955012,16412924593). Linux 106 distinct tests, Windows 104 (two Unix-only tests). Six macOS jobs queued, no unified certification yet. Capture candidate 48564756271 passed 107 distinct Linux tests and strict Clippy. Manifest candidate 48565133763 passed 107 tests but strict Clippy failed manual_is_multiple_of; applied exact CI formatted source and replaced the offending expression without suppression. New full regression required. No live accounts or destructive operations.

## Persisted restoration regression

Candidate 48566362075 passed 108 tests including doc tests and strict Clippy after formatting. Full 48566362171 native preflight failed on one rustfmt change; previous full 48565525918 Windows native failed unused_mut on Unix-only DirBuilder mutation. Applied exact formatting and platform-specific directory creation without suppressions. Windows ACL and complete native regression still outstanding. Linux candidate success does not certify Windows/macOS.

## Windows capture diagnostic and compatibility candidate

SQLite candidate 48567317608 passed 110 tests including doctest and strict Clippy. Native Windows 48567119266 passed lint then failed two trusted capture fixtures with generic GitFailed; exact subprocess unknown. Git-for-Windows extended canonical path incompatibility is a documented hypothesis (https://github.com/block/buzz/issues/3707). Keep canonical filesystem checks but convert ordinary local drive paths at Git argument/env boundary; reject UNC/device, ambiguous trailing space/dot and long paths rather than changing meaning. Added fixed operation enum/exit code without stderr or private path logging, and Windows-only path conversion fixture. CI needed to confirm actual cause; no success claim. No broader Windows ACL/race guarantee.

## Consolidated pass validation correction

Candidate 48570099409 identified two recovery key dereference/type-coercion compile errors. Applied exact CI rustfmt export from 48570763715 to five files, corrected both errors by binding recovered zeroizing key before borrowing, and added early aggregate byte budget enforcement during tree inspection. New candidate and native CI triggered; no success claim for these latest features until results. Prior 119-test candidate, native Git baseline and Linux signed provenance succeeded on e74b7f8. No main changes or release.

## Local archive lint correction

Candidate 48571077862 executed 124 tests successfully, but strict Clippy failed manual_is_ascii_check in portable filename validation. Both Linux and Windows native jobs stopped at that same lint. Replaced with is_ascii_digit without suppression. Full run 48571077937 passed preflight, browser, security, both Linux/Windows credential families (including binary recovery-key fixture); macOS queued. Native Git and WinGet certification still pending. Exact-head regression required.

## Dry-run verification and contract hardening

Exact code commit b16d21b candidate 48615515505 completed success: 134 tests including exact-head policy integration, strict Clippy, feature gate and installed CLI; native Linux/Windows in 48615515727 passed. Strict gated workflow e9d9582 run 48615929501 dry-run job passed and released subsequent families. Added fail-closed coverage-contract validation rejecting empty, invalid, duplicate, missing or overlapping mappings, new unmapped modules and missing/ignored tests. Four isolated Python unit tests executed locally in the assistant's container (not the user's device), all passed; exact Git blob hashes 1a8709d6ae9b2570a39baf255fd1bf04364a20c6 and 14c89b48d3d97c411c886e87e19bccfb9d77c34a verified against uploaded blobs. CI now runs those tests before Rust compilation. New full CI required; no merge. Sole open PR #1 is conflict-free, zero returned review threads. No maintainer action needed now; production license/signing/publication later.

## PR #14 cross-epic continuation
Full certification run 48670617185 passed 18/18 and 194 Rust tests at tested merge SHA b576a55146b953e797357864ab024ad9f754c105 (tree identical to 9de93a7). Artifact IDs and digests recorded in PRODUCT_COMPLETION_ACCEPTANCE. Corrected WinGet formatting and added scoped transfer preflight, bounded historical views, exact-head thread evidence and regression hardening. Latest runtime pending; no real mutation, license/signing/pilot/publication authorization or claim of full acceptance.

## Exact checkpoint and native upgrade candidate (2026-12-11)

- Full run [48760466971](https://github.com/smresponsibilities/repotidy/actions/runs/48760466971) completed success, 18/18 jobs, exact branch c670d58e3f3427c61e48fb46d5a89230d8c2ef80; tested merge e11076edeff27e16af517e2831e1803ab22c7a4f. Both Git trees are 6008e7c2f04b4f8afe477216b12a447891a5cbb5. Linux candidate log: 44 + 142 + 7 + 8 + 2 + 1 = 204 passed Rust tests, no failed or ignored. Windows workspace has two fewer platform-specific tests, with independent doc-test rerun on each native platform. Strict fmt, Clippy, locked release build, feature contract, installed journeys, four native platform families, eight credential jobs, browser, security and pinned competitor all passed. Certification artifact 16510769285 SHA-256 be9d7ded6a82b6826f2ed5495f05b70afcc1265eea59be7c42fe233396b66e3b. Native artifacts: Linux 16511216966, Windows 16510809793, Intel macOS 16511726040, Apple Silicon 16509868730. Artifact API archive digests, not signatures or independently extracted binaries.
- New candidate adds native DEB, PKG and MSI package version 0.1.0 -> 0.1.1 transactions, checks installed receipt/registry version and exact binary SHA-256, reruns installed CLI journeys after upgrade, requires cleanup, and records native artifact checksums/source tree/lock/compiler. Both packages intentionally contain the same candidate binary: this proves package lifecycle only, not migration between two published application releases. WinGet validates a synthetic MSI manifest, not installation through the production WinGet channel. No signing, publication, owner credentials, or remote mutation.
- Local independent Debian probe ran on a temporary dpkg root with a synthetic shell payload: build/install 0.1.0, query version, hash and execute, upgrade 0.1.1, query version, hash and execute, remove and verify absence; all commands exited 0. No Rust/Cargo or GitHub DNS in local environment; no local application compilation or actual macOS/Windows test claim. Native candidate must receive fresh exact-head full CI. No acceptance checkbox closed.
- References: https://manpages.debian.org/unstable/dpkg/dpkg-query.1.en.html ; https://keith.github.io/xcode-man-pages/pkgbuild.1.html ; https://documentation.help/WiX-3.10.1/majorupgrade.html .


## Portable recovery package creation candidate

`repotidy backup export-portable SNAPSHOT CAPTURE SCRATCH GIT PACKAGE --key-stdin --trusted --json` accepts an independently generated, uniformly random, unique 32-byte wrapping key via noninteractive stdin. Keep that key in separate offline custody; do not reuse it or use a password. The application does not write or print the key. Explicit absolute private paths are required; the package must be outside capture and scratch. Selected capture is rehearsed using native keys, then the wrapped keys are independently reopened and rehearsal repeated before ciphertext-only no-clobber publication. A failed directory sync may leave the package; inspect before retry. Native credential access is blocked in GitHub Actions. Synthetic roundtrip and no-clobber regression and installed refusal guard authored. Actual native export, Windows ACL/privacy, release/forge semantics, interrupted journals, acquisition, key custody and complete backup remain unverified. No retention authorization. Local Rust and GitHub DNS unavailable; exact-head CI required.


## Selected release and forge semantic rehearsal candidate

Native capture plans may explicitly specify `"format":"release_set_v1"` with component `release_assets` and an absolute directory containing `release-set.json` (schema_version 1, repository_id, release_id, tag_name, assets array of provider-style id/name/size/digest/state rows) plus one `asset-ID.bin` per asset. Files, checksums, unique IDs/names and exact directory coverage are checked; a private tree archive is created and independently validated after restoration. `"format":"forge_observation_v1"` with component `forge_metadata` accepts a bounded serialized ForgeObservation, requiring stable identifiers and explicit omissions. Authenticated manifest version 2 binds these formats to restore; legacy raw components remain byte-only. Portable export and fresh-machine rehearsal preserve this distinction. Imported metadata is not fresh provider provenance, full release history, full forge coverage or retention authority. New mandatory regressions authored; local Rust unavailable, candidate runtime pending.


### Local source acquisition and attempt journal

The existing `backup capture-native` plan now accepts explicit source formats `git_bundle` (Git objects or wiki, trusted local repository), `working_tree` (working-tree root), `git_directory` (Git local state directory), `lfs_objects` (local LFS object root), and `ledger_online` (existing current-schema SQLite ledger, using the online backup API). Acquisition uses the existing bounded capture/pack/verify primitives and independent rehearsal. Sources must be explicitly trusted and quiescent except for SQLite's supported online backup behavior. A permanent snapshot-specific claim directory in the caller's shared private scratch contains no-clobber staged/captured/verified/failed markers, with file sync and Unix directory sync. A missing final marker means incomplete/unknown; markers are not authenticated authority, no auto-resume or cleanup occurs. Same snapshot in a different scratch directory is not globally serialized; native credential store CAS, Windows ACL and crash durability remain unverified. Remote acquisition is not provided. New mandatory synthetic tests authored; exact-head CI required. No retention or release authorization.


### Modern MCP stdio candidate

The fixed historical-snapshot server now supports the 2026-07-28 per-request protocol alongside the legacy 2025-11-25 handshake. It supports server/discover, ping, tools/list and the same two scoped read-only tools; modern requests require version and capability metadata, unsupported versions return -32022, successful results include resultType and server identity. No scope, database path, shell, SQL, provider URL, arbitrary tool or mutation access. Existing message/frame limits retained. Regression covers discovery, direct first-call, missing metadata, version mismatch and hostile scope override. Real SDK interoperability, cancellation/polling and full interface parity remain open. References: https://modelcontextprotocol.io/specification/2026-07-28/basic/versioning and https://modelcontextprotocol.io/specification/2026-07-28/server/discover . Ratatui still requires a correctly locked dependency resolution; local Rust/network unavailable, no fabricated lockfile or TUI claim.


### Native Ratatui terminal candidate

Run `repotidy tui --db PATH --actor ID --selection ID [--ledger PATH] [--releases PATH]` in an interactive terminal. Fixed historical inventory, owner groups, latest changes, explicitly selected ledger and scoped release rows share the CLI read models. Attention and backup tabs explicitly show unknown until persisted scoped evidence is integrated. Tab/arrows, scrolling, search, selection, quit, small-terminal handling and terminal restoration guard are implemented. `--render WIDTH HEIGHT` uses the actual Ratatui TestBackend; installed CI saves text buffer evidence and verifies the database unchanged. No live network access or mutation authority. Ratatui 0.29.0 and Crossterm 0.28.1 were resolved with Rust 1.90 in isolated run 48786114536; exact generated lock SHA256 4209402a86cae829daec196067c6dbb71a98c17d92aa0031cda2a511513cbbfe, artifact 16522961879. Cargo check passed for the dependencies on that checkout; new terminal code and cross-platform security/native certification require fresh CI. Actual interactive terminal lifecycle smoke, richer detail views, saved filters, focus refresh, attention/backup model integration and real SDK interoperability remain open.


### Explicit static GraphQL inventory candidate

`repotidy scan-graphql [--org LOGIN ID] --token-stdin --json` traverses a fixed GraphQL personal owner or explicitly selected organization repository connection with shared request budget/deadline, stable REST-authenticated viewer identity, explicit organization stable ID, full repository database IDs, owner binding, count/cursor validation and partial error preservation. No arbitrary query or live mutation. Organization results are not persisted into the personal scope. Complete means traversal of the selected credential-visible connection only; no atomic snapshot, all-authorized-scope accounting or retention authority. Nested organization discovery, persistent request-saving sync and broader scale/real API evidence remain open. Mock trace and installed auth guard authored. Official reference: https://docs.github.com/en/graphql/reference/users and https://docs.github.com/en/graphql/reference/repos . Exact-head runtime pending.


### Observed authored PR stack graph

Authored PR discovery and attention reports now include exact repository/ref/SHA-bound candidate parent relationships, missing bindings, unobserved parents, commit mismatch, ambiguity, duplicate IDs and cycles. The graph is limited to observed open authored PRs: absence is never proof of independence, and neither a stack edge nor an apparently clear row authorizes merging or mutation. Existing exact-head evidence rejects changed branch bindings. Mandatory regression authored; exact-head CI required. Cross-actor dependency discovery, independent provider graph coverage and approval remain open.


### Terminal dependency security remediation

The 209ef4f Linux candidate passed 226 tests and real terminal integration, but full CI 48787631574 security/audit failed on RUSTSEC-2024-0436 (paste unmaintained), RUSTSEC-2026-0002 and RUSTSEC-2026-0253 (lru unsoundness). No ignore or policy changes. Ratatui 0.30.2/Crossterm 0.29.0 and lru 0.18.2 were resolved with Rust 1.90; obsolete paste is absent from the generated lock. Resolver 48789263548 passed cargo check --workspace --locked after adapting the in-memory backend API; artifact 16525265116. Exact exported lock and manifest SHA256 independently checked: fdb4ed83f948331b01e9d9b09cb1dda5614f56d21dbbb99ecf5abf1a322e2fa2 and a3e68c46c7e016b16f83a356fe4384b1efe2c0191ae0607287fc9e01e7f1c353. Full exact-head tests and unchanged security audit remain mandatory. Official references: https://ratatui.rs/installation/ and https://rustsec.org/advisories/RUSTSEC-2026-0253.html .

## Full automated certification #321 — 21/21 jobs succeeded

Branch `8257c0b109c61c5f48e44cc253e15a88a308002a`; actual tested PR merge `bce72ce89c15a81307562d9111775cf9fa0fe74b`; exact matching tree `4a124fd47c3f1f97146a6cdde2f896739cf2cd74`. Linux ordinary tests 290 (47+219+11+10+2+1); both macOS architectures 289, Windows 287 (Unix-only and Linux-only tests excluded). All zero failed, one native interruption ignored in ordinary suites and explicitly passed in four application credential jobs. Signed Git fixture passed both ordinary and separate exact Linux invocation. Windows installed private ledger export/restore and broad-root rejection passed; four platform fixture package lifecycle/rollback passed. Full certification [artifact 16604521287](https://github.com/smresponsibilities/repotidy/actions/runs/48942941070/artifacts/16604521287) API ZIP digest sha256:7407c2f3733e93429b267ea9f5eb5aa609e4247800d57807d0cee6e47b394246. No signing or publication claim.

The lockfile hash difference was independently reproduced from the actual committed ASCII lockfile: LF fdb4ed83f948331b01e9d9b09cb1dda5614f56d21dbbb99ecf5abf1a322e2fa2; exact CRLF conversion 97b9067ce7c364068c251c77edb1619942be76259d323def70bacc1adb64b2b3 matches Windows log. Same dependency content, not same bytes. Successor pins Cargo.lock LF and checks raw committed and working bytes before/after build. It also adds mandatory SQLite foreign-key enforcement on fresh, reopened, read-only and restored connections and corrupt external-writer refusal. Sources https://git-scm.com/docs/gitattributes and https://sqlite.org/foreignkeys.html. Successor not certified yet.

Current scorecard 19 PASS, 33 PARTIAL, 6 BLOCKED, 0 FAIL, 0 NOT RUN at tested tree. External prerequisites unchanged; no main changes or publication.
