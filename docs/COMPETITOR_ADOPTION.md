# Adoption and competitive demand audit — 2026-12-10

Third research pass, distinct from source audit. Data are public GitHub page snapshots observed on 2026-12-10, not authenticated live counters. Page crawl dates vary (today to two months old). Rounded k values remain rounded; zero means the page reported zero, not zero users. Unknown (U) means not retrieved. GitHub connector normalizes repository metadata and omits stars/forks, so public repository pages are the source. Last observed commits separately retrieved from GitHub connector. Stars measure interest, forks measure copies, watchers subscriptions, release downloads file requests, package installs events; none proves unique active users or retention. No competitor runtime execution in this pass.

## 1. Direct competitors and close substitutes

| Repository (primary source) | Stars | Forks | Watchers | License as displayed | Snapshot age | Market relationship |
|---|---:|---:|---:|---|---|---|
| [remove-github-forks](https://github.com/denis-sokolov/remove-github-forks) | 284 | 21 | 5 | ISC | last month | historical bulk fork deletion |
| [delete-github-forks](https://github.com/yangshun/delete-github-forks) | 249 | 40 | 3 | MIT | last month | direct, local UI and branch PR checks |
| [GitDeck](https://github.com/debba/gitdeck) | 442 | 57 | 1 | MIT | today | close local multi-forge dashboard |
| [RepoReaper](https://github.com/kanak227/RepoReaper) | 15 | 25 (older snapshot) | U | MIT | last week | hosted OAuth bulk deletion/unstar |
| [repjan](https://github.com/llbbl/repjan) | 4 | 0 | 0 | FSL-1.1-MIT | today | TUI archival and SQLite |
| [ZIT-Suite](https://github.com/TheHolyOneZ/ZIT-Suite) | 3 | 0 | 1 | GPL-3.0-only per manifest | last week | broad Rust/Tauri desktop |
| [ZRepoManager](https://github.com/TheHolyOneZ/RepositoryManager) | 2 | 0 | 1 | GPL-3.0 | last week | superseded by ZIT-Suite; don't sum adoption |
| [gh-clean-forks](https://github.com/nhedger/gh-clean-forks) | 2 | 0 | 0 | MIT | today | simple Go extension |
| [github-helpers](https://github.com/maxgfr/github-helpers) | 0 | 0 | 0 | MIT | 4 days | broad shell maintenance |
| [gh-repo-cleanup](https://github.com/mariodrengner/gh-repo-cleanup) | 0 | 0 | 0 | MIT | ~2 months | backup-first cleanup |
| [gh-repo-manager](https://github.com/palhamel/gh-repo-manager) | 0 | 0 | 0 | U | last week | browser bulk management/deployment checks |
| [RepoSweeper](https://www.reposweeper.com/) | U | U | U | U | last month | hosted service, no independently verified user count |
| [fork-janitor](https://github.com/kamalesh404/fork-janitor) | U | U | U | U | topic page only | audit ahead/behind, unique branches, PRs; direct page inaccessible |
| [caub github-clean-forks](https://caub.github.io/github-clean-forks/) | U | U | U | U | alternative cited by remove-github-forks | legacy browser cleanup, repo fetch failed |

**Correction:** repjan's license is Functional Source License with future MIT, not an unrestricted MIT license today. Review exact conversion and competitive-use conditions before copying or integrating. ZIT-Suite legacy and successor are one lineage, not independent users. RepoReaper fork count is older than star observation; no ratio calculation. delete-github-forks also had a 41-fork search snapshot; keep 40 from the matched repository page and don't claim decline from crawl discrepancies.

## 2. Adjacent benchmarks and platform channels

| Repository | Stars | Forks | Watchers | License | Snapshot age | Role |
|---|---:|---:|---:|---|---|---|---|
| [GitHub CLI](https://github.com/cli/cli) | 47.6k | 9.5k | 1.2k | MIT | today | distribution/auth platform, native substitute |
| [GitHub MCP](https://github.com/github/github-mcp-server) | 35.1k | 5.5k | 421 | MIT | today | agent integration platform |
| [Refined GitHub](https://github.com/refined-github/refined-github) | 32.6k | 2.0k | 231 | MIT | today | browser workflow and native UX augmentation |
| [gh-dash](https://github.com/dlvhdr/gh-dash) | 12.8k | 479 | 26 | MIT | today | recurring PR and issue attention |
| [GitLab MCP](https://github.com/zereight/gitlab-mcp) | 2.1k | 378 | 13 | U | today | alternate forge agent integration |
| [python-github-backup](https://github.com/josegonzalez/python-github-backup) | 1.6k | 274 | 24 | MIT | today | established preservation baseline |
| [Allstar](https://github.com/ossf/allstar) | 1.5k | 162 | 32 | Apache-2.0 | today | continuous policy enforcement |
| [gh-poi](https://github.com/seachicken/gh-poi) | 1.0k | 42 | 3 | MIT | yesterday | recurring local branch hygiene |
| [safe-settings](https://github.com/github-community-projects/safe-settings) | 946 | 242 | 15 | ISC | today | policy-as-code for organizations |
| [wingetcreate](https://github.com/microsoft/winget-create) | 673 | 122 | 22 | MIT | today | native package submission adapter |
| [Komac](https://github.com/russellbanks/Komac) | 497 | 34 | 5 | GPL-3.0-or-later (Homebrew) | today | recurring package release adapter |
| [ghstats](https://github.com/vladkens/ghstats) | 212 | 17 | 2 | MIT | 2 days | Rust/SQLite persistent traffic history, self-hosted |
| [gh-tidy](https://github.com/HaywardMorihara/gh-tidy) | 64 | 9 | 3 | Unlicense | 2 days | workspace cleanup |
| [gh-purge](https://github.com/RichardAtCT/gh-purge) | 2 | 0 | 0 | MIT | today | multi-stage merge detection |
| [git-tidy](https://github.com/Dirac-Software/git-tidy) | 0 | 0 | 0 | AGPL-3.0 label; README says MIT, unresolved | today | squash/rebase-aware cleanup |
| [ghsync](https://github.com/samykabu/ghsync) | 0 | 0 | 0 | MIT | today | multi-platform backup/mirroring |
| [git-vault](https://github.com/tinto1970/git-vault) | 0 | 0 | 0 | MIT | today | verified bundles/metadata |
| [backup-git-repos](https://github.com/alrayyes/backup-git-repos) | 0 | 0 | 0 | GPL-3.0 | today | multi-forge mirror backups |
| [github-repo-backup](https://github.com/Chaganti-Reddy/github-repo-backup) | 0 | 0 | 0 | U | today | PowerShell/Bash, LFS |
| [Active Forks](https://activeforks.net/) | U | U | U | U | today | claims 193,000 repositories indexed, not users |
| [Cloudback](https://cloudback.it/docs/github/backup-contents) | U | U | U | U | not refreshed | hosted backup |
| [Mergify](https://docs.mergify.com/merge-queue/lifecycle/) | U | U | U | U | not refreshed | merge queue and CI |
| GitHub/GitLab native | not applicable | not applicable | not applicable | platform terms | not applicable | native settings and PR screens |

Accounting: direct numeric rows = 11 (including RepoReaper); adjacent numeric rows = 19; total 30. Remaining 7 rows unknown/not applicable (three direct, four adjacent). Do not combine stars across categories, sum users, or infer TAM. Some rows have rounded counts and mixed crawl times.

## 3. Actual usage proxies, separate units

| Product | Measure | Observed value | Source and limitations |
|---|---|---:|---|
| Refined GitHub | Chrome Web Store listed users | 100,000 | [official store](https://chromewebstore.google.com/detail/refined-github/hlepfoohegkhhmjieoechaddaejaokhf?hl=en), crawled 3 weeks ago; rounded store number |
| Refined GitHub | Firefox listed users | 9,460 | [official AMO](https://addons.mozilla.org/en-US/firefox/addon/refined-github-/), today; 4.9/5 from 205 reviews; cannot add to Chrome as unique people |
| GitHub CLI | Homebrew 30-day install events | 369,408 | [official Homebrew analytics](https://formulae.brew.sh/analytics/install/30d/index.html), today; upgrades, CI, dependencies included |
| GitHub CLI | Homebrew 30-day requested install events | 365,187 | [official Homebrew analytics](https://formulae.brew.sh/analytics/install-on-request/30d/index.html), today; upgrades/reinstalls included |
| GitHub CLI | Homebrew 365-day install events | 3,327,922 | [official Homebrew analytics](https://formulae.brew.sh/analytics/install/365d/index.html), today |
| Komac | Homebrew install events 30/90/365 days | 15 / 181 / 406 | [official formula](https://formulae.brew.sh/formula/komac), today; v2.17.2, 15/181/406 on request too; narrow channel, Windows usage not measured |
| GitLab MCP | third-party reported weekly npm downloads | 172,920 | [Rig Index](https://rigindex.dev/t/gitlab-mcp-server/) crawled yesterday; different service/window from rows below |
| GitLab MCP | third-party weekly npm downloads | 103,930 | [PluginStats](https://www.pluginstats.com/plugins/npm/zereight--mcp-gitlab), last month; not comparable trend without exact window |
| GitLab MCP | third-party weekly npm downloads | 251,983 | [MCPVetter](https://www.mcpvetter.com/servers/zereight-mcp-gitlab), audit 2026-11-03; CI/npx invocations may inflate |
| gh-dash | third-party release asset downloads | ~9,300 | [GStars search snapshot](https://www.gstars.dev/repo/dlvhdr/gh-dash), release date Oct 16 2026; current opened page returned older July data, therefore provisional, exclude from claims until primary API verification |
| RepoSweeper | vendor testimonials, pricing | free bulk manager; paid adjacent plans | [product](https://reposweeper.com/), [pricing](https://www.reposweeper.com/pricing); no verified paid users, revenue or active sessions |
| Active Forks | indexed repositories | 193,000 | [vendor site](https://activeforks.net/); coverage, not adoption |

Primary npm download endpoint and PyPI Stats package page inaccessible in this pass; don't report third-party figures as verified npm counts. No primary release asset totals retrieved for the smaller utilities. Homebrew core formula URLs for gh-dash and gh-poi inaccessible; this does not mean zero installs. Official PyPI [github-backup](https://pypi.org/project/github-backup/) shows recent release availability, not usage count. Obtain dated data from primary release assets API, npm downloads date range, PyPI BigQuery/PyPI Stats and package-specific distribution stats in subsequent environment. Record package identity; no estimates from star-to-user conversion. A tool installed via gh extension clone may produce no release download at all; GitHub release asset counts can include checksums and automated CI. Do not add cross-channel totals as unique users.

## 4. Maintenance evidence: exact retrieved latest listed commits

GitHub connector search, 2026-12-10. These are latest returned default-branch commits, not proof of all branches/release cadence.

| Repo | Commit date UTC | SHA | Change |
|---|---|---|---|
| nhedger/gh-clean-forks | 2023-12-23 | ad4dd1f9c4135d3927090894e95320af35c97605 | initial commit |
| maxgfr/github-helpers | 2026-11-21 | 37fc2db940b2124fa8f4f79a11b7cab5ca2e4f1e | release 1.10.2 |
| mariodrengner/gh-repo-cleanup | 2026-12-07 | 9b7b70e9a9f516484a1de3dcbeba79db8dae5f9b | dependency update |
| llbbl/repjan | 2026-12-05 | 833cd9ffc1bd74ea90544a2a5d328731c83a06e3 | CI dependency update |
| TheHolyOneZ/RepositoryManager | 2026-11-07 | 7368abdeae0dbb313506e5f32bb8b6f2f6baee20 | funding config |
| TheHolyOneZ/ZIT-Suite | 2026-11-07 | 78db28f85ad9c6f4c3c87c0d47cbab700a78dacc | funding config |
| debba/gitdeck | 2026-11-14 | f77bde35427f7de4ae9ecd3e6ae1b0ca0ca7e552 | release 1.0.10 merge |
| yangshun/delete-github-forks | 2026-11-13 | 82cb3c50fca90c0b60d6d31703533003b8ffbfa1 | release 0.2.1 |
| dlvhdr/gh-dash | 2026-11-30 | 38fca36ba753805ad2df3598e68ea5f0790425b7 | issue types, conflicts, unresolved threads |

Distinguish feature work from bots, funding and dependency maintenance. gh-dash has a genuinely recent functional enhancement, not just a commit timestamp. repjan and gh-repo-cleanup are active in the sense of recent maintenance, despite very low public star counts. Single initial commit in gh-clean-forks is evidence of limited visible development, not proof of broken functionality.

## 5. Adoption patterns and strategic implications

The 11 direct/close repository entries with numeric stars are 284,249,442,15,4,3,2,2,0,0,0; median 3. Seven are at or below four stars. Three are at or above 200; zero reach 1,000. This is a convenience sample with selection bias and mixed dates, not a market census. Direct cleanup-only legacy tools sit in the hundreds, while the frequent-use PR tool gh-dash is at 12.8k and local branch tool gh-poi at ~1k. The public evidence is consistent with a repeated-use advantage but cannot establish causality: age, maintainer reach, distribution, polish, audience size, platform and promotion differ. GitDeck 442 stars suggests meaningful interest in broad local dashboards, but no verified active user counts. ZIT-Suite 3 stars despite a large documented feature set is a warning that feature count alone does not drive adoption. Zero stars for recently maintained tools are not evidence of no users.

Native substitutes matter. [Reddit accidental fork](https://www.reddit.com/r/github/comments/rva8gu/while_browsing_a_repo_i_accidentally_created_a/) contains a user recommending Refined GitHub's delete-fork convenience. [GitHub native cleanup](https://github.blog/changelog/2019-02-14-prompt-to-clean-up-merged-forks/) reduces one-time need; remove-github-forks README explicitly says its usefulness fell after native functionality appeared. A user can already solve simple cleanup with native UI or an alias. Do not build a larger delete screen and expect a durable audience.

Frequency model, hypotheses to test:
- episodic cleanup: one-off account tidy, user leaves after successful session; low repeat value; strong native substitute.
- PR attention: frequent, clear daily workflow, strong adoption comparator (gh-dash); compete on contributor-specific obligations rather than duplicating generic PR dashboard.
- release obligations: event-driven recurring work, narrow high-intent segment; Komac and wingetcreate are credible integration partners/alternatives, not tools to displace.
- persistent knowledge: value increases only after a second project or next release; demonstrate reconstruction and changed eligibility, not storage size.
- governance/backup: strong existing niche tools; use proven patterns, not enterprise feature expansion before demand.

Proposed positioning: "Know what needs your attention across GitHub, and remember what to contribute to next — without keeping every fork." Lead with read-only actions + upstream ledger, not bulk delete. CLI-first does not preclude TUI; gh-dash is evidence that a focused terminal experience can be popular, not proof RepoTidy will achieve similar adoption.

## 6. New competitors and engineering consequences

- [gh-repo-manager](https://github.com/palhamel/gh-repo-manager) documents role discovery (owner/fork/org/collaborator), deployment checks, Pages/homepage/watchers signals and confirmation. Incorporate role and deployment evidence; unknown deployment scope is not "unused".
- [RepoReaper](https://github.com/kanak227/RepoReaper) uses React/Express/OAuth with hosted UI for deletion and unstar. Do not optimize for bulk unstar or vanity metrics. Investigate fork-heavy adoption as possible contribution/tutorial activity, not active users.
- [fork-janitor](https://github.com/topics/repo-management?o=asc&s=forks) documents ahead/behind, unique branches and PR verdict. Direct page inaccessible; treat as discovery candidate only until pinned code.
- [ghstats](https://github.com/vladkens/ghstats) demonstrates local Rust/SQLite time-series history, filters, privacy-aware public cards and recurring sync. Retain evidence history and explicit time windows; do not turn RepoTidy into a traffic dashboard. Privacy filter needs actual tests.
- [gh-extension atlas](https://github.com/myzkey/awesome-gh-extensions) lists 929 extensions as of Oct 26 2026; independent catalog discovery path, not users. Consider gh extension compatibility alias only after standalone CLI works. [gh-poi discussion](https://github.com/seachicken/gh-poi/discussions/179) documents catalog maintainer asking for accuracy review; listing is not endorsement.
- [GitDeck release history](https://github.com/debba/gitdeck/releases) shows fixes to permission guidance and preserving filters during transient errors. RepoTidy should preserve selection/filter state but invalidate mutation approval on changed evidence. [gh-dash issue list](https://github.com/dlvhdr/gh-dash/issues) and latest commit show ongoing workflow improvements; test exact-head indicators, unresolved threads and author filters.

## 7. Product validation before feature expansion

Track explicit opt-in local pilot events only, no default remote telemetry. Proposed measurements: time to first useful action; number of correct contributor action items confirmed against manual inspection; return after 7/30 days or next release (separate denominators); time to reconstruct eligible submission; missed/duplicate package obligations; false-safe deletion candidates (must be zero); percentage of unknowns resolved without unsafe scope expansion. Measure with 5 repeat-workflow trials and 10 interviews as planned, plus compare composed existing workflow. No actual pilot data yet. A user can report anonymized timings without sharing private repo data. Define cohort sizes and missing follow-up before reporting retention. A star target is a marketing outcome, not engineering acceptance; no arbitrary 1k-star promise.

Distribution plan: standalone binary, install tests on all platforms, optional gh extension wrapper (verify naming/extension compatibility), Homebrew/WinGet/Scoop/crates.io when stable and eligible, no bulk directory submissions. Demonstrate 3 scenarios in README with synthetic evidence: action queue, recurring release drift, reconstruction after retired fork. Build native release proof before outreach.

## 8. Open research and evidence gaps

Exact primary release asset downloads and unique usage unavailable for most competitors; finish per-version asset manifest and package download window with authorized public-network runner. Need pin source and LICENSE for git-tidy conflict, fork-janitor, caub, RepoReaper and gh-repo-manager; issue histories, maintainers and contributors per direct competitor; deeper independent community use cases including HN. No real competitor execution or mutation tests performed. Do not mistake source inspection, stars, package listing or vendor testimonials for runtime validation. Continue P0, not implementation readiness.

## Fourth pass: time series and observed usage

[COMPETITOR_USAGE_AND_USER_EVIDENCE.md](COMPETITOR_USAGE_AND_USER_EVIDENCE.md) adds gh-dash historical snapshots, seven primary Homebrew package/cask install windows, 17 new adjacent tools, and 33 issue-derived requirements. Direct evidence: a 2021 delete-github-forks user reported removing over 50 forks; no active-user totals or retention measurement. New adjacent benchmarks include DevHub, Gitify, Octobox, Git Town, gita, multi-gitter and myrepos. Do not add stars across lineages or infer unique installs.
