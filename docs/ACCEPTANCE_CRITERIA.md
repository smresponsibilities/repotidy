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
