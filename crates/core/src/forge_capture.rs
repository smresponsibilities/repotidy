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

#[derive(Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct Release {
    pub id: u64,
    pub tag_name: String,
    pub name: Option<String>,
    pub body: Option<String>,
    pub draft: bool,
    pub prerelease: bool,
    pub assets: Vec<ReleaseAsset>,
}

#[derive(Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct Issue {
    pub id: u64,
    pub number: u64,
    pub title: String,
    pub body: Option<String>,
    pub state: String,
    pub pull_request: Option<serde_json::Value>,
}

type ForgeFamilies = (Vec<Release>, Vec<Issue>, Vec<Discussion>);
pub(crate) const FORGE_ROW_LIMIT: usize = 1000;
const FORGE_BYTES: usize = 15 * 1024 * 1024;

#[derive(Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Discussion {
    pub issue_number: u64,
    pub comments: Vec<serde_json::Value>,
    pub reviews: Vec<serde_json::Value>,
    pub review_comments: Vec<serde_json::Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thread_snapshot: Option<ThreadSnapshot>,
}

#[derive(Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ThreadSnapshot {
    pub pull_id: u64,
    pub number: u64,
    pub head_sha: String,
    pub state: String,
    pub draft: bool,
    pub threads: Vec<ThreadState>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<PullDetails>,
}

#[derive(Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct PullDetails {
    pub base_repo_id: u64,
    pub base_sha: String,
    pub base_ref: String,
    pub head_ref: String,
    pub head_repo_id: Option<u64>,
    pub commit_count: u64,
    pub changed_files: u64,
    pub commits: Vec<String>,
    pub files: Vec<PullFile>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub commit_metadata: Option<Vec<PullCommit>>,
}

#[derive(Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct PullCommit {
    pub sha: String,
    pub commit: CommitMetadata,
    pub parents: Vec<CommitParent>,
}

#[derive(Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct CommitParent {
    pub sha: String,
}

#[derive(Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct CommitMetadata {
    pub message: String,
    pub author: CommitPerson,
    pub committer: CommitPerson,
    pub tree: CommitParent,
}

#[derive(Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct CommitPerson {
    pub name: String,
    pub email: String,
    pub date: String,
}

#[derive(Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct PullFile {
    pub sha: String,
    pub filename: String,
    pub status: String,
    pub additions: u64,
    pub deletions: u64,
    pub changes: u64,
    pub previous_filename: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub patch: Option<String>,
}

pub(crate) fn valid_commit_metadata(detail: &PullDetails) -> bool {
    let Some(rows) = &detail.commit_metadata else {
        return false;
    };
    let sha = |value: &str| {
        value.len() == 40
            && value
                .bytes()
                .all(|b| b.is_ascii_digit() || matches!(b, b'a'..=b'f'))
    };
    let person = |value: &CommitPerson| {
        value.name.len() <= 4096
            && value.email.len() <= 4096
            && !value.date.is_empty()
            && value.date.len() <= 64
            && !value.date.chars().any(char::is_control)
    };
    rows.len() == detail.commits.len()
        && rows.iter().zip(&detail.commits).all(|(row, expected)| {
            let mut parents = BTreeSet::new();
            &row.sha == expected
                && sha(&row.commit.tree.sha)
                && row.commit.message.len() <= 1024 * 1024
                && person(&row.commit.author)
                && person(&row.commit.committer)
                && row.parents.len() <= 128
                && row
                    .parents
                    .iter()
                    .all(|parent| sha(&parent.sha) && parents.insert(&parent.sha))
        })
        && detail.files.iter().all(|file| {
            file.patch
                .as_ref()
                .is_none_or(|patch| patch.len() <= 1024 * 1024)
        })
}

pub(crate) fn valid_pull_details(detail: &PullDetails, repo: u64) -> bool {
    let mut commits = BTreeSet::new();
    let mut files = BTreeSet::new();
    let sha = |value: &str| {
        value.len() == 40
            && value
                .bytes()
                .all(|b| b.is_ascii_digit() || matches!(b, b'a'..=b'f'))
    };
    let label = |value: &str| {
        !value.is_empty() && value.len() <= 4096 && !value.chars().any(char::is_control)
    };
    detail.base_repo_id == repo
        && repo != 0
        && detail.head_repo_id != Some(0)
        && sha(&detail.base_sha)
        && label(&detail.base_ref)
        && label(&detail.head_ref)
        && detail.commit_count <= 250
        && detail.commit_count == detail.commits.len() as u64
        && detail.changed_files <= FORGE_ROW_LIMIT as u64
        && detail.changed_files == detail.files.len() as u64
        && detail
            .commits
            .iter()
            .all(|id| sha(id) && commits.insert(id))
        && detail.files.iter().all(|file| {
            sha(&file.sha)
                && label(&file.filename)
                && files.insert(&file.filename)
                && matches!(
                    file.status.as_str(),
                    "added"
                        | "removed"
                        | "modified"
                        | "renamed"
                        | "copied"
                        | "changed"
                        | "unchanged"
                )
                && file.additions.checked_add(file.deletions) == Some(file.changes)
                && file.previous_filename.as_deref().is_none_or(label)
                && (file.status != "renamed" || file.previous_filename.is_some())
        })
}

#[derive(Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ThreadState {
    pub id: String,
    #[serde(rename = "isResolved")]
    pub resolved: bool,
    #[serde(rename = "isOutdated")]
    pub outdated: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub comment_ids: Option<Vec<u64>>,
}

/// Exact REST/GraphQL membership correspondence, not inferred from reply links.
pub(crate) fn valid_thread_membership(
    snapshot: &ThreadSnapshot,
    comments: &[serde_json::Value],
) -> bool {
    let mut expected = BTreeSet::new();
    for comment in comments {
        let Some(id) = comment["id"].as_u64() else {
            return false;
        };
        if id == 0 || !expected.insert(id) {
            return false;
        }
    }
    for thread in &snapshot.threads {
        let Some(ids) = &thread.comment_ids else {
            return false;
        };
        if ids.len() > FORGE_ROW_LIMIT || !ids.iter().all(|id| expected.remove(id)) {
            return false;
        }
    }
    expected.is_empty()
}

fn graph_id(value: &serde_json::Value) -> Option<u64> {
    value
        .as_u64()
        .or_else(|| value.as_str()?.parse().ok())
        .filter(|id| *id != 0)
}

pub(crate) fn valid_thread_snapshot(row: &ThreadSnapshot, issue: &Issue) -> bool {
    let mut ids = BTreeSet::new();
    row.pull_id != 0
        && row.number == issue.number
        && issue.pull_request.is_some()
        && matches!(
            (issue.state.as_str(), row.state.as_str()),
            ("open", "OPEN") | ("closed", "CLOSED" | "MERGED")
        )
        && row.head_sha.len() == 40
        && row
            .head_sha
            .bytes()
            .all(|b| b.is_ascii_digit() || matches!(b, b'a'..=b'f'))
        && row.threads.len() <= FORGE_ROW_LIMIT
        && row.threads.iter().all(|thread| {
            !thread.id.is_empty()
                && thread.id.len() <= 512
                && !thread.id.chars().any(char::is_control)
                && ids.insert(&thread.id)
        })
}

