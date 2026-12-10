# Architectural decisions

ADR-001 accepted for design: local-first Rust, SQLite + JSON export; no cloud. Alternative hosted dashboard rejected for privacy/operational burden; no mandatory LLM.
ADR-002: upstream identity and contribution obligations independent of workspace; tombstone not cascade. Alternative fork as source of truth fails recreation.
ADR-003: deterministic tri-state policy and read-only first; no heuristic deletion. Search only discovery, unknown blocks.
ADR-004: Git CLI initial read adapter; compare gix/git2 in spike, isolate subprocess. Provider direct typed REST/GraphQL provisional pending spike vs octocrab.
ADR-005: no organization default, virtual grouping first. Transfer active forks blocked pending fixture evidence.
ADR-006: backup coverage and verified restore before mutation; GitHub restoration not guarantee.
ADR-007: package adapter orchestration, not package manager implementation.
ADR-008: optional MCP read-only, no arbitrary execution; TUI after CLI model stable.
ADR-009: license, MSRV, encryption format and final dependency versions deferred to explicit choice/spikes. No invented benchmarks.
ADR-010: separate speculative capsule exchange from committed roadmap. Wonder-Pill exploration not evidence of feasibility.

ADR-011: prioritize usable read-only alpha (inventory, attention, upstream ledger, manual obligations) over breadth. See FEATURE_FEASIBILITY_MATRIX and FEASIBILITY_STUDY. Fast and deep scan have separate completeness and request budgets. Do not weaken unknown gates to enable deletion; if safe scope is unattainable ship planning only. No universal recovery or offline real-time claim. GitHub external-write capabilities checked separately from read authorization. P0 still open; read-only spike may be reviewed independently.

ADR-012 (experimental, not final export format): use existing audited-dependency candidate ring AES-256-GCM for a bounded envelope with fresh independent random key per encryption and authenticated purpose/context. Separate recovery key; no password-derived key or streaming archive until design and recovery tests. Evaluate interoperability and independent cryptographic review before release.

ADR-013: exact-head required-check evidence is a scoped observation, not GitHub merge readiness. Bind base branch/SHA and PR identity before and after policy evaluation; app mismatch, ambiguous duplicate status/check names, missing or unsupported workflow gates are unknown. Merge commit and queue checks remain separate.
