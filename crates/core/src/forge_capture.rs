//! Explicit bounded read-only forge metadata and release asset observations.
//! No remote writes, binary downloads, secrets, or claims of full restoration.
use crate::backup::{verify_artifact, ArtifactDigest};
use crate::github::Github;
use crate::inventory::{valid_path, Failure, RepoId};
use reqwest::header::LINK;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::path::Path;

#[derive(Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct ReleaseAsset {
    pub id: u64,
    pub name: String,
    pub size: u64,
    pub digest: Option<String>,
    pub state: String,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct Release {
    pub id: u64,
    pub tag_name: String,
    pub name: Option<String>,
    pub body: Option<String>,
    pub draft: bool,
    pub prerelease: bool,
    pub assets: Vec<ReleaseAsset>,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct Issue {
    pub id: u64,
    pub number: u64,
    pub title: String,
    pub body: Option<String>,
    pub state: String,
    pub pull_request: Option<serde_json::Value>,
}

#[derive(Deserialize)]
struct Identity {
    id: u64,
    full_name: String,
    has_wiki: bool,
}

#[derive(Deserialize)]
struct GuidelineCommit {
    sha: String,
}

#[derive(Deserialize)]
struct GuidelineEntry {
    path: String,
    sha: String,
    #[serde(rename = "type")]
    kind: String,
}

pub fn valid_guideline(commit: &str, document: &str) -> bool {
    commit.len() == 40
        && commit
            .bytes()
            .all(|b| b.is_ascii_digit() || matches!(b, b'a'..=b'f'))
        && matches!(
            document,
            "CONTRIBUTING.md" | ".github/CONTRIBUTING.md" | "docs/CONTRIBUTING.md"
        )
}

impl Github {
    /// Read one explicitly selected guideline at a pinned commit; never run or
    /// expose its prose. A matching hash does not establish rule interpretation.
    pub fn guideline_report(
        &self,
        repo: &RepoId,
        path: &str,
        commit: &str,
        document: &str,
    ) -> Result<serde_json::Value, Failure> {
        if repo.host() != "github.com" || !valid_path(path) || !valid_guideline(commit, document) {
            return Err(Failure::InvalidPath);
        }
        let prefix = format!("repos/{path}");
        let identity = || -> Result<Identity, Failure> {
            let (row, _): (Identity, _) = self.get(self.endpoint(&prefix)?)?;
            if row.id != repo.provider_id() || !row.full_name.eq_ignore_ascii_case(path) {
                return Err(Failure::EvidenceChanged);
            }
            Ok(row)
        };
        let before = identity()?;
        let (pinned, _): (GuidelineCommit, _) =
            self.get(self.endpoint(&format!("{prefix}/commits/{commit}"))?)?;
        if pinned.sha != commit {
            return Err(Failure::EvidenceChanged);
        }
        let mut url = self.endpoint(&format!("{prefix}/contents/{document}"))?;
        url.query_pairs_mut().append_pair("ref", commit);
        let (entry, _): (GuidelineEntry, _) = self.get(url)?;
        if entry.path != document || entry.kind != "file" {
            return Err(Failure::Malformed);
        }
        let bytes = self.verified_manifest_blob(path, &entry.sha)?;
        if identity()?.full_name != before.full_name {
            return Err(Failure::EvidenceChanged);
        }
        let document_sha256: String = ring::digest::digest(&ring::digest::SHA256, &bytes)
            .as_ref()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        Ok(serde_json::json!({
            "schema_version":1,
            "completeness":"partial",
            "upstream":repo,
            "commit_sha":commit,
            "document":document,
            "git_blob_sha":entry.sha,
            "document_sha256":document_sha256,
            "bytes":bytes.len(),
            "blob_identity_verified":true,
            "rule_interpretation_verified":false,
            "submission_authorized":false,
            "remote_mutation":false
        }))
    }
}

#[derive(Deserialize)]
struct PackageRef {
    #[serde(rename = "ref")]
    reference: String,
    object: PackageRefObject,
}

#[derive(Deserialize)]
struct PackageRefObject {
    #[serde(rename = "type")]
    kind: String,
    sha: String,
}

#[derive(Deserialize, Eq, PartialEq)]
struct PackagePull {
    id: u64,
    number: u64,
    state: String,
    head: PackagePullRef,
    base: PackagePullRef,
}

#[derive(Deserialize, Eq, PartialEq)]
struct PackagePullRef {
    sha: String,
    #[serde(rename = "ref")]
    reference: String,
}

fn valid_package_pull_ref(value: &PackagePullRef) -> bool {
    value.sha.len() == 40
        && value.sha.bytes().all(|b| b.is_ascii_hexdigit())
        && !value.reference.is_empty()
        && value.reference.len() <= 1024
        && !value.reference.chars().any(char::is_control)
}

#[derive(Deserialize)]
struct PackageChange {
    filename: String,
    previous_filename: Option<String>,
}

pub fn valid_package_target(branch: &str, file: &str) -> bool {
    let (folder, name) = file.split_once('/').unwrap_or(("", file));
    let suffix = match folder {
        "bucket" => ".json",
        "Formula" | "Casks" | "" => ".rb",
        _ => return false,
    };
    let Some(stem) = name.strip_suffix(suffix) else {
        return false;
    };
    matches!(branch, "main" | "master")
        && !stem.is_empty()
        && stem.len() <= 128
        && stem.as_bytes()[0].is_ascii_alphanumeric()
        && stem
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'@'))
}