// Provider response content remains inert JSON in encrypted backup staging.
// The selected parent binding is checked against the canonical GitHub API URL.
pub(crate) fn valid_discussion_rows(
    rows: &[serde_json::Value],
    parent: &str,
    binding: &str,
    seen: &mut BTreeSet<u64>,
) -> bool {
    rows.len() <= FORGE_ROW_LIMIT
        && rows.iter().all(|row| {
            let Some(id) = row.get("id").and_then(serde_json::Value::as_u64) else {
                return false;
            };
            let body = row.get("body");
            id != 0
                && seen.insert(id)
                && row.get(binding).and_then(serde_json::Value::as_str) == Some(parent)
                && body.is_some_and(|body| body.is_null() || body.is_string())
        })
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

#[derive(Deserialize, Eq, PartialEq, Serialize)]
struct PackagePull {
    id: u64,
    number: u64,
    state: String,
    head: PackagePullRef,
    base: PackagePullRef,
}

#[derive(Deserialize, Eq, PartialEq, Serialize)]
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
            if pulls.iter().any(|pull| {
                pull.id == 0
                    || !ids.insert(pull.id)
                    || pull.number == 0
                    || pull.state != "open"
                    || !valid_package_pull_ref(&pull.head)
                    || !valid_package_pull_ref(&pull.base)
            }) || pulls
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
        let bindings = serde_json::to_vec(&pulls).map_err(|_| Failure::Malformed)?;
        let bindings_sha256: String = ring::digest::digest(&ring::digest::SHA256, &bindings)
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
            "open_pull_bindings_sha256":bindings_sha256,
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

#[derive(Deserialize)]
struct PackageTree {
    sha: String,
    truncated: bool,
    tree: Vec<PackageTreeEntry>,
}

#[derive(Deserialize)]
struct PackageTreeEntry {
    path: String,
    mode: String,
    #[serde(rename = "type")]
    kind: String,
    sha: String,
}

#[derive(Deserialize)]
struct PackageCommit {
    sha: String,
    tree: PackageCommitTree,
}

#[derive(Deserialize)]
struct PackageCommitTree {
    sha: String,
}

fn tree_sha_valid(sha: &str) -> bool {
    sha.len() == 40 && sha.bytes().all(|b| b.is_ascii_hexdigit())
}

#[derive(Deserialize, Eq, PartialEq)]
struct WingetSearchPage {
    total_count: u64,
    incomplete_results: bool,
    items: Vec<WingetSearchHit>,
}

#[derive(Deserialize, Eq, PartialEq)]
struct WingetSearchHit {
    number: u64,
    repository_url: String,
    pull_request: serde_json::Value,
}

#[derive(Deserialize, Eq, PartialEq)]
struct WingetPullDetail {
    id: u64,
    number: u64,
    state: String,
    merged: bool,
    head: PackagePullRef,
    base: WingetPullBase,
}

#[derive(Deserialize, Eq, PartialEq)]
struct WingetPullBase {
    #[serde(flatten)]
    reference: PackagePullRef,
    repo: WingetPullRepo,
}

#[derive(Deserialize, Eq, PartialEq)]
struct WingetPullRepo {
    id: u64,
    full_name: String,
}

impl Github {
    /// Search is a discovery hint, not exhaustive history. Verify matching
    /// paths against bounded actual PR file lists and exact PR identities.
    pub fn winget_overlap_report(
        &self,
        package: &str,
        version: &str,
    ) -> Result<serde_json::Value, Failure> {
        const REPO: &str = "microsoft/winget-pkgs";
        let path = crate::winget::package_path(package, version).ok_or(Failure::InvalidPath)?;
        let prefix = format!("{}/", path.to_ascii_lowercase());
        let query = format!("repo:{REPO} is:pr \"{package}\" in:title,body");
        let search = || -> Result<WingetSearchPage, Failure> {
            let mut url = self.endpoint("search/issues")?;
            url.query_pairs_mut()
                .append_pair("q", &query)
                .append_pair("sort", "created")
                .append_pair("order", "desc")
                .append_pair("per_page", "10");
            let (mut page, _): (WingetSearchPage, _) = self.get(url)?;
            let mut seen = BTreeSet::new();
            if page.items.len() > 10
                || page.items.len() as u64 > page.total_count
                || page.items.iter().any(|row| {
                    row.number == 0
                        || !seen.insert(row.number)
                        || row.repository_url
                            != "https://api.github.com/repos/microsoft/winget-pkgs"
                        || !row.pull_request.is_object()
                })
            {
                return Err(Failure::Malformed);
            }
            page.items.sort_by_key(|row| row.number);
            Ok(page)
        };
        let page = search()?;
        let mut incomplete = Vec::new();
        let mut hits = Vec::new();
        for row in &page.items {
            let read = || -> Result<WingetPullDetail, Failure> {
                let (detail, _): (WingetPullDetail, _) =
                    self.get(self.endpoint(&format!("repos/{REPO}/pulls/{}", row.number))?)?;
                if detail.id == 0
                    || detail.number != row.number
                    || !matches!(detail.state.as_str(), "open" | "closed")
                    || (detail.merged && detail.state != "closed")
                    || detail.base.repo.id != 197275551
                    || !detail.base.repo.full_name.eq_ignore_ascii_case(REPO)
                    || !valid_package_pull_ref(&detail.head)
                    || !valid_package_pull_ref(&detail.base.reference)
                {
                    return Err(Failure::EvidenceChanged);
                }
                Ok(detail)
            };
            let before = read()?;
            let mut url = self.endpoint(&format!("repos/{REPO}/pulls/{}/files", row.number))?;
            url.query_pairs_mut().append_pair("per_page", "100");
            let (changes, headers): (Vec<PackageChange>, _) = self.get(url)?;
            if headers.contains_key(LINK) || changes.len() >= 100 {
                incomplete.push(row.number);
            }
            let matches = |name: &str| name.to_ascii_lowercase().starts_with(&prefix);
            let hit = changes.iter().any(|change| {
                matches(&change.filename)
                    || change.previous_filename.as_deref().is_some_and(matches)
            });
            if before != read()? {
                return Err(Failure::EvidenceChanged);
            }
            if hit {
                hits.push(serde_json::json!({
                    "number":row.number,
                    "provider_id":before.id,
                    "state":before.state,
                    "merged":before.merged,
                    "head_sha":before.head.sha,
                    "base_sha":before.base.reference.sha,
                    "base_ref":before.base.reference.reference
                }));
            }
        }
        if page != search()? {
            return Err(Failure::EvidenceChanged);
        }
        Ok(serde_json::json!({
            "schema_version":1,
            "completeness":"partial",
            "package":package,
            "version":version,
            "path":path,
            "search_total":page.total_count,
            "search_incomplete":page.incomplete_results || page.total_count > page.items.len() as u64,
            "incomplete_file_lists":incomplete,
            "matching_pulls":hits,
            "search_bindings_rechecked":true,
            "duplicate_absence_proven":false,
            "submission_authorized":false,
            "remote_mutation":false
        }))
    }
}

impl Github {
    /// WinGet's huge repository cannot safely be recursively enumerated.
    /// Walk only the canonical package/version path through bounded nonrecursive
    /// trees at a pinned commit. A missing exact version path is not publication
    /// or duplicate-submission absence.
    pub fn winget_presence_report(
        &self,
        package: &str,
        version: &str,
    ) -> Result<serde_json::Value, Failure> {
        const PREFIX: &str = "repos/microsoft/winget-pkgs";
        const REPO_ID: u64 = 197275551;
        let path = crate::winget::package_path(package, version).ok_or(Failure::InvalidPath)?;
        let identity = || -> Result<Identity, Failure> {
            let (row, _): (Identity, _) = self.get(self.endpoint(PREFIX)?)?;
            if row.id != REPO_ID || !row.full_name.eq_ignore_ascii_case("microsoft/winget-pkgs") {
                return Err(Failure::EvidenceChanged);
            }
            Ok(row)
        };
        let base = || -> Result<String, Failure> {
            let (row, _): (PackageRef, _) =
                self.get(self.endpoint(&format!("{PREFIX}/git/ref/heads/master"))?)?;
            if row.reference != "refs/heads/master"
                || row.object.kind != "commit"
                || !tree_sha_valid(&row.object.sha)
            {
                return Err(Failure::Malformed);
            }
            Ok(row.object.sha)
        };
        let before = identity()?;
        let commit = base()?;
        let (binding, _): (PackageCommit, _) =
            self.get(self.endpoint(&format!("{PREFIX}/git/commits/{commit}"))?)?;
        if binding.sha != commit || !tree_sha_valid(&binding.tree.sha) {
            return Err(Failure::EvidenceChanged);
        }
        let mut sha = binding.tree.sha.clone();
        let mut checked = Vec::new();
        let mut state = "version_directory_present";
        let mut stopped_at = None;
        let mut walked = String::new();
        for component in path.split('/') {
            let (tree, headers): (PackageTree, _) =
                self.get(self.endpoint(&format!("{PREFIX}/git/trees/{sha}"))?)?;
            if tree.sha != sha {
                return Err(Failure::EvidenceChanged);
            }
            if tree.truncated || headers.contains_key(LINK) || tree.tree.len() > 10_000 {
                return Err(Failure::PageBudget);
            }
            let mut seen = BTreeSet::new();
            let mut matches = Vec::new();
            for entry in &tree.tree {
                if entry.path.is_empty()
                    || entry.path.contains('/')
                    || entry.path.len() > 4096
                    || !tree_sha_valid(&entry.sha)
                    || !seen.insert(&entry.path)
                {
                    return Err(Failure::Malformed);
                }
                if entry.path.eq_ignore_ascii_case(component) {
                    matches.push(entry);
                }
            }
            if !walked.is_empty() {
                walked.push('/');
            }
            walked.push_str(component);
            checked.push(serde_json::json!({
                "component":component,"tree_sha":sha,"entry_count":tree.tree.len()
            }));
            match matches.as_slice() {
                [] => {
                    state = "version_path_absent_at_pinned_base";
                    stopped_at = Some(walked.clone());
                    break;
                }
                [entry]
                    if entry.path == component
                        && entry.kind == "tree"
                        && entry.mode == "040000" =>
                {
                    sha = entry.sha.clone();
                }
                _ => {
                    state = "path_collision_review_required";
                    stopped_at = Some(walked.clone());
                    break;
                }
            }
        }
        if commit != base()? || before.full_name != identity()?.full_name {
            return Err(Failure::EvidenceChanged);
        }
        Ok(serde_json::json!({
            "schema_version":1,
            "completeness":"partial",
            "repository_id":REPO_ID,
            "repository":before.full_name,
            "package":package,
            "version":version,
            "path":path,
            "base_commit":commit,
            "root_tree_sha":binding.tree.sha,
            "checked_trees":checked,
            "state":state,
            "stopped_at":stopped_at,
            "publication_verified":false,
            "duplicate_absence_proven":false,
            "submission_authorized":false,
            "remote_mutation":false
        }))
    }
}

impl Github {
    /// Inspect an exact pinned, complete tree, not a 404 response. A missing
    /// path does not establish package-name or historical submission absence.
    pub fn package_presence_report(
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
                || !tree_sha_valid(&row.object.sha)
            {
                return Err(Failure::Malformed);
            }
            Ok(row.object.sha)
        };
        let before = identity()?;
        let commit = base()?;
        let (binding, _): (PackageCommit, _) =
            self.get(self.endpoint(&format!("{prefix}/git/commits/{commit}"))?)?;
        if binding.sha != commit || !tree_sha_valid(&binding.tree.sha) {
            return Err(Failure::EvidenceChanged);
        }
        let mut url = self.endpoint(&format!("{prefix}/git/trees/{}", binding.tree.sha))?;
        url.query_pairs_mut().append_pair("recursive", "1");
        let (tree, headers): (PackageTree, _) = self.get(url)?;
        if tree.sha != binding.tree.sha {
            return Err(Failure::EvidenceChanged);
        }
        if tree.truncated || headers.contains_key(LINK) || tree.tree.len() > 10_000 {
            return Err(Failure::PageBudget);
        }
        let mut seen = BTreeSet::new();
        let mut matching = Vec::new();
        for entry in &tree.tree {
            if entry.path.is_empty()
                || entry.path.len() > 4096
                || !tree_sha_valid(&entry.sha)
                || !seen.insert(&entry.path)
            {
                return Err(Failure::Malformed);
            }
            let ancestor = file
                .split_once('/')
                .is_some_and(|(parent, _)| entry.path.eq_ignore_ascii_case(parent));
            if entry.path.eq_ignore_ascii_case(file)
                || (ancestor
                    && (entry.kind != "tree"
                        || entry.mode != "040000"
                        || !file.starts_with(&format!("{}/", entry.path))))
            {
                matching.push(entry);
            }
        }
        let state = match matching.as_slice() {
            [] => "path_absent_at_pinned_base",
            [entry] if entry.path == file && entry.kind == "blob" && entry.mode == "100644" => {
                "existing_regular_definition"
            }
            _ => "path_collision_review_required",
        };
        if commit != base()? || before.full_name != identity()?.full_name {
            return Err(Failure::EvidenceChanged);
        }
        Ok(serde_json::json!({
            "schema_version":1,
            "completeness":"partial",
            "repository":repo,
            "path":path,
            "branch":branch,
            "base_commit":commit,
            "tree_sha":binding.tree.sha,
            "file":file,
            "state":state,
            "tree_entries_observed":tree.tree.len(),
            "matching_paths":matching.iter().map(|entry| &entry.path).collect::<Vec<_>>(),
            "package_absence_proven":false,
            "duplicate_absence_proven":false,
            "historical_pull_coverage_complete":false,
            "submission_authorized":false,
            "remote_mutation":false
        }))
    }
}

