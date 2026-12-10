# Deterministic retention policy

Every gate is PASS, FAIL, UNKNOWN or NOT_APPLICABLE with justification/evidence/freshness. All applicable gates must pass; NOT_APPLICABLE is explicitly justified. Unknown never passes. Classifications are descriptive, not permission. Hard self-protection cannot be overridden by generic config.

Precedence: self/control repo, DB, backups and infra permanent protect; explicit exclusions/retention; non-fork remote (no deletion workflow in first mutation release); live PR or unique work; dependencies/recurrence; incomplete evidence; candidate only after every check. Archive and transfer also require their own dependency and permission gates. A dormant recurring obligation may be eligible for fork-on-demand only by explicit policy with proven reconstruction and no current workspace dependency.

Checks: verified genuine fork and correct stable ID; full pagination and permission coverage; all head PRs closed and outcome understood; no active other project; all branches/tags/releases and unique work preserved or explicitly disposed; no child fork risk; no Actions/workflow/deployment/Pages/package/docs links found within declared scope; no recurring obligation requiring live fork; local clone evidence across registered machines, dirty/stash/unpushed state; upstream exists/access verified; knowledge persisted with integrity; backup manifest complete and restore verified. Internet-wide dependency absence cannot be proven; document search scope and residual risk, require informed human attestation for unknown local/external coverage; do not relabel unknown as PASS. Initially unknown blocks deletion even with approval; later separately designed exception flow must never bypass hard gates.

Policy output: action, reason codes, evidence IDs, missing checks, scope, plan digest, expiry, policy version. Fresh revalidation immediately before write, per-repo approval; no unattended batch. A stale plan, changed SHA, reopened PR, new dependency or lost scope invalidates it. No deletion API atomic compare-and-swap assumed; residual race documented, short window and postcondition verification. If cannot establish safety, retain.

## Competitor-derived mandatory regressions

Authored-PR query alone cannot prove no dependent PR; inspect all known fork refs and base relations, including other authors. Every cursor chain requires terminal page, no unresolved GraphQL errors, no duplicate/missing cursor; a successful first page is not completeness. Positive open-PR evidence protects even if rest is partial. Compare all refs and later commits, not just default branch. See RT-C01–C07 and C11–C15 in [deep audit](COMPETITOR_DEEP_DIVE.md).

## Offline evidence strengthens merge and backup rules

The [executed probe](../research/offline_probe.py) confirms squash-merged head is not ancestor despite equal trees; later commits change the tree; stable patch ID can match distinct whitespace contents. Patch ID is supporting evidence only, not sufficient for disposal. Bundle restoration matched fixture branch refs and fsck passed while untracked files were not restored. Verify exact manifest plus all separate local-state obligations; unknown blocks. See [research](DEPENDENCY_AND_OFFLINE_RESEARCH.md).