impl Github {
    /// Inspect a caller-selected tap or bucket at an exact current base.
    /// Ruby/JSON remains inert; overlapping open PRs are a warning, not authority.
    pub fn package_target_report(
        &self,
        repo: &RepoId,
        path: &str,
        branch: &str,
        file: &str,
    ) -> Result<serde_json::Value, Failure> {
        if repo.host() != "github.com" || !valid_path(path) || !valid_package_target(branch, file) {
            return Err(Failure::InvalidPath);
        }
        let prefix = format!("repos/{path}");
        let identity = || -> Result<Identity, Failure> {
            let (row, _): (Identity, _) = self.get(self.endpoint(&prefix)?)?;
            if row.id != repo.provider_id() || !row.full_name.eq_ignore_ascii_case(path) {
                return Err(Failure::EvidenceChanged);
            }
            Ok(row)
        };
        let base = || -> Result<String, Failure> {
            let (row, _): (PackageRef, _) =
                self.get(self.endpoint(&format!("{prefix}/git/ref/heads/{branch}"))?)?;
            if row.reference != format!("refs/heads/{branch}")
                || row.object.kind != "commit"
                || row.object.sha.len() != 40
                || !row.object.sha.bytes().all(|b| b.is_ascii_hexdigit())
            {
                return Err(Failure::Malformed);
            }
            Ok(row.object.sha)
        };
        let read_pulls = || -> Result<Vec<PackagePull>, Failure> {
            let mut url = self.endpoint(&format!("{prefix}/pulls"))?;
            url.query_pairs_mut()
                .append_pair("state", "open")
                .append_pair("per_page", "100");
            let (mut pulls, headers): (Vec<PackagePull>, _) = self.get(url)?;
            if headers.contains_key(LINK) || pulls.len() > 20 {
                return Err(Failure::PageBudget);
            }
            pulls.sort_by_key(|pull| pull.number);
            let mut ids = BTreeSet::new();
            if pulls
                .iter()
                .any(|pull| {
                    pull.id == 0
                        || !ids.insert(pull.id)
                        || pull.number == 0
                        || pull.state != "open"
                        || !valid_package_pull_ref(&pull.head)
                        || !valid_package_pull_ref(&pull.base)
                })
                || pulls
                    .windows(2)
                    .any(|pair| pair[0].number == pair[1].number)
            {
                return Err(Failure::Malformed);
            }
            Ok(pulls)
        };
        let before = identity()?;
        let commit = base()?;
        let mut url = self.endpoint(&format!("{prefix}/contents/{file}"))?;
        url.query_pairs_mut().append_pair("ref", &commit);
        let (entry, _): (GuidelineEntry, _) = self.get(url)?;
        if entry.path != file || entry.kind != "file" {
            return Err(Failure::Malformed);
        }
        let bytes = self.verified_manifest_blob(path, &entry.sha)?;
        let pulls = read_pulls()?;
        let mut overlapping = Vec::new();
        for pull in &pulls {
            let mut url = self.endpoint(&format!("{prefix}/pulls/{}/files", pull.number))?;
            url.query_pairs_mut().append_pair("per_page", "100");
            let (changes, headers): (Vec<PackageChange>, _) = self.get(url)?;
            if headers.contains_key(LINK) || changes.len() >= 100 {
                return Err(Failure::PageBudget);
            }
            if changes.iter().any(|change| {
                change.filename.eq_ignore_ascii_case(file)
                    || change
                        .previous_filename
                        .as_deref()
                        .is_some_and(|name| name.eq_ignore_ascii_case(file))
            }) {
                overlapping.push(pull.number);
            }
        }
        if pulls != read_pulls()? || commit != base()? || before.full_name != identity()?.full_name
        {
            return Err(Failure::EvidenceChanged);
        }
        let sha256: String = ring::digest::digest(&ring::digest::SHA256, &bytes)
            .as_ref()
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
        Ok(serde_json::json!({
            "schema_version":1,
            "completeness":"partial",
            "repository":repo,
            "path":path,
            "branch":branch,
            "base_commit":commit,
            "file":file,
            "git_blob_sha":entry.sha,
            "file_sha256":sha256,
            "file_bytes":bytes.len(),
            "overlapping_open_pull_numbers":overlapping,
            "open_pull_count_observed":pulls.len(),
            "open_pull_bindings_rechecked":true,
            "observed_at_unix":std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_secs()),
            "duplicate_absence_proven":false,
            "definition_executed":false,
            "publication_verified":false,
            "submission_authorized":false,
            "remote_mutation":false
        }))
    }
}

