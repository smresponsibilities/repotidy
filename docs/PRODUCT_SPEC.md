# Product specification

## Jobs and boundaries
A maintainer needs a daily attention queue, safe retirement of temporary contribution workspaces, reusable upstream knowledge, and release-channel obligations. Target independent multi-project maintainers first; organization administrators are secondary. Non-goals: hosting Git, general issue tracker, automatic mass submission, profile ranking manipulation, cloud account aggregation, or deleting local clones.

## Workflows
1. Connect account in read-only mode; select authorized organizations; scan, showing covered scopes and unavailable data. Inventory supports multiple labels: original production, portfolio, university, experiment, active/completed/rejected fork, recurring package fork, distribution infrastructure, archived, future candidate, dependency, unknown. Derive from upstream identity, PR history, release/package links and explicit user tags, never name alone. Show evidence and protection reasons, permit manual corrections with audit.
2. Daily actions sorted by actor and urgency: contributor, maintainer, running CI, awaiting review, none, external blocker, unknown. Explain exact source and timestamp; no auto-comment.
3. Review cleanup candidates with per-check state and reason. Choices keep, archive, transfer plan, backup/delete, recreate when needed, manual review, permanent protection. Initial release cannot mutate remote state.
4. For future submissions match project facts to current upstream eligibility, check duplicates, refresh guidelines; reconstruct a contribution workspace only on authorization.
5. Release tracking shows channel/version/asset/checksum/architecture and submission/publication/install evidence independently.
6. Organization planning compares no-change, personal archive, move inactive fork, and fork-on-demand; no organization creation by default.

## UX contract
Commands: scan, status, prs, actions, forks, opportunities, releases, knowledge, cleanup --dry-run, backup, restore (local only initially), recreate --dry-run, organize --dry-run, doctor. Every read command supports --json with schema_version, scope, completeness, timestamp, warnings; errors on stderr; exit codes 0 complete, 2 partial, 3 blocked, 4 invalid config, 5 operational error. Never expose token. TUI panels reuse CLI read models; key navigation, search, filter, reason/evidence drilldown, no decorative counters. Preview must show exact IDs, dependencies and unrecoverable losses. Mutation commands gated later by separate build/capability, no --yes global shortcut.

## Adoption-informed first-use contract

Show one evidence-backed contributor action, a protected fork reason, and any known recurring obligation; explicitly show unknown if no evidence. Saved views and author filters affect presentation only, never protection coverage. Distinguish local dismissal from GitHub notification state. Preserve selection across refresh but invalidate stale mutation approval. No generic multi-repo shell runner or default notification daemon. See [actual user reports](COMPETITOR_USAGE_AND_USER_EVIDENCE.md).

## Feature feasibility and explicit exclusions

See [50-group feature matrix](FEATURE_FEASIBILITY_MATRIX.md) and [feasibility study](FEASIBILITY_STUDY.md). First alpha: read-only inventory, external PR attention, durable upstream/recipe knowledge and manual release obligations. Use explicit preliminary-review candidate, protected and unknown states; no deletion claim from a light scan. Exclude automatic organization creation, unconditional restoration of forge identity, proof of internet-wide dependency absence, guaranteed semantic eligibility, unattended destructive actions and offline real-time monitoring. User-confirmed facts supplement classification rather than guessed intent.
