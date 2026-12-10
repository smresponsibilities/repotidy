# RepoTidy

Local-first repository and contribution lifecycle management for GitHub. Rust; Windows, macOS, Linux. **Development: the read-only Rust CLI and SQLite ledger baseline merged in PR #1; no public release is shipped.**

A fork is a replaceable workspace, not the source of truth for contribution knowledge. RepoTidy should answer what requires attention, what must be retained, and how to reconstruct a contribution without retaining every fork.

Start with [product specification](docs/PRODUCT_SPEC.md), [architecture](docs/ARCHITECTURE.md), [safety policy](docs/RETENTION_POLICY.md), [roadmap](ROADMAP.md), and [handoff](docs/HANDOFF.md). No public installation instructions until a signed, runnable release exists. No mandatory cloud or AI. Initial release is read-only against GitHub.

Engineering evidence: [status and CI runs](docs/ENGINEERING_STATUS.md). Implemented development CLI paths include session-only inventory, authored PR discovery, WinGet manifest observation, dependency/network inspection, native credential opt-in, historical snapshots and offline reports. Library-only foundations include retention, ledger, encrypted selected-artifact recovery and exact-head policy observation. No global inventory coverage, automatic deletion, remote mutation or released installer is claimed. CI runs only sanitized synthetic fixtures; live CLI account scans are blocked in CI.

## Maintainer acceptance

Review [merged baseline PR #1](https://github.com/smresponsibilities/repotidy/pull/1) and the current product-completion draft and [full CI](https://github.com/smresponsibilities/repotidy/actions). The exact candidate must pass strict formatting, locked dependencies, lint, tests, feature evidence and an installed CLI journey before native/platform certification. All native and credential targets, browser, security and competitor gates must pass for the same commit. Do not merge on a green Linux-only run, or close roadmap issues solely because their modules have tests. No secrets or live account access needed for CI. Code-signing credentials, license choice and public package publication are separate release decisions, not needed now. See [acceptance](docs/ACCEPTANCE_CRITERIA.md).

`repotidy pull-checks OWNER/REPO BASE_ID PR --token-stdin --json` requests exact-head required-check evidence for an authored PR, bound to a stable base repository ID. It always reports partial authority; review threads and merge authorization remain unknown/false. Candidate validation pending.

Local candidate commands: `knowledge list --db PATH --json` (bounded upstream metadata), `knowledge show --db PATH HOST ID NAME REVISION --json` (explicit inert recipe text), and `discover ROOT DEPTH LIMIT --json` (opt-in marker scan, no Git execution). Use a private, explicitly selected database and root. Results are historical or partial, never permission to delete. SQLite may need WAL shared-memory sidecars. Candidate native validation pending.

`release demo --json` runs a synthetic two-product, two-release workflow. `release status --stdin --json` evaluates versioned, manually supplied JSON, not authenticated provider evidence; no publication, install or submission authorization is inferred. See the input fields in `crates/core/src/obligations.rs` (`ManualInput`).

Explicit single-recipe exchange: `knowledge export --db PATH HOST ID NAME REVISION --json` includes the selected recipe body; protect the output as private. `knowledge import --db PATH --stdin` targets an existing ledger with the upstream already registered, and refuses conflicting immutable revisions. This is not complete ledger portability. `backup verify-ledger PATH BYTES SHA256 --json` verifies a standalone v2 ledger against a separately trusted digest; never restores files or authenticates a full backup.

`release inspect OWNER/REPO REPO_ID RELEASE_ID --token-stdin --json` observes exact GitHub release metadata and rechecks asset inventory. Provider digest declarations are not byte verification, package publication or installation proof. CI blocks live credentials.

`attention LIMIT --token-stdin --json` provides a bounded authored PR action queue (1–20 detail records), combines exact-head reviews/checks with required policy evidence, and retains per-row failures. Resolved threads and stacks remain unknown; no merge authority is inferred.

`groups --db PATH --actor ID --selection ID --json` summarizes owner labels in a selected historical snapshot; it does not transfer repositories. Experimental `mcp --db PATH --actor ID --selection ID` serves the same summary through legacy MCP 2025-11-25 stdio with a fixed read-only tool. No arbitrary client paths, remote access or mutation; session limits apply. Modern MCP revisions and real-client interoperability are not yet certified.

`pull-threads OWNER/REPO BASE_ID PR --token-stdin --json` uses a fixed read-only GraphQL query (POST transport, no mutation operation), independently bounded thread pagination and REST identity/head revalidation. GraphQL partial errors and cursor anomalies retain incomplete coverage. Thread counts do not identify who must respond or authorize merging.

Offline local observations: `local status --stdin --json` parses caller-supplied NUL-terminated Git porcelain v2, and `local worktrees --stdin --json` parses worktree porcelain. Never infers clean/complete inventory authority from imported bytes. `backup rehearse-bundle GIT CAPTURE SCRATCH --trusted --json` reuses persisted bundle rehearsal, only for a caller-trusted executable and capture in private scratch, with 1 GiB and 120-second bounds. Does not restore to live repositories or authenticate the original capture.

`winget-content PACKAGE VERSION --token-stdin --json` checks actual pinned manifest blob bytes against legacy Git object IDs; it does not validate YAML schema or installers. `scoop-manifest BUCKET PACKAGE --token-stdin --json` reads pinned main/extras/versions bucket JSON, reports declared per-architecture SHA-256 metadata and presence of checkver/autoupdate. No scripts, downloads, registry publication, or install proof. Array/multi-file and non-SHA-256 installer metadata remain unknown.

`crate-index PACKAGE VERSION --json` reads one public crates.io sparse index file and reports the exact version, yank state and declared archive SHA-256. `brew-info formula|cask PACKAGE --json` observes official Homebrew core/cask JSON, including stable version, revision/rebuild and bottle checksums where present. No credentials, installer execution or verified artifact bytes. Platform-specific cask variations and private taps remain unsupported. CI blocks live public queries.

`release record --db PATH --actor ID --selection ID --stdin --json` persists a validated manual release observation in a separate local SQLite database. `release queue --db PATH --actor ID --selection ID --json` reads the latest observation per exact product/channel/package/architecture/version and reevaluates freshness at current time. Repeated identical observations are idempotent; conflicting same-time observations are refused. Historical manual input is never live evidence or submission authority. Private storage and explicit scope selection are required.

`preferences record --db PATH --actor ID --selection ID --stdin --json` stores explicit versioned scope-bound repository aliases, virtual groups and exclusions in a separate local database. `inventory-view --db SNAPSHOT --preferences PREFS --actor ID --selection ID --json` renders a historical view without changing the snapshot. Labels bind to stable repository IDs across renames; excluded records remain visible in a separate section and missing identities remain unknown. No transfer or retention authority.