#[derive(Debug, Serialize)]
pub struct ForgeObservation {
    pub repository_id: u64,
    pub full_name: String,
    pub has_wiki: bool,
    pub releases: Vec<Release>,
    pub issues_and_pulls: Vec<Issue>,
    pub observed_at: u64,
    pub complete_backup: bool,
    pub omitted: Vec<&'static str>,
}

impl ReleaseAsset {
    /// Validate a separately acquired, explicitly selected regular file
    /// against the provider's declared bytes and SHA-256. Missing digest fails.
    pub fn verify_file(&self, path: &Path, budget: u64) -> Result<(), Failure> {
        if self.id == 0 || self.state != "uploaded" || self.size > budget {
            return Err(Failure::Malformed);
        }
        let sha = self
            .digest
            .as_deref()
            .and_then(|s| s.strip_prefix("sha256:"))
            .ok_or(Failure::Malformed)?;
        verify_artifact(
            path,
            &ArtifactDigest {
                bytes: self.size,
                sha256: sha.to_owned(),
            },
            budget,
        )
        .map_err(|_| Failure::Malformed)
    }
}

#[derive(Deserialize, Eq, PartialEq, Serialize)]
struct ReleaseBinding {
    id: u64,
    tag_name: String,
    draft: bool,
    prerelease: bool,
    published_at: Option<String>,
}

impl Github {
    /// Observe a specific release, rechecking repository, release and asset identity.
    /// Provider digest metadata is not proof of downloaded bytes or installation.
    pub fn release_report(
        &self,
        repo: &RepoId,
        path: &str,
        release_id: u64,
    ) -> Result<serde_json::Value, Failure> {
        if repo.host() != "github.com" || !valid_path(path) || release_id == 0 {
            return Err(Failure::InvalidPath);
        }
        let prefix = format!("repos/{path}");
        let release_path = format!("{prefix}/releases/{release_id}");
        let identity = || -> Result<Identity, Failure> {
            let (value, _): (Identity, _) = self.get(self.endpoint(&prefix)?)?;
            if value.id != repo.provider_id() || !value.full_name.eq_ignore_ascii_case(path) {
                return Err(Failure::EvidenceChanged);
            }
            Ok(value)
        };
        let read_release = || -> Result<ReleaseBinding, Failure> {
            let (value, _): (ReleaseBinding, _) = self.get(self.endpoint(&release_path)?)?;
            if value.id != release_id || value.tag_name.is_empty() || value.tag_name.len() > 512 {
                return Err(Failure::Malformed);
            }
            Ok(value)
        };
        let read_assets = || -> Result<Vec<ReleaseAsset>, Failure> {
            let mut url = self.endpoint(&format!("{release_path}/assets"))?;
            url.query_pairs_mut().append_pair("per_page", "100");
            let (mut assets, headers): (Vec<ReleaseAsset>, _) = self.get(url)?;
            if headers.contains_key(LINK) || assets.len() >= 100 {
                return Err(Failure::PageBudget);
            }
            let mut ids = BTreeSet::new();
            for asset in &assets {
                if asset.id == 0 || !ids.insert(asset.id) || asset.name.is_empty() {
                    return Err(Failure::Malformed);
                }
            }
            assets.sort_by_key(|asset| asset.id);
            Ok(assets)
        };
        let before = identity()?;
        let release = read_release()?;
        let assets = read_assets()?;
        if release != read_release()? || assets != read_assets()? {
            return Err(Failure::EvidenceChanged);
        }
        let after = identity()?;
        if before.full_name != after.full_name {
            return Err(Failure::EvidenceChanged);
        }
        Ok(serde_json::json!({
            "schema_version": 1,
            "scope": "github_release_metadata",
            "completeness": "partial",
            "repository": repo,
            "release": release,
            "assets": assets,
            "asset_bytes_verified": false,
            "installation_verified": false,
            "remote_mutation": false
        }))
    }

