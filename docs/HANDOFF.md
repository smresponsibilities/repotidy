# Handoff

Initial design branch created from empty repository with minimal README base. No application code, CI or destructive tests. Public docs intentionally omit actual account inventory and private contribution information. Read RESEARCH and COMPETITORS for source grades, WONDERPILL for actual skill provenance, IMPLEMENTATION_PLAN for tickets.

Next actions: close P0 competitor pinned-source/runtime and independent demand evidence gaps; test environment must have isolated credentials. Capture exact adoption/license/activity and issues; compare code paths. Verify org-owned fork behavior using authorized disposable account only. Prototype Rust dependencies and schema with mock APIs; implement P1 read-only binary before any mutations. No automatic local cleanup, no live tests on owner's repos. Do not merge without review. No license decision yet. Record branch head and compare in PR; update handoff when implementation begins.

## Second research pass

Read [COMPETITOR_DEEP_DIVE.md](COMPETITOR_DEEP_DIVE.md) before further P0 work. Remaining gaps: pinned source coverage for all tools, exact current adoption/licenses/issues, isolated runtime tests, dependency spikes and disposable transfer/recovery. Runner DNS blocked; do not repeat installation attempts in same environment without changed conditions. Next agent should address RT-C01–C21 and remaining source paths, not repeat the initial README survey.

## Third research pass

Read [COMPETITOR_ADOPTION.md](COMPETITOR_ADOPTION.md) for public adoption snapshots and primary installation signals. Remaining work: exact release asset downloads, package windows, remaining pinned source and issue histories, independent pilot evidence, dependency spikes and isolated runtime. Do not repeat star collection unless updating dates; next pass should prioritize source and usage gaps.

## Fourth research pass

Read [COMPETITOR_USAGE_AND_USER_EVIDENCE.md](COMPETITOR_USAGE_AND_USER_EVIDENCE.md). 39 issue records sampled from 8 repos, 33 issue-derived cases, seven primary Homebrew usage windows, 17 additional adjacent entries, gh-dash historical tracker evidence. Exact direct-competitor release downloads/npm inaccessible; preserve unknown. Next prioritize unsampled direct competitors and pinned mutation code, package/organization semantics, and isolated runtime; do not repeat this survey.

## Fifth research pass

Read [FEATURE_FEASIBILITY_MATRIX.md](FEATURE_FEASIBILITY_MATRIX.md) and [FEASIBILITY_STUDY.md](FEASIBILITY_STUDY.md). 50 capability groups mapped to competitor clusters, provider primitives, limiting conditions, existing RT tickets and release slices. 14 directly feasible, 30 conditional, 6 excluded from initial/product promises. First read-only alpha prioritizes P1–P3 and manual obligations. No live execution, native build, or disposable transfer/deletion proof; P0 stays open. Next do read-only technical spikes and remaining benchmark evidence, not another generic feature audit.

## Sixth research pass

Read [DEPENDENCY_AND_OFFLINE_RESEARCH.md](DEPENDENCY_AND_OFFLINE_RESEARCH.md). Actual offline Git/SQLite probe passed 14/14 twice, identical output, remote blobs matched local. RT-002 partially evidenced, not closed; no Rust/Cargo/gh available and DNS fails. Next use native network-enabled isolated runner for Rust build comparisons, mock provider coverage, native credential and platform tests, exact competitor downloads and controlled competitor runs. Do not repeat identical dependency survey or claim production readiness.

## Eighth pass: executable delivery roadmap

[DELIVERY_EPICS.md](DELIVERY_EPICS.md) is the current issue tracker map: 12 real open epics #2–#13 cover all 18 RT work packages, including read-only alpha, market pilot, native CI, safety/recovery and optional mutation. Start #2 with isolated Rust workspace/native CI; no production credentials. Then #3, #4, parallel #5/#6, #7 alpha and #13 read-only distribution subset. No code or CI implemented in this pass. Competitor and native proof gaps remain; no issue closure or publishing without evidence/authorization.

## Engineering batch — native CI established

