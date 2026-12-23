# Product completion acceptance register

Baseline: `ca918ff418b4ce237ec36fd91a1ca14a18e205d5` merges certified `77f6c7ed8e256e8aada4996e26d87882eff9b500`. [Historical CI](https://github.com/smresponsibilities/repotidy/actions/runs/48617228409): 18/18 jobs passed. This is baseline evidence, not certification of new changes. [Consolidated draft PR #14](https://github.com/smresponsibilities/repotidy/pull/14). All issue criteria remain open; related tests are not blanket acceptance. Initial register only; per-checkbox evidence must be refined against exact executable tests, not inferred. Core filenames refer to `crates/core/src/` unless stated otherwise.

## #2 — [E01 / P0] Evidence closure, native Rust workspace and CI feasibility gates

Baseline implementation: ci/spike, ci/native.py, ci/git-baseline.py, ci/competitor-backup.py.

Relevant test evidence: synthetic_inventory_and_retention_at_three_scales; native and competitor jobs.

Outstanding: reqwest/octocrab and gix/git2 equivalent runs, remaining competitor fixtures, license.

| Acceptance checkbox (from issue) | Initial status |
|---|---|
| cargo fmt --all -- --check; cargo clippy --workspace --all-targets --locked -- -D warnings; cargo test --workspace --locked; cargo build --release --locked at same commit. | Evidence met at c670d58 (48760466971); subsequent candidate requires re-certification |
| Native run of built binary --version/--help and fixture smoke on each supported platform; exact compiler, host, lock hash, logs and artifact hashes. | Evidence met at c670d58 (48760466971); subsequent candidate requires re-certification |
| Re-run 14 offline Git/SQLite assertions in Rust; compare equivalent semantics, not speed alone. | Open / partial or not yet verified |
| No access to real account tokens; HTTP trace proves no remote writes. Publish limitations and evidence grade. | Open / partial or not yet verified |
| Complete separate P0 evidence checklist before claiming P0 closed; no unsafe test merely to unblock. | Open / partial or not yet verified |

## #3 — [E02 / MVP] Read-only identity, authentication, inventory and completeness engine

Baseline implementation: inventory.rs, github.rs, snapshots.rs, credentials.rs.

Relevant test evidence: exact_get_trace_and_101_rows; scope_switch_and_wrong_host_do_not_mix_observations.

Outstanding: static GraphQL, nested cursors, resumable checkpoints, persistent preferences.

| Acceptance checkbox (from issue) | Initial status |
|---|---|
| Mock traces: 101 and 1,000 repos, duplicate IDs, renamed paths, missing/repeated cursor, 304 missing cache, 403/429, 200 partial errors, cross-host Link and cancellation. | Open / partial or not yet verified |
| Successful page followed by error remains partial; positive protection retained; no auth secret leakage, no mutation operations available in read binary. | Open / partial or not yet verified |
| Explain classification and coverage per scope; stable JSON golden, account switching isolation, cold/warm request counts. | Open / partial or not yet verified |
| Native smoke runs in CI at exact SHA. No automatic real-account scanning in CI. | Evidence met at c670d58 (48760466971); subsequent candidate requires re-certification |

## #4 — [E03 / MVP] Fork-independent upstream knowledge, recipes and eligibility ledger

Baseline implementation: ledger.rs, db_guard.rs.

Relevant test evidence: retirement_recreation_and_reopen_preserve_recipe; migration_preserves_committed_wal_and_old_schema_backup.

Outstanding: portable JSON, historical import, structured rules, CLI and concurrency.

| Acceptance checkbox (from issue) | Initial status |
|---|---|
| Two synthetic products use same upstream; retire old workspace and recreate new ID; history and rule remain, no cascade, no duplicate. | Open / partial or not yet verified |
| Changed guidelines invalidate recipe; rejected opportunity changes only when documented predicate changes; ambiguous rule produces unknown, not automatic submission. | Open / partial or not yet verified |
| Transactional migration rollback, future schema refusal, FK per connection, concurrent read/write tests; online backup includes committed WAL data. | Open / partial or not yet verified |
| Export/import round trip, malformed/import path/oversized text rejection, no token/private export by default. | Open / partial or not yet verified |
| Reproduce offline ledger assertions in Rust; exact fixture evidence and CLI golden outputs. | Open / partial or not yet verified |

## #5 — [E04 / MVP] External contribution action queue and exact-head reconciliation

Baseline implementation: pulls.rs, attention.rs, pull_evidence.rs, required_checks.rs, CLI.

Relevant test evidence: required_head_policy_rechecks_identity_app_and_policy; required_head_report_is_partial_and_target_bound (new, pending).

Outstanding: review threads, stacked graphs, persistent actor queue, approvals and deployments.

| Acceptance checkbox (from issue) | Initial status |
|---|---|
| Fixtures: open/merged/closed/reopened, missing head, other-author PR, stale check for old SHA, unresolved review thread, pending deployment/approval, stacked PR dependency and ambiguous actor. | Open / partial or not yet verified |
| Search cap/partial GraphQL never establishes no dependent PRs; filter hides item only from display, not retention evidence. | Open / partial or not yet verified |
| Exact action and source for all known synthetic cases; unknown shown for ambiguous intent. JSON schema and no write trace. | Open / partial or not yet verified |
| Compare task against native GitHub dashboard and gh-dash, record observed time/error separately; no superiority claim before data. | Open / partial or not yet verified |

## #6 — [E05 / MVP] Release obligations and WinGet-first read-only adapter

Baseline implementation: obligations.rs, winget.rs, ci/native.py.

Relevant test evidence: only_matching_fresh_install_is_verified; winget_manifest_is_pinned_to_commit_and_not_publication.

Outstanding: actual provider manifest bytes, releases, duplicates, publication and isolated WinGet installation.

| Acceptance checkbox (from issue) | Initial status |
|---|---|
| Synthetic release increments across multiple channels; existing open matching PR prevents duplicate suggestion; wrong package ID or architecture blocked; unavailable manifest is unknown. | Open / partial or not yet verified |
| Merge not treated as publication, publication not treated as install; stale install evidence invalidated when artifact changes. | Open / partial or not yet verified |
| One accurate next action per obligation, including manual exception and automatic updater wait; exact source/time. | Open / partial or not yet verified |
| No write requests or token scope escalation; no real package submission. Native WinGet validation on disposable runner later E09/E12. | Open / partial or not yet verified |
| Demonstrate repeat second-release use with fixture and baseline checklist. | Open / partial or not yet verified |

## #7 — [E06 / MVP gate] Repeat-workflow product validation and read-only alpha release

Baseline implementation: CLI, ci/installed_e2e.py.

Relevant test evidence: version_and_help; installed CLI native jobs.

Outstanding: two-product repeat workflow, consented pilot and owner go/no-go.

| Acceptance checkbox (from issue) | Initial status |
|---|---|
| Exact SHA artifacts on supported Windows/macOS/Linux, tests and reproducible quickstart; no write scope. | Open / partial or not yet verified |
| Real anonymized consented pilot results or explicit blocked/not run; no invented users. | Open / external gate |
| D1/D2/D3 differentiation acceptance from FEATURE_FEASIBILITY_MATRIX; second release and fork tombstone workflow. | Open / partial or not yet verified |
| Review go/no-go against thresholds, report unknown and limitations; product owner decides public alpha. | Open / partial or not yet verified |
| Release notes accurately separate tested features and roadmap. | Open / partial or not yet verified |

## #8 — [E07 / Safety] Local Git discovery and evidence-bound fork retention

Baseline implementation: discovery.rs, git_evidence.rs, deep_scan.rs, retention.rs.

Relevant test evidence: malformed_and_truncated_status_never_becomes_clean; each_gate_independently_blocks_for_unknown_fail_missing_or_stale.

Outstanding: full trusted local orchestration, hostile config isolation, complete coverage, integrated retention.

| Acceptance checkbox (from issue) | Initial status |
|---|---|
| Reproduce local offline Git evidence in Rust including equal-tree squash and whitespace patch-ID equivalence. | Open / partial or not yet verified |
| RT-C01–07, C11–15 and RT-U14–21 mapped to fixtures; other-author PR, missing cursor, unique tag/branch, locked worktree, signed log, malicious config, partial clone and unavailable registered machine. | Open / partial or not yet verified |
| Property tests: any applicable UNKNOWN/FAIL or hard protection blocks; order-independent digest; changed head/PR/obligation invalidates prior plan. | Open / partial or not yet verified |
| Read-only process and HTTP trace; no remote/local mutation, no hidden pruning or fetch. | Open / partial or not yet verified |
| Synthetic 10/100/1000 inventory benchmark and targeted deep scan; report request counts and scope not guessed safety. | Open / partial or not yet verified |

## #9 — [E08 / Safety] Encrypted backup, independent restore rehearsal and loss accounting

Baseline implementation: backup_transaction.rs, git_capture.rs, local_archive.rs, forge_capture.rs, recovery_export.rs.

Relevant test evidence: e2e_encrypted_repository_lifecycle; interrupted_transaction_never_publishes_manifest.

Outstanding: remote acquisition, journals, Windows ACL, fault injection and CLI.

| Acceptance checkbox (from issue) | Initial status |
|---|---|
| RT-C08–10, C19–20: same-day collision, missing LFS/assets, bad key, stale backup, privacy and credential absence. | Open / partial or not yet verified |
| Fault injection disk full, interruption, corruption, symlink/path traversal, concurrent DB write; existing snapshot preserved; failure never marked verified. | Open / partial or not yet verified |
| Restore exact declared refs, tags, selected asset hashes and DB; untracked/stash/ignored state explicitly accounted, not implied by bundle. | Open / partial or not yet verified |
| Native tests for Windows/macOS/Linux filesystem and key access, no plaintext fallback or secret export. | Open / partial or not yet verified |
| Restore report distinguishes Git contents vs repository identity, permissions, secrets and forge metadata; deletion remains disabled. | Open / partial or not yet verified |

## #10 — [E09 / Workflow] Multi-channel release verification and contribution reconstruction plans

Baseline implementation: obligations.rs, winget.rs.

Relevant test evidence: duplicate_ambiguity_and_rejection_block_new_submission.

Outstanding: Scoop/Homebrew/crates/GitHub adapters, reconstruction, tool integration.

| Acceptance checkbox (from issue) | Initial status |
|---|---|
| D1/D2: two products and two releases, same upstream recipe; changed upstream rule and duplicate existing PR stop proposal. | Open / partial or not yet verified |
| Scoop autoupdate lag and false-current manifest, Homebrew tap vs core/cask and revision, crates yank, partial channel query and mismatched installer hash. | Open / partial or not yet verified |
| Per-channel state distinguishes submitted, merged, published, install-tested, unknown; exact actor and reason; repeated sync idempotent. | Open / partial or not yet verified |
| Native tool output and artifact provenance where runnable; unknown for unsupported platform; no production package write. | Open / partial or not yet verified |
| Compare task against actual GoReleaser + manual workflow; report measured repeat-task rework. | Open / partial or not yet verified |

## #11 — [E10 / Workflow] Virtual organization, transfer preflight and CLI/TUI/MCP parity

Baseline implementation: report.rs, inventory.rs.

Relevant test evidence: report_escapes_untrusted_text_and_discloses_partial_authority.

Outstanding: TUI/MCP, virtual groups, transfer preflight and native interface evidence.

| Acceptance checkbox (from issue) | Initial status |
|---|---|
| Active fork or unknown transfer condition blocked; destination collision and old redirect reuse reported, no live transfer. | Open / partial or not yet verified |
| TUI/CLI/MCP output semantic parity, unknown preserved, author filter presentation only, no permission bypass or arbitrary GraphQL. | Open / partial or not yet verified |
| Native terminal tests, focus refresh and cancellation; bounded polling, explicit opt-in, offline stale state. | Open / partial or not yet verified |
| Test hostile text in PR titles/branch names and MCP calls; zero unintended writes. | Open / partial or not yet verified |
| Explain external dependency limitations; no remote organization change in this epic. | Open / partial or not yet verified |

## #12 — [E11 / Restricted] Per-action approval, remote mutation journal and disposable recovery gates

Baseline implementation: retention.rs, backup_transaction.rs (prerequisites only).

Relevant test evidence: each_gate_independently_blocks_for_unknown_fail_missing_or_stale.

Outstanding: typed approvals, journal, replay, disposable remote authorization; production mutation disabled.

| Acceptance checkbox (from issue) | Initial status |
|---|---|
| Changed ref/reopened PR/permission revoked/expired digest blocks; approval cannot be reused across target/action. | Open / partial or not yet verified |
| Interrupted response and async fork/transfer reconcile; no blind duplicate. | Open / partial or not yet verified |
| Independent backup/restore proof exact scope before destructive action; known unrecoverable metadata disclosed, unknown blocks. | Open / partial or not yet verified |
| Authorized disposable remote tests demonstrate intended operation and postcondition or mark blocked; no fake green from dry-run. | Open / external gate |
| Security review and owner decision required before shipping mutation; read-only alpha/release remains independent. | Open / external gate |

## #13 — [E12 / Release] Native distribution, release attestation and competitive scorecard

Baseline implementation: ci/native.py, ci/installed_e2e.py, .github/workflows/full-ci.yml, .github/workflows/baseline-provenance.yml.

Relevant test evidence: native install/remove, security, baseline provenance jobs.

Outstanding: upgrade, SBOM, signing/notarization, license, release and channel authorization.

| Acceptance checkbox (from issue) | Initial status |
|---|---|
| Exact SHA CI evidence, native --version/--help and fixture workflow plus clean removal; package install proof, not just build. | Open / partial or not yet verified |
| Signed/checksummed artifacts and provenance appropriate to release; scan failures explicit. | Open / partial or not yet verified |
| All advertised features have tests, RT-C/RT-U mapping and pass/fail/unknown scorecard. No false safe deletion; zero unintended writes. | Open / partial or not yet verified |
| Read-only releases do not depend on remote mutation proof; mutation release blocked until E11 approval. | Open / partial or not yet verified |
| Owner authorizes publishing or external distribution PR separately. | Open / external gate |

No release, package submission, live repository mutation or pilot is authorized by this register. New PR head CI must be linked after verification. Local environment lacks Cargo/rustc and GitHub DNS; Rust formatting/compile and native execution are pending strict CI, not locally passed.

## Continuation candidate

#4: read-only ledger open, bounded metadata index and explicitly named recipe retrieval; missing database is not created. #8: explicit bounded marker scan CLI; no Git configuration is read or executed. Both have mandatory regression coverage and installed-CLI cases. No claim of complete ledger portability or authenticated local Git evidence. Sources: https://sqlite.org/wal.html and https://git-scm.com/docs/gitrepository-layout.html. CI pending.

#6/#7/#10: manual release-obligation evaluator exposed via CLI, explicit unverified provenance and a synthetic two-product/two-release journey. Zero observation timestamp is stale. GitHub Releases added as a manual mapping channel, not a live adapter. No provider publication/install or human pilot claim. Mandatory regression and installed CLI checks pending.

#4/#9 continuation: single-recipe portable JSON with size/version validation, immutable-revision conflict refusal, no implicit missing destination creation, and standalone ledger backup verification CLI. No full ledger export, remote restore or authenticated digest claim. Strict dry-run 48639375174 failed on one obligations.rs closure layout; exact formatting correction applied in this candidate. Source: https://sqlite.org/lang_transaction.html. New Rust tests pending.

#6/#10: exact-ID GitHub release metadata adapter and CLI; bounded GET-only asset inventory, release and stable repository revalidation, no byte download or install proof. Mock drift rejection and installed CI guard included. Official schema: https://docs.github.com/en/rest/releases/assets. Candidate runtime validation pending.

#5: bounded authored PR attention queue connected to exact-head and required-policy observations with per-row warnings and canonical PR links. Unavailable policy is explicitly unknown; no resolved threads/stack or merge authority claimed. CI guard and mock regression authored. Full GraphQL thread pagination and persistent filters remain open.

#11: virtual owner grouping and experimental fixed-scope legacy MCP stdio with one read-only tool, bounded frames/messages, explicit startup snapshot selection, CLI parity and installed fixture. No transfer, arbitrary paths, shell, live access or mutation tools. Legacy protocol source: https://modelcontextprotocol.io/specification/2025-11-25/basic/lifecycle. Modern 2026-07-28 protocol, Ratatui and client interoperability remain open.

#3/#5: first static GraphQL query transport, fixed endpoint/query with typed variables, shared request limits and no arbitrary query text. Thread summaries independently page with identity/head/count/cursor validation, retain partial errors without echoing provider text. No live GraphQL schema certification or nested comments/addressee/stack coverage yet. Official references: https://docs.github.com/en/graphql/guides/forming-calls-with-graphql and https://docs.github.com/en/graphql/reference/pulls. Authored fixture and installed CI guard pending execution.

#8/#9: expose local status/worktree evidence parsers without executing Git on discovered paths; path-free aggregate output and caller-supplied provenance, no retention authority. Explicit trusted bundle rehearsal CLI wraps existing digest/ref/fsck verification with bounded scratch, no live overwrite. No complete backup/authenticated capture claim. Official reference: https://git-scm.com/docs/git-status and https://git-scm.com/docs/git-bundle. Regression and installed CLI checks added; runtime pending.

#12: fixture-only typed Archive/Delete plan, stable target/action/policy/evidence/nonce/expiry digest, exact confirmation, fresh retention reevaluation, persisted pending/uncertain and terminal rehearsal states, replay/active-target refusal under SQLite immediate transaction and exact-target synthetic reconciliation. No live transport, production approval, CLI capability, authenticated postcondition, disposable remote test or issue closure. Local journal assumes private trusted path; not a security boundary. Mandatory regression pending.

#6/#10: pinned WinGet YAML blob byte identity verification and first Scoop official bucket adapter with fixed paths, bounded strict base64 decoding, Git SHA-1 object identity (not authenticity), exact version and architecture-specific declared SHA-256 metadata, inert scripts/autoupdate. No native YAML validation, installer bytes, install or publication proof. Sources: https://docs.github.com/en/rest/git/blobs and https://github.com/ScoopInstaller/Scoop/wiki/App-Manifests. Mandatory parser and installed authentication guards added. Mutation journal formatting fixed from run 48649936821.

#10: separate credential-free bounded public registry GET adapters for crates.io sparse exact version and yank/declared archive hash, Homebrew official formula/cask metadata and stable version/revision/bottle rebuild/checksums. Fixed endpoints, no redirects/proxies, explicit CI block and malformed identity/duplicate record fixtures. No archive or bottle bytes, variant selection, native install, custom taps, or automated submission proof. Sources: https://doc.rust-lang.org/cargo/reference/registry-index.html and https://formulae.brew.sh/docs/api/. Runtime pending.

#6/#7/#10: separate scope-bound durable manual release observation history and queue with immutable exact product/channel/package/architecture/version/timestamp key, idempotent retry, conflicting payload refusal, latest-per-key query and current-time staleness evaluation. Bounded results and explicit manual provenance, never native installation or submission authority. Two versions/reopen/scope/stale fixture and installed commands added. Live adapter evidence ingestion and autonomous submission orchestration remain open. Prior package formatter output applied exactly from run 48650870239.

#3/#11: separate scope-bound preference revisions for stable-ID aliases, virtual groups and display exclusions; exact revision sequence, idempotent retry and stale-writer conflict handling. Historical inventory view separates excluded rows, reports unmatched preferences and bounds output without changing inventory. Rename/recreation and scope regression plus installed record/refusal cases authored. No live credential authority, persistent scan cursor or actual organization transfer. Applied exact release store formatting corrections from run 48653243483. Runtime pending.

#9: portable encrypted fresh-machine rehearsal CLI with exact raw wrapping-key input into zeroizing storage, bounded encrypted package, authenticated manifest/key reconciliation, explicit missing component/loss report, no live restore/retention authority. Capture/scratch canonical disjointness guard and final-component link refusal. Fixture verifies wrong/truncated/extra keys and scratch cleanup without original store. Full remote LFS/asset/wiki coverage, secure parent/ACL races, power-loss proof and native UX remain open. Exact inventory formatter correction applied from run 48654246907. Runtime pending.

#8/#12: manual offline retention preview against existing 27-gate policy, typed versioned input and bounded evidence count, current-time staleness, per-gate supplied coverage and explicit hypothetical classification, never emits plan/digest/authorization even with all passes. Mandatory regression and installed tests authored. No automatically authenticated evidence collection or live mutation. Runtime pending.

#4: immutable ledger recipe recheck with pinned commit/document hash claims, explicit human confirmation, typed predicates and 7-day fact age, product/package-bound rejection basis, irrelevant-fact suppression, relevant changes and rule drift handling. Uses existing recipe persistence/export and read-only DB; no schema migration. Rule/fact data is manually supplied, no actual provider document fetch or authenticated approval. Mandatory regression and installed identity refusal authored. Runtime pending.

#4: pinned GitHub guideline observation, stable repository ID revalidated before/after, exact commit SHA and allowlisted CONTRIBUTING.md path, bounded blob verification and document SHA-256. Separate from typed human-interpreted rule recipe; no automatic import, verified predicate or submission authorization. Mock GET trace/hash fixture and installed guard authored. Runtime pending.

#10/#13: cross-project Agent research and existing package repositories inspected; see DISTRIBUTION_REUSE.md. Custom tap/bucket target probe with stable repo ID, current base, exact existing definition blob/SHA-256, bounded overlapping open PR file/rename detection and repeated identity/base/open-list checks. No full PR-head coverage or absence proof, no package execution or publication. Existing Clickless planner remains canonical, no duplicate taps. Runtime pending. Exact eligibility formatter correction from run 48656717481.

#10: package-target open PR snapshot now includes provider ID, head/base SHA and refs; duplicate ID refusal and head-drift regression extend the existing test. Repeated snapshots not atomic and no closed/history/branch search or absence proof. Exact formatter correction applied from run 48657553634. Runtime pending.

#10: deterministic offline Scoop existing-definition update preview, canonical stable version comparison, exact original text SHA-256 and actual local asset digest, single-x64 GitHub release URL binding, metadata preserved, same-version checksum conflict and downgrade refused. Based on existing Clickless/DIYPets shared bucket definitions; no archive layout/provider authentication, native installation, target revalidation or submission. Regression and installed relative-path refusal authored. Applied exact formatting from run 48658040563. Runtime pending.

#10: inert single-asset Homebrew cask/formula textual update preview based on actual Clickless tap definitions; local bytes and existing definition digest checked, version/hash/URL only changed, other old-version references counted, downgrade/same-version checksum conflict refused. DIYPets multi-platform formula deliberately unsupported until per-architecture binding. No Ruby execution, authenticated release source, native install or submission. Regression and installed guard authored. Exact Scoop formatter correction applied from run 48658874399. Runtime pending.

#6/#10: x64 portable WinGet multi-file preview using existing DIYPets manifest shape and Clickless preflight principles. Actual local size/SHA256, safe identity/version, case-insensitive duplicate executable/alias/dependency refusal, quoted metadata, exact release URL and consistent three files/path. Native schema, archive layout, PE architecture, source/ordering/duplicate/install evidence remain unverified. Regression and installed guard authored; exact Homebrew formatter correction from 48660013999. Runtime pending.

#6/#10: authenticated release-asset verification CLI joins explicit repository/release/asset ID and exact name to actual local asset bytes, provider digest/size, verified bounded SHA256SUMS.txt bytes and unique matching hash entry, with repeated release metadata before/after. Draft/prerelease/unpublished, duplicate names, missing digests and changed evidence refused. Private quiescent local staging required; no download, signature, ZIP/PE, install or submit authority. Mock positive/tampered sum regression and installed credential guard authored; exact WinGet formatter output from 48660665681. Runtime pending.

#6/#10: combined package-verify-preview command reuses existing three candidate generators and fresh authenticated release verification, binds product/repository/tag/asset bytes and digest, rehashes local file, never trusts imported provider flags. Explicit bounded config file and credential stdin separated. Nested manual preview remains partial; no archive layout, target, duplicate or install verification. Regression binding mismatch and installed invalid path/credential guard authored. Earlier exact HEAD e6aa691 candidate job 149561610591 succeeded; later runtime pending.

#6/#10: package-plan combines same-session release and existing custom destination observations, verifies exact original definition hash against live pinned base, repeats destination evidence, flags overlapping open PRs, preserves downgrade/same-version/unchanged classification and never authorizes submission. Partial only; no first-add, WinGet destination planning, complete duplicate coverage, atomicity or native install. Regression and installed credential guard authored. Exact combined-preview formatter output from run 48661808153. Runtime pending.

#10: destination observations now include a SHA256 of sorted stable PR identity/head/base/ref bindings; repeated package-plan checks compare it rather than only counts/overlap numbers. Channel/path mismatch refused (Scoop bucket JSON, Homebrew formula or exact named cask). No claim of atomicity or complete duplicate absence. Exact formatter correction from 48662886694; earlier dd09085 candidate job 149567612645 passed 182 Rust tests and strict checks; latest runtime pending.

#10/#13: package-presence adds first-add destination reconnaissance with stable repo ID, exact base commit and root tree identity, bounded complete tree, case/type collision distinction, and repeated base/repo checks. No 404-to-absence or duplicate-history claim. Regression and installed credential guard authored. Exact rustfmt correction from 48665836959; preceding 71dfddc candidate succeeded, downstream macOS pending at inspection. Latest runtime pending.

#10/#13: bounded historical path and rename inspection includes recent closed/open PRs, retains hits with incomplete file lists, checks stable identity/head/base bindings twice, reports history truncation. No merge/rejection interpretation or complete duplicate absence; no integration into first-add plan yet. Regression and installed guard authored. Exact formatter correction from 48667636430. Latest runtime pending.

#10/#13: package-first-add joins live pinned presence and bounded history, refuses changing destination observations, preserves explicit review states for existing definition, collision, historical overlap and incomplete history. Parent directory symlink/type/case collisions detected. Regression and credential guard authored; no candidate generation, full-history proof, publication or acceptance closure. Runtime pending.

#10/#13: first-add Scoop candidate generation now joins explicit metadata, actual local artifact, authenticated release evidence and pinned first-add destination review. Exact package filename binding and duplicate executable refusal. Candidate suppressed for collisions, overlaps or incomplete history; no license/ZIP/native install or complete duplicate proof. Regression and credential guard authored. Exact first-add review formatting correction from 48669399360. Latest runtime pending.

#10/#13: narrow first-add Homebrew cask preview using common authenticated first-add plan and exact Casks/package.rb binding, conservative Ruby literal validation, actual local digest, and collision/overlap/incomplete-history candidate suppression. Regression and credential guard authored. Formula/multi-asset, archive/signature/native validation pending. Exact Scoop formatting correction from 48670090973. Runtime pending.

Certified checkpoint: 9de93a793990aa36dcbbe8a55b2601f19c756da7, [run 48670617185](https://github.com/smresponsibilities/repotidy/actions/runs/48670617185): all 18 jobs passed, candidate 194 Rust tests (41 CLI, 135 core, 7 Git, 8 inventory, 2 scale, 1 doc), strict formatting/Clippy and native/browser/competitor/security/credential/final certification. This is evidence at that exact SHA only, not blanket product acceptance. #6/#10: WinGet presence now walks bounded nonrecursive pinned tree chain at official repository stable ID 197275551, rejects truncation and case/type collisions, distinguishes missing path without interpreting 404, rechecks master/repository identity. Regression and installed guard authored; new HEAD runtime pending.

#6/#10: WinGet package-plan reuses authenticated release and existing manifest preview with pinned official version-path observations before/after, binds exact package/version/path and suppresses files for present version/collision. Moving base refused; manual-only absent state, no open/historical PR, duplicate, version-order, native schema/install or publication proof. Regression and installed guard authored. Exact subtree formatting correction from 48745287870. Latest runtime pending.

#6/#10: WinGet package-plan includes bounded package-name PR search across open/closed history, validates actual version path/rename matches against PR identities and head/base before/after, retains merge state, withholds candidate for overlap or reported incomplete search/file lists. Search is not exhaustive; duplicate absence always false. Regression authored. Last complete certification 9de93a7; new runtime pending.

Cross-epic continuation: #5 attaches bounded independent thread coverage to exact-head attention rows, never infers contributor addressee or readiness. #3/#11 bounds historical group output and preference JSON allocation while preserving total counts. #11 adds read-only transfer preflight with repeated source/admin/fork, destination owner and collision evidence; all forks blocked and 404 ambiguous. No remote authorization. Regression and installed guard authored. Runtime pending. Exact WinGet overlap formatter output from 48758904789.

## Verified acceptance evidence (not current HEAD certification)

Run [48670617185](https://github.com/smresponsibilities/repotidy/actions/runs/48670617185) tested merge commit `b576a55146b953e797357864ab024ad9f754c105`, parents `ca918ff418b4ce237ec36fd91a1ca14a18e205d5` and PR head `9de93a793990aa36dcbbe8a55b2601f19c756da7`. Both merge and branch commit have tree `10b216e2a9e9586bf6ec4ccc5356e83ec77e17ac`. 18/18 jobs succeeded; strict candidate 194 tests. Rust 1.90.0. Exact command logs, host/compiler/build/lock hashes and unsigned fixture install/run/remove evidence are in the following uploaded artifacts. These are GitHub-reported ZIP archive digests, not signature claims.

| Artifact | ID | SHA256 |
|---|---:|---|
| candidate-validation | [16466548574](https://github.com/smresponsibilities/repotidy/actions/runs/48670617185/artifacts/16466548574) | `deaf1e80ad53c470e287ed6c0d06c8c5c7525a3da52ae930259ab3ca837ddbba` |
| full-certification | [16470775546](https://github.com/smresponsibilities/repotidy/actions/runs/48670617185/artifacts/16470775546) | `0980587edf3bae9ada23dc5b2b799e365c710a15e3ed4016eaf85bbfbb1bbaf5` |
| native-x86_64-unknown-linux-gnu | [16466843672](https://github.com/smresponsibilities/repotidy/actions/runs/48670617185/artifacts/16466843672) | `a1a6cb2c3d4926a65305643406de0a061e57364809305e10d0bb54cff982c397` |
| native-x86_64-pc-windows-msvc | [16468410747](https://github.com/smresponsibilities/repotidy/actions/runs/48670617185/artifacts/16468410747) | `e64690fc56b2eb0e3ce46b46e0ff156b1ff10a3d5277fbccfa642639b212b16d` |
| native-aarch64-apple-darwin | [16467844665](https://github.com/smresponsibilities/repotidy/actions/runs/48670617185/artifacts/16467844665) | `e33f583273660b866fc66f61e8a2cd11fd35422cb20a3bbc842bb538946b7d54` |
| native-x86_64-apple-darwin | [16468882221](https://github.com/smresponsibilities/repotidy/actions/runs/48670617185/artifacts/16468882221) | `9a94c1ea5cd536e7c7c7fd8b9800fd81abc89a1ab613ec4e13f7e89feea9dd22` |

Three original CI/fixture criteria have checkpoint evidence; 55 other original criteria remain open, and latest exact-head recertification remains mandatory for all applicable runtime criteria. Native fixture install is not native installation of generated production package manifests. No issue is closed. Added explicit all-protection and PR/obligation invalidation regression, bounded historical output and thread identity regression; new tests not yet executed.

## Exact checkpoint and native upgrade candidate (2026-12-11)

- Full run [48760466971](https://github.com/smresponsibilities/repotidy/actions/runs/48760466971) completed success, 18/18 jobs, exact branch c670d58e3f3427c61e48fb46d5a89230d8c2ef80; tested merge e11076edeff27e16af517e2831e1803ab22c7a4f. Both Git trees are 6008e7c2f04b4f8afe477216b12a447891a5cbb5. Linux candidate log: 44 + 142 + 7 + 8 + 2 + 1 = 204 passed Rust tests, no failed or ignored. Windows workspace has two fewer platform-specific tests, with independent doc-test rerun on each native platform. Strict fmt, Clippy, locked release build, feature contract, installed journeys, four native platform families, eight credential jobs, browser, security and pinned competitor all passed. Certification artifact 16510769285 SHA-256 be9d7ded6a82b6826f2ed5495f05b70afcc1265eea59be7c42fe233396b66e3b. Native artifacts: Linux 16511216966, Windows 16510809793, Intel macOS 16511726040, Apple Silicon 16509868730. Artifact API archive digests, not signatures or independently extracted binaries.
- New candidate adds native DEB, PKG and MSI package version 0.1.0 -> 0.1.1 transactions, checks installed receipt/registry version and exact binary SHA-256, reruns installed CLI journeys after upgrade, requires cleanup, and records native artifact checksums/source tree/lock/compiler. Both packages intentionally contain the same candidate binary: this proves package lifecycle only, not migration between two published application releases. WinGet validates a synthetic MSI manifest, not installation through the production WinGet channel. No signing, publication, owner credentials, or remote mutation.
- Local independent Debian probe ran on a temporary dpkg root with a synthetic shell payload: build/install 0.1.0, query version, hash and execute, upgrade 0.1.1, query version, hash and execute, remove and verify absence; all commands exited 0. No Rust/Cargo or GitHub DNS in local environment; no local application compilation or actual macOS/Windows test claim. Native candidate must receive fresh exact-head full CI. No acceptance checkbox closed.
- References: https://manpages.debian.org/unstable/dpkg/dpkg-query.1.en.html ; https://keith.github.io/xcode-man-pages/pkgbuild.1.html ; https://documentation.help/WiX-3.10.1/majorupgrade.html .

## Historical inventory comparison and MCP drill-down

`history --db PATH --actor ID --selection ID --changes --json` compares the latest two saved observations of precisely the selected scope in a single SQLite read statement. Stable provider IDs distinguish renamed/changed repositories from newly observed or no-longer-observed rows. Missing rows never establish deletion, regardless of source completeness; both timestamps, warnings and coverage are retained. Reports limit each changed category to 1,000 rows and retain complete category counts. With fewer than two observations no comparison is fabricated. MCP adds `inventory_page` (required integer offset and limit, 1–100 rows), stable-ID ordering and explicit next offset, on the same fixed historical snapshot; no path, scope override, remote action or current-authority claim. Existing summary remains unchanged. Three new mandatory Rust regressions plus installed CLI/MCP scope, comparison and parity checks. Legacy MCP protocol only; no Ratatui, live incremental sync or newer-client certification claimed. Runtime pending CI. No dependencies or new top-level CLI commands.

## Scoped saved attention presentation (candidate)

Use `attention LIMIT --view ABSOLUTE_JSON_FILE --token-stdin --json` with a caller-private reusable JSON file containing schema_version: 1, the exact scope {actor:{host:"github.com",provider_id:ID},selection:ID}, actors (array of known actor labels), and upstream_ids (array of stable provider IDs). Empty arrays select all. The file is size bounded, rejects unknown fields and duplicate filters, and is validated before credential access. The authenticated scope must match before the queue is queried. The returned queue retains all original observed rows, warnings and coverage; presentation.visible_row_indices identifies matching rows and reports hidden/unknown counts. No search narrowing, retention exclusion, merge authority or remote write. This is saved file-based presentation, not an automatically managed filter database; caller must keep the config in a trusted private path. New mandatory Rust regression and installed CLI refusal checks authored. Runtime pending CI.

Prior candidate 5bb86ea failed strict formatting only (run 48771086073); applied the two exact rustfmt changes in mcp.rs and snapshots.rs. Prior native-upgrade candidate a2c69fd passed all 18 jobs in run 48769411342, including the four native install/upgrade/launch/remove fixture jobs. Independent local SQLite 3.46.1 latest-two scoped query probe executed 5/5 assertions with unchanged database SHA-256; no local Rust toolchain. New exact-head certification required. No issue closure or external publication.

## Locked source SBOM and attention formatting correction

Candidate 49a22f9 failed strict formatting (run 48771835607) before compilation. Applied every emitted correction in main.rs and pull_evidence.rs, without changing Rust semantics or disabling checks. New CI gate generates a CycloneDX 1.6 workspace source SBOM using locked Cargo metadata and Cargo.lock, checks registry archive checksums, unique identities, workspace roots and closed dependency graph; records declared license strings (unknown stays unknown), lock-only entries, commit and lock SHA-256. Deterministic identifiers avoid embedding local absolute metadata IDs. CI runs six independent Python tests and publishes workspace.cdx.json plus SHA-256 in candidate-validation. Local execution: Python 3.13.5, python ci/sbom.py --self-test, 6/6 passed, exit 0, script Git blob 3f40a25a7249c078bfdb5774469a03126c5a82d1 and SHA-256 72bc48aba373d73bb4a91f619768f397566d3a74c65b4d1e2692640711f3a95b. References: https://doc.rust-lang.org/cargo/commands/cargo-metadata.html ; https://github.com/CycloneDX/specification/blob/master/schema/bom-1.6.schema.json . This is a workspace resolution inventory, not per-binary composition, external schema certification, license approval, a signature or a publication. No dependencies added; exact-head runtime still pending; no issue checkbox closed.

## Replay-validated inventory checkpoints (candidate)

New explicit commands: `repotidy scan --token-stdin --json --snapshot-db ABSOLUTE_PATH --page-budget N` (1–100 pages) and the same with `--resume N` (additional pages, combined cap 100). Resume authenticates the selected scope, opens only its latest page-budget observation, replays the full prefix in a fresh bounded session, and compares stable IDs and all observed repository fields before continuing the freshly obtained cursor. Prefix mismatch, terminal page or provider failure blocks continuation and does not replace the saved checkpoint. Only deliberate local pauses or completed traversals are saved by this command. No cached cursor or stored credentials are trusted, no automatic provider retries, no network-write API. Prior ordinary scan semantics remain; this is replay-based resumption, not a request-saving incremental sync or atomic provider snapshot. Explicitly report checkpoint flags; ordinary snapshot storage remains immutable and same-timestamp conflict fails closed. Two mandatory Rust fixture tests cover exact cursor sequence, scope/duplicate/changed prefix rejection, terminal/failure behavior; installed CLI guards cover invalid budget, path and CI credential blocking. Runtime pending exact-head CI. No new dependency.

Previous checkpoint 436f7925aab09a1856b20359581c3e574be3ca89 certified in run 48774045574: 18/18 jobs, Linux 208 Rust tests (44+146+7+8+2+1), none failed or ignored; source SBOM 217 components/218 graph nodes. Certification artifact 16518167185 archive SHA-256 7d050606ac8b1c304aa4150a48c2412a5d3c30280b514b8022c161a956e4bc52; candidate artifact 16516144676 SHA-256 d828fa639619e9650425816fa7c2479146df6323df505f679649f678002b6e79. API digests only; no signature or external publication. No acceptance checkbox closed. Local Rust toolchain unavailable.

## Multi-platform Homebrew reconstruction preview

Added `package-preview brew-multi --stdin --json` for explicit nested OS/architecture blocks matching the shared DIYPets tap pattern. Input JSON binds schema_version, product stable ID, repository, Formula identity, new version, exact existing definition and SHA-256, plus 2–4 platform entries (target, asset_name, absolute path, artifact bytes/SHA-256). Supports macOS arm64/x64 and Linux arm64/x64 when each uses its own six-line OS/arch block. Every URL/hash must match a supplied block; each local artifact is verified separately, with distinct target, asset, path and digest. Only version, exact per-platform URL and checksum lines are replaced. Same-version checksum changes and downgrades emit no candidate. Other version references counted, no Ruby evaluation or archive/native install claim. Official nested block guidance: https://docs.brew.sh/Formula-Cookbook . Existing owner formula inspected at smresponsibilities/homebrew-tap Formula/diypets.rb. This is offline preview only; fresh same-release multi-asset provider binding and destination checks remain open. Mandatory Rust regression and installed malformed-input guard authored. Corrected exact checkpoint-test rustfmt diff from run 48776753596 (failed before compilation). Prior 436f792 certification remains valid; latest code requires new CI. No dependency, package publication, or external PR.

## Authenticated multi-platform release binding (candidate)

`package-verify-multi RELEASE_ID SUMS CONFIG --token-stdin --json` consumes an explicit absolute private JSON configuration {schema_version:1, asset_ids:{TARGET:ID}, preview:BREW_MULTI_INPUT}. It reuses the multi-platform generator and existing authenticated release asset verifier for every platform, including provider digest, exact SHA256SUMS asset bytes and selected stable release. Unique nonzero per-target asset IDs required. Full release observations bracket verification and each asset/checksum identity is bound to the same baseline release; local artifact hashes/preview rechecked after provider observations. No candidate returned on detected release drift. No automatic submission, signatures, archive platform validation or destination overlap reconciliation. New mandatory cross-release/checksum mismatch regression and installed credential/invalid-input guard authored; not yet compiled locally (Rust unavailable). Corrected exact two rustfmt changes from 48777270671; no gate weakened. Last full certification 436f792, 18/18 jobs and 208 Rust tests. No issue closure or external publication.

## Consolidated distribution and native recovery candidate

- Fixed a cross-release verification defect discovered by inspecting the actual release_report shape: it omitted repository_path, while multi_release_binding required it. The read-only report now carries that exact selected path alongside stable repository ID. The latest previous candidate 99cd0c2 passed strict formatter, Clippy, Rust tests and feature coverage at inspection (48778675307); installed/native certification not yet verified.
- `package-plan-multi RELEASE_ID SUMS CONFIG --token-stdin --json`: config schema_version:1, destination:{repository:RepoId,path,branch,file}, release_plan:{schema_version:1,asset_ids,preview}. Requires existing Formula/*.rb target, authenticates all release assets, checks exact original formula digest and repeated pinned destination/open-PR bindings. Destination drift rejects; known overlap suppresses candidate. Shared reconciliation also checks both observations for single-asset plans. No closed-PR absence, actual native install, signature, or external PR authority.
- `backup capture-native SNAPSHOT DEST SCRATCH GIT --stdin --trusted --json`: stdin schema_version:1, artifacts:[{component,path}] for selected pre-staged regular files. Explicit unique nonzero snapshot hex and absolute paths, trusted private quiescent directories, distinct components and canonical file paths. Native keys stored and recovered through separate OS namespace; manifest-last encryption then independent semantic rehearsal via existing ledger/Git/archive adapters. Reports missing components and explicit unverified release/forge coverage, never complete backup or retention approval. Failure may leave ciphertext/orphan keys; no destructive cleanup or blind retry. Native store writes blocked in CI; core fixture uses injected in-memory key callbacks, not production keychain. No portable key-package creation command, automated acquisition, ACL certification, or real forge restore. Native key writes serialized by caller.
- Two new mandatory core regressions and two installed blocked-live/native-store guard cases. New runtime pending exact-head CI; local Rust unavailable. No dependencies added; no issue closure.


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


### Historical attention terminal integration

The terminal accepts an explicitly selected absolute `--attention PATH` report and `--view attention`. Only a bounded, scope-bound projection of known PR identity/action fields is displayed; arbitrary metadata is excluded, prior actor is historical, current actor is unknown, and merge authority is false. Wrong scope and authority claims are rejected. This is an unverified imported observation, not persistent authenticated live task storage; no refresh or remote mutation. Mandatory Rust regression and installed CLI integration authored; exact-head CI pending.


### Recovery journal inspection and terminal backup view

`backup journal SNAPSHOT SCRATCH --json` and terminal `--journal SNAPSHOT SCRATCH --view backup` inspect explicit trusted private scratch markers without credentials or restore. Missing, incomplete, failed, verified-marker and inconsistent states remain distinct. Exact marker bytes and file type are checked; symlink/reparse markers are refused. Markers cannot prove authenticated recovery or permit retry/retention. Caller must ensure quiescent private parents; no global scope binding or power-loss proof. Unit and installed fixture authored; exact-head CI pending.


### Bounded nested organization inventory

Explicit `scan-graphql --organizations --token-stdin --json` discovers up to 20 credential-visible memberships in two independent pages, then traverses each observed owner's repository connection up to ten pages with the shared session request/deadline guard. Stable viewer/organization IDs, duplicate membership identities, count and cursor consistency are checked. Each organization retains its own report; partial nested results do not erase previous evidence. Not an atomic snapshot or all-authorized-scope proof; no personal snapshot persistence or retention authorization. Fixed query only; mandatory mock and installed credential refusal authored. Official schema: https://docs.github.com/en/graphql/reference/users and https://docs.github.com/en/graphql/reference/orgs. Exact-head runtime pending.


### Provider-acquired encrypted forge metadata

Explicit `backup capture-forge SNAPSHOT DEST SCRATCH GIT OWNER/REPO ID --token-stdin --trusted --json` now joins fixed authenticated GET observation, a bounded aggregate metadata budget, temporary private source, encrypted manifest-last capture, native key callbacks and independent semantic rehearsal. No issue/release content is printed. Temporary plaintext exists in trusted scratch and is removed on normal completion, not securely erased or crash-proof; Windows ACL and authenticated portable provenance remain unverified. Omitted release bytes, wiki, comments, reviews, permissions, secrets, artifacts and original identities remain explicit. No full backup/retention authority. Mandatory mocked encrypted capture and installed CI credential refusal authored; exact-head runtime pending.


### Persistent historical attention projections

Explicit `attention record --db PATH --actor ID --selection ID --revision N --stdin --json`, `attention history` and TUI `--attention-db PATH` provide a guarded SQLite revision store. Only projected known fields are persisted; scope and revision are explicit, retries idempotent, stale/conflicting revisions refused, stored payload revalidated on read, missing read-only DB never created. Caller controls private DB directory; no encrypted or authenticated live evidence, no current task/merge/retention authority. Unit and installed fixture authored; exact-head CI pending.


### Persistent conditional inventory cache

Opt-in `scan --token-stdin --json --cache ABSOLUTE_DB` stores bounded validated REST page payloads in a private caller-selected SQLite database. Cache HMAC is bound to the supplied session credential, API version, origin and stable scope; no token is stored. Only fresh provider 304 replies can reuse cached rows. Tampered, mismatched or expired credential cache entries are cold misses; completed observations alone update the cache. Reports count reused pages, not fewer HTTP requests: conditional requests can reduce payload and eligible provider rate-limit use, not round trips. Private repository metadata is not encrypted at rest; use a private directory and do not share the database. This is not authenticated live deletion authority or an atomic snapshot. Mandatory warm/cold/tamper fixture and installed CI refusal authored; exact runtime pending.


### Provider release-asset acquisition

`backup capture-release SNAPSHOT DEST SCRATCH GIT OWNER/REPO REPO_ID RELEASE_ID --token-stdin --trusted --json` acquires one exact release asset set, repeated authenticated release/asset identity and digest checks, bounded byte transfer (512 MiB aggregate), selected asset encryption and independent semantic rehearsal. Fixed asset API accepts binary 200 or one HTTPS redirect to exact GitHub release CDN hosts; the redirected request carries no session authorization, cookies or referer. Unrecognized redirects are rejected, never logged. No production CDN success claim: mock covers direct 200 and hostile redirect refusal, live credential testing remains external. Staging plaintext is normally removed, not securely erased; private trusted scratch required. No original forge identity, complete backup, portable provider provenance or retention authority. Official API https://docs.github.com/en/rest/releases/assets . Exact-head CI pending.

## Production certification checkpoint

See [production acceptance scorecard](PRODUCTION_ACCEPTANCE_SCORECARD.md) and chronological [crosswalk](ACCEPTANCE_EVIDENCE_CROSSWALK.md). All 58 gates remain open pending compound acceptance and exact-head certification.
