# P0 evidence checklist — exact scope, not release approval

Reconciliation of PRODUCT_COMPLETION_ACCEPTANCE.md #2 and production scorecard 2.1–2.5. This is a separate closure checklist, not a replacement for the original criteria.

| Required evidence | Status | Verified evidence / remaining work |
|---|---|---|
| Locked format, lint, test, release build | PASS in earlier scope | [CI #528 candidate](https://github.com/smresponsibilities/repotidy/actions/runs/49362044649/job/151911520586) passed 351 ordinary Rust tests, zero failures, one ignored; latest source not certified |
| Native executable journeys, compiler/host/lock and artifact provenance | PASS in predecessor scope | CI #480, 21/21 jobs, four platforms; newer exact-tree aggregate pending |
| Original 14 offline Git/SQLite semantic assertions | PASS in earlier scope | Scorecard 2.3, CI 48942941070; no speed-equivalence claim |
| Independent synthetic credential and remote-write refusal | PARTIAL | [CI #528 candidate](https://github.com/smresponsibilities/repotidy/actions/runs/49362044649/job/151911520586) passed 75 independent refusal/offline cases and 5,552 syscall entries, file/env canary calibration and three positive local read-only routes; full live provider and independent review remain |
| Pinned competitor backup, dashboard, release workflows | PARTIAL | [gh-dash #506](https://github.com/smresponsibilities/repotidy/actions/runs/49323417809/job/151775642160) and [GoReleaser #506](https://github.com/smresponsibilities/repotidy/actions/runs/49323417809/job/151775642263) passed pinned competitors again; independent native GitHub human task and equivalent task/request accuracy remain incomplete |
| Equivalent reqwest/octocrab and gix/git2 runs | PARTIAL | [CI #524 Git comparator](https://github.com/smresponsibilities/repotidy/actions/runs/49361046244/job/151910765427) passed six matched Git identity cases, 360 timings; [artifact](https://github.com/smresponsibilities/repotidy/actions/runs/49361046244/artifacts/16797275991) hash and all medians independently checked. HTTP comparator pending; no full product or human workflow equivalence. |
| Independent human demand/task evidence | BLOCKED | Consented pilot required; no invented human timing |
| License and owner release/security decisions | BLOCKED | Explicit owner review and independent review required; no publication or mutation |

P0 remains open. Never use real credentials or unsafe remote mutation to complete a checklist item. Machine fixture results, live read-only metadata, independent review and human observations are separate evidence grades. Revalidate on the exact release revision.

Offline artifact verification: `python ci/verify-library-evidence.py ARCHIVE EXPECTED_SHA256`. Actual Git artifact 16797275991 passed; seven modified-archive negative checks (archive hash, lock hash, median, missing sample, oracle mismatch, exaggerated scope, extra entry) refused locally. This checks internal consistency against an independently obtained digest, not independent execution or authenticity without that digest.
