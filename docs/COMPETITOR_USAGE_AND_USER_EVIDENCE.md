# Adoption, repeat workflows and real user evidence — fourth research pass

Observed 2026-12-10. Builds on COMPETITOR_ADOPTION and COMPETITOR_DEEP_DIVE, not a repeat of the original star survey. Public stars are snapshots, not active-user counts. All issue statements are reports or feature requests at the retrieved state, not independently reproduced defects. Repository issue searches sampled up to eight recently updated issues per repository, not a representative census. No private account data used.

## 1. Longitudinal adoption: gh-dash

| Observation date/window | Signal | Source |
|---|---|---|
| 2021-10-14 | repository creation | [Top Repos](https://toprepos.vercel.app/repo/dlvhdr/gh-dash) |
| 2021-11-21 | first tagged release according to secondary timeline | [KipFound](https://kipfound.com/p/gh-dash/) |
| 2022-04-04 | recorded Go trending rank #5 | [Star History](https://www.star-history.com/dlvhdr/gh-dash/) |
| 2026-07-01 | about 12,000 stars, 408 forks, 95 contributors in historical snapshot | [GStars](https://www.gstars.dev/repo/dlvhdr/gh-dash) |
| 2026-10-26 | 12.7k stars | [extension catalog](https://github.com/myzkey/awesome-gh-extensions) |
| 2026-11-18 | 12,764 stars | [Top Repos](https://toprepos.vercel.app/repo/dlvhdr/gh-dash) |
| 2026-12-07 | 12,806 stars | same tracker |
| 2026-12-10 retrieval | 12,816 stars, +23/7d, +80/30d, +317/90d | [GitTrend](https://gittrend.io/repo/dlvhdr/gh-dash), third-party snapshot |

The same Top Repos series increases by 42 stars over 19 calendar days (roughly 2.2 net/day), with one decrease on Nov 23. This is a measured tracker interval, not a prediction. Do not subtract rounded snapshots from different services as exact deltas. GitTrend reports 176 days on its own trending lists since April 2026; not official GitHub Trending. Public GitHub Archive-derived [Explorer](https://ghe.derekchia.com/repo/dlvhdr/gh-dash) reports 5,666 recorded star events and 190 fork events from its 2023-08-15 onward dataset, plus 420 PR events, 224 issue events and 339 pushes (events, not unique PRs/users). Archive file accounting is complete according to vendor but some event types undercaptured. This is not lifetime totals nor retained stars.

Why it matters: a five-year-old project continues to gain interest. Its README, dedicated [docs](https://gh-dash.dev/), GitHub CLI extension install, YAML search sections, keyboard shortcuts, release notes and Discord create a short path from discovery to real workflow. These are observable mechanisms; their causal contribution to stars is unproven. Reddit [v4.19.0 announcement](https://www.reddit.com/r/golang/comments/1ojfey0) and [ENHANCE Actions TUI announcement](https://www.reddit.com/r/golang/comments/1nwdarl) are maker promotion, not independent satisfaction. A [2024 Reddit TUI thread](https://www.reddit.com/r/git/comments/1fuaono/looking_for_a_git_tui_tool_similar_to_the_kraken/) names gh-dash as a candidate, but does not prove installation. Do not invent conversion rates.

## 2. Expand competitor coverage to recurring jobs (new distinct entries)

| Product | Public star snapshot | Observable workflow and distribution | RepoTidy decision |
|---|---:|---|---|
| [DevHub](https://github.com/devhubapp/devhub) | 10.2k; 861 forks; 178 watchers | AGPL-3.0, React Native web/mobile/desktop; configurable notification/activity columns; Marketplace GitHub App | saved views; avoid broad activity feed and hosted dependency |
| [Gitify](https://github.com/gitify-app/gitify) | 5.4k; 301 forks; 48 watchers | menu-bar notifications, multi-forge adapter and read/done/unsubscribe capability matrix; Homebrew cask, native releases | distinguish remote read/done from local dismissed; no tray daemon MVP |
| [Octobox](https://github.com/octobox/octobox) | 4.5k; 349 forks; 61 watchers | AGPL-3.0 Rails; notification inbox, keyboard triage, web extension, [GitHub App](https://github.com/apps/octobox), free public repos, private paid plans | action queue and optional snooze; not notification clone |
| [Git Town](https://github.com/git-town/git-town) | 3.4k | Go, MIT, branch sync/ship/cleanup; Homebrew, native CLI | explicit Git state transitions; delegate branch workflow rather than duplicate |
| [gita](https://github.com/nosarthur/gita) | 2.0k | Python MIT, multi-repo status/grouping and subprocess Git; Homebrew | local inventory grouping; no arbitrary command broadcast |
| [multi-gitter](https://github.com/lindell/multi-gitter) | 1.3k rounded; secondary 1,252 | Go Apache-2.0; multi-repo scripted changes and PR creation; Homebrew/Go install | bulk planning and per-repo outcomes; no mass-submission or external script execution |
| [git-machete](https://github.com/VirtusLab/git-machete) | ~1.1k (public mirror snapshot) | MIT, Python, branch relationship/rebase workflow and GitHub PR operations; Homebrew | use branch dependency graph, stacked PR awareness |
| [gr](https://github.com/mixu/gr) | 682 | multi-repository Git command dispatcher; maintainer README notes limited personal needs | simple workflow benchmark; no arbitrary Git forwarding |
| [gitopolis](https://github.com/timabell/gitopolis) | 70 | tag-based multi-repo command/clone management; Nix config reference | virtual groups rather than organization transfers |
| [myrepos](https://myrepos.branchable.com/) | U, canonical non-GitHub site | GPL-2.0-or-later, Perl; register/check out/sync multiple repos; Homebrew mr | portable inventory, no execution of downloaded config |
| [multi-git-status](https://github.com/fboender/multi-git-status) | U | MIT, multi-clone untracked/uncommitted/unpushed status; Homebrew | simple local safety baseline |
| [git-wipe](https://github.com/noirbizarre/git-wipe) | U | docs describe patch-ID squash checks, protected targets, separate dirty worktree prompt | test patch-equivalence limitations; no force bypass |
| [gh-repo-dashboard](https://github.com/KyleKing/gh-repo-dashboard) | U | multi-repo status; its README compares gita, gr, myrepos and git-xargs | benchmark discovery and filtering |
| [PR Radar](https://github.com/deployhq/pr-radar) | U | multi-forge toolbar PR dashboard with CI, unresolved comments, deployment | exact-head CI and action explanation |
| [GitHub Repository Manager VS Code](https://github.com/ftzi/GitHub-Repository-Manager) | U, 23 forks older snapshot | clone/init/open repositories in editor | low-friction clone navigation, optional integration later |
| [smart-repository-manager-cli](https://github.com/smartlegionlab/smart-repository-manager-cli) | U, 2 forks older snapshot | Python CLI synchronization, SSH and deletion | compare local/remote separation and credential safety |
| [github-pokemon](https://github.com/utahcon/github-pokemon) | U | clone/fetch organization repos, prune local archived repos | never equate archive with local disposable data |

These are 17 additional competitor/adjacent entries, not 17 direct competitors. Further source/license/maintenance/usage evidence required where U. No claim they lack durable contribution recipes without source review. GitDeck derivatives are not independent adoption: [kecci/gh-dashboard](https://github.com/kecci/gh-dashboard), [krstivoja/gh-dashboard](https://github.com/krstivoja/gh-dashboard) and [Eugene3dotdev/gh-dashboard](https://github.com/Eugene3dotdev/gh-dashboard) surfaced with similar descriptions; verify lineage before counting.

## 3. Primary installation evidence: additional channels

Homebrew formula/cask pages, retrieved Dec 10; individual pages have different crawl dates. Counts are installation events, not unique users, and include updates/reinstalls. No cross-package sum or market share.

| Package | 30d | 90d | 365d | Version displayed | Primary source |
|---|---:|---:|---:|---|---|
| Gitify (cask) | 708 | 932 | 2,321 | 8.3.0 | [cask](https://formulae.brew.sh/cask/gitify) |
| Git Town | 311 | 601 | 3,475 | 24.2.0 | [formula](https://formulae.brew.sh/formula/git-town) |
| git-machete | 59 | 229 | 1,655 | 3.46.1 | [formula](https://formulae.brew.sh/formula/git-machete) |
| multi-gitter | 41 | 140 | 374 | 0.63.1 | [formula](https://formulae.brew.sh/formula/multi-gitter) |
| myrepos (mr) | 47 | 108 | 437 | 1.20180726 | [formula](https://formulae.brew.sh/formula/mr) |
| gita | 28 | 68 | 148 | 0.16.8.2 | [formula](https://formulae.brew.sh/formula/gita) |
| multi-git-status | 6 | 12 | 72 | 2.3 | [formula](https://formulae.brew.sh/formula/multi-git-status) |

Git Town also has 262 in a newer aggregate Homebrew 30-day table; do not merge different snapshots or infer decline. Multi-platform package install counts are not comparable to GitHub stars. Gitify has a different cask update mechanism from formulas. The old myrepos version still reports installation activity, a useful counterexample to equating recency with usage. GitHub release endpoints for gh-dash and gh-poi and npm downloads for delete-github-forks failed to open; the third-party GitDeck release stats page also failed. Leave counts unknown rather than fabricate. gh extensions installed from git may not create release-asset events. See release API field download_count and [ghstats](https://github.com/vladkens/ghstats) daily counter sampling: retain per asset ID, timestamp, release tag and asset class; checksum files excluded from binary installs; never retroactively infer time series from current cumulative counts.

## 4. Actual issue evidence and product requirements

Sampled 8 repositories: 8 gh-dash, 8 gh-poi, 8 GitDeck, 8 delete-github-forks, 1 gh-repo-cleanup, 1 github-helpers, 5 repjan, 0 ZIT-Suite = 39 returned issue records. No issue search result is not proof of no complaints. Bot dependency dashboard and maintainer tickets are not independent customer demand. Status as retrieved 2026-12-10.

| Evidence (issue URL) | State | Reported problem / demand | RepoTidy test/decision |
|---|---|---|---|
| [delete-github-forks #12](https://github.com/yangshun/delete-github-forks/issues/12) | closed | 2021 user reports deleting 50+ forks, requests dry-run | RT-U01 actual qualitative usage; preview by default |
| [#6](https://github.com/yangshun/delete-github-forks/issues/6) | closed | preserve active PR workspace for reviewer-requested edits | RT-U02 open PR protection |
| [#31](https://github.com/yangshun/delete-github-forks/issues/31) | closed | work may exist before PR creation; show fork ahead | RT-U03 preserve unsubmitted commits |
| [#27](https://github.com/yangshun/delete-github-forks/issues/27) | closed | private repository support | RT-U04 permission coverage, private data never exposed |
| [#10](https://github.com/yangshun/delete-github-forks/issues/10) | closed | deprecated token query parameter | RT-U05 authorization header, redact URLs |
| [gh-dash #997](https://github.com/dlvhdr/gh-dash/issues/997) | open | notification done state differs from GitHub UI | RT-U06 remote state vs local dismissal; refresh from source |
| [#995](https://github.com/dlvhdr/gh-dash/issues/995) | open | reviewer wants commit count to estimate effort | RT-U07 display observed review context, not fabricated effort |
| [#993](https://github.com/dlvhdr/gh-dash/issues/993) | open | long description expansion resets per PR | RT-U08 persistent preference and drill-down |
| [#992](https://github.com/dlvhdr/gh-dash/issues/992) | open | author autocomplete capped at 100 | RT-U09 paginated autocomplete and explicit search coverage |
| [#986](https://github.com/dlvhdr/gh-dash/issues/986) | open | unwanted view adds keystrokes | RT-U10 configurable views; primary queue default |
| [#991](https://github.com/dlvhdr/gh-dash/issues/991) | open | terminal suspend/resume expected | RT-U11 terminal restoration, cancellation |
| [#983](https://github.com/dlvhdr/gh-dash/issues/983) | open | security report alleges remote branch names injected into custom shell bindings | RT-U12 no shell interpolation, argv allowlist; do not reproduce exploit against live tool |
| [#827](https://github.com/dlvhdr/gh-dash/issues/827) | open | Void Linux i686 packaging test fails | RT-U13 explicit architecture matrix, no unsupported platform promises |
| [gh-poi #195](https://github.com/seachicken/gh-poi/issues/195) | open | merged stacked PR branches not identified | RT-U14 model parent-child PR dependency |
| [#200](https://github.com/seachicken/gh-poi/issues/200) | open | single-branch clone missing default branch causes dry-run failure | RT-U15 incomplete local refs are unknown, not safe |
| [#196](https://github.com/seachicken/gh-poi/issues/196) | open | remote prune failure reportedly hidden by success output | RT-U16 per-step failure and partial outcome |
| [#199](https://github.com/seachicken/gh-poi/issues/199) | open | Git failure reportedly exits zero | RT-U17 nonzero exit on failed/partial operation |
| [#170](https://github.com/seachicken/gh-poi/issues/170) | closed | squash-merged branch not detected | RT-U18 authoritative PR/patch/branch evidence, no ancestry-only assumption |
| [#186](https://github.com/seachicken/gh-poi/issues/186) | open | dummy push URL breaks repo identity resolution | RT-U19 separate fetch/push remotes; don't execute unsafe URL |
| [#190](https://github.com/seachicken/gh-poi/issues/190) | closed | signed commit output breaks parser | RT-U20 machine-readable plumbing and config isolation |
| [#103](https://github.com/seachicken/gh-poi/issues/103) | open | confusing outside-repo error | RT-U21 explicit discovery/context diagnostics |
| [GitDeck #51](https://github.com/debba/gitdeck/issues/51) | closed | simple GitLab project response omitted archived field | RT-U22 omitted field unknown; provider capability matrix |
| [#24](https://github.com/debba/gitdeck/issues/24) | closed | authenticated status but data endpoints 401 | RT-U23 validate effective auth with real read probe |
| [#27](https://github.com/debba/gitdeck/issues/27) | closed | exclude bot/self authors from issue/PR display | RT-U24 configurable display filters never filter protection scan |
| [#50](https://github.com/debba/gitdeck/issues/50) | open | user says uses app locally and wants native desktop | RT-U25 desktop demand signal, TUI/CLI first then validate |
| [#15](https://github.com/debba/gitdeck/issues/15) | open | adjacent founder asks about contributor follow-up signals | RT-U26 competitor overlap; founder question not customer validation |
| [#12](https://github.com/debba/gitdeck/issues/12) | closed | last deselection collapses panel/focus | RT-U27 preserve selection and focus on refresh |
| [#10](https://github.com/debba/gitdeck/issues/10) | closed | label contrast problems | RT-U28 terminal theme and contrast tests |
| [github-helpers #2](https://github.com/maxgfr/github-helpers/issues/2) | closed | renamed repo leaves old package identity behind | RT-U29 stable package/repo linkage and alias |
| [repjan #38](https://github.com/llbbl/repjan/issues/38) | open | automatic major release should require decision | RT-U30 no unsupervised major release/publishing |
| [#43](https://github.com/llbbl/repjan/issues/43) | closed | exact tag must trigger binary release | RT-U31 release artifact provenance |
| [#48](https://github.com/llbbl/repjan/issues/48) | closed | coordinated SQLite/migration dependency updates | RT-U32 database migration compatibility |
| [#24](https://github.com/llbbl/repjan/issues/24) | closed | archive-candidate fixture failed | RT-U33 property tests for retention |

33 distinct issue-derived cases above; these overlap earlier RT-C cases intentionally and should be mapped to existing tests rather than duplicate suites. Additional cross-product evidence: [GitHub CLI #13380](https://github.com/cli/cli/issues/13380) reports remote PR merge succeeds but local branch deletion fails from a worktree; [#13792](https://github.com/cli/cli/issues/13792) reports stale base after merge; [gh-stack #137](https://github.com/github/gh-stack/issues/137) reports branch removed but stack metadata persists. Require operation reconciliation across domains, not generic success. [Hacker News Codeberg migration thread](https://news.ycombinator.com/item?id=47530330) contains a user who misses Octobox and finds email notification tracking difficult; a sentence appears internally inconsistent about supported forge, so do not infer current support from it. This is independent anecdotal demand for triage, not evidence of RepoTidy adoption.

## 5. Competitive strategy and validation

The user report of 50+ forks is direct historical evidence that bulk cleanup can save real time. The same project received a request to protect pending PRs in 2019, dry-run in 2021 and preserve ahead-of-upstream work in 2026. [Author's public account](https://www.linkedin.com/posts/yangshun_codex-helped-me-revisit-and-improve-a-really-activity-7483029248421793793-14gh) describes revisiting a years-old tool using local npx UI and having had hundreds of forks; maker testimony, not independent usage. The primary research question shifts from "does cleanup solve a problem?" (yes, documented anecdote) to "will a contributor return once the cleanup is over?" (not measured). Real competition for attention includes DevHub, Gitify and Octobox, not just gh-dash. Local multi-repo commands are well established; avoid building a generic shell runner.

First-use demo: in read-only mode, show one actual evidence-backed contributor action, one protected fork with reason, and one upcoming package obligation; show how knowledge persists using a synthetic fork tombstone. Installation friction: one binary, gh-auth reuse where appropriate without write scope, useful partial output and doctor command, no required browser or daemon. Recurring use: saved views, per-project obligations, fresh evidence, no noisy repeated reminders. Retention experiment: participants use their existing dashboard/cleanup/ledger baseline for first task, then RepoTidy when implemented, counterbalance order and compare next-release or second-contribution task; no actual participant data yet. For safety use synthetic or consented read-only datasets and never evaluate deletion on real accounts.

## 6. Evidence limits and next work

No exact release asset totals, direct npm download counts or user retention data for the direct cleanup cohort were obtained. Repeated endpoint failures should not be re-tried unchanged; alternate authorized public-network runner can query releases and npm with exact windows. No runtime competitor test, destructive operation or repository changes outside RepoTidy. P0 remains open. Next: remaining direct competitors' issue histories (RepoReaper, gh-repo-manager, fork-janitor, caub, ZRepoManager, GitHub native), exact license/source pinning, package adapters, GitHub organization transfer semantics, and controlled runtime fixtures. Use primary sources and note sampling bias. All new requirements below feed existing RT-003–RT-018 tickets; do not multiply roadmap just for counts.
