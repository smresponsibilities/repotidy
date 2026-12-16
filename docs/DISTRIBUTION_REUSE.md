# Distribution reuse — existing owner research

Audit date: 2026-12-11 IST. This is evidence from repository reads, not newly qualified submissions. No external PR, package release or directory submission authorized by this audit.

## Research sources inspected

- [Agent DIYPets channel inventory](https://github.com/smresponsibilities/Agent/blob/main/projects/diypets/distribution/channels.json): 538 channel records, including 370 LEAD, 152 HOLD, 5 GATED, 4 OWNER_REPO_EXISTS, 4 LISTED_REPORTED, 2 PUBLISHED_REPORTED and 1 OWNER_CHANNEL. These are historical states; not unique publishers across projects.
- [Agent Clickless competitor queue](https://github.com/smresponsibilities/Agent/blob/main/projects/clickless/competitor-distribution-queue.md) and [Clickless distribution tracker](https://github.com/smresponsibilities/clickless/blob/main/docs/distribution-tracker.md): prior directory PRs, OS/package gates and peer evidence.
- [Agent OmniScrobbler inventory](https://github.com/smresponsibilities/Agent/blob/main/projects/omniscrobbler/distribution/channels.json): 11 structured records, 5 discovered and 6 blocked. Browser stores and integration directories are product-specific, not automatic RepoTidy prospects.
- [Five-project follow-up](https://github.com/smresponsibilities/Agent/blob/main/projects/campaigns/20261210-five-project-directory-follow-up.md): historical 25 submissions, 5 published, 20 pending; RepoTidy 0 submitted and 1 blocked route. [RepoTidy eligibility checkpoint](https://github.com/smresponsibilities/Agent/blob/main/projects/repotidy/runs/20261210T2123Z-dot-directory-reconciliation.jsonl) documents no public release or confirmed license.
- [Clickless package candidate generator and gates](https://github.com/smresponsibilities/clickless/blob/main/docs/distribution-candidates.md), [read-only planner](https://github.com/smresponsibilities/clickless/blob/main/scripts/plan_distribution_update.py), [DIYPets package CI](https://github.com/smresponsibilities/diypets/blob/main/.github/workflows/packages.yml).

## Existing owner package infrastructure (tree/API read)

| Destination | Stable repository ID | Current existing definition paths |
|---|---:|---|
| smresponsibilities/scoop-bucket | 1469087259 | bucket/clickless.json, bucket/diypets.json |
| smresponsibilities/homebrew-tap | 1469087084 | Casks/clickless.rb, Formula/clickless-linux.rb, Formula/diypets.rb |
| smresponsibilities/diypets-bucket | 1480709837 | bucket/diypets.json |
| smresponsibilities/homebrew-diypets | 1480709869 | diypets.rb |

All four default branches are main. Prefer existing shared bucket/tap after owner selection; no destructive consolidation or duplicate repo creation. Exact public release API read: Clickless v0.1.3 (6 assets), DIYPets v0.4.3 (7 assets), RepoTidy and OmniScrobbler no public releases returned. Draft DIYPets tags excluded. No asset-byte or native-install claim.

## RepoTidy product gates

Reuse Clickless's existing architecture: select exact stable release, verify SHA256SUMS and provider digest/bytes, reject prerelease/draft and unsafe archive paths, reproduce candidate output, pin destination base and detect overlapping PRs, independently install/launch/upgrade/remove before owner-approved external proposal. RepoTidy's new package-target command is a read-only existing-definition probe, not a complete replacement for that planner.

| Channel | Next gate |
|---|---|
| GitHub Releases | License/owner approval, exact-head native build and provenance |
| crates.io/docs.rs | Publishable crate metadata and license, verified dependency order, explicit publication |
| WinGet | Real Windows package, exact installer checksum, schema validation, isolated install/upgrade/remove |
| Scoop | Existing shared bucket, native validation and current destination state |
| Homebrew | Existing shared tap, platform-specific artifact layout/checksum, native macOS/Linux validation |
| AUR/Nix/Chocolatey/Flathub/Snap | Research only; independent native packaging constraints |
| Awesome Rust/CLI catalogs, OSS directories | Reuse existing Agent and Clickless candidate history; confirm license, real released artifact, rules and duplicates first |
| MCP catalogs | Hold until actual protocol/client interoperability and published installable MCP surface |

No directory research count is equivalent to actionable channels, published listings, or backlinks. Recheck release and license gates before any new RepoTidy submission. Never mass resubmit or infer store approval from a merged PR.

Package-target now rechecks each listed open PR's stable provider ID, head/base SHA and refs as well as the repository and target branch. A same-number head update is explicitly evidence drift. This still does not establish an atomic observation or search closed PRs.

The Scoop reconstruction preview supports the common single-x64 definition shape found in the owner shared bucket (Clickless and DIYPets); preserves metadata and exact conventional GitHub release URLs, with matching checkver/autoupdate declarations only. It hashes the actual local asset and checks the exact supplied original definition. It does not prove artifact provenance or ZIP layout, nor replace the existing native validation/planner. Candidate remains inert JSON for manual review.

Homebrew preview now supports the existing Clickless single-asset cask and Linux formula shape, with explicit manual review of stale test literals. The DIYPets nested on_macos/on_linux multi-asset formula is held until per-platform artifact binding is implemented. No changes made to the shared tap.

WinGet preview reuses [DIYPets packaging/winget](https://github.com/smresponsibilities/diypets/tree/main/packaging/winget) and [Clickless prepare_winget.py](https://github.com/smresponsibilities/clickless/blob/main/scripts/prepare_winget.py). It emits only inert candidate text for the pinned 1.6.0 portable ZIP shape; official [manifest documentation](https://learn.microsoft.com/windows/package-manager/package/manifest), [native validation](https://learn.microsoft.com/windows/package-manager/winget/validate) and [submission validation](https://learn.microsoft.com/windows/package-manager/package/winget-validation) remain separate requirements. Current schema acceptance, PE/ZIP validation, release source provenance, exact target and native install are not claimed.

The release verify-asset command now independently compares local asset and checksum-list bytes to authenticated provider metadata before and after verification. This closes part of the evidence gap common to Clickless's exact release workflow, while keeping provenance signatures, archive layout, and native installation separate. It does not automatically feed the manual candidate generators or publish.

Combined package-verify-preview now binds each of the three existing manual candidate generators to fresh same-session release verification, exact stable release tag and actual local digest. No imported report can authorize a candidate. Native install and destination checks remain independent.

Existing Scoop/Homebrew update plans now require fresh exact original-definition hash reconciliation against a selected live destination and repeat base/file/overlap observations. A known overlap blocks candidate review pending existing PR review. First additions, full historical duplicate search, WinGet target plans, native validation and actual submission remain separate.

Repeated destination plan probes now compare the digest of complete bounded open-PR binding snapshots, not just the number of open/overlapping PRs. Channel/destination path mismatches are refused before provider observation. No complete historical duplicate claim.

For first additions, package-presence distinguishes an absent exact path at a pinned base from case/type collisions and incomplete trees. This is destination reconnaissance only; historical submissions and alternate package names are still separate gates.

Package-history now provides a bounded recent closed/open PR path/rename reconnaissance route, distinct from existing open-only destination checks. Reports partial evidence without inferring merged/rejected state or absence; historical first-add decision integration remains pending.

First-add reconnaissance now joins pinned path and recent historical PR evidence, with a second pinned presence check. Ancestor path collisions are handled. All outcomes require review; no candidate is emitted and no duplicate absence or submission authority is asserted.

Scoop first-add candidate generation now reuses release verification and destination first-add review. Candidate is withheld when known conflicts or incomplete history are observed; no release, license, archive or native install certification beyond the explicitly reported asset evidence.

Homebrew first-add app-bundle cask preview shares Scoop's first-add gating and rejects unsafe Ruby literals. No generated formula or multi-platform artifact, native install or submission claim.

WinGet destination reconnaissance uses the official repository's stable ID and nonrecursive pinned tree descent to avoid the oversized recursive listing, following [GitHub Git trees documentation](https://docs.github.com/en/rest/git/trees). Exact version path presence is separate from publication, overlapping PR search and native validation; no submission authority.

WinGet package-plan now combines same-session authenticated release evidence and repeated pinned official destination presence. Existing versions or path collisions suppress the generated file bundle. The candidate remains manual-review-only; open/closed PR reconnaissance, ordering, schema and native install remain independent.

WinGet plan adds bounded package-name search, verifies matching changed/renamed version paths against repeated exact PR detail, and withholds candidate for known overlap or incomplete search/file lists. Search indexing and alternate titles mean no full-history absence claim.

## Multi-platform Homebrew reconstruction preview

Added `package-preview brew-multi --stdin --json` for explicit nested OS/architecture blocks matching the shared DIYPets tap pattern. Input JSON binds schema_version, product stable ID, repository, Formula identity, new version, exact existing definition and SHA-256, plus 2–4 platform entries (target, asset_name, absolute path, artifact bytes/SHA-256). Supports macOS arm64/x64 and Linux arm64/x64 when each uses its own six-line OS/arch block. Every URL/hash must match a supplied block; each local artifact is verified separately, with distinct target, asset, path and digest. Only version, exact per-platform URL and checksum lines are replaced. Same-version checksum changes and downgrades emit no candidate. Other version references counted, no Ruby evaluation or archive/native install claim. Official nested block guidance: https://docs.brew.sh/Formula-Cookbook . Existing owner formula inspected at smresponsibilities/homebrew-tap Formula/diypets.rb. This is offline preview only; fresh same-release multi-asset provider binding and destination checks remain open. Mandatory Rust regression and installed malformed-input guard authored. Corrected exact checkpoint-test rustfmt diff from run 48776753596 (failed before compilation). Prior 436f792 certification remains valid; latest code requires new CI. No dependency, package publication, or external PR.

## Authenticated multi-platform release binding (candidate)

`package-verify-multi RELEASE_ID SUMS CONFIG --token-stdin --json` consumes an explicit absolute private JSON configuration {schema_version:1, asset_ids:{TARGET:ID}, preview:BREW_MULTI_INPUT}. It reuses the multi-platform generator and existing authenticated release asset verifier for every platform, including provider digest, exact SHA256SUMS asset bytes and selected stable release. Unique nonzero per-target asset IDs required. Full release observations bracket verification and each asset/checksum identity is bound to the same baseline release; local artifact hashes/preview rechecked after provider observations. No candidate returned on detected release drift. No automatic submission, signatures, archive platform validation or destination overlap reconciliation. New mandatory cross-release/checksum mismatch regression and installed credential/invalid-input guard authored; not yet compiled locally (Rust unavailable). Corrected exact two rustfmt changes from 48777270671; no gate weakened. Last full certification 436f792, 18/18 jobs and 208 Rust tests. No issue closure or external publication.

## Consolidated distribution and native recovery candidate

- Fixed a cross-release verification defect discovered by inspecting the actual release_report shape: it omitted repository_path, while multi_release_binding required it. The read-only report now carries that exact selected path alongside stable repository ID. The latest previous candidate 99cd0c2 passed strict formatter, Clippy, Rust tests and feature coverage at inspection (48778675307); installed/native certification not yet verified.
- `package-plan-multi RELEASE_ID SUMS CONFIG --token-stdin --json`: config schema_version:1, destination:{repository:RepoId,path,branch,file}, release_plan:{schema_version:1,asset_ids,preview}. Requires existing Formula/*.rb target, authenticates all release assets, checks exact original formula digest and repeated pinned destination/open-PR bindings. Destination drift rejects; known overlap suppresses candidate. Shared reconciliation also checks both observations for single-asset plans. No closed-PR absence, actual native install, signature, or external PR authority.
- `backup capture-native SNAPSHOT DEST SCRATCH GIT --stdin --trusted --json`: stdin schema_version:1, artifacts:[{component,path}] for selected pre-staged regular files. Explicit unique nonzero snapshot hex and absolute paths, trusted private quiescent directories, distinct components and canonical file paths. Native keys stored and recovered through separate OS namespace; manifest-last encryption then independent semantic rehearsal via existing ledger/Git/archive adapters. Reports missing components and explicit unverified release/forge coverage, never complete backup or retention approval. Failure may leave ciphertext/orphan keys; no destructive cleanup or blind retry. Native store writes blocked in CI; core fixture uses injected in-memory key callbacks, not production keychain. No portable key-package creation command, automated acquisition, ACL certification, or real forge restore. Native key writes serialized by caller.
- Two new mandatory core regressions and two installed blocked-live/native-store guard cases. New runtime pending exact-head CI; local Rust unavailable. No dependencies added; no issue closure.