See [ENGINEERING_STATUS.md](ENGINEERING_STATUS.md) for exact code commits and run evidence. Foundation passed on all four native targets; inventory domain and Git fixture tests now exist. Continue existing PR #1 and branch, no merge. All builds/tests/experiments must execute in GitHub Actions, never on the owner’s computer. Next: inspect native run 48532206490 and isolated dependency run 48531978394. Pin the CI-generated candidate lock after inspecting artifact, then implement actual typed authenticated GET-only transport, scope-bound cache and SQLite persistence. Keep dependencies and competing implementations separate until measured. No public release, issue closure or remote mutation.

## Engineering continuation — typed read-only provider and ledger

Production root lock and isolated candidate lock recovered from actual CI, root lock SHA-256 9106705a7189d7312c2e3498637a1714e32ab6bf9db650db51d264801dcd4f5d. Native run 48535586484 passed all four targets at fbba3b7 (26 unique tests per target, zero failed or ignored); dependency security run 48536344010 succeeded with two unused license allowance warnings. Latest code SHA 2ec69008ce1db8b144b07c925d2171c5f49e2e85 includes read-only CLI, expanded HTTP tests, PR attention and release obligation policies; exact CI rerun 48537088477 pending. No release, no issue closure. Next: inspect actual lint/tests/native results and fix; connect persistent scope-bound inventory/cache/ETags, native credential storage, SQLite full contribution schema and migrations, real external PR provider and WinGet read-only observation. Validate architecture and artifact evidence; no real account scans in CI. See ENGINEERING_STATUS.md for exact evidence and limitations. Main unchanged.

## Continuation: backups, historical CLI and external distribution observations

Native 48537859053 passed 4/4 (39 tests); native 48541681050 passed 4/4 (47 tests). CI-only candidates passed 50, 53, 57 and 60 tests in sequence; latest 48542809101 passed strict Clippy and all 60 tests. Apply exact CI-exported formatting in next commit and verify full native run at that SHA. Implemented online SQLite backups and explicit v1 migration (no overwrite, WAL preservation, integrity and FK checks, writer reservation); historical snapshot CLI; read-only authored PR search/details with stable IDs; pinned WinGet manifest file observation. Pending: secure native credential store and private paths, exact-head check/review/thread reconciliation, PR and WinGet CLI/persistence, YAML manifest content validation, actual publication/install observation, retention eligibility and repository backup/restore. All issues open; no main changes or release. See ENGINEERING_STATUS.md.

## Continuation: exact-head and retention evidence

Latest Linux candidate 48544652142 passed strict Clippy and all 70 distinct tests; exact formatted files applied. Prior 60-test native run had ARM64 parallel timestamp tempdir collision; replaced with exclusive tempfile and repeated stress fixture in native CI. Exact-head REST check/review observations and revalidation implemented, but required-check and resolved-thread coverage unknown. Added pure 27-gate retention classifier and local Git porcelain status/worktree parsers connected to disposable Git fixtures. Pending: native regression at formatted SHA, secure credential store and private paths, resolved review threads/required checks, PR and WinGet CLI/persistence, actual deep-scan local/remote producers and evidence identity binding, signed plan/digest, repository backup and restoration, native packaging, independent benchmarks. Main unchanged, all issues open; no mutation capability.

## Continuation: backup evidence, local discovery, observation CLI

Native 70-test gate passed all four targets at 86dd012, run 48544998097, plus repeated parallel Git fixture regression. Latest Linux candidate 48546006136 passed all 78 distinct tests, strict Clippy. Backup bundle digest and exact-ref verification wired into disposable Git capture/restore fixture; no full archive orchestration. Bounded local marker discovery, protected paths, symlink/reparse refusals, no Git config execution. Authored PR and WinGet manifest CLI commands share explicit session token and hard CI live-scan block. Dependency security recheck 48545601060 passed. Exact formatted source committed, native validation pending. Remaining: native credential store, private/race-safe paths, actual local/remote deep scan, review threads and required checks, complete backup/restore and WinGet content/publication/install evidence, packaging, benchmarks. Owner license decision optional now, required before open-source release; MIT suggested, not selected. Main unchanged and all issues open.

