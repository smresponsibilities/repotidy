# V1 release and distribution gate

The release-bundle workflow builds native archives for Windows x64 (ZIP), Linux x64 and Intel/ARM macOS (tar.gz), binds them to the exact version/commit, verifies inner executable and outer archive hashes, checks the full four-target matrix and generates SHA256SUMS and a machine-readable manifest. PR rehearsal has read-only permissions; signed attestations run only on a manually dispatched version tag matching the current fully certified main commit. No workflow publishes a release or submits packages. A signed provenance attestation is not OS code signing or notarization.

## Owner release steps

1. Complete D1/D2/D3 using OWNER_DOGFOOD.md and record only redacted results. Select project license explicitly; the public repository has no selected license. Do not treat dependency licenses as the project license.
2. Verify exact final PR full CI plus release-bundle rehearsal. Merge only after approval. Confirm full main push CI passes at exact merge SHA.
3. Create matching version tag (current workspace 0.1.0, so v0.1.0) only after approval. Manually dispatch **Release bundle rehearsal and provenance** against that tag. The tag must equal certified main. Check every job, including provenance, and download verified-release-bundle plus verification receipts.
4. Verify SHA256SUMS independently and run gh attestation verify on each exact release asset with repository and source commit binding. Never publish CI fixture MSI/PKG/DEB archives as release installers. Publish only verified portable assets after approval; then re-download the public assets and compare their hashes.
5. WinGet: prepare portable ZIP manifest, validate with native winget, confirm package identity/overlap and request upstream review. Scoop: use existing shared bucket and exact Windows archive digest. Homebrew: use shared tap formula with the three Unix assets and their respective digests; independently validate native install/upgrade/removal. No automatic external PRs.
6. crates.io: workspace deliberately has publish=false; no project license chosen, and core is a path-only dependency. After explicit license choice, add SPDX license and descriptions/repository metadata, set registry eligibility, give CLI dependency a registry version plus local path, verify package contents, name availability and owner access. Update the existing upgrade fixture when adding the dependency version. Publish core first, verify registry availability, then dry-run and publish CLI. Do not claim crates.io readiness from source-install fixtures. Do not create a license or publish a crate on the owner's behalf without the separate decision.

References: https://docs.github.com/en/actions/how-tos/secure-your-work/use-artifact-attestations/use-artifact-attestations ; https://cli.github.com/manual/gh_attestation_verify ; https://doc.rust-lang.org/cargo/reference/manifest.html .

Status: implementation candidate only; native release bundle and tag attestation not yet executed or certified.

## Offline package candidate generator

After obtaining the verified four-target bundle, run the following with explicitly approved values (the tool does not validate the legal license choice or publisher ownership):

```sh
python ci/distribution_candidates.py generate BUNDLE OUTPUT --license APPROVED_SINGLE_SPDX_ID --publisher APPROVED_PUBLISHER --winget-id APPROVED.PACKAGE_ID
```

It rehashes all archives, checks their inner binaries and exact manifest/checksum bindings, and creates a Scoop JSON, three WinGet v1.9.0 YAML files, a three-target Homebrew formula, and a review JSON. No network or submissions. The predictable release URLs are proposals, not verified live assets; independently re-download from the published release, verify attestations, recheck destination duplicates/ownership and run native validation before submitting. Synthetic tests use a fixture license and publisher, not a decision for RepoTidy.

References: https://github.com/ScoopInstaller/Scoop/wiki/App-Manifests ; https://docs.brew.sh/Formula-Cookbook ; https://github.com/microsoft/winget-pkgs/blob/master/doc/manifest/schema/1.9.0/installer.md .

## CI-only package validation

The release rehearsal now runs each exact assembled archive natively, with isolated offline smoke and actual loopback Scoop/WinGet portable installation and Homebrew formula installation on supported hosted targets. Fixture publisher/license/ID and loopback URL substitutions are explicit; not public package approvals. A separate isolated Cargo workspace rehearses both source archive packages with temporary metadata and versioned core binding; no cargo publish or actual license change. A tag provenance job requires both native package and Cargo rehearsal jobs to pass. All new runtime results pending until verified CI; no fabricated install or signing claim. Official contracts: https://learn.microsoft.com/windows/package-manager/winget/validate ; https://doc.rust-lang.org/cargo/commands/cargo-package.html ; https://cli.github.com/manual/gh_attestation_verify .

WinGet validation distinguishes three outcomes: exit 0 (clean), `0x8A150028`
(`APPINSTALLER_CLI_ERROR_MANIFEST_VALIDATION_WARNING`, validation succeeded with
warnings) and `0x8A150029` (`..._VALIDATION_FAILURE`). The rehearsal accepts only
0 and the warning code, requires the "Manifest validation succeeded" text and
records whether the result was clean or warning-bearing; every other exit fails,
and the install/launch/uninstall assertions are unchanged. A hosted Intel macOS
runner without a *working* Homebrew — a PATH entry is not proof, since a stale
shim has been observed failing on invocation — validates the generated formula
syntax and its URL/digest binding but performs no formula installation, which is
exercised on ARM macOS and Linux. Return codes: https://github.com/microsoft/winget-cli/blob/master/doc/windows/package-manager/winget/returnCodes.md .

## Owner-triggered draft creation

After D1/D2/D3, project license selection, merge and exact main certification, the owner can dispatch the tag-bound workflow with create_draft enabled. It requires the license file, exact current main tag, all native/Cargo validation and verified provenance; refuses existing releases; creates only a draft, re-downloads every asset and compares exact bytes. It never publishes or modifies external package registries. Owner reviews draft and clicks Publish. An interrupted draft upload is not automatically retried or overwritten. Dispatch with the default false performs no release write. The input represents explicit owner approval for draft creation, not evidence that owner dogfood was completed.
