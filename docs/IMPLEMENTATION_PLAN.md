# Engineering ticket inventory

All tickets proposed, not implemented. Each evidence requirement includes exact revision, fixture, command, result and artifact hash; no live account mutation. Dependencies are blocking unless explicitly marked optional.

## RT-001 — Pinned competitor evidence (P0)
- Problem: Pinned competitor evidence must be independently verifiable rather than assumed.
- Scope/dependencies: No dependencies.
- Implementation: Pin revisions, capture licenses/stars/releases/issues; inspect source and run isolated read-only fixtures.
- Failure modes: Unavailable network or hardcoded API => unknown.
- Acceptance: Reproduce matrix with raw artifacts; no live credentials.
- Regression: Fixture A–L and fake token guard.
- Security: Supply chain and privacy.
- Evidence: attach exact command, commit, sanitized fixture and output demonstrating acceptance; mark untested cases explicitly.

## RT-002 — Provider and dependency spike (P0)
- Problem: Provider and dependency spike must be independently verifiable rather than assumed.
- Scope/dependencies: RT-001.
- Implementation: Compare reqwest/octocrab, Git CLI/gix/git2, SQLite backup and credential store on three OS.
- Failure modes: Unsupported APIs, dependency license.
- Acceptance: Record compile/run measurements and chosen rationale.
- Regression: Mock pagination and credential failure.
- Security: No secret output.
- Evidence: attach exact command, commit, sanitized fixture and output demonstrating acceptance; mark untested cases explicitly.

## RT-003 — Account and coverage (P1)
- Problem: Account and coverage must be independently verifiable rather than assumed.
- Scope/dependencies: RT-002.
- Implementation: Implement typed read transport; account/scope fingerprint; paginate owned/collab/org; direct detail.
- Failure modes: Rate limit, partial pages, duplicate IDs.
- Acceptance: Complete vs partial explicit, no write calls.
- Regression: 100+ repo pagination, 403, cursor loop, cap.
- Security: Read-only capability.
- Evidence: attach exact command, commit, sanitized fixture and output demonstrating acceptance; mark untested cases explicitly.

## RT-004 — Explainable classification (P1)
- Problem: Explainable classification must be independently verifiable rather than assumed.
- Scope/dependencies: RT-003.
- Implementation: Evidence-backed multi-label engine and manual overrides, protected IDs.
- Failure modes: Unknown/contradiction.
- Acceptance: Each label has source and rule; name alone insufficient.
- Regression: Unknown name, overlapping labels, self protect.
- Security: No heuristic delete.
- Evidence: attach exact command, commit, sanitized fixture and output demonstrating acceptance; mark untested cases explicitly.

## RT-005 — Ledger schema and export (P2)
- Problem: Ledger schema and export must be independently verifiable rather than assumed.
- Scope/dependencies: RT-003.
- Implementation: Migrations, FK, alias/tombstone and versioned export/import.
- Failure modes: Corruption, name reuse, future schema.
- Acceptance: Upstream records survive fork recreation; atomic import.
- Regression: Migration crash, selective forget, duplicate events.
- Security: Private data and token exclusion.
- Evidence: attach exact command, commit, sanitized fixture and output demonstrating acceptance; mark untested cases explicitly.

## RT-006 — Recipe and eligibility (P2)
- Problem: Recipe and eligibility must be independently verifiable rather than assumed.
- Scope/dependencies: RT-005.
- Implementation: Fetch versioned rule/template snapshots; human review predicates; rejected/deferred triggers.
- Failure modes: Stale rule, malicious content, duplicate.
- Acceptance: Changed-criteria-only reevaluation with provenance.
- Regression: Rule edits, rejection, injection.
- Security: Data not commands.
- Evidence: attach exact command, commit, sanitized fixture and output demonstrating acceptance; mark untested cases explicitly.

