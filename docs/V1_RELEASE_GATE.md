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
