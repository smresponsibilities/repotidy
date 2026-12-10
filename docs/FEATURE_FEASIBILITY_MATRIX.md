# Feature feasibility and competitive gap matrix

Design review 2026-12-10; source baseline: COMPETITOR_DEEP_DIVE, COMPETITOR_ADOPTION, COMPETITOR_USAGE_AND_USER_EVIDENCE. No implemented RepoTidy feature or runtime competitor benchmark is claimed. The comparative references are documented precedents, not exhaustive per-product absence checks; a gap is a proposed integrated workflow to validate, not a claim of uniqueness.

Feasibility: Direct = documented primitives/local implementation make scope credible; Conditional = technically possible only within observed permissions, evidence, human input or native runner; No guarantee/Impossible/Forbidden/No supported path = do not promise. Release groups: MVP = first usable read-only CLI (P1–P3 plus thin manual obligations); Safety = P4–P5 scoped assessment and backup; Next = P6–P8/P10 read-only adapters and planning; Mutation = P9 explicit approval only; Defer = post-validation; Exclude = not product promises. Counts reflect feature groups, not implementation percentages.

| ID | Feature | Competitor precedent | Feasibility | Release group | Mechanism / limiting condition | Existing ticket |
|---|---|---|---|---|---|---|
| F01 | Account and authorized-scope inventory | gh CLI, gh-repo-manager, GitDeck | Direct | MVP | REST /user/repos, org membership; record scope and terminal pages | RT-003 |
| F02 | Stable repository IDs and aliases | Native API, ghstats | Direct | MVP | Host-qualified database ID; observe renames, not complete historical discovery | RT-003/005 |
| F03 | Multi-label evidence classification | repjan, github-helpers | Conditional | MVP | Structural fork/archived fields plus user-confirmed purpose; cannot infer university/production reliably from name | RT-004 |
| F04 | Virtual project groups, exclusions, overrides | gita, gitopolis, repjan | Direct | MVP | Local project associations, rule version, hard protections win | RT-004 |
| F05 | Incremental/offline scan and coverage | GitDeck, repjan, ghstats | Direct | MVP | REST ETag, cursors and transactions; offline marked stale | RT-003/005 |
| F06 | External authored PR discovery | gh-dash, GitDeck, gh-clean-forks | Conditional | MVP | GraphQL viewer.pullRequests and direct base/number; scoped completeness, search not sole evidence | RT-007 |
| F07 | PR status, review and checks | gh-dash, GitDeck, PR Radar | Direct | MVP | GraphQL reviewDecision/mergeStateStatus; checks/status exact head; null and stale distinct | RT-007/008 |
| F08 | Contributor versus maintainer action queue | gh-dash, Gitify, Octobox, DevHub | Conditional | MVP | Rules for explicit requests, check ownership; uncertain comment intent manual review | RT-008 |
| F09 | Saved views, focus, JSON, doctor | gh-dash, repjan, gita | Direct | MVP | Presentation filters never shrink safety scan; schema version and partial exit | RT-003/008/017 |
| F10 | Durable upstream identity and PR history | github-backup, git-vault; combined reuse unverified | Direct | MVP | SQLite independent FK domains and tombstones; historical gap visible | RT-005 |
| F11 | Versioned guideline and template snapshots | Native contents API; competing combined feature unverified | Direct | MVP | Fetch known paths at immutable commit, content hashes and permissions | RT-006 |
| F12 | Recipe and contributed-path history | Manual ledger, github-backup | Conditional | MVP | PR files/templates plus human-reviewed recipe; pagination and diff size caps | RT-006 |
| F13 | Rejection reason and eligibility predicates | Manual ledger; competitor coverage unverified | Conditional | MVP | Explicit label/comment evidence and manual rule definitions; no arbitrary prose execution | RT-006 |
| F14 | Manual recurring release/channel obligations | Komac, wingetcreate, manual checklist | Direct | MVP | Local product/channel/version mapping, release read, user-defined due trigger | RT-013 |
| F15 | All-head PR dependency discovery | delete-github-forks, fork-janitor | Conditional | Safety | Ref.associatedPullRequests + base direct checks; inaccessible or deleted refs unknown | RT-007/010 |
| F16 | Stacked PR dependency graph | git-machete, gh-stack, Git Town | Conditional | Safety | Base/head links, explicit stack metadata where exposed; ambiguity protects | RT-007/010 |
| F17 | Local clone/worktree discovery | gita, myrepos, multi-git-status, gh-poi | Conditional | Safety | Opt-in roots, Git plumbing, path/permission boundaries; other devices unknown | RT-009 |
| F18 | Dirty, stash, untracked, detached, unique refs | gh-poi, gh-tidy, git-tidy | Conditional | Safety | Porcelain/NUL-safe output; no auto-delete; incomplete/shallow clones unknown | RT-009 |
| F19 | Squash/rebase/cherry-pick equivalence | gh-poi, gh-purge, git-wipe | Conditional | Safety | Authoritative merged PR + patch/tree evidence; no universal equivalence oracle | RT-010 |
| F20 | Known repository dependency scan | gh-repo-manager, GitDeck, github-helpers | Conditional | Safety | Known links, Actions, Pages, packages and registered clones; scope-bound negative proof only | RT-010 |
| F21 | Explainable retention dry-run | delete-github-forks, repjan, gh-repo-cleanup | Conditional | Safety | Four-state gates; preliminary candidates distinct from executable approval | RT-010 |
| F22 | Git refs and objects backup | gh-repo-cleanup, ghsync, git-vault | Conditional | Safety | Mirror/bundle/fsck, shallow/partial and missing refs block; no live deletion | RT-011 |
| F23 | Metadata, wiki, releases, LFS backup | github-backup, Cloudback, backup-git-repos | Conditional | Safety | Scoped metadata/API + separate wiki/LFS/assets; inaccessible material is explicit loss | RT-011 |
| F24 | Encrypted DB export and restore rehearsal | repjan, ghstats, backup tools | Direct | Safety | Consistent SQLite snapshot, authenticated encryption and independent restore; key recovery test | RT-011/012 |
| F25 | WinGet version drift and duplicate detection | Komac, wingetcreate | Conditional | Next | Read manifest and current PRs, check version/hash/architecture, native validation | RT-013 |
| F26 | Scoop autoupdate and manifest drift | Scoop checkver/Excavator | Conditional | Next | Observe actual bucket publication; autoupdate field not proof update occurred | RT-013 |
| F27 | Homebrew formula/cask and bottle drift | brew livecheck, bump-formula-pr | Conditional | Next | Distinguish core/tap/cask, version/revision and bottle availability | RT-013 |
| F28 | crates.io and GitHub Releases version drift | cargo, gh CLI | Direct | Next | Registry release state/yanked, asset IDs and checksums; no auto publish | RT-013 |
| F29 | Native install verification | Native package tooling, CI | Conditional | Next | Windows/macOS/Linux runner matrix and exact install/upgrade test; no universal local claim | RT-013/018 |
| F30 | Opportunity matching and changed-criteria recheck | Manual ledger, adjacent GitDeck contributor follow-up | Conditional | Next | Structured eligibility predicates, explicit facts and duplicates; unknown blocks prep | RT-006/014 |
| F31 | Reconstruction patch/PR draft | Komac, multi-gitter, native gh | Conditional | Next | Current upstream snapshot, recipe refresh, separate branch plan; sandbox validation | RT-014 |
| F32 | Organization and transfer plan | Native GitHub, Safe-settings, Allstar | Conditional | Next | Target policy, network collision, Pages/package/permissions; active fork blocked | RT-015 |
| F33 | Keyboard TUI and configurable views | gh-dash, repjan | Direct | Next | Use same read models; not separate policy; terminal/contrast tests | RT-017 |
| F34 | Read-only MCP resource/tools | GitHub MCP, GitLab MCP | Direct | Next | Typed allowlisted queries, scope/redaction and read-only capability | RT-017 |
| F35 | Scheduled polling and local notifications | Gitify, Octobox, ghstats | Conditional | Next | Opt-in OS task, local process must run; no always-on/cloud promise | RT-017 |
| F36 | Authorized fork creation/synchronization | Native gh, github-helpers, Komac | Conditional | Mutation | POST forks is asynchronous; verify new ID/source and branch, no blind retry | RT-014/016 |
| F37 | Authorized push/PR creation | Komac, multi-gitter, gh | Conditional | Mutation | External write token constraints; current rule/duplicate checks; per-action consent | RT-016 |
| F38 | Archive/unarchive | repjan, native GitHub, RepoSweeper | Conditional | Mutation | Admin capability and dependencies; not cosmetic hiding, archive makes read-only | RT-016 |
| F39 | Backup and delete fork | gh-repo-cleanup, delete-github-forks | Conditional | Mutation | All gates scoped pass; residual race; explicit approval, independent restore, reconcile | RT-016 |
| F40 | Transfer inactive repository | Native GitHub, RepoSweeper adjacent | Conditional | Mutation | Target consent/admin, no same name/network collision, postcheck; active blocked | RT-015/016 |
| F41 | Optional desktop GUI | ZIT-Suite, GitDeck, Gitify, DevHub | Direct | Defer | Native UI is buildable but costly duplication; validate demand after CLI/TUI | RT-017 |
| F42 | Optional AI suggestions for prose | GitDeck optional digest | Conditional | Defer | User opt-in, redacted context, advisory-only and never policy input | RT-006/008 |
| F43 | Multi-machine private synchronization | Git-backed export pattern, GitDeck multi-account adjacent | Conditional | Defer | Conflict resolution, encrypted export and forgetting; no public repo sync | RT-005 |
| F44 | Additional forge support | GitDeck, RepoSweeper, GitLab MCP | Conditional | Defer | GitLab capabilities/IDs differ; avoid generic API abstraction until validated | RT-003 |
| F45 | Full GitHub identity/history restoration | Native restore, backup tools | No guarantee | Exclude | Nonempty fork network restore requires support; metadata/IDs/secret values may be unrecoverable | RT-012 |
| F46 | Prove no external dependency anywhere | No established competitor guarantee | Impossible | Exclude | Internet-wide references and undiscovered local clones unobservable | RT-010 |
| F47 | Guaranteed automatic semantic eligibility/intent | No established competitor guarantee | Impossible | Exclude | Policies and maintainer intent ambiguous; human review required | RT-006/008 |
| F48 | Unattended deletion, transfer, bulk submission | RepoReaper, broad bulk tooling adjacent | Forbidden by scope | Exclude | No global yes, no mass PRs, no automatic local deletion, no destructive AI | RT-016 |
| F49 | Automatic organization creation | Native account UI | No supported MVP path | Exclude | No need for cosmetic grouping; manual user decision, org policies | RT-015 |
| F50 | Global real-time monitoring of all upstreams while offline | Hosted dashboards, webhooks | Impossible locally | Exclude | Local process offline cannot receive new events; show last verified date | RT-017 |