## RT-007 — External PR discovery (P3)
- Problem: External PR discovery must be independently verifiable rather than assumed.
- Scope/dependencies: RT-003,RT-005.
- Implementation: Search authored PRs plus head dependency queries; refresh direct base/number.
- Failure modes: Search lag, deleted head, external author.
- Acceptance: Stable IDs and all coverage limitations surfaced.
- Regression: Reopen, same fork multi-PR, null head.
- Security: No false absence.
- Evidence: attach exact command, commit, sanitized fixture and output demonstrating acceptance; mark untested cases explicitly.

## RT-008 — Action queue (P3)
- Problem: Action queue must be independently verifiable rather than assumed.
- Scope/dependencies: RT-007.
- Implementation: Fetch head checks/reviews/threads; map actor and reason, dedupe events.
- Failure modes: Stale CI, unresolved thread, maintainer wait.
- Acceptance: Exact head proof and actionable reason, no auto-comment.
- Regression: Failed old SHA, pending approval, draft.
- Security: Untrusted comments.
- Evidence: attach exact command, commit, sanitized fixture and output demonstrating acceptance; mark untested cases explicitly.

## RT-009 — Local clone evidence (P4)
- Problem: Local clone evidence must be independently verifiable rather than assumed.
- Scope/dependencies: RT-003.
- Implementation: Opt-in roots, canonical paths, Git plumbing, worktree/ref/stash/dirty/LFS observations.
- Failure modes: Locked, shallow, unsafe config, offline machine.
- Acceptance: Unknown explicit, no local write.
- Regression: Windows path, multiple clones, malicious config.
- Security: Subprocess sandbox.
- Evidence: attach exact command, commit, sanitized fixture and output demonstrating acceptance; mark untested cases explicitly.

## RT-010 — Retention evaluator (P4)
- Problem: Retention evaluator must be independently verifiable rather than assumed.
- Scope/dependencies: RT-004,RT-007,RT-009.
- Implementation: Enumerate refs/dependencies; merge equivalence; pure tri-state policy and plan digest.
- Failure modes: Squash ambiguity, shared fork, hidden dependency.
- Acceptance: Hard and unknown gates always block; explain reasons.
- Regression: Property tests, fixture A–L.
- Security: Fail closed.
- Evidence: attach exact command, commit, sanitized fixture and output demonstrating acceptance; mark untested cases explicitly.

## RT-011 — Backup manifest (P5)
- Problem: Backup manifest must be independently verifiable rather than assumed.
- Scope/dependencies: RT-005,RT-010.
- Implementation: Git mirror/bundle, metadata/LFS/assets; SQLite online backup; encrypt and atomic finalize.
- Failure modes: Disk full, permission gaps, bad key.
- Acceptance: Coverage and hash verification, no deletion if incomplete.
- Regression: Fault injection at each write.
- Security: Keys separate.
- Evidence: attach exact command, commit, sanitized fixture and output demonstrating acceptance; mark untested cases explicitly.

## RT-012 — Restore rehearsal (P5)
- Problem: Restore rehearsal must be independently verifiable rather than assumed.
- Scope/dependencies: RT-011.
- Implementation: Restore to temp, verify DB/FK, refs/fsck, assets; explicit loss report.
- Failure modes: Corrupt archive or non-restorable metadata.
- Acceptance: Verified recovery evidence bound to plan.
- Regression: Wrong key, interrupted restore, reinstall.
- Security: No overwrite.
- Evidence: attach exact command, commit, sanitized fixture and output demonstrating acceptance; mark untested cases explicitly.

## RT-013 — Release/channel drift (P6)
- Problem: Release/channel drift must be independently verifiable rather than assumed.
- Scope/dependencies: RT-005.
- Implementation: Store assets and channel adapters; compare versions, publication and install status.
- Failure modes: Broken URL, non-semver, delayed registry.
- Acceptance: Independent channel obligations and dedupe.
- Regression: Synthetic release 0.4.4, auto-update delay.
- Security: No auto-submit.
- Evidence: attach exact command, commit, sanitized fixture and output demonstrating acceptance; mark untested cases explicitly.

