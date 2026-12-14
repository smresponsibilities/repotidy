# P0 evidence checklist — exact scope, not release approval

Reconciliation of PRODUCT_COMPLETION_ACCEPTANCE.md #2 and production scorecard 2.1–2.5. This is a separate closure checklist, not a replacement for the original criteria.

| Required evidence | Status | Verified evidence / remaining work |
|---|---|---|
| Locked format, lint, test, release build | PASS in earlier scope | CI 49301249788 candidate passed; 325 ordinary Rust executions, no failures; latest source not certified |
| Native executable journeys, compiler/host/lock and artifact provenance | PASS in predecessor scope | CI #480, 21/21 jobs, four platforms; newer exact-tree aggregate pending |
| Original 14 offline Git/SQLite semantic assertions | PASS in earlier scope | Scorecard 2.3, CI 48942941070; no speed-equivalence claim |
| Independent synthetic credential and remote-write refusal | PARTIAL | 59 existing refusal cases, 4 calibration probes in #480; new fake file/env canaries and open-path calibration authored, execution pending; live provider process/egress and independent security review remain |
| Pinned competitor backup, dashboard, release workflows | PARTIAL | Actual pinned backup fixture, gh-dash 7/7 renders, GoReleaser/manual compiler-failure recovery 2/2; equivalent task and request/omission accuracy comparisons still incomplete |
| Equivalent reqwest/octocrab and gix/git2 runs | OPEN | No equivalent benchmark established; do not substitute unrelated measurements |
| Independent human demand/task evidence | BLOCKED | Consented pilot required; no invented human timing |
| License and owner release/security decisions | BLOCKED | Explicit owner review and independent review required; no publication or mutation |

P0 remains open. Never use real credentials or unsafe remote mutation to complete a checklist item. Machine fixture results, live read-only metadata, independent review and human observations are separate evidence grades. Revalidate on the exact release revision.