impl Github {
    /// First-add reconnaissance only; never creates a package or claims
    /// repository-wide duplicate absence. Recheck the destination around
    /// historical observations so a moving base cannot produce a clean review.
    pub fn package_first_add_report(
        &self,
        repo: &RepoId,
        path: &str,
        branch: &str,
        file: &str,
    ) -> Result<serde_json::Value, Failure> {
        let before = self.package_presence_report(repo, path, branch, file)?;
        let history = self.package_history_report(repo, path, branch, file)?;
        let after = self.package_presence_report(repo, path, branch, file)?;
        if before != after {
            return Err(Failure::EvidenceChanged);
        }
        let state = first_add_review_state(&after, &history)?;
        Ok(serde_json::json!({
            "schema_version":1,
            "completeness":"partial",
            "state":state,
            "destination":after,
            "history":history,
            "destination_observations_agree":true,
            "candidate_generated":false,
            "duplicate_absence_proven":false,
            "installation_verified":false,
            "submission_authorized":false,
            "remote_mutation":false
        }))
    }
}

fn first_add_review_state(
    presence: &serde_json::Value,
    history: &serde_json::Value,
) -> Result<&'static str, Failure> {
    let matches = history["matching_pulls"]
        .as_array()
        .ok_or(Failure::Malformed)?;
    let incomplete = history["incomplete_file_lists"]
        .as_array()
        .ok_or(Failure::Malformed)?;
    let more = history["history_page_may_have_more"]
        .as_bool()
        .ok_or(Failure::Malformed)?;
    match presence["state"].as_str() {
        Some("existing_regular_definition") => Ok("existing_definition_review_required"),
        Some("path_collision_review_required") => Ok("path_collision_review_required"),
        Some("path_absent_at_pinned_base") if !matches.is_empty() => {
            Ok("historical_overlap_review_required")
        }
        Some("path_absent_at_pinned_base") if more || !incomplete.is_empty() => {
            Ok("incomplete_history_review_required")
        }
        Some("path_absent_at_pinned_base") => Ok("manual_first_add_review_required"),
        _ => Err(Failure::Malformed),
    }
}