## Continuation: remote dependencies, plan binding, scale

Native 48546372037 at 07383df passed all four (78 tests Linux/macOS, 77 Windows). Added deep remote observations including other-author open PRs on known parent/source, explicit positive protections, target/head/revision-bound retention evidence and canonical SHA-256 plan digest; synthetic 10/100/1000 measured inventory/retention workloads and rate-limit partial case. Linux candidate 48548815233 passed 85 distinct tests and strict Clippy; exact formatted files applied. Pending native regression, actual complete bounded pagination and wider fork network coverage, secure private paths/native credentials, resolved threads/required checks, Git process orchestration with safe provenance, WinGet manifest content/publication/install and independent benchmark. All issues open; no mutation or main changes.

## Continuation: shared transport, database and credentials

Prior native 48549214580 passed 4/4 at 48eca9f (85 distinct tests Linux/macOS; 84 Windows). New Linux candidates passed 90, 93, 94, 95, 99, and 103 tests in sequence. Latest 48555331100 passed strict Clippy and tests; security 48555331047 passed. Older native 48553184059 passed Linux/Windows, macOS jobs cancelled. Exact formatted source applied; require native rerun. Added bounded remote pagination/network, shared session request/deadline/stop, inspect/network CLI, numeric cooldown hints and no library retries, guarded database links/schema and private new Unix file mode, zeroized owned credential inputs and stable account-slot boundary. Separate keyring 4.2.0 real Secret Service CI spike 48555716620 pending; capture CI lock and security review, then native Windows/macOS actual persistence before adoption. Remaining: Windows ACL/ownership and path races, native credential store, safe Git process orchestration, real backup capture, required checks/threads, WinGet content/installation, packaging, independent pilots/benchmarks. All issues remain open; no live account scans or destructive functionality.


Credential spike update: 48555716620 succeeded on Linux real isolated Secret Service. Artifact 16410647052 contains candidate lock and graph. Recover exact lock, audit separately, then test real Windows Credential Manager and macOS Keychain before app adoption. Root native regression 48555878164 pending.

## User-requested full CI and browser validation

Implemented offline CLI HTML report, 12 actual browser journeys in Chromium/Firefox/WebKit desktop/mobile (run 48561810166, artifact 16413437082), portable ZIP and actual Linux DEB, macOS PKG, Windows MSI fixture installation/launch/removal. Native credential original wrapper runtime 4/4, but separate audit failed 3 unmaintained zbus dependencies. Replaced with explicitly pinned keyring-core and platform stores; Linux alternative roundtrip/security passed, Windows runtime passed, macOS alternative queued. Integrated explicit native credential save/remove/stored scan into app, no live account CI, no plaintext fallback. Root candidate 48562485743 passed; exact CI formatted sources and lock committed. Full CI reusable orchestration now triggers at exact committed SHA, final gate rejects skipped/cancelled/failures. Verify current full run and all actual artifacts; do not claim pending jobs as pass. Remaining product work: safe Git orchestration, production backup capture, deeper WinGet content/publication/install, required PR checks/resolved threads, Windows ACL/TOCTOU, signing/notarization/package publication, independent benchmarks/pilots, license decision. No merge/release or actual account credentials.

## Continuation: actual Git capture and full CI

Unified CI at 8fc8587 run 48563238681 passed Linux/Windows native, both Linux/Windows credential backends, root and separate credential audit, 12 browser journeys; macOS jobs queued. No aggregate certification yet. Implemented trusted-source bundle capture and independent restore/fsck, exact refs/HEAD, persisted manifest and rehash checks. Candidate 48564756271 107 tests + strict Clippy passed; 48565133763 107 tests passed but lint failed manual_is_multiple_of; fixed with exact CI formatting. Require full exact-head regression. No CLI exposure or arbitrary discovered repository execution, no complete local/LFS/forge backup. Next: independently restore persisted artifact, local state capture, required checks/review threads, WinGet content and verification, independent pilot/benchmark, signed/upgrade packages. All issues open and main unchanged.

