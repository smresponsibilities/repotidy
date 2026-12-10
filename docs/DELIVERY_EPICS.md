# Delivery roadmap and epic tracker — 2026-12-10

This execution roadmap refines P0–P11 without renumbering existing RT-001–018 tickets. GitHub issues are the major epics; RT tickets are their internal work packages. All issues open, not implemented. Dates are not estimated until native Rust spike yields effort measurements. Owner approval remains required for actual publishing, external submissions, and any disposable remote mutation experiments. Design PR #1 remains draft.

## Fresh web evidence and product implications
- [GitHub PR dashboard GA, July 9 2026](https://blog.github.com/changelog/2026-07-09-new-pull-requests-dashboard-is-now-generally-available/) and [repository PR page GA, Sept 21](https://blog.github.com/changelog/2026-09-21-refreshed-repository-pull-requests-page-generally-available/): saved views and native triage reduce standalone dashboard differentiation. Link to native workflows instead of cloning them.
- [Stacked PRs GA, Oct 6 2026](https://blog.github.com/changelog/2026-10-06-stacked-pull-requests-generally-available/): stack relationships are now a real mainstream safety requirement; don't infer exposure of an API field without verifying provider schema. Ambiguous stack remains protected.
- [GoReleaser](https://goreleaser.com/) supports Rust and several package channels. Integrate summaries/observations, do not create competing release publisher. [WinGet submission](https://github.com/microsoft/winget-pkgs/blob/master/doc/README.md) requires duplicate checks; [validation](https://github.com/microsoft/winget-pkgs/blob/master/doc/Validation.md) reports validation per step. [Scoop autoupdate](https://github.com/ScoopInstaller/Scoop/wiki/App-Manifest-Autoupdate) describes manifest generation; actual publication still must be observed. [Scoop releases](https://github.com/ScoopInstaller/Scoop/releases) note checkver behavior changes: pin native test version, refresh adapter rules.
- [REST limits](https://docs.github.com/en/rest/using-the-rest-api/rate-limits-for-the-rest-api), [GraphQL limits](https://docs.github.com/en/graphql/overview/rate-limits-and-query-limits-for-the-graphql-api) and [conditional request guidance](https://docs.github.com/en/rest/using-the-rest-api/best-practices-for-using-the-rest-api): use bounded retries, scope-partitioned ETags and independent completeness.
- [gh authentication](https://cli.github.com/manual/gh_auth_login) documents plaintext fallback; no silent fallback in RepoTidy. [SQLite online backup](https://sqlite.org/backup.html) informs consistent DB snapshot. [GitHub restore](https://docs.github.com/en/repositories/creating-and-managing-repositories/restoring-a-deleted-repository) and [transfer](https://docs.github.com/en/repositories/creating-and-managing-repositories/transferring-a-repository) prohibit unconditional recovery/transfer assurances.
- [Cargo test](https://doc.rust-lang.org/cargo/commands/cargo-test.html) locked dependencies; [Actions secure use](https://docs.github.com/en/actions/reference/security/secure-use) full-SHA pins and least privilege. CI must use synthetic fixtures, no owner's credentials.

## Epic index
| Epic | Actual issue | Work packages | Start after | Completion artifact |
|---|---|---|---|---|
| E01 Research/native spike | [#2](https://github.com/smresponsibilities/repotidy/issues/2) | RT-001/002, early RT-018 | none | native CI + pinned evidence |
| E02 Inventory/identity | [#3](https://github.com/smresponsibilities/repotidy/issues/3) | RT-003/004 | E01 read-only spike | scope-aware CLI + zero-write trace |
| E03 Durable ledger | [#4](https://github.com/smresponsibilities/repotidy/issues/4) | RT-005/006 | E02 identity | two-project tombstone and recipe test |
| E04 PR actions | [#5](https://github.com/smresponsibilities/repotidy/issues/5) | RT-007/008 | E02/03 | exact-head action fixtures |
| E05 Release obligations | [#6](https://github.com/smresponsibilities/repotidy/issues/6) | RT-013 initial slice | E02/03, integrate E04 | WinGet observation + manual channel ledger |
| E06 Alpha/pilot | [#7](https://github.com/smresponsibilities/repotidy/issues/7) | product gate, RT-018 alpha slice | E01 native CI, E02–05 | read-only artifact, pilot report |
| E07 Retention | [#8](https://github.com/smresponsibilities/repotidy/issues/8) | RT-009/010 | E02–04 | scope-bound review plan, zero false-safe fixture |
| E08 Recovery | [#9](https://github.com/smresponsibilities/repotidy/issues/9) | RT-011/012 | E03/07 | encrypted restore + manifest and loss report |
| E09 Distribution/recreation | [#10](https://github.com/smresponsibilities/repotidy/issues/10) | RT-013 remainder, RT-014 | E03–05; E07 for workspace plan | adapters, native evidence, patch plan |
| E10 Organization/TUI/MCP | [#11](https://github.com/smresponsibilities/repotidy/issues/11) | RT-015/017 | E02–05; E07 for transfer, E09 for full channel UI | transfer plan and read model parity |
| E11 Optional mutation | [#12](https://github.com/smresponsibilities/repotidy/issues/12) | RT-016 | E07–10, separate authorization | disposable fixture proof and journal |
| E12 Distribution/scorecard | [#13](https://github.com/smresponsibilities/repotidy/issues/13) | RT-018 full | E01/06 for alpha; E07–10 for advanced; E11 only if mutation shipped | native artifacts/attestation/benchmark |

## Release train and independent lanes
- R0 engineering foundation: E01. Competitor runtime closure can run independently of the native read-only spike; RT-001 stays open until evidence available. No CI implemented yet.
- R1 alpha, suggested 0.1.x (version proposal, not a tag): E02/03 -> E04 and E05 in parallel -> E06 + read-only part E12. Lead with upstream ledger and release obligations. Actual WinGet observation promoted from Next to alpha; manual mapping for other channels. No destructive transport, no TUI requirement. Keep PR queue supportive; native dashboard is baseline.
- R2 safety beta, suggested 0.2.x: E07 -> E08. May begin after E02–04 independent of market pilot, but do not expand product indefinitely if pilot fails. Retention recommendations and recovery are useful even if mutation never ships.
- R3 repeat workflows, suggested 0.3.x: E09 and E10. Read-only release adapters can run in parallel with safety work; recreation and transfer planning depend on relevant safety evidence. Optional TUI/MCP, not separate policy.
- R4 approved operations, no version commitment: E11 only after complete scoped safety proof and authorization; may remain unshipped. E12 validates what is actually shipped on each release train. No global auto-delete, no auto-submit, no organization creation.
- R5 deferred: GUI, extra forges, multi-machine sync, optional AI; require evidence of repeat use and separate ADR before allocating issues. Not part of current epic scope.

## Definition of done for every epic
1. Issue acceptance checklist backed by exact commit, native/fixture command, reproducible output and artifact hash. Distinguish PASS/FAIL/UNKNOWN/N/A with justified scope; no pass based on screenshots alone.
2. Tests and documentation accompany implementation, including adversarial cases RT-C01–21 and RT-U01–33 mapped where applicable. Don't claim all 54 unique tests; overlap exists.
3. No live account credentials in logs or CI; only explicitly authorized synthetic/disposable fixtures. Read-only builds have no mutation transport, external text is data, no generic shell.
4. Review dependencies and security, locked Rust build, fmt/clippy/test, supported native smoke. Unknown evidence blocks unsafe decisions, not routine safe read-only progress.
5. Open epic until acceptance evidence reviewed; no closing based on roadmap commit. No merging or publishing implied by this document.

## Go/no-go market checkpoint
E06 includes ten independent interviews and five repeat-workflow pilots, compare actual existing tools/checklist against RepoTidy, proposed 6/10 recurring friction, 4/5 completion, 30% median time reduction, zero unintended writes/false-safe. These are proposed thresholds, not results or predictions. If unsuccessful narrow to personal obligation ledger and reassess. No telemetry by default; no private-account details in public issues. Current blocker: native Rust/gh and DNS unavailable in prior isolated runner; E01 uses GitHub-hosted native CI or equivalent approved runner, not repeated attempts in same environment. No CI or app code created by this roadmap pass.