#[cfg(test)]
mod package_first_add_tests {
    use super::*;

    #[test]
    fn first_add_states_preserve_overlap_and_incomplete_evidence() {
        let absent = serde_json::json!({"state":"path_absent_at_pinned_base"});
        let mut history = serde_json::json!({
            "matching_pulls":[],
            "incomplete_file_lists":[],
            "history_page_may_have_more":false
        });
        assert_eq!(
            first_add_review_state(&absent, &history),
            Ok("manual_first_add_review_required")
        );
        history["history_page_may_have_more"] = true.into();
        assert_eq!(
            first_add_review_state(&absent, &history),
            Ok("incomplete_history_review_required")
        );
        history["matching_pulls"] = serde_json::json!([{"number":7}]);
        assert_eq!(
            first_add_review_state(&absent, &history),
            Ok("historical_overlap_review_required")
        );
        let existing = serde_json::json!({"state":"existing_regular_definition"});
        assert_eq!(
            first_add_review_state(&existing, &history),
            Ok("existing_definition_review_required")
        );
    }
}

impl Github {
    /// Bounded recent open/closed PR history, including rename sources.
    /// Missing hits are never proof of duplicate absence.
    pub fn package_history_report(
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
        let read_history = || -> Result<(Vec<PackagePull>, bool), Failure> {
            let mut url = self.endpoint(&format!("{prefix}/pulls"))?;
            url.query_pairs_mut()
                .append_pair("state", "all")
                .append_pair("sort", "created")
                .append_pair("direction", "desc")
                .append_pair("per_page", "20");
            let (mut pulls, headers): (Vec<PackagePull>, _) = self.get(url)?;
            if pulls.len() > 20 {
                return Err(Failure::PageBudget);
            }
            let mut ids = BTreeSet::new();
            let mut numbers = BTreeSet::new();
            if pulls.iter().any(|pull| {
                pull.id == 0
                    || pull.number == 0
                    || !ids.insert(pull.id)
                    || !numbers.insert(pull.number)
                    || !matches!(pull.state.as_str(), "open" | "closed")
                    || !valid_package_pull_ref(&pull.head)
                    || !valid_package_pull_ref(&pull.base)
            }) {
                return Err(Failure::Malformed);
            }
            let more = headers.contains_key(LINK) || pulls.len() == 20;
            pulls.sort_by_key(|pull| pull.number);
            Ok((pulls, more))
        };
        let before = identity()?;
        let (pulls, more) = read_history()?;
        let mut hits = Vec::new();
        let mut incomplete = Vec::new();
        for pull in &pulls {
            let mut url = self.endpoint(&format!("{prefix}/pulls/{}/files", pull.number))?;
            url.query_pairs_mut().append_pair("per_page", "100");
            let (changes, headers): (Vec<PackageChange>, _) = self.get(url)?;
            if headers.contains_key(LINK) || changes.len() >= 100 {
                incomplete.push(pull.number);
            }
            if changes.iter().any(|change| {
                change.filename.eq_ignore_ascii_case(file)
                    || change
                        .previous_filename
                        .as_deref()
                        .is_some_and(|name| name.eq_ignore_ascii_case(file))
            }) {
                hits.push(serde_json::json!({
                    "number":pull.number,
                    "provider_id":pull.id,
                    "state":pull.state,
                    "head_sha":pull.head.sha,
                    "base_sha":pull.base.sha,
                    "base_ref":pull.base.reference,
                    "selected_branch":pull.base.reference == branch
                }));
            }
        }
        let (after, after_more) = read_history()?;
        if pulls != after || more != after_more || before.full_name != identity()?.full_name {
            return Err(Failure::EvidenceChanged);
        }
        Ok(serde_json::json!({
            "schema_version":1,
            "completeness":"partial",
            "repository":repo,
            "path":path,
            "branch":branch,
            "file":file,
            "observed_pull_count":pulls.len(),
            "matching_pulls":hits,
            "history_page_may_have_more":more,
            "incomplete_file_lists":incomplete,
            "history_bindings_rechecked":true,
            "merge_state_verified":false,
            "duplicate_absence_proven":false,
            "submission_authorized":false,
            "remote_mutation":false
        }))
    }
}

#[derive(Deserialize, Eq, PartialEq)]
struct TransferSource {
    id: u64,
    full_name: String,
    fork: bool,
    archived: bool,
    permissions: Option<TransferPermissions>,
}

#[derive(Deserialize, Eq, PartialEq)]
struct TransferPermissions {
    admin: bool,
}

#[derive(Deserialize, Eq, PartialEq)]
struct TransferOwner {
    id: u64,
    login: String,
    #[serde(rename = "type")]
    kind: String,
}

pub fn valid_transfer_target(owner: &str, name: &str) -> bool {
    owner.len() <= 39
        && !owner.starts_with('-')
        && !owner.ends_with('-')
        && owner
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-')
        && valid_path(&format!("{owner}/{name}"))
}

