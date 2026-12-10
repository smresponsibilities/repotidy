# Competitor landscape

All entries are documentation observations, not execution results. U = unknown/unverified; do not interpret unknown as absent. Exact stars, downloads, last commit and license must be captured at pinned revision in follow-up where not noted. No superiority claim.

| Product / source | Documented capability / technology | Install/auth | Safety, persistence, recovery and differentiation |
|---|---|---|---|
| [gh-clean-forks](https://github.com/nhedger/gh-clean-forks) | CLI extension for fork cleanup | gh extension; delete_repo scope | Adopt focused workflow; inspect branch coverage and dry-run; ledger/recovery U |
| [github-helpers](https://github.com/maxgfr/github-helpers) | shell/CLI bulk audit, sync, fork cleanup, topics and releases | shell/Homebrew; GitHub API | documented popularity protection and dry-run; inspect override defaults and backup; no proven durable upstream ledger |
| [gh-repo-cleanup](https://github.com/mariodrengner/gh-repo-cleanup) | archive/delete inactive repos; mandatory backups claimed | authenticated gh + git | adopt backup-first; compare branch-ahead logic against squash and multi-branch; recovery fidelity U |
| [repjan](https://github.com/llbbl/repjan) | Go TUI stale-repo audit/archive; [agent skills](https://github.com/llbbl/skills) | build/clone; auth U | archive/unarchive workflow; compare selection/export, not assume delete |
| [ZRepoManager](https://github.com/TheHolyOneZ/RepositoryManager) | Rust/Tauri desktop bulk queue/cleanup; Windows/Linux | desktop; auth U | successor exists; inspect old implementation vs claims |
| [ZIT-Suite](https://github.com/TheHolyOneZ/ZIT-Suite) | Rust/Tauri successor, cross-repo PRs, actions, releases and dry-run; Windows/Linux | desktop downloads; auth U | serious adjacent competitor; test whether real dry-run and recovery hold |
| [RepoSweeper](https://www.reposweeper.com/docs) | web GitHub/GitLab bulk management | connect GitHub; browser | hosted trust boundary; policy, retention and recovery U; avoid assuming hosted privacy |
| [GitDeck](https://github.com/debba/gitdeck) | local multi-account dashboard, GitHub/GitLab/Forgejo; JS ecosystem | local app; token file under ~/.gitdeck documented | adopt cross-repo visibility; avoid plaintext secret design; credential encryption not verified |
| [gh-dash](https://github.com/dlvhdr/gh-dash) | Go TUI PR/issue views; MIT | gh extension or standalone; gh auth | adopt actionable filters/keyboard; inspect read vs write commands |
| [Refined GitHub](https://github.com/refined-github/refined-github) | browser extension improving GitHub UI | browser extension; browser session | adopt contextual affordances; no remote cleanup claim |
| [GitHub CLI](https://cli.github.com/manual/) and native dashboard | repo fork/archive/delete, PR/search and profile | native gh or browser; scope-based auth | explicit permissions; no universal deletion recovery |
| [delete-github-forks](https://github.com/yangshun/delete-github-forks) | bulk cleanup; claims check every branch for open PR | npm/clone, gh delete_repo auth | direct baseline for safety coverage; verify implementation, no token on CLI |
| [remove-github-forks](https://github.com/denis-sokolov/remove-github-forks) | older fork-cleaning utility | token-based CLI | avoid token args/history; native shortcut reduced need per docs |
| [gh-poi](https://github.com/seachicken/gh-poi) | local branch cleanup including squash concerns | gh extension | useful local merge heuristics; different scope |
| [gh-tidy](https://github.com/HaywardMorihara/gh-tidy) | local branch/worktree cleanup | gh extension | clean landed worktrees and confirmation claimed; never auto-delete local clones |
| [Komac](https://github.com/russellbanks/Komac) | Rust WinGet manifest and update workflow | cargo/binary; classic token for submit documented | use adapter, not rewrite; separate submission auth |
| [wingetcreate](https://github.com/microsoft/winget-create) | C# Windows manifest generation/update | Windows package; token | use validation workflow; no secrets in scripts |
| [GitHub MCP](https://github.com/github/github-mcp-server) | official MCP toolsets/read-only switch | binary/container/remote; token | read-only takes priority; RepoTidy MCP should expose policy results not generic writes |
| [GitLab MCP](https://github.com/zereight/gitlab-mcp) | GitLab REST/GraphQL toolsets | auth/config | read-only mode precedent; generic API escape hatch needs caution |

## Evidence still required per row
Pinned source SHA, license SPDX or proprietary terms, platform matrix, release date, stars and download counts where public, install command, auth storage behavior, data schema, backup restore test, issues/complaints and exact code path. For native/vendor products use official documentation and disposable test account. Governance comparison also evaluate GitHub organization rules, GitLab groups/archiving and policy-as-code (candidate: OpenSSF Scorecard, not a cleanup tool). Do not declare unverified features absent.

## Second-pass audit

See [COMPETITOR_DEEP_DIVE.md](COMPETITOR_DEEP_DIVE.md) for source-level findings, expanded backup/governance competitors, public metadata snapshots, and test cases. In particular repjan already uses SQLite, ZIT-Suite uses Rust and native keyring dependencies, and delete-github-forks enumerates branch-associated PRs; these are not unique RepoTidy capabilities. GitDeck's current credential writer requires further inspection; do not assume plaintext from the README alone.

## Adoption evidence (third pass)

[COMPETITOR_ADOPTION.md](COMPETITOR_ADOPTION.md) expands the comparison with public counts, usage proxies and exact retrieved maintenance commits. New entries include RepoReaper, gh-repo-manager, fork-janitor and ghstats. repjan's displayed license is FSL-1.1-MIT, not plain MIT; git-tidy has conflicting license signals requiring review. No copying code before license verification.