## Persisted restore rehearsal candidate

Added independent trusted-bundle rehearsal from persisted capture only, bounded private copy, hash verification before/after Git clone/fsck, exact manifest refs and symbolic HEAD comparison. Disposable CI fixture moves source away, exercises missing tag in manifest, byte corruption, size budget and successful retry. New full and candidate CI required; no execution result claimed at authoring. Still no encrypted local-state capture or complete backup, no CLI exposure, no destructive permission. Scratch directory must be caller-controlled; process descendants, disk expansion and hostile paths remain outside current guarantees.

## Persisted restoration regression

Candidate 48566362075 passed 108 tests including doc tests and strict Clippy after formatting. Full 48566362171 native preflight failed on one rustfmt change; previous full 48565525918 Windows native failed unused_mut on Unix-only DirBuilder mutation. Applied exact formatting and platform-specific directory creation without suppressions. Windows ACL and complete native regression still outstanding. Linux candidate success does not certify Windows/macOS.

## Standalone ledger verification candidate

Online SQLite backup now has a digest-returning API and an independent read-only verification API. Requires a trusted expected digest, bounded hash, exact current schema, integrity_check and foreign_key_check; rejects unexpected WAL/SHM/journal sidecars and verifies bytes again after closing. Disposable tests cover original source moved away, no-clobber, corruption, size bound, unexpected sidecar and unknown schema with matching digest. No encryption, key recovery, persisted aggregate manifest, peak disk quota, or working-tree capture yet. Plaintext only in an explicitly caller-private directory; do not expose through CLI or claim authenticated complete backup. CI results pending.

## Authenticated envelope spike

Added bounded in-memory AES-256-GCM using existing pinned ring 0.17.14 and zeroize. One fresh OS-random key and nonce per envelope, authenticated version/purpose/snapshot context, no caller-specified sealing key or nonce, no plaintext fallback. Recovery key returned separately (no Debug/Serialize/Clone on wrapper). Limit 16 MiB; not a streaming format. Tests exercise roundtrip, wrong key/context/type, every single-byte mutation and every truncation of a small fixture, appended bytes and oversize. References: https://docs.rs/ring/0.17.14/ring/aead/ and https://csrc.nist.gov/pubs/sp/800/38/d/final. No key persistence/recovery orchestration, aggregate manifest, secure deletion, zeroization of cryptographic implementation internals, or authenticated end-to-end repository backup is claimed. Provisional format only, no CLI exposure. CI pending.

## Aggregate backup coverage declaration candidate

Eight mandatory components in canonical order: Git objects, working tree, Git local state, LFS, ledger, release assets, forge metadata and wiki. Each is explicitly declared with artifact size/digest or missing with typed reason. Reject omissions, duplicates, reorderings, malformed digest, unknown fields/versions and snapshot mismatch. Bounded parser expects already authenticated bytes; no restore authorization or full-backup boolean. Caller still must measure actual artifacts, authenticate the manifest and independently rehearse restoration. No persisted aggregate transaction or working-tree capture yet. CI pending.

## Windows capture diagnostic and compatibility candidate

