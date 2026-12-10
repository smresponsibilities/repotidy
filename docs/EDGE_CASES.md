# Failure-mode inventory

| Case | Required outcome / test |
|---|---|
| REST page omitted / GraphQL partial error / 1000 search cap | coverage partial, no cleanup; mock missing last page and cursor loop |
| rate limit / 429 / 403 | respect Retry-After, checkpoint, no tight retry |
| 401 / revoked / private visibility change | inaccessible unknown not deleted; invalidate plan |
| stale cache / indexing delay | fresh direct reads; timestamp and completeness surfaced |
| renamed org/repo / path reused / duplicate network | stable ID mapping, aliases and collision block |
| upstream deleted / fork creation fails | preserve ledger, no retry on ambiguous result |
| reopened PR / force push / concurrent mutation | invalidate digest, stop before write |
| squash/rebase/cherry-pick / signed commits | PR+patch/tree evidence, preserve unique/signed objects, ambiguity blocks |
| shared fork / multiple branches / later commits | aggregate all leases and refs |
| recurring update after delete / rejected opportunity | durable obligations and changed-rule triggers |
| workflow secrets/Actions policy / Pages / package dependency | unknown or active blocks; cannot export secret values |
| corrupt DB / migration crash / disk full | recover from verified backup, never initialize over damaged DB |
| interrupted backup/transfer/delete | operation journal; reconcile provider, no blind retry |
| local stash/untracked/detached/shallow/partial/LFS | protected or unknown, no local deletion |
| offline / account suspension | read-only stale knowledge and portable backup |
| malicious README / path / shell / public export | data-only parser, allowlist, sensitivity checks |
| multiple machines / conflict / forgetting | conflict review, tombstone suppresses stale resurrection |

Each case requires fixture ID, expected reason code, observed result, and evidence before release. See TEST_STRATEGY for harness.
