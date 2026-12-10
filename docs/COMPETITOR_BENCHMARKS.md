# Reproducible comparison protocol

Status: documentation inspection only; no installations or runtime executions verified. Do not run third-party deletion code with a real account token. Use isolated HOME, empty GH_TOKEN/GITHUB_TOKEN, no credential helpers, pinned commit and verified checksums; deny network except controlled mock endpoint or explicitly authorized disposable account. Record OS, tool version, SHA, license, command, exit, duration, stdout redacted and fixture hash. Inspect source before install; stop if hardcoded API cannot be isolated.

Fixtures: A clean merged fork; B squash merge with unique SHA; C open PR on non-default branch; D closed-unmerged with valuable commits; E shared fork across projects; F recurring package obligation; G missing local evidence; H partial API / 403 / search cap; I interrupted backup; J org-owned active PR; K fork with releases/LFS; L stale upstream rules and duplicate submission. For each tool run read-only or dry-run first; actual destructive test only on authorized fixture, restore and check ref/metadata fidelity. Record supported / unsupported / unknown / not applicable, with evidence and any false positives. Track time and API count but not compare until same environment. Zero unsafe deletion candidates is a mandatory gate, not a weighted average.

## Expanded adversarial matrix

RT-C01–RT-C21 in [deep audit](COMPETITOR_DEEP_DIVE.md) add other-author PR, renamed/missing head, partial GraphQL after first page, >10 associated PRs, post-merge unique commits, same-day backups, LFS/assets, forge identity loss, scan cap, stale head, auth scope, recurring obligation, stale DB, dry-run HTTP trace, revoked permissions, packaging, privacy egress, legacy credential migration and host IDs. Baselines: each direct tool and a composed workflow (gh-dash + fork cleaner + metadata backup + manual ledger). Capture cold/warm 10/100/1000 fixture performance, API count, incomplete-scope correctness, time-to-action and restore fidelity. No measurements yet.

## Issue-derived regression coverage

Map RT-U01–RT-U33 from [usage and user evidence](COMPETITOR_USAGE_AND_USER_EVIDENCE.md) into existing cases, especially author filters never affecting protection, stacked PR dependencies, signed-log parsing, separate push/fetch URLs, auth status vs effective access, stale/missing archive metadata, partial-success exit codes, per-asset provenance and terminal focus. Real reports are not reproduced defects. Compare notification clients and multi-repo status tools as separate workflow baselines.

## Benchmark evidence boundary

The existing native disposable Git bundle/restore tests are a correctness baseline, not independent competitor measurements. Run direct competitors only with pinned inspected sources and no real credentials. No independent execution or superiority claimed by this candidate.

## Consolidated policy and distribution candidate

Added conservative required-check matching of supplied complete exact-head evidence and explicit app identity, missing/ambiguous results remain unknown. Not wired to provider branch policy acquisition; 403 remains unresolved. Windows native CI now validates a synthetic singleton WinGet manifest tied to actual generated MSI SHA-256 using official CLI; placeholder URL, no published package or WinGet install claim. Independent native Git baseline runs 10/100/1000 synthetic refs x3, bundle create/restore vs mirror clone with exact refs and fsck. Not direct competitor product benchmarks. Separate public-repo Linux build provenance workflow pins attestation action and verifies through gh; no release, code-signing certificate or notarization. CI pending. References: https://learn.microsoft.com/windows/package-manager/winget/validate and https://docs.github.com/en/actions/how-tos/secure-your-work/use-artifact-attestations/use-artifact-attestations.

## Executed Git baseline

Run 48569608660 at e74b7f8: Git 2.56.1 Linux, 9/9 exact refs and fsck for bundle restore and independent mirror. Median capture/restore/mirror ms: 11 refs 2.3/5.8/7.1; 101 refs 3.3/9.8/7.9; 1001 refs 15.3/50.3/15.4. All refs point to one synthetic commit; no real-world throughput or direct-product comparison claim. Signed Linux binary provenance verified separately in same run.

## Forge and independent direct competitor candidate

Added explicit bounded GET-only repository metadata/release/asset/issue observations, repository identity revalidation, duplicate and pagination rejection, explicit omissions and provider SHA-256/size verification for separately acquired release assets. No binary download or complete forge restore. API schema refs: https://docs.github.com/en/rest/releases/assets and https://docs.github.com/en/rest/releases/releases. Added separate CI-only direct competitor backup function runtime fixture: exact source commit 9b7b70e9 and blob be968525, compile only inspected Go backup function with synthetic scan.Repo stub, no competitor CLI, auth or remote mutation, isolate HOME and disable Go dependency network. Exercises same-day failed capture on disposable repo and observes whether prior bundle survives; results pending, no claim of full competitor runtime coverage.

Pinned direct competitor fixture 48573128747 succeeded: exact upstream backup function at 9b7b70e9, synthetic scan type, disposable repo, second same-day call with missing mirror returned error and removed earlier valid bundle (prior_bundle_exists_after_failed_same_day_retry=false). Not a whole-CLI result. RepoTidy no-clobber E2E guards this case.
