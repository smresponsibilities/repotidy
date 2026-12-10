# Market gap stress test — 2026-12-10

Seventh research pass. Reassesses the positioning against new direct substitutes, rather than assuming all previously proposed differentiators are novel. Public page snapshots observed 2026-12-10; counts are stars, not users. No new runtime tests, user interviews, market-size or willingness-to-pay data.

## Competitive threats newly examined

| Product | Observed stars | Established/documented overlap | Implication |
|---|---:|---|---|
| [GitHub native PR dashboard](https://blog.github.com/changelog/2026-07-09-new-pull-requests-dashboard-is-now-generally-available/) | N/A | GA July 9 2026; cross-repo attention, filters and configurable sections | Generic PR dashboard has high platform substitution risk |
| [GoReleaser](https://github.com/goreleaser/goreleaser) | 16.2k | Rust support, Homebrew/Scoop/WinGet publishing, release summaries, PR generation | Integrate rather than build release automation competitor |
| [Repology updater](https://github.com/repology/repology-updater) | 589 | cross-repository package version matching and outdated detection | Version drift alone not differentiator; verify explicit channel identity and actual install |
| [OSS Scout](https://github.com/costajohnt/oss-scout) | 3 | history-personalized issue discovery, saved results re-vetting, guideline probing, existing PR and claim detection | Opportunity discovery and guideline extraction already overlap; source behavior not audited |
| [Repo Radar](https://github.com/quangshuynh/repo-radar) | 9 | local recommendation feedback, blocking/dismissal, contribution search | Rejection memory is not novel in generic recommendation systems |
| [PR Marmot](https://github.com/oliver-kriska/prmarmot) | 12 | Rust/GPUI PR next-action note, exact review/check/thread/stack context | Rule-based PR triage and native Rust are not unique |
| [Shepherd](https://github.com/Automattic/shepherd) | 0 | cross-repo team PR attention with MCP and gh auth | Read-only MCP plus PR queue is already documented elsewhere |
| [gh-own](https://github.com/snrsw/gh-own) | unknown | grouped authored PR next actions | CLI-native personal triage substitute |
| [OSCT](https://osct.onrender.com/) | unknown | contribution history and metrics across repositories | Historical PR ledger alone not a differentiated product |
| [opensource-contributions-tracker](https://github.com/NihalJain/opensource-contributions-tracker) | unknown | history discovery, cached PR/issue data and reports | Importing contribution history not novel |
| [GitHub native fork cleanup](https://github.blog/changelog/2019-02-14-prompt-to-clean-up-merged-forks/) | N/A | merged fork deletion shortcut | simple cleanup has low differentiation |

Additional references: [GoReleaser summaries](https://goreleaser.com/customization/summary/), [WinGet publishing](https://www.goreleaser.com/customization/publish/winget/), [Scoop publishing](https://www.goreleaser.com/customization/publish/scoop/), [Repology](https://repology.org/), [GitHub CLI discussion 12570](https://github.com/cli/cli/discussions/12570), [GitHub community discussion 201691](https://github.com/orgs/community/discussions/201691). Native PR dashboard is a material new counterargument to earlier daily-dashboard-first marketing. These are observed documented functions, not source/runtime verification of every capability.

## Gap hypotheses, ranked qualitatively

| Gap | Feasibility | Relative promise | Falsifier |
|---|---|---|---|
| Product-specific upstream contribution recipes independent of retired forks, reusable across projects with current rules and duplicate checks | High for ledger, conditional for eligibility/reconstruction | Highest differentiation hypothesis | Existing workflow reproduces equivalent history, revalidation and reconstruction with negligible effort |
| Cross-project release obligations including external PR, registry publication, install proof, exceptions and actor responsible | High for observation, conditional for native install and policy | High repeat-use hypothesis | GoReleaser + Repology + existing scripts already cover maintainer needs without gaps |
| Structured rejection reasons and event-triggered eligibility recheck | High for explicit predicates, conditional for prose/intent | Medium-high, complementary | Dismiss/block plus ordinary reminders already adequate |
| Evidence-based fork retention + durable recipe + restore plan | Conditional; no universal absence proof | Medium, trust-building | Users prefer one-time native cleanup; unknown gates prevent useful recommendations |
| Generic PR queue, notification dashboard, repo labels | High | Low as standalone | Already broadly available |
| Generic issue discovery, mass PR automation, enterprise governance | Conditional or out of scope | Low for initial segment | Crowded or divergent audience |

The strongest potential gap is the integrated loop: own product release -> external contribution obligation -> upstream PR -> observed publication and native install -> retire workspace -> retain upstream procedure -> next product/release revalidate and recreate only when approved. No reviewed product documentation established this full loop, but absence is not proven; scripts, spreadsheets, GitHub Projects and agent workflows may be sufficient substitutes. No claim of first/only.

## Beachhead and scope

Target independent open-source maintainers managing at least two actively released tools, multiple external distribution channels, and recurring contributions to repositories they do not own. Criteria are a recruiting hypothesis, not market statistics. Single-project beginners, passive GitHub users and enterprise fleet administrators are not first target. Lead with "Know what to update after each release, and reuse your upstream contribution knowledge without keeping every fork." Keep PR attention as supporting context, not headline; native dashboard links rather than duplicating all UI. Read-only alpha: ledger + manual obligation mapping + one observed package channel (WinGet or Scoop) + exact linked PR state + evidence/recheck; keep cleanup planning read-only. Compare against user's existing workflow, not a deliberately weak tool. No auto submissions.

## Proposed validation gate (not executed)

Recruit 10 independent maintainers fitting segment; ask for recent actual release timeline, tools, failure/delay, missed obligations and actual rework before explaining product. No collection of private credentials. Run five counterbalanced repeat-workflow pilots using consented read-only or synthetic data. Compare native GitHub dashboard + GoReleaser/Repology where already used + user's scripts/checklist versus RepoTidy. Predeclare target: at least 6/10 report recurring friction based on concrete examples; 4/5 pilots complete second release or second project reconstruction, median task time at least 30% lower, zero incorrect safe-delete recommendations and zero unintended writes. Thresholds are proposed go/no-go criteria, not forecasts or statistical proof. Ask whether users actually switch/reuse without prompting; willingness to pay separate interview. If fails, narrow to obligation ledger or ship small personal CLI. No TAM or star projection. No implementation, adoption guarantee or completed market validation.