## Portfolio totals
- MVP: 14
- Safety: 10
- Next: 11
- Mutation: 5
- Defer: 4
- Exclude: 6
Feasibility counts: Direct 14; Conditional 30; No guarantee 1; Impossible 2; Forbidden by scope 1; No supported MVP path 1; Impossible locally 1.

## Consolidated competitive clusters — every prior reference has a home
- Direct cleanup: gh-clean-forks, remove-github-forks, delete-github-forks, gh-repo-cleanup, github-helpers, repjan, RepoReaper, RepoSweeper, gh-repo-manager, fork-janitor, caub github-clean-forks. Baseline F15–F23/F38–39; source coverage varies. Compare actual protection and recovery, not number of buttons.
- Local dashboard: GitDeck, ZRepoManager/ZIT-Suite (same lineage), gh-dash, Refined GitHub, DevHub, Gitify, Octobox, PR Radar, gh-repo-dashboard, GitHub Repository Manager VS Code. Baseline F06–F09/F33/F35/F41; don't duplicate notifications/merge management.
- Local multi-repo/branch: gh-poi, gh-tidy, gh-purge, git-tidy, git-wipe, Git Town, git-machete, gita, gr, gitopolis, myrepos, multi-git-status, multi-gitter, smart-repository-manager-cli, github-pokemon, gh-stack. Baseline F16–F19/F31/F36–37; no generic shell runner.
- Preservation and telemetry: ghsync, git-vault, backup-git-repos, github-backup, Cloudback, github-repo-backup, ghstats, Active Forks. Baseline F02/F05/F10/F22–24; evidence history is common, contribution recipe reuse is a hypothesis.
- Provider/governance: GitHub CLI, native GitHub/GitLab, GitHub MCP, GitLab MCP, Safe-settings, Allstar, Mergify. Baseline F01/F07/F32/F34/F38–40/F44; not enterprise admin enforcement.
- Package: Komac, wingetcreate, Scoop built-ins, Homebrew, Cargo, native GitHub Releases. Baseline F14/F25–29; reuse current adapters, not package manager replacement.

All named prior references are analyzed by relevant capability cluster; remaining source or runtime unknowns remain unknown. High-adoption adjacent tools are daily-use UX baselines, not direct competition for every capability.

## Differentiation acceptance (end-to-end)
D1: same upstream, two synthetic products, merged old PR, workspace tombstone, later eligibility refresh and recreated workspace ID; retained rules and prior decisions, no duplicate. D2: release A advances while three channels are published/current, lagging-auto, manual; show exact actor and evidence, no duplicate PR. D3: mixed open external PRs, stale head, waiting maintainer, unresolved request; user locates correct action without granting write token. D4: unique branch, other-author PR, unknown local clone, expired evidence; every unsafe case protected, explain reason. D5: encrypted backup restores exact declared ref set/assets/database while reporting lost forge identities; no false promise of recovery. These are proposed gates against composed workflow (gh-dash + fork cleaner + backup + manual ledger); not passed tests.