impl Github {
    /// Read-only reconciliation of an externally attempted asynchronous operation.
    /// A missing or inaccessible destination never establishes failure or retry
    /// safety. A visible result is an observation, not proof of who created it.
    pub fn reconcile_repository_operation(
        &self,
        source: &RepoId,
        destination: &str,
        fork: bool,
    ) -> Result<serde_json::Value, Failure> {
        #[derive(Deserialize, Eq, PartialEq)]
        struct Observed {
            id: u64,
            full_name: String,
            fork: bool,
            parent: Option<Parent>,
        }
        #[derive(Deserialize, Eq, PartialEq)]
        struct Parent {
            id: u64,
        }
        if source.host() != "github.com" || !valid_path(destination) {
            return Err(Failure::InvalidPath);
        }
        let observe = || -> Result<Option<Observed>, Failure> {
            match self.get::<Observed>(self.endpoint(&format!("repos/{destination}"))?) {
                Ok((row, _)) if row.id != 0 && valid_path(&row.full_name) => Ok(Some(row)),
                Ok(_) => Err(Failure::Malformed),
                Err(Failure::NotFound | Failure::Forbidden | Failure::Unauthorized) => Ok(None),
                Err(failure) => Err(failure),
            }
        };
        let first = observe()?;
        let second = observe()?;
        if first != second {
            return Err(Failure::EvidenceChanged);
        }
        let state = match first.as_ref() {
            None => "unknown_pending_or_not_visible",
            Some(row) if !row.full_name.eq_ignore_ascii_case(destination) => {
                "canonical_path_mismatch"
            }
            Some(row)
                if fork
                    && row.fork
                    && row.id != source.provider_id()
                    && row
                        .parent
                        .as_ref()
                        .is_some_and(|p| p.id == source.provider_id()) =>
            {
                "expected_fork_identity_observed"
            }
            Some(row) if !fork && row.id == source.provider_id() => {
                "expected_transfer_identity_observed"
            }
            Some(_) => "destination_identity_mismatch",
        };
        Ok(serde_json::json!({
            "schema_version":1,
            "scope":self.scope(),
            "completeness":"partial",
            "operation":if fork {"fork"} else {"transfer"},
            "source":source,
            "destination":destination,
            "destination_repository_id":first.as_ref().map(|row| row.id),
            "state":state,
            "observed_at_unix":std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH).map_err(|_| Failure::Unavailable)?.as_secs(),
            "operation_success_proven":false,
            "retry_authorized":false,
            "remote_mutation":false
        }))
    }

    /// Read-only transfer reconnaissance; a 404 is ambiguous and never proves
    /// the destination is available. Forks are blocked pending dependency tests.
    pub fn transfer_preflight(
        &self,
        repo: &RepoId,
        path: &str,
        owner: &str,
        name: &str,
    ) -> Result<serde_json::Value, Failure> {
        if repo.host() != "github.com" || !valid_path(path) || !valid_transfer_target(owner, name) {
            return Err(Failure::InvalidPath);
        }
        let destination = format!("{owner}/{name}");
        if path.eq_ignore_ascii_case(&destination) {
            return Err(Failure::InvalidPath);
        }
        let source = || -> Result<TransferSource, Failure> {
            let (row, _): (TransferSource, _) =
                self.get(self.endpoint(&format!("repos/{path}"))?)?;
            if row.id != repo.provider_id() || !row.full_name.eq_ignore_ascii_case(path) {
                return Err(Failure::EvidenceChanged);
            }
            Ok(row)
        };
        let target_owner = || -> Result<TransferOwner, Failure> {
            let (row, _): (TransferOwner, _) =
                self.get(self.endpoint(&format!("users/{owner}"))?)?;
            if row.id == 0
                || !row.login.eq_ignore_ascii_case(owner)
                || !matches!(row.kind.as_str(), "User" | "Organization")
            {
                return Err(Failure::EvidenceChanged);
            }
            Ok(row)
        };
        let collision = || -> Result<Option<Identity>, Failure> {
            match self.get::<Identity>(self.endpoint(&format!("repos/{destination}"))?) {
                Ok((row, _)) if row.id != 0 && valid_path(&row.full_name) => Ok(Some(row)),
                Ok(_) => Err(Failure::Malformed),
                Err(Failure::NotFound) => Ok(None),
                Err(e) => Err(e),
            }
        };
        let before = source()?;
        let target = target_owner()?;
        let existing = collision()?;
        let after = collision()?;
        if before != source()?
            || target != target_owner()?
            || existing.as_ref().map(|row| (row.id, &row.full_name))
                != after.as_ref().map(|row| (row.id, &row.full_name))
        {
            return Err(Failure::EvidenceChanged);
        }
        let state = if before.fork {
            "fork_transfer_blocked"
        } else if existing.is_some() {
            "destination_collision_or_redirect"
        } else if before.archived {
            "archived_source_review_required"
        } else if !before.permissions.as_ref().is_some_and(|p| p.admin) {
            "source_admin_permission_unknown_or_missing"
        } else {
            "destination_and_dependency_review_required"
        };
        let destination_observation = match existing.as_ref() {
            None => "not_found_or_not_visible",
            Some(row) if row.id == repo.provider_id() => "source_identity_at_destination",
            Some(row) if row.full_name.eq_ignore_ascii_case(&destination) => "occupied",
            Some(_) => "different_canonical_path",
        };
        Ok(serde_json::json!({
            "schema_version":1,
            "completeness":"partial",
            "source":repo,
            "source_path":path,
            "source_is_fork":before.fork,
            "source_archived":before.archived,
            "source_admin_observed":before.permissions.map(|p| p.admin),
            "destination_path":destination,
            "destination_owner_id":target.id,
            "destination_owner_type":target.kind,
            "destination_observation":destination_observation,
            "collision_repository_id":existing.as_ref().map(|row| row.id),
            "collision_repository_path":existing.as_ref().map(|row| &row.full_name),
            "state":state,
            "destination_available_proven":false,
            "destination_permission_verified":false,
            "dependency_coverage_complete":false,
            "transfer_authorized":false,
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
    pub discussions: Vec<Discussion>,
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

pub fn valid_release_asset_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 128
        && name.as_bytes()[0].is_ascii_alphanumeric()
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
        && !name.contains("..")
        && !name.ends_with('.')
        && !name.eq_ignore_ascii_case("SHA256SUMS.txt")
}

fn verified_sums(sums: &ReleaseAsset, path: &Path, asset: &ReleaseAsset) -> Result<(), Failure> {
    use std::io::Read;
    const LIMIT: u64 = 256 * 1024;
    let meta = std::fs::symlink_metadata(path).map_err(|_| Failure::Malformed)?;
    if !meta.is_file() || meta.file_type().is_symlink() || meta.len() > LIMIT {
        return Err(Failure::Malformed);
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if meta.file_attributes() & 0x400 != 0 {
            return Err(Failure::Malformed);
        }
    }
    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .map_err(|_| Failure::Malformed)?
        .take(LIMIT + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| Failure::Malformed)?;
    if bytes.len() as u64 != sums.size || sums.size > LIMIT {
        return Err(Failure::EvidenceChanged);
    }
    let digest: String = ring::digest::digest(&ring::digest::SHA256, &bytes)
        .as_ref()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    if sums.digest.as_deref() != Some(format!("sha256:{digest}").as_str()) {
        return Err(Failure::EvidenceChanged);
    }
    let text = std::str::from_utf8(&bytes).map_err(|_| Failure::Malformed)?;
    let mut names = BTreeSet::new();
    let mut matched = false;
    for line in text.lines() {
        let mut fields = line.split_whitespace();
        let hash = fields.next().ok_or(Failure::Malformed)?;
        let name = fields.next().ok_or(Failure::Malformed)?;
        let name = name.strip_prefix('*').unwrap_or(name);
        if fields.next().is_some()
            || hash.len() != 64
            || !hash.bytes().all(|b| b.is_ascii_hexdigit())
            || !valid_release_asset_name(name)
            || !names.insert(name.to_ascii_lowercase())
        {
            return Err(Failure::Malformed);
        }
        if name == asset.name {
            let expected = asset
                .digest
                .as_deref()
                .and_then(|value| value.strip_prefix("sha256:"))
                .ok_or(Failure::Malformed)?;
            if !expected.eq_ignore_ascii_case(hash) {
                return Err(Failure::EvidenceChanged);
            }
            matched = true;
        }
    }
    if !matched {
        return Err(Failure::EvidenceChanged);
    }
    Ok(())
}

impl Github {
    /// Compare separately acquired local files with repeated authenticated
    /// release metadata and the exact checksum-list bytes. Caller owns private
    /// quiescent staging; this does not verify signatures or archive contents.
    pub fn release_asset_report(
        &self,
        repo: &RepoId,
        path: &str,
        release_id: u64,
        asset_id: u64,
        asset_name: &str,
        files: (&Path, &Path),
    ) -> Result<serde_json::Value, Failure> {
        let (artifact, sums) = files;
        if asset_id == 0
            || !valid_release_asset_name(asset_name)
            || !artifact.is_absolute()
            || !sums.is_absolute()
            || artifact == sums
        {
            return Err(Failure::InvalidPath);
        }
        let before = self.release_report(repo, path, release_id)?;
        let release: ReleaseBinding =
            serde_json::from_value(before["release"].clone()).map_err(|_| Failure::Malformed)?;
        if release.draft
            || release.prerelease
            || release.published_at.as_deref().is_none_or(str::is_empty)
        {
            return Err(Failure::Malformed);
        }
        let assets: Vec<ReleaseAsset> =
            serde_json::from_value(before["assets"].clone()).map_err(|_| Failure::Malformed)?;
        let mut names = BTreeSet::new();
        if assets
            .iter()
            .any(|row| !names.insert(row.name.to_ascii_lowercase()))
        {
            return Err(Failure::Malformed);
        }
        let asset = assets
            .iter()
            .find(|row| row.id == asset_id && row.name == asset_name)
            .ok_or(Failure::EvidenceChanged)?;
        let checksums = assets
            .iter()
            .find(|row| row.name == "SHA256SUMS.txt" && row.state == "uploaded")
            .ok_or(Failure::EvidenceChanged)?;
        if asset.size == 0 {
            return Err(Failure::Malformed);
        }
        asset.verify_file(artifact, 1024 * 1024 * 1024)?;
        verified_sums(checksums, sums, asset)?;
        let after = self.release_report(repo, path, release_id)?;
        if !same_release_observation(&before, &after) {
            return Err(Failure::EvidenceChanged);
        }
        Ok(serde_json::json!({
            "schema_version":1,
            "completeness":"partial",
            "repository":repo,
            "repository_path":path,
            "release":release,
            "asset":asset,
            "checksums_asset_id":checksums.id,
            "checksums_digest":checksums.digest,
            "asset_bytes_verified":true,
            "checksum_list_verified":true,
            "release_metadata_rechecked":true,
            "observed_at_unix":std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_secs()),
            "archive_layout_verified":false,
            "signature_verified":false,
            "installation_verified":false,
            "submission_authorized":false,
            "remote_mutation":false
        }))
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
            if value.id != release_id
                || value.tag_name.is_empty()
                || value.tag_name.len() > 512
                || value.tag_name.chars().any(char::is_control)
            {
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
                if asset.id == 0
                    || !ids.insert(asset.id)
                    || asset.name.is_empty()
                    || asset.name.len() > 1024
                    || asset.name.chars().any(char::is_control)
                {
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
        let observed_at = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(|_| Failure::Unavailable)?
            .as_secs();
        if observed_at == 0 {
            return Err(Failure::Unavailable);
        }
        Ok(serde_json::json!({
            "schema_version": 1,
            "scope": "github_release_metadata",
            "account_scope": self.scope(),
            "observed_at_unix": observed_at,
            "source": "github_authenticated_release_metadata",
            "completeness": "partial",
            "repository": repo,
            "repository_path": path,
            "release": release,
            "assets": assets,
            "asset_bytes_verified": false,
            "installation_verified": false,
            "remote_mutation": false
        }))
    }

    /// Acquire one explicitly selected release into a fresh private staging
    /// directory. Every asset requires an exact provider size and SHA-256.
    /// Caller owns the staging directory and is responsible for cleanup.
    pub(crate) fn acquire_release_set(
        &self,
        repo: &RepoId,
        path: &str,
        release_id: u64,
        root: &Path,
    ) -> Result<(), Failure> {
        use std::io::Write;
        let before = self.release_report(repo, path, release_id)?;
        let assets: Vec<ReleaseAsset> =
            serde_json::from_value(before["assets"].clone()).map_err(|_| Failure::Malformed)?;
        if !(1..=99).contains(&assets.len()) {
            return Err(Failure::Malformed);
        }
        let mut total = 0u64;
        let mut names = BTreeSet::new();
        for asset in &assets {
            total = total.checked_add(asset.size).ok_or(Failure::Oversized)?;
            if total > crate::backup_stream::MAX_ARTIFACT / 2
                || asset.state != "uploaded"
                || !names.insert(asset.name.to_ascii_lowercase())
                || !asset
                    .digest
                    .as_deref()
                    .and_then(|s| s.strip_prefix("sha256:"))
                    .is_some_and(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit()))
            {
                return Err(Failure::Malformed);
            }
        }
        for asset in &assets {
            let file = root.join(format!("asset-{}.bin", asset.id));
            let mut options = std::fs::OpenOptions::new();
            options.create_new(true).write(true);
            #[cfg(unix)]
            {
                use std::os::unix::fs::OpenOptionsExt;
                options.mode(0o600);
            }
            let mut output = options.open(&file).map_err(|_| Failure::Unavailable)?;
            self.download_release_asset(path, asset.id, asset.size, &mut output)?;
            output.sync_all().map_err(|_| Failure::Unavailable)?;
            drop(output);
            asset.verify_file(&file, crate::backup_stream::MAX_ARTIFACT)?;
        }
        let after = self.release_report(repo, path, release_id)?;
        if !same_release_observation(&before, &after) {
            return Err(Failure::EvidenceChanged);
        }
        let metadata = serde_json::json!({
            "schema_version":1,"repository_id":repo.provider_id(),"release_id":release_id,
            "tag_name":before["release"]["tag_name"],"assets":assets
        });
        let mut options = std::fs::OpenOptions::new();
        options.create_new(true).write(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut file = options
            .open(root.join("release-set.json"))
            .map_err(|_| Failure::Unavailable)?;
        file.write_all(metadata.to_string().as_bytes())
            .map_err(|_| Failure::Unavailable)?;
        file.sync_all().map_err(|_| Failure::Unavailable)?;
        crate::semantic_backup::verify_release_set(root).map_err(|_| Failure::EvidenceChanged)
    }

    /// One bounded page per family, explicit partial failure on truncation.
    /// Repeat selected metadata fields and stable repository identity; not atomic.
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
        let prefix = format!("repos/{}", before.full_name);
        let (releases, issues, discussions) = self.forge_families(&prefix, before.id)?;
        let repeated = self.forge_families(&prefix, before.id)?;
        if releases != repeated.0 || issues != repeated.1 || discussions != repeated.2 {
            return Err(Failure::EvidenceChanged);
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
            discussions,
            observed_at: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_secs()),
            complete_backup: false,
            omitted: vec![
                "release asset bytes",
                "wiki Git objects",
                "PR patches unavailable or truncated by provider, remaining PR details",
                "permissions and settings",
                "secrets",
                "actions artifacts",
                "original forge identities",
            ],
        })
    }

    // Re-read all selected typed fields, sorted by stable IDs so harmless
    // provider ordering changes are not confused with changed evidence.
    // The shared session request/deadline budget remains authoritative.
    fn forge_pages<T: serde::de::DeserializeOwned + Serialize>(
        &self,
        path: &str,
        repository_id: u64,
        bytes: &mut usize,
    ) -> Result<Vec<T>, Failure> {
        let mut result = Vec::new();
        for page in 1..=10 {
            let (rows, headers): (Vec<T>, _) = self.get(self.deep_url(path, page)?)?;
            let count = rows.len();
            if count > 100 {
                return Err(Failure::Malformed);
            }
            *bytes = bytes
                .checked_add(
                    serde_json::to_vec(&rows)
                        .map_err(|_| Failure::Malformed)?
                        .len(),
                )
                .ok_or(Failure::Oversized)?;
            if *bytes > FORGE_BYTES {
                return Err(Failure::Oversized);
            }
            result.extend(rows);
            if !self.deep_next(path, repository_id, page, count, &headers)? {
                return Ok(result);
            }
        }
        Err(Failure::PageBudget)
    }

    // Read-only GraphQL POST: the fixed query contains no mutation fields.
    // REST provides the independent pull identity and head anchor.
    fn forge_threads(
        &self,
        path: &str,
        repository_id: u64,
        issue: &Issue,
        bytes: &mut usize,
    ) -> Result<ThreadSnapshot, Failure> {
        let (detail, _): (serde_json::Value, _) =
            self.get(self.endpoint(&format!("repos/{path}/pulls/{}", issue.number))?)?;
        let id = detail["id"].as_u64().ok_or(Failure::Malformed)?;
        let head = detail["head"]["sha"].as_str().ok_or(Failure::Malformed)?;
        let draft = detail["draft"].as_bool().ok_or(Failure::Malformed)?;
        let merged = detail["merged"].as_bool().ok_or(Failure::Malformed)?;
        let state = match (detail["state"].as_str(), merged) {
            (Some("open"), false) => "OPEN",
            (Some("closed"), false) => "CLOSED",
            (Some("closed"), true) => "MERGED",
            _ => return Err(Failure::Malformed),
        };
        if detail["base"]["repo"]["id"].as_u64() != Some(repository_id)
            || detail["number"].as_u64() != Some(issue.number)
        {
            return Err(Failure::EvidenceChanged);
        }
        let mut result = ThreadSnapshot {
            pull_id: id,
            number: issue.number,
            head_sha: head.to_owned(),
            state: state.into(),
            draft,
            threads: Vec::new(),
            detail: None,
        };
        if !valid_thread_snapshot(&result, issue) {
            return Err(Failure::Malformed);
        }
        let commit_count = detail["commits"].as_u64().ok_or(Failure::Malformed)?;
        let changed_files = detail["changed_files"].as_u64().ok_or(Failure::Malformed)?;
        if commit_count > 250 || changed_files > FORGE_ROW_LIMIT as u64 {
            return Err(Failure::PageBudget);
        }
        let pull_path = format!("repos/{path}/pulls/{}", issue.number);
        let commit_rows: Vec<PullCommit> =
            self.forge_pages(&format!("{pull_path}/commits"), repository_id, bytes)?;
        let commits = commit_rows.iter().map(|row| row.sha.clone()).collect();
        let mut files: Vec<PullFile> =
            self.forge_pages(&format!("{pull_path}/files"), repository_id, bytes)?;
        files.sort_by(|a, b| a.filename.cmp(&b.filename));
        let captured = PullDetails {
            base_repo_id: repository_id,
            base_sha: detail["base"]["sha"]
                .as_str()
                .ok_or(Failure::Malformed)?
                .into(),
            base_ref: detail["base"]["ref"]
                .as_str()
                .ok_or(Failure::Malformed)?
                .into(),
            head_ref: detail["head"]["ref"]
                .as_str()
                .ok_or(Failure::Malformed)?
                .into(),
            head_repo_id: detail["head"]["repo"]["id"].as_u64(),
            commit_count,
            changed_files,
            commits,
            files,
            commit_metadata: Some(commit_rows),
        };
        if !valid_pull_details(&captured, repository_id) || !valid_commit_metadata(&captured) {
            return Err(Failure::EvidenceChanged);
        }
        result.detail = Some(captured);
        let mut expected = None;
        let mut cursor: Option<String> = None;
        let mut cursors = BTreeSet::new();
        for _ in 0..20 {
            let page = self.review_thread_page(path, issue.number, cursor.as_deref())?;
            if page
                .get("errors")
                .is_some_and(|errors| !errors.as_array().is_some_and(|rows| rows.is_empty()))
            {
                return Err(Failure::SearchIncomplete);
            }
            let repo = &page["data"]["repository"];
            let pull = &repo["pullRequest"];
            if graph_id(&repo["fullDatabaseId"]) != Some(repository_id)
                || !repo["nameWithOwner"]
                    .as_str()
                    .is_some_and(|name| name.eq_ignore_ascii_case(path))
                || graph_id(&pull["fullDatabaseId"]) != Some(id)
                || pull["number"].as_u64() != Some(issue.number)
                || pull["headRefOid"].as_str() != Some(head)
                || pull["state"] != state
                || pull["isDraft"].as_bool() != Some(draft)
            {
                return Err(Failure::EvidenceChanged);
            }
            let connection = &pull["reviewThreads"];
            let total = connection["totalCount"]
                .as_u64()
                .ok_or(Failure::Malformed)?;
            let nodes: Vec<ThreadState> = serde_json::from_value(connection["nodes"].clone())
                .map_err(|_| Failure::Malformed)?;
            if nodes.len() > 50
                || total > FORGE_ROW_LIMIT as u64
                || expected.is_some_and(|old| old != total)
            {
                return Err(Failure::EvidenceChanged);
            }
            expected = Some(total);
            let empty = nodes.is_empty();
            result.threads.extend(nodes);
            if !valid_thread_snapshot(&result, issue) || result.threads.len() as u64 > total {
                return Err(Failure::Malformed);
            }
            let info = &connection["pageInfo"];
            match info["hasNextPage"].as_bool() {
                Some(false) if result.threads.len() as u64 == total => {
                    result.threads.sort_by(|a, b| a.id.cmp(&b.id));
                    return Ok(result);
                }
                Some(false) => return Err(Failure::SearchIncomplete),
                Some(true) => {
                    let next = info["endCursor"].as_str().ok_or(Failure::MissingCursor)?;
                    if empty || next.is_empty() || next.len() > 2048 {
                        return Err(Failure::MissingCursor);
                    }
                    if !cursors.insert(next.to_owned()) {
                        return Err(Failure::RepeatedCursor);
                    }
                    cursor = Some(next.to_owned());
                }
                None => return Err(Failure::Malformed),
            }
        }
        Err(Failure::PageBudget)
    }

    fn forge_thread_comments(
        &self,
        repository_id: u64,
        snapshot: &mut ThreadSnapshot,
    ) -> Result<(), Failure> {
        let mut aggregate = BTreeSet::new();
        for thread in &mut snapshot.threads {
            let mut ids = BTreeSet::new();
            let mut cursors = BTreeSet::new();
            let mut cursor: Option<String> = None;
            let mut expected = None;
            let mut complete = false;
            for _ in 0..20 {
                let page = self.review_thread_comments_page(&thread.id, cursor.as_deref())?;
                if page
                    .get("errors")
                    .is_some_and(|errors| !errors.as_array().is_some_and(|rows| rows.is_empty()))
                {
                    return Err(Failure::SearchIncomplete);
                }
                let node = &page["data"]["node"];
                let pull = &node["pullRequest"];
                if node["id"].as_str() != Some(thread.id.as_str())
                    || node["isResolved"].as_bool() != Some(thread.resolved)
                    || node["isOutdated"].as_bool() != Some(thread.outdated)
                    || graph_id(&node["repository"]["fullDatabaseId"]) != Some(repository_id)
                    || graph_id(&pull["fullDatabaseId"]) != Some(snapshot.pull_id)
                    || pull["number"].as_u64() != Some(snapshot.number)
                    || pull["headRefOid"].as_str() != Some(snapshot.head_sha.as_str())
                    || pull["state"] != snapshot.state
                    || pull["isDraft"].as_bool() != Some(snapshot.draft)
                {
                    return Err(Failure::EvidenceChanged);
                }
                let connection = &node["comments"];
                let total = connection["totalCount"]
                    .as_u64()
                    .ok_or(Failure::Malformed)?;
                let rows = connection["nodes"].as_array().ok_or(Failure::Malformed)?;
                if rows.len() > 50
                    || total > FORGE_ROW_LIMIT as u64
                    || expected.is_some_and(|old| old != total)
                {
                    return Err(Failure::EvidenceChanged);
                }
                expected = Some(total);
                for row in rows {
                    let id = graph_id(&row["fullDatabaseId"]).ok_or(Failure::Malformed)?;
                    if !ids.insert(id)
                        || !aggregate.insert(id)
                        || aggregate.len() > FORGE_ROW_LIMIT
                        || graph_id(&row["pullRequest"]["fullDatabaseId"]) != Some(snapshot.pull_id)
                    {
                        return Err(Failure::Malformed);
                    }
                }
                let info = &connection["pageInfo"];
                match info["hasNextPage"].as_bool() {
                    Some(false) if ids.len() as u64 == total => {
                        complete = true;
                        break;
                    }
                    Some(false) => return Err(Failure::SearchIncomplete),
                    Some(true) => {
                        let next = info["endCursor"].as_str().ok_or(Failure::MissingCursor)?;
                        if rows.is_empty() || next.is_empty() || next.len() > 2048 {
                            return Err(Failure::MissingCursor);
                        }
                        if !cursors.insert(next.to_owned()) {
                            return Err(Failure::RepeatedCursor);
                        }
                        cursor = Some(next.to_owned());
                    }
                    None => return Err(Failure::Malformed),
                }
            }
            if !complete {
                return Err(Failure::PageBudget);
            }
            thread.comment_ids = Some(ids.into_iter().collect());
        }
        Ok(())
    }

    fn forge_families(&self, prefix: &str, repository_id: u64) -> Result<ForgeFamilies, Failure> {
        let mut bytes = 0;
        let mut releases: Vec<Release> =
            self.forge_pages(&format!("{prefix}/releases"), repository_id, &mut bytes)?;
        let label = |value: &str| {
            !value.is_empty() && value.len() <= 1024 && !value.chars().any(char::is_control)
        };
        let mut seen = BTreeSet::new();
        let mut assets_seen = BTreeSet::new();
        for release in &mut releases {
            if release.id == 0 || !seen.insert(release.id) || !label(&release.tag_name) {
                return Err(Failure::Malformed);
            }
            let mut assets: Vec<ReleaseAsset> = self.forge_pages(
                &format!("{prefix}/releases/{}/assets", release.id),
                repository_id,
                &mut bytes,
            )?;
            for asset in &assets {
                if asset.id == 0 || !assets_seen.insert(asset.id) || !label(&asset.name) {
                    return Err(Failure::Malformed);
                }
            }
            assets.sort_by_key(|asset| asset.id);
            release.assets = assets;
        }
        let mut issues: Vec<Issue> =
            self.forge_pages(&format!("{prefix}/issues"), repository_id, &mut bytes)?;
        seen.clear();
        let mut numbers = BTreeSet::new();
        for issue in &issues {
            if issue.id == 0
                || issue.number == 0
                || !seen.insert(issue.id)
                || !numbers.insert(issue.number)
                || !matches!(issue.state.as_str(), "open" | "closed")
                || issue
                    .pull_request
                    .as_ref()
                    .is_some_and(|value| !value.is_object())
            {
                return Err(Failure::Malformed);
            }
        }
        let mut discussions = Vec::new();
        let mut comment_ids = BTreeSet::new();
        let mut review_ids = BTreeSet::new();
        let mut review_comment_ids = BTreeSet::new();
        for issue in &issues {
            let issue_path = format!("{prefix}/issues/{}", issue.number);
            let pull_path = format!("{prefix}/pulls/{}", issue.number);
            let issue_parent = format!("https://api.github.com/{issue_path}");
            let pull_parent = format!("https://api.github.com/{pull_path}");
            let mut comments =
                self.forge_pages(&format!("{issue_path}/comments"), repository_id, &mut bytes)?;
            if !valid_discussion_rows(&comments, &issue_parent, "issue_url", &mut comment_ids) {
                return Err(Failure::Malformed);
            }
            let mut reviews = Vec::new();
            let mut review_comments = Vec::new();
            let mut thread_snapshot = None;
            if issue.pull_request.is_some() {
                reviews =
                    self.forge_pages(&format!("{pull_path}/reviews"), repository_id, &mut bytes)?;
                if !valid_discussion_rows(
                    &reviews,
                    &pull_parent,
                    "pull_request_url",
                    &mut review_ids,
                ) {
                    return Err(Failure::Malformed);
                }
                review_comments =
                    self.forge_pages(&format!("{pull_path}/comments"), repository_id, &mut bytes)?;
                if !valid_discussion_rows(
                    &review_comments,
                    &pull_parent,
                    "pull_request_url",
                    &mut review_comment_ids,
                ) {
                    return Err(Failure::Malformed);
                }
                let path = prefix.strip_prefix("repos/").ok_or(Failure::InvalidPath)?;
                let mut threads = self.forge_threads(path, repository_id, issue, &mut bytes)?;
                self.forge_thread_comments(repository_id, &mut threads)?;
                if !valid_thread_membership(&threads, &review_comments) {
                    return Err(Failure::EvidenceChanged);
                }
                bytes = bytes
                    .checked_add(
                        serde_json::to_vec(&threads)
                            .map_err(|_| Failure::Malformed)?
                            .len(),
                    )
                    .ok_or(Failure::Oversized)?;
                if bytes > FORGE_BYTES {
                    return Err(Failure::Oversized);
                }
                thread_snapshot = Some(threads);
            }
            for rows in [&mut comments, &mut reviews, &mut review_comments] {
                rows.sort_by_key(|row| row["id"].as_u64().unwrap_or(0));
            }
            discussions.push(Discussion {
                issue_number: issue.number,
                comments,
                reviews,
                review_comments,
                thread_snapshot,
            });
        }
        releases.sort_by_key(|release| release.id);
        issues.sort_by_key(|issue| issue.id);
        discussions.sort_by_key(|discussion| discussion.issue_number);
        Ok((releases, issues, discussions))
    }
}

/// Preserve all release bindings while allowing the observation clock to advance.
pub(crate) fn same_release_observation(
    before: &serde_json::Value,
    after: &serde_json::Value,
) -> bool {
    let (Some(first), Some(second)) = (before.as_object(), after.as_object()) else {
        return false;
    };
    let (Some(start), Some(end)) = (
        before["observed_at_unix"].as_u64(),
        after["observed_at_unix"].as_u64(),
    ) else {
        return false;
    };
    start > 0
        && end >= start
        && first.len() == second.len()
        && first
            .iter()
            .all(|(key, value)| key == "observed_at_unix" || second.get(key) == Some(value))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backup::hash_artifact;

    #[test]
    fn release_recheck_accepts_clock_progress_not_binding_drift() {
        let first = serde_json::json!({
            "observed_at_unix":100,"account_scope":{"actor":1},
            "repository":{"id":42},"repository_path":"owner/project",
            "release":{"id":7,"tag_name":"v1"},"assets":[{"id":9,"digest":"sha256:abc"}],
            "source":"github_authenticated_release_metadata"
        });
        let mut second = first.clone();
        second["observed_at_unix"] = serde_json::json!(101);
        assert!(same_release_observation(&first, &second));
        for (key, value) in [
            ("account_scope", serde_json::json!({"actor":2})),
            ("repository", serde_json::json!({"id":43})),
            ("repository_path", serde_json::json!("other/project")),
            ("release", serde_json::json!({"id":8,"tag_name":"v1"})),
            ("assets", serde_json::json!([])),
            ("source", serde_json::json!("manual")),
            ("observed_at_unix", serde_json::json!(99)),
            ("observed_at_unix", serde_json::Value::Null),
        ] {
            let mut changed = second.clone();
            changed[key] = value;
            assert!(!same_release_observation(&first, &changed));
        }
        second.as_object_mut().unwrap().remove("source");
        assert!(!same_release_observation(&first, &second));
    }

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