## RT-014 — Fork reconstruction plan (P7)
- Problem: Fork reconstruction plan must be independently verifiable rather than assumed.
- Scope/dependencies: RT-006,RT-007,RT-010.
- Implementation: Refresh rules, identity, eligibility, duplicate scan, prepare branch/patch proposal.
- Failure modes: Collision, stale recipe, closed upstream.
- Acceptance: Plan only; no duplicate or stale submission.
- Regression: Recreated ID, changed templates, duplicate entry.
- Security: Validate sandbox only.
- Evidence: attach exact command, commit, sanitized fixture and output demonstrating acceptance; mark untested cases explicitly.

## RT-015 — Organization plan (P8)
- Problem: Organization plan must be independently verifiable rather than assumed.
- Scope/dependencies: RT-003,RT-010.
- Implementation: Compare virtual grouping, permissions, network, secrets names, Pages, package/CI links.
- Failure modes: Active PR, destination collision, unknown policy.
- Acceptance: Active fork blocked; pre/post checklist and manual path.
- Regression: Org fixture, redirect reuse.
- Security: No actual transfer.
- Evidence: attach exact command, commit, sanitized fixture and output demonstrating acceptance; mark untested cases explicitly.

## RT-016 — Approval and mutation transport (P9)
- Problem: Approval and mutation transport must be independently verifiable rather than assumed.
- Scope/dependencies: RT-010,RT-012,RT-014,RT-015.
- Implementation: Separate capability, per-target nonce/digest expiry; fresh preflight; operation journal and reconcile.
- Failure modes: Race, lost response, revoked token.
- Acceptance: Authorized disposable real mutation/restore proof; no blind retry.
- Regression: Reopened PR, force push, ambiguous HTTP.
- Security: No generic write endpoint.
- Evidence: attach exact command, commit, sanitized fixture and output demonstrating acceptance; mark untested cases explicitly.

## RT-017 — CLI/TUI/MCP (P10)
- Problem: CLI/TUI/MCP must be independently verifiable rather than assumed.
- Scope/dependencies: RT-008,RT-010,RT-013.
- Implementation: Stable JSON schema, accessible TUI, read-only MCP tools.
- Failure modes: Unknown coverage, malicious client.
- Acceptance: Parity with CLI policy, no arbitrary shell/SQL.
- Regression: Golden outputs, keyboard and read-only tests.
- Security: No bypass.
- Evidence: attach exact command, commit, sanitized fixture and output demonstrating acceptance; mark untested cases explicitly.

## RT-018 — Native distribution and release gate (P11)
- Problem: Native distribution and release gate must be independently verifiable rather than assumed.
- Scope/dependencies: RT-001,RT-016,RT-017.
- Implementation: CI build/install/execute/uninstall across OS; signed/checksummed artifacts; benchmark evidence.
- Failure modes: Platform packaging failure, advisory.
- Acceptance: All safety gates pass with exact SHA and native logs.
- Regression: Native package install/upgrade and scorecard.
- Security: Supply chain.
- Evidence: attach exact command, commit, sanitized fixture and output demonstrating acceptance; mark untested cases explicitly.

## GitHub epic mapping and dependency refinement

[DELIVERY_EPICS.md](DELIVERY_EPICS.md) links actual issues E01–E12 (#2–#13), covering all RT-001–018 work packages with individual checklists. RT-001 competitor evidence remains required for P0 closure but does not block an isolated E01 read-only Rust spike. RT-002 read-only prerequisite blocks E02 implementation until tested. Split RT-013 into manual mappings + first WinGet observation (E05) and remaining adapters (E09); split RT-018 into read-only alpha native evidence (E01/E06/E12) and advanced/restricted release gates (E12, RT-016 only if shipping mutation). RT-014 reconstruction/RT-015 transfer planning retain safety prerequisites, independent observations can proceed. RT-017 CLI read-model work begins earlier, TUI/MCP parity later. Do not close issues until concrete acceptance evidence. See market pilot E06.
