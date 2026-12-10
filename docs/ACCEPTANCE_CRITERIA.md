# Acceptance and scorecard

All statuses are NOT IMPLEMENTED; documentation is not passing tests.

| Gate | Required evidence |
|---|---|
| Inventory | every page/authorized scope accounted, partial flags, stable IDs; zero mutations |
| Ledger | delete/recreate synthetic workspace leaves upstream history/obligations unchanged; export/import round trip |
| Attention | actor-specific queue with source at exact head; no notification spam |
| Retention | all hard/unknown cases block; deterministic explainable results; originals/self protected |
| Backup | restored DB/Git refs/assets verified; explicit metadata loss; interruption tests |
| Release | channel drift vs published vs installed tracked; no duplicates |
| Recreation | stale rules and duplicate fail closed; branch from current upstream |
| Organization | permissions/collision/dependency plans; active fork blocked |
| Local | all clone/worktree edge cases covered; no deletion |
| Mutation | explicit fresh per-target approval; disposable real test; recovery and ambiguous response handling |
| Distribution | Windows/macOS/Linux install + execution + uninstall evidence |
| Security | token redaction, injection/path tests, dependency review, private export safeguards |

For each attach commit, fixture, command, result, artifact checksum and limitations. Safety gates are conjunctive: no averaging away failures. P0 remains open until benchmark and evidence gaps documented in HANDOFF are addressed.

## Full feature and end-to-end CI candidate

Applied exact seven CI rustfmt exports from 48573410984. Candidate 48573410907 passed 130 tests and strict Clippy. Competitor 48573128747 reproduced prior bundle loss on same-day failed capture at pinned source; exact function only, not whole product. Added cross-feature eight-component encrypted lifecycle (real Git/SQLite/tree/LFS, synthetic asset/forge and reused wiki Git pair), interruption, fresh-machine key recovery, no-clobber, corruption. Installed CLI E2E on ZIP and native DEB/MSI/PKG exercises help/doctor/demo/history/report, scope isolation, no-write, blocked live/credential commands and invalid/destructive command refusal. Test contract checks every core Rust module has mapped passed test(s), and rejects missing executed tests. Full certification includes pinned competitor runtime family. Live APIs remain blocked in CI; no production release or all roadmap feature claim. No merge until exact-head results. PR #1 is sole open PR; issues #2–13 remain open.

## Provider E2E expansion

Added actual loopback HTTP request tests for forge observation (stable repository identity, asset listing, GET-only trace, explicit omissions) and required policy (classic and effective rule integration IDs, slash-encoded branch, 403 fail closed). Both are required by the feature contract; candidate now fails if mapped execution evidence is absent. This verifies adapters against controlled fixtures, not live account access. Existing PR #1 is the only open PR and must remain unmerged until its exact-head full certification and scope review. No issue closed prematurely.