    /// One bounded page per family, explicit partial failure on truncation.
    /// Revalidate stable repository identity; not an atomic remote snapshot.
    /// Caller explicitly selects the repository and protects returned text.
    pub fn forge_observation(
        &self,
        repo: &RepoId,
        path: &str,
    ) -> Result<ForgeObservation, Failure> {
        if repo.host() != "github.com" || !valid_path(path) {
            return Err(Failure::InvalidPath);
        }
        let prefix = format!("repos/{path}");
        let (before, _): (Identity, _) = self.get(self.endpoint(&prefix)?)?;
        if before.id != repo.provider_id() || !before.full_name.eq_ignore_ascii_case(path) {
            return Err(Failure::EvidenceChanged);
        }
        let mut url = self.endpoint(&format!("{prefix}/releases"))?;
        url.query_pairs_mut().append_pair("per_page", "100");
        let (mut releases, headers): (Vec<Release>, _) = self.get(url)?;
        if headers.contains_key(LINK) || releases.len() >= 100 {
            return Err(Failure::PageBudget);
        }
        let mut seen = BTreeSet::new();
        let mut assets_seen = BTreeSet::new();
        for release in &mut releases {
            if release.id == 0 || !seen.insert(release.id) || release.tag_name.is_empty() {
                return Err(Failure::Malformed);
            }
            let mut url = self.endpoint(&format!("{prefix}/releases/{}/assets", release.id))?;
            url.query_pairs_mut().append_pair("per_page", "100");
            let (assets, headers): (Vec<ReleaseAsset>, _) = self.get(url)?;
            if headers.contains_key(LINK) || assets.len() >= 100 {
                return Err(Failure::PageBudget);
            }
            for asset in &assets {
                if asset.id == 0 || !assets_seen.insert(asset.id) || asset.name.is_empty() {
                    return Err(Failure::Malformed);
                }
            }
            release.assets = assets;
        }
        let mut url = self.endpoint(&format!("{prefix}/issues"))?;
        url.query_pairs_mut()
            .append_pair("state", "all")
            .append_pair("per_page", "100");
        let (issues, headers): (Vec<Issue>, _) = self.get(url)?;
        if headers.contains_key(LINK) || issues.len() >= 100 {
            return Err(Failure::PageBudget);
        }
        seen.clear();
        let mut numbers = BTreeSet::new();
        for issue in &issues {
            if issue.id == 0
                || issue.number == 0
                || !seen.insert(issue.id)
                || !numbers.insert(issue.number)
            {
                return Err(Failure::Malformed);
            }
        }
        let (after, _): (Identity, _) = self.get(self.endpoint(&prefix)?)?;
        if before.id != after.id
            || before.full_name != after.full_name
            || before.has_wiki != after.has_wiki
        {
            return Err(Failure::EvidenceChanged);
        }
        Ok(ForgeObservation {
            repository_id: before.id,
            full_name: before.full_name,
            has_wiki: before.has_wiki,
            releases,
            issues_and_pulls: issues,
            observed_at: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_secs()),
            complete_backup: false,
            omitted: vec![
                "release asset bytes",
                "wiki Git objects",
                "issue comments",
                "PR reviews and threads",
                "permissions and settings",
                "secrets",
                "actions artifacts",
                "original forge identities",
            ],
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backup::hash_artifact;

    #[test]
    fn release_asset_requires_provider_digest_and_exact_bytes() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("asset");
        std::fs::write(&path, b"fixture").unwrap();
        let digest = hash_artifact(&path, 100).unwrap();
        let mut asset = ReleaseAsset {
            id: 1,
            name: "fixture".into(),
            size: digest.bytes,
            digest: Some(format!("sha256:{}", digest.sha256)),
            state: "uploaded".into(),
        };
        assert_eq!(asset.verify_file(&path, 100), Ok(()));
        std::fs::write(&path, b"tampered").unwrap();
        assert!(asset.verify_file(&path, 100).is_err());
        std::fs::write(&path, b"fixture").unwrap();
        asset.digest = None;
        assert!(asset.verify_file(&path, 100).is_err());
    }
}
