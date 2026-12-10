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
