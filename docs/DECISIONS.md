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
