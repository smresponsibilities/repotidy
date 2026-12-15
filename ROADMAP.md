# Roadmap

Every stage is a release gate, not a claim of implementation. Detailed tickets: [implementation plan](docs/IMPLEMENTATION_PLAN.md).

| Stage | Deliverable | Gate |
|---|---|---|
| P0 | Research, design, threat model | Source audit and isolated competitor runs; outstanding |
| P1 | Read-only identity, inventory and completeness | Pagination, permission errors, zero write calls |
| P2 | Durable upstream ledger | Fork deletion/tombstone does not cascade; migration and export |
| P3 | PR attention queue | Head identity, review/check freshness, no spam |
| P4 | Local Git evidence + retention | All refs and worktrees; fail closed |
| P5 | Backups and recovery | Restore rehearsal, manifest coverage and hashes |
| P6 | Release/eligibility obligations | Drift and changed-criteria tests |
| P7 | Recreation plan | Current rules and duplicate detection |
| P8 | Organization transfer plan | Dependency/permission report; no live transfer |
| P9 | Approved mutation | Disposable fixture evidence; fresh plan, per-action confirmation |
| P10 | TUI and read-only MCP | CLI parity, no bypass of policy |
| P11 | Packaging, native install, comparison | Windows/macOS/Linux native tests |

P4 local discovery precedes deletion policy; P5 recovery precedes every destructive operation. P6 and P8 planning can proceed independently after P2. No automated external PR submission before P9. No automatic local deletion in any milestone.

## Feasibility-informed release slices

[Feature matrix](docs/FEATURE_FEASIBILITY_MATRIX.md) and [feasibility study](docs/FEASIBILITY_STUDY.md) divide 50 capability groups into 14 MVP, 10 safety, 11 next, 5 approval-gated mutations, 4 deferred and 6 excluded. Existing P0–P11 numbering remains stable. First usable read-only alpha: P1–P3 plus a thin manual release-obligation subset of RT-013; do not require all native adapters or TUI. P4–P5 safety beta follows; P6–P8/P10 planning and TUI are independent of P9 mutation release. Mutation can remain disabled indefinitely if coverage/recovery cannot satisfy gates. An isolated read-only implementation spike may be reviewed independently while P0 competitor runtime gaps remain open. No timeline or market-size estimate without data.

## Executable GitHub epic roadmap (2026-12-10)

See [DELIVERY_EPICS.md](docs/DELIVERY_EPICS.md) for 12 actual GitHub issues #2–#13, RT-001–018 mapping, dependencies, release train, acceptance gates and fresh source evidence. Promote one real read-only WinGet observation to alpha (F25); all other channel adapters may follow. E01 native foundation -> E02 identity -> E03 ledger -> E04 PR actions and E05 obligations (parallel) -> E06 pilot/alpha and E12 native package slice. E07 retention -> E08 recovery; E09/E10 later read workflows; E11 optional restricted mutation. E12 applies to each shipped slice, not blocked by unshipped mutation. Proposed versions only; no dates, releases or passing tests claimed. This execution dependency refinement supersedes conflicting earlier all-or-nothing P0/RT-018 dependencies without closing those evidence requirements.

## Locked V1 completion plan — supersedes prior expansion (2026-12-15)

V1 is read-only plus encrypted backup and offline preparation. CLI/TUI/MCP only. Keep the existing five release channels and explicitly registered local paths/devices; unavailable is unknown. Synthetic CI only; owner runs D1/D2/D3 locally. Legacy credential migration N/A. Freeze benchmark expansion and external pilot. All remote mutations and approval/rehearsal expansion deferred to V2; paid signing/notarization deferred. V1 distribution target: SHA-256 and GitHub Actions build provenance attestation, subject to platform/repository availability and owner approval.

1. Core intelligence: PR lifecycle/action oracle, five-channel release reconciliation and duplicate review, positive read-only transport/subprocess checks.
2. Retention, freshness and parity: local registered paths, pre/post capture evidence, read-only secret warning, canonical CLI/TUI/MCP semantics.
3. README truth pass, short owner dogfood script and green CI. One coherent push plus at most one compiler/fmt/Clippy fixup per wave (max six pushes); advance only after green CI. Do not merge, tag or publish without owner decision.

Track V1 engineering separately from owner/distribution and deferred criteria in the production scorecard. No new competitor timing or OS-specific tracing gates.

Wave 1: `release sync CONFIG --db ABSOLUTE_DB --token-stdin --json` refreshes the five explicitly mapped channels into one release store. The JSON config has `github`, `scoop`, `winget`, `brew`, and `crates_io` request objects; the product and release version must agree, and each artifact checksum remains independently specified. Per-channel failures are explicit; observations are non-atomic and do not grant publication or installation authority. CI #627 passed 24/24 jobs at `ba8f1e304c489a3b0c7caad8ef8cc554873af4ea`, including the five-channel persistence and action/overlap fixtures. Live owner dogfood remains separate.

Wave 2 candidate: registered local protected paths and metadata-only secret-name warnings; selected artifact digest recheck before manifest publication; authenticated Git clone restricted to its private staging destination; shared historical release scope/authority guard in TUI and MCP. Synthetic regression execution pending. No claim of atomic capture, provider freshness, secret absence or safe retention.

Wave 3 draft: README current-scope truth pass, owner-only offline smoke and D1/D2/D3 checklist, and combined five-channel acquisition-to-store regression using the established authenticated loopback fixtures plus the crates.io reader seam. Pending exact candidate execution; no new criterion promoted from authored tests.

Wave 3 pre-push review: require 34 GET requests per integrated sync, one historical row per channel, unchanged crate observation on failed refresh, and cross-selection isolation. The owner offline smoke is now a required Linux candidate step with a disposable child home and restricted environment. Native and owner gates are unchanged.

Wave 3 handoff: owner requests continued work without waiting for predecessor CI. Queue one successor while retaining all certification requirements; do not infer predecessor or successor PASS from queued runs. Full-CI concurrency does not cancel an already running run. Fifth push uses the remaining budget except one final correction. No merge/tag/publication.

Final budgeted correction: fixed owner smoke working-directory shadowing. Local Python subprocess stub reproduced the old failure (FileNotFoundError after fixture cleanup); corrected runner completed all seven commands with a sanitized environment, and Python compilation passed. This verifies harness behavior only, not the Rust binary. All existing CI checks remain mandatory. Sixth push exhausts the locked budget; no further push or release without explicit authorization.


## Owner-authorized closure budget increase

Additional documentation and verification pushes authorized. [CI #630](https://github.com/smresponsibilities/repotidy/actions/runs/49629006647) passed 24/24 jobs at `ef8a4a36f743bebaa380fb3079cadd0d32d625a7` (four native targets, credentials, browser, security, six comparator jobs and aggregate certification). [Candidate logs](https://github.com/smresponsibilities/repotidy/actions/runs/49629006647/job/152936566989) confirm the feature contract, seven offline smoke commands and 75 refusal/offline cases with 5,552 syscall entries. D1/D2/D3 were explicitly NOT RUN. This documentation successor requires its own exact-head certification.

45/45 engineering criteria accepted within locked synthetic V1 scope; five owner/distribution criteria remain open and eight remain deferred. Historical 58-row grades remain unchanged. No release, live owner testing, automatic deletion, global completeness or publication authority is implied. No additional feature expansion planned. Remaining: successor certification, D1/D2/D3, release asset SHA-256 and build provenance, explicit merge/tag/publication decision and distribution. No release authority inferred from budget increase.