SQLite candidate 48567317608 passed 110 tests including doctest and strict Clippy. Native Windows 48567119266 passed lint then failed two trusted capture fixtures with generic GitFailed; exact subprocess unknown. Git-for-Windows extended canonical path incompatibility is a documented hypothesis (https://github.com/block/buzz/issues/3707). Keep canonical filesystem checks but convert ordinary local drive paths at Git argument/env boundary; reject UNC/device, ambiguous trailing space/dot and long paths rather than changing meaning. Added fixed operation enum/exit code without stderr or private path logging, and Windows-only path conversion fixture. CI needed to confirm actual cause; no success claim. No broader Windows ACL/race guarantee.

## Consolidated backup work candidate

Added a separate experimental bounded-memory streaming format (1 MiB frames, 1 GiB artifact cap), fresh key per artifact, counter nonce and authenticated header/index/length, exact EOF, private no-clobber staging and key persistence callback before publication. Native binary recovery keys use a separate namespace and round-trip validation; existing real OS-store fixture exercises persistence across processes. Selected regular file capture works independently of Git; whole-tree, index/config/reflog and aggregate crash recovery remain open. Tests include 17 MiB roundtrip, wrong key, reordered frames, truncation, no-clobber and recovery callback failure. No final format or security review, no portable key export/recovery, no guaranteed secure erase/ACL or power-loss cleanup, no atomic multi-artifact commit. CI pending.

## Consolidated policy and distribution candidate

Added conservative required-check matching of supplied complete exact-head evidence and explicit app identity, missing/ambiguous results remain unknown. Not wired to provider branch policy acquisition; 403 remains unresolved. Windows native CI now validates a synthetic singleton WinGet manifest tied to actual generated MSI SHA-256 using official CLI; placeholder URL, no published package or WinGet install claim. Independent native Git baseline runs 10/100/1000 synthetic refs x3, bundle create/restore vs mirror clone with exact refs and fsck. Not direct competitor product benchmarks. Separate public-repo Linux build provenance workflow pins attestation action and verifies through gh; no release, code-signing certificate or notarization. CI pending. References: https://learn.microsoft.com/windows/package-manager/winget/validate and https://docs.github.com/en/actions/how-tos/secure-your-work/use-artifact-attestations/use-artifact-attestations.

## Authenticated selected-artifact transaction candidate

New capture_selected/rehearse_selected APIs bind each fixed coverage slot and recovery key to a unique snapshot identity, encrypt selected files (including authenticated empty files), publish the authenticated manifest last, refuse destination reuse, independently rehash and decrypt declared artifacts, reject unexpected files and check restored ledger schema/integrity. Missing coverage stays explicit. Tests exercise failed key persistence, no final manifest on failure, offline rehearsal, corruption and empty-file support. Caller-selected artifacts only; full directory traversal, Git index/reflog/config semantics, complete Git pair rehearsal and power-loss-safe parent fsync remain open. No portable key export, secure erasure, or complete backup claim. CI pending.

## Local tree archive and verified baseline evidence

Implemented explicitly selected, quiescent regular-file working-tree and Git-directory archive, distinct scopes, separate .git, empty files/directories, portable path and case collision refusal, symlink/reparse/hardlink/special-file refusal, bounded manifest/entries/bytes, exact per-file SHA-256 and second scan, private disposable restore, no live-tree replacement. Aggregate encrypted rehearsal validates tree archive semantics for those components. Plaintext staging is caller-private; no secure erasure or complete ACL/timestamp/ownership/linked worktree guarantee. Actual full Git metadata, LFS and forge recovery still incomplete. Linux consolidated candidate 48569608338 passed 119 tests + strict Clippy after formatting; Git baseline and provenance 48569608660 both passed, 9/9 exact ref/fsck baseline and attestation 79298592 verified. New tree candidate pending. Native code signing/notarization, direct competitor benchmarks and full WinGet publication remain open.

## Consolidated pass validation correction

Candidate 48570099409 identified two recovery key dereference/type-coercion compile errors. Applied exact CI rustfmt export from 48570763715 to five files, corrected both errors by binding recovered zeroizing key before borrowing, and added early aggregate byte budget enforcement during tree inspection. New candidate and native CI triggered; no success claim for these latest features until results. Prior 119-test candidate, native Git baseline and Linux signed provenance succeeded on e74b7f8. No main changes or release.

## Local archive lint correction

Candidate 48571077862 executed 124 tests successfully, but strict Clippy failed manual_is_ascii_check in portable filename validation. Both Linux and Windows native jobs stopped at that same lint. Replaced with is_ascii_digit without suppression. Full run 48571077937 passed preflight, browser, security, both Linux/Windows credential families (including binary recovery-key fixture); macOS queued. Native Git and WinGet certification still pending. Exact-head regression required.

## Portable recovery package and durability candidate

Export only keys for a validated snapshot as a bounded authenticated encrypted package, with a new independent wrapping key retained separately. No raw recovery key file; recovered keys in zeroizing memory, wrong key/tamper/unknown key tests and independent rehearsal after dropping original key store. Caller must authenticate manifest first; portable package bootstrap from snapshot plus authenticated manifest remains a separate UX concern. Added Unix parent-directory fsync after publication and destination directory creation; failure explicitly DurabilityUnknown, do not blindly retry. Windows directory durability, actual power-loss fault injection, offline wrapping-key custody and security review still open. CI pending.

## Portable bootstrap, Git pair and LFS local object rehearsal

Portable key package can bootstrap from snapshot ID and separate wrapping key without original manifest, then reconcile recovered IDs against independently authenticated manifest. Added strict capture-pair archive (capture.json and repository.bundle), encrypted aggregate rehearsal requires trusted Git and independently runs persisted bundle verify/fsck and refs/HEAD. Added LFS local object archive with canonical aa/bb/64-hex OID paths and SHA-256 equality, independently restores bytes. Not proof of remote LFS completeness or pointer coverage. CI-only integration fixture tests source offline and refusal without trusted Git. No arbitrary remote metadata capture, release asset completeness, signed distribution or power-loss proof. CI pending.

## Forge and independent direct competitor candidate

Added explicit bounded GET-only repository metadata/release/asset/issue observations, repository identity revalidation, duplicate and pagination rejection, explicit omissions and provider SHA-256/size verification for separately acquired release assets. No binary download or complete forge restore. API schema refs: https://docs.github.com/en/rest/releases/assets and https://docs.github.com/en/rest/releases/releases. Added separate CI-only direct competitor backup function runtime fixture: exact source commit 9b7b70e9 and blob be968525, compile only inspected Go backup function with synthetic scan.Repo stub, no competitor CLI, auth or remote mutation, isolate HOME and disable Go dependency network. Exercises same-day failed capture on disposable repo and observes whether prior bundle survives; results pending, no claim of full competitor runtime coverage.

## Branch policy and wiki verification candidate

Added bounded explicit-branch classic protection plus effective ruleset observation through fixed GET endpoints, app/integration ID binding, context reconciliation, required-workflow visibility, no 403/404-to-empty conversion and no merge-ready assertion. Provider PR-base/head binding and GraphQL review threads remain unimplemented. Wiki can now use the same authenticated Git capture pair with independent fsck and exact refs/HEAD rehearsal for an explicitly selected trusted wiki clone; no automated remote wiki clone or remote existence/completeness claim. References: https://docs.github.com/en/rest/branches/branch-protection and https://docs.github.com/en/rest/repos/rules. CI pending.

## Full feature and end-to-end CI candidate

Applied exact seven CI rustfmt exports from 48573410984. Candidate 48573410907 passed 130 tests and strict Clippy. Competitor 48573128747 reproduced prior bundle loss on same-day failed capture at pinned source; exact function only, not whole product. Added cross-feature eight-component encrypted lifecycle (real Git/SQLite/tree/LFS, synthetic asset/forge and reused wiki Git pair), interruption, fresh-machine key recovery, no-clobber, corruption. Installed CLI E2E on ZIP and native DEB/MSI/PKG exercises help/doctor/demo/history/report, scope isolation, no-write, blocked live/credential commands and invalid/destructive command refusal. Test contract checks every core Rust module has mapped passed test(s), and rejects missing executed tests. Full certification includes pinned competitor runtime family. Live APIs remain blocked in CI; no production release or all roadmap feature claim. No merge until exact-head results. PR #1 is sole open PR; issues #2–13 remain open.

## Provider E2E expansion

Added actual loopback HTTP request tests for forge observation (stable repository identity, asset listing, GET-only trace, explicit omissions) and required policy (classic and effective rule integration IDs, slash-encoded branch, 403 fail closed). Both are required by the feature contract; candidate now fails if mapped execution evidence is absent. This verifies adapters against controlled fixtures, not live account access. Existing PR #1 is the only open PR and must remain unmerged until its exact-head full certification and scope review. No issue closed prematurely.

## E2E execution checkpoint

Candidate 48575551680 passed 131 tests and strict Clippy, including the integrated encrypted repository lifecycle. Exact rustfmt exports for github.rs and git_fixture.rs from latest native preflight 48575774582 applied. Added an independent installed executable journey to Linux candidate so CLI coverage can execute before slower native matrix; full native package and browser/credential/security gates unchanged. New exact-head results pending. No merge.

## Exact PR head/base policy integration

Previous exact commit c2efac7: candidate 133 tests and strict Clippy; unified CI 48576295111 Linux, Windows and macOS Intel native passed, browser/security/competitor/Linux+Windows credentials passed; ARM and macOS credentials pending. Added bounded required_head_evidence joining stable PR identity/head/base branch/base SHA, classic/effective policies, actual exact-head checks and statuses with GitHub App IDs. Re-fetch policy and PR binding, reject drift, incomplete or ambiguous results; does not establish test merge commit, merge queue, thread resolution or authorization. Loopback fixture exercises matching app, wrong app, changed policy and GET-only trace. API sources: https://docs.github.com/en/rest/checks/runs and https://docs.github.com/en/pull-requests/how-tos/merge-and-close-pull-requests/troubleshooting-required-status-checks. CI pending.

Branch update failed for first candidate with generic connector error; no rulesets visible. This revision leaves workflow configuration unchanged; existing full CI should trigger from source changes if branch update succeeds.

## Exact-commit dry-run gate

Previous latest b16d21b passed exact native preflight (48615515727) and candidate strict Clippy (48615515505, tests still executing at checkpoint). Development container has no Rust toolchain and cannot resolve github.com; actual builds/tests remain on disposable Actions runners. Candidate is now a reusable strict dry-run job plus standalone manual dispatch, not independent push-triggered duplicate. It checks exact checkout SHA, rustfmt without rewriting passing sources, locked dependency metadata, Clippy, complete tests/feature contract, installed release CLI and clean tracked diff. A formatter failure exports correction evidence but remains failed. Full CI requires this gate before scheduling native, browser, credential, security or competitor jobs; certification fails on any skipped/failed family including dry run. Existing standalone workflow triggers outside full CI remain unchanged. No main or release changes; new workflow execution pending.

## Dry-run verification and contract hardening

Exact code commit b16d21b candidate 48615515505 completed success: 134 tests including exact-head policy integration, strict Clippy, feature gate and installed CLI; native Linux/Windows in 48615515727 passed. Strict gated workflow e9d9582 run 48615929501 dry-run job passed and released subsequent families. Added fail-closed coverage-contract validation rejecting empty, invalid, duplicate, missing or overlapping mappings, new unmapped modules and missing/ignored tests. Four isolated Python unit tests executed locally in the assistant's container (not the user's device), all passed; exact Git blob hashes 1a8709d6ae9b2570a39baf255fd1bf04364a20c6 and 14c89b48d3d97c411c886e87e19bccfb9d77c34a verified against uploaded blobs. CI now runs those tests before Rust compilation. New full CI required; no merge. Sole open PR #1 is conflict-free, zero returned review threads. No maintainer action needed now; production license/signing/publication later.

## PR #14 consolidated checkpoint
Last fully certified checkpoint 9de93a793990aa36dcbbe8a55b2601f19c756da7: [run 48670617185](https://github.com/smresponsibilities/repotidy/actions/runs/48670617185), 18/18 jobs and 194 tests. New changes require fresh certification. PR #14 remains draft. See PRODUCT_COMPLETION_ACCEPTANCE for per-criterion gaps. Do not mistake package previews for native installs, historical observations for complete coverage, or fixture rehearsal for authorized mutation. License, consented pilot, disposable remote authorization and signing/publication are independent owner gates.
