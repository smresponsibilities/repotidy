//! Strict semantic validation of selected release assets and forge observations.
//! A self-consistent imported observation is not independent provider authority.
use crate::backup_stream::{StreamError, MAX_ARTIFACT};
use crate::forge_capture::{
    valid_commit_metadata, valid_discussion_rows, valid_pull_details, valid_thread_membership,
    valid_thread_snapshot,
    Discussion, Issue, Release, ReleaseAsset, FORGE_ROW_LIMIT,
};
use serde::Deserialize;
use std::collections::BTreeSet;
use std::fs;
use std::io::Read;
use std::path::Path;

const MAX_METADATA: u64 = 16 * 1024 * 1024;
const OMITTED: [&str; 8] = [
    "release asset bytes",
    "wiki Git objects",
    "issue comments",
    "PR reviews and threads",
    "permissions and settings",
    "secrets",
    "actions artifacts",
    "original forge identities",
];

fn ordinary(path: &Path, directory: bool) -> Result<(), StreamError> {
    let meta = fs::symlink_metadata(path).map_err(|_| StreamError::Io)?;
    if meta.file_type().is_symlink()
        || (directory && !meta.is_dir())
        || (!directory && !meta.is_file())
    {
        return Err(StreamError::Invalid);
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if meta.file_attributes() & 0x400 != 0 {
            return Err(StreamError::Invalid);
        }
    }
    Ok(())
}

fn read_json<T: serde::de::DeserializeOwned>(path: &Path) -> Result<T, StreamError> {
    ordinary(path, false)?;
    let mut bytes = Vec::new();
    fs::File::open(path)
        .map_err(|_| StreamError::Io)?
        .take(MAX_METADATA + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| StreamError::Io)?;
    if bytes.len() as u64 > MAX_METADATA {
        return Err(StreamError::Oversized);
    }
    serde_json::from_slice(&bytes).map_err(|_| StreamError::Invalid)
}

fn label(value: &str) -> bool {
    !value.is_empty() && value.len() <= 1024 && !value.chars().any(char::is_control)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ReleaseSet {
    schema_version: u32,
    repository_id: u64,
    release_id: u64,
    tag_name: String,
    assets: Vec<ReleaseAsset>,
}

/// Exact manifest plus asset-ID files. No unlisted files, aliases, or missing
/// checksums. The manifest is caller-supplied, not a fresh provider response.
pub(crate) fn verify_release_set(root: &Path) -> Result<(), StreamError> {
    ordinary(root, true)?;
    let set: ReleaseSet = read_json(&root.join("release-set.json"))?;
    if set.schema_version != 1
        || set.repository_id == 0
        || set.release_id == 0
        || !label(&set.tag_name)
        || !(1..=99).contains(&set.assets.len())
    {
        return Err(StreamError::Invalid);
    }
    let mut expected = BTreeSet::from(["release-set.json".to_owned()]);
    let mut names = BTreeSet::new();
    let mut total = 0u64;
    for asset in &set.assets {
        let file = format!("asset-{}.bin", asset.id);
        if !label(&asset.name)
            || !names.insert(asset.name.to_ascii_lowercase())
            || !expected.insert(file.clone())
        {
            return Err(StreamError::Invalid);
        }
        total = total
            .checked_add(asset.size)
            .ok_or(StreamError::Oversized)?;
        if total > MAX_ARTIFACT {
            return Err(StreamError::Oversized);
        }
        let path = root.join(file);
        ordinary(&path, false)?;
        asset
            .verify_file(&path, MAX_ARTIFACT)
            .map_err(|_| StreamError::Authentication)?;
    }
    for entry in fs::read_dir(root).map_err(|_| StreamError::Io)? {
        let entry = entry.map_err(|_| StreamError::Io)?;
        let name = entry
            .file_name()
            .into_string()
            .map_err(|_| StreamError::Invalid)?;
        if !expected.remove(&name) {
            return Err(StreamError::Invalid);
        }
    }
    if !expected.is_empty() {
        return Err(StreamError::Invalid);
    }
    Ok(())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ForgeSnapshot {
    repository_id: u64,
    full_name: String,
    #[serde(rename = "has_wiki")]
    _has_wiki: bool,
    releases: Vec<Release>,
    issues_and_pulls: Vec<Issue>,
    #[serde(default)]
    discussions: Option<Vec<Discussion>>,
    observed_at: u64,
    complete_backup: bool,
    omitted: Vec<String>,
}

/// Validate a persisted ForgeObservation structurally. The fixed omission
/// contract prevents imported metadata from being mistaken for full coverage.
pub(crate) fn verify_forge_snapshot(path: &Path) -> Result<(), StreamError> {
    let observation: ForgeSnapshot = read_json(path)?;
    let omissions: BTreeSet<_> = observation.omitted.iter().map(String::as_str).collect();
    let expanded = observation.discussions.is_some();
    let metadata_bound =
        omissions.contains("PR patches unavailable or truncated by provider, remaining PR details");
    let detail_bound = metadata_bound
        || omissions.contains("PR file patches, commit metadata and remaining PR details");
    let membership_bound = detail_bound || omissions.contains("complete PR details");
    let thread_bound =
        membership_bound || omissions.contains("complete PR details and thread-comment membership");
    let limit = if expanded { FORGE_ROW_LIMIT } else { 99 };
    if observation.repository_id == 0
        || !crate::inventory::valid_path(&observation.full_name)
        || observation.observed_at == 0
        || observation.complete_backup
        || observation.releases.len() > limit
        || observation.issues_and_pulls.len() > limit
        || omissions.len() != observation.omitted.len()
        || omissions.len() > 64
        || OMITTED.iter().any(|item| {
            !(omissions.contains(item)
                || expanded && matches!(*item, "issue comments" | "PR reviews and threads"))
        })
        || (expanded
            && !thread_bound
            && !omissions.contains("PR thread resolution and complete PR details"))
    {
        return Err(StreamError::Invalid);
    }
    let mut releases = BTreeSet::new();
    let mut assets = BTreeSet::new();
    for release in observation.releases {
        if release.id == 0
            || !releases.insert(release.id)
            || !label(&release.tag_name)
            || release.assets.len() > limit
        {
            return Err(StreamError::Invalid);
        }
        for asset in release.assets {
            if asset.id == 0 || !assets.insert(asset.id) || !label(&asset.name) {
                return Err(StreamError::Invalid);
            }
        }
    }
    let mut issues = BTreeSet::new();
    let mut numbers = BTreeSet::new();
    let mut pulls = BTreeSet::new();
    for issue in &observation.issues_and_pulls {
        if issue.id == 0
            || issue.number == 0
            || !issues.insert(issue.id)
            || !numbers.insert(issue.number)
            || !matches!(issue.state.as_str(), "open" | "closed")
            || issue
                .pull_request
                .as_ref()
                .is_some_and(|value| !value.is_object())
        {
            return Err(StreamError::Invalid);
        }
        if issue.pull_request.is_some() {
            pulls.insert(issue.number);
        }
    }
    if let Some(discussions) = observation.discussions {
        if discussions.len() != numbers.len() {
            return Err(StreamError::Invalid);
        }
        let mut comments = BTreeSet::new();
        let mut reviews = BTreeSet::new();
        let mut review_comments = BTreeSet::new();
        let mut pull_ids = BTreeSet::new();
        let mut thread_ids = BTreeSet::new();
        for row in discussions {
            let number = row.issue_number;
            let issue_parent = format!(
                "https://api.github.com/repos/{}/issues/{number}",
                observation.full_name
            );
            let pull_parent = format!(
                "https://api.github.com/repos/{}/pulls/{number}",
                observation.full_name
            );
            let issue = observation
                .issues_and_pulls
                .iter()
                .find(|issue| issue.number == number)
                .ok_or(StreamError::Invalid)?;
            if let Some(thread) = &row.thread_snapshot {
                if !valid_thread_snapshot(thread, issue)
                    || (membership_bound && !valid_thread_membership(thread, &row.review_comments))
                    || (detail_bound && thread.detail.is_none())
                    || thread.detail.as_ref().is_some_and(|detail| {
                        !valid_pull_details(detail, observation.repository_id)
                            || (metadata_bound && !valid_commit_metadata(detail))
                    })
                    || !pull_ids.insert(thread.pull_id)
                    || thread
                        .threads
                        .iter()
                        .any(|state| !thread_ids.insert(state.id.clone()))
                {
                    return Err(StreamError::Invalid);
                }
            } else if thread_bound && pulls.contains(&number) {
                return Err(StreamError::Invalid);
            }
            if !numbers.remove(&number)
                || (!pulls.contains(&number)
                    && (!row.reviews.is_empty() || !row.review_comments.is_empty()))
                || !valid_discussion_rows(&row.comments, &issue_parent, "issue_url", &mut comments)
                || !valid_discussion_rows(
                    &row.reviews,
                    &pull_parent,
                    "pull_request_url",
                    &mut reviews,
                )
                || !valid_discussion_rows(
                    &row.review_comments,
                    &pull_parent,
                    "pull_request_url",
                    &mut review_comments,
                )
            {
                return Err(StreamError::Invalid);
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn release_set_refuses_missing_tampered_and_unlisted_assets() {
        let root = tempfile::tempdir().unwrap();
        let asset = root.path().join("asset-9.bin");
        fs::write(&asset, b"asset").unwrap();
        let digest = crate::backup::hash_artifact(&asset, 100).unwrap();
        let manifest = serde_json::json!({
            "schema_version":1,"repository_id":42,"release_id":7,"tag_name":"v1",
            "assets":[{"id":9,"name":"fixture.zip","size":digest.bytes,
            "digest":format!("sha256:{}",digest.sha256),"state":"uploaded"}]
        });
        fs::write(root.path().join("release-set.json"), manifest.to_string()).unwrap();
        assert_eq!(verify_release_set(root.path()), Ok(()));
        fs::write(&asset, b"other").unwrap();
        assert!(verify_release_set(root.path()).is_err());
        fs::write(&asset, b"asset").unwrap();
        fs::write(root.path().join("unlisted"), b"x").unwrap();
        assert!(verify_release_set(root.path()).is_err());
        fs::remove_file(root.path().join("unlisted")).unwrap();
        fs::remove_file(asset).unwrap();
        assert!(verify_release_set(root.path()).is_err());
    }

    #[test]
    fn commit_metadata_must_match_exact_ordered_sha_inventory() {
        let mut detail: crate::forge_capture::PullDetails =
            serde_json::from_value(serde_json::json!({
                "base_repo_id":42,"base_sha":"b".repeat(40),"base_ref":"main",
                "head_ref":"feature","head_repo_id":43,"commit_count":1,"changed_files":0,
                "commits":["a".repeat(40)],"files":[],
                "commit_metadata":[{"sha":"a".repeat(40),
                    "commit":{"message":"fixture","tree":{"sha":"d".repeat(40)},
                        "author":{"name":"fixture","email":"fixture@example.invalid","date":"2026-01-01T00:00:00Z"},
                        "committer":{"name":"fixture","email":"fixture@example.invalid","date":"2026-01-01T00:00:00Z"}},
                    "parents":[{"sha":"b".repeat(40)}]}]
            }))
            .unwrap();
        assert!(valid_commit_metadata(&detail));
        detail.commits[0] = "c".repeat(40);
        assert!(!valid_commit_metadata(&detail));
        detail.commits[0] = "a".repeat(40);
        let rows = detail.commit_metadata.as_mut().unwrap();
        rows[0].commit.tree.sha = "invalid".into();
        assert!(!valid_commit_metadata(&detail));
        detail.commit_metadata = None;
        assert!(!valid_commit_metadata(&detail));
    }

    #[test]
    fn pull_detail_rejects_truncated_and_duplicate_file_inventory() {
        let mut detail: crate::forge_capture::PullDetails =
            serde_json::from_value(serde_json::json!({
                "base_repo_id":42,"base_sha":"b".repeat(40),"base_ref":"main",
                "head_ref":"feature","head_repo_id":43,"commit_count":1,"changed_files":1,
                "commits":["a".repeat(40)],
                "files":[{"sha":"c".repeat(40),"filename":"fixture.txt","status":"added",
                    "additions":1,"deletions":0,"changes":1}]
            }))
            .unwrap();
        assert!(valid_pull_details(&detail, 42));
        assert!(!valid_pull_details(&detail, 43));
        detail.changed_files = 2;
        assert!(!valid_pull_details(&detail, 42));
        let duplicate =
            serde_json::from_value(serde_json::to_value(&detail.files[0]).unwrap()).unwrap();
        detail.files.push(duplicate);
        assert!(!valid_pull_details(&detail, 42));
        detail.files.pop();
        detail.changed_files = 1;
        detail.commit_count = 251;
        assert!(!valid_pull_details(&detail, 42));
    }

    #[test]
    fn thread_membership_requires_exact_rest_comment_set() {
        let mut snapshot: crate::forge_capture::ThreadSnapshot =
            serde_json::from_value(serde_json::json!({
                "pull_id":101,"number":1,"head_sha":"a".repeat(40),"state":"OPEN",
                "draft":false,"threads":[
                    {"id":"one","isResolved":true,"isOutdated":false,"comment_ids":[92]},
                    {"id":"two","isResolved":false,"isOutdated":false,"comment_ids":[93]}
                ]
            }))
            .unwrap();
        let rows = [serde_json::json!({"id":92}), serde_json::json!({"id":93})];
        assert!(valid_thread_membership(&snapshot, &rows));
        assert!(!valid_thread_membership(&snapshot, &rows[..1]));
        snapshot.threads[1].comment_ids = Some(vec![92]);
        assert!(!valid_thread_membership(&snapshot, &rows));
        snapshot.threads[1].comment_ids = Some(vec![93, 94]);
        assert!(!valid_thread_membership(&snapshot, &rows));
        snapshot.threads[1].comment_ids = None;
        assert!(!valid_thread_membership(&snapshot, &rows));
    }

    #[test]
    fn thread_bound_snapshot_requires_pull_identity_and_unique_threads() {
        let issue: Issue = serde_json::from_value(serde_json::json!({
            "id":11,"number":1,"title":"pull","state":"open","pull_request":{}
        }))
        .unwrap();
        let mut snapshot: crate::forge_capture::ThreadSnapshot =
            serde_json::from_value(serde_json::json!({
                "pull_id":101,"number":1,"head_sha":"a".repeat(40),"state":"OPEN",
                "draft":false,"threads":[{"id":"thread-1","isResolved":true,"isOutdated":false}]
            }))
            .unwrap();
        assert!(valid_thread_snapshot(&snapshot, &issue));
        snapshot.number = 2;
        assert!(!valid_thread_snapshot(&snapshot, &issue));
        snapshot.number = 1;
        snapshot.state = "MERGED".into();
        assert!(!valid_thread_snapshot(&snapshot, &issue));
        snapshot.state = "OPEN".into();
        let duplicate =
            serde_json::from_value(serde_json::to_value(&snapshot.threads[0]).unwrap()).unwrap();
        snapshot.threads.push(duplicate);
        assert!(!valid_thread_snapshot(&snapshot, &issue));
    }

    #[test]
    fn expanded_forge_snapshot_requires_exact_discussion_coverage_and_parent() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("forge.json");
        let data = serde_json::json!({
            "repository_id":42,"full_name":"fixture/repo","has_wiki":false,
            "releases":[],"observed_at":1,"complete_backup":false,
            "omitted":[
                "release asset bytes","wiki Git objects",
                "PR thread resolution and complete PR details",
                "permissions and settings","secrets","actions artifacts",
                "original forge identities"
            ],
            "issues_and_pulls":[
                {"id":11,"number":1,"title":"issue","state":"open"},
                {"id":12,"number":2,"title":"pull","state":"closed","pull_request":{}}
            ],
            "discussions":[
                {"issue_number":1,"comments":[
                    {"id":81,"issue_url":"https://api.github.com/repos/fixture/repo/issues/1","body":"comment"}
                ],"reviews":[],"review_comments":[]},
                {"issue_number":2,"comments":[],"reviews":[
                    {"id":91,"pull_request_url":"https://api.github.com/repos/fixture/repo/pulls/2","body":"review"}
                ],"review_comments":[]}
            ]
        });
        let verify = |value: &serde_json::Value| {
            fs::write(&path, value.to_string()).unwrap();
            verify_forge_snapshot(&path)
        };
        assert_eq!(verify(&data), Ok(()));
        for scenario in 0..6 {
            let mut changed = data.clone();
            match scenario {
                0 => changed["discussions"][1]["issue_number"] = 1.into(),
                1 => {
                    changed["discussions"][0]["comments"][0]["issue_url"] =
                        "https://api.github.com/repos/other/repo/issues/1".into()
                }
                2 => {
                    changed["discussions"][0]["reviews"] = data["discussions"][1]["reviews"].clone()
                }
                3 => changed["discussions"] = serde_json::json!([]),
                4 => changed["discussions"] = serde_json::Value::Null,
                _ => {
                    changed["discussions"][0]["comments"] = serde_json::json!([
                        data["discussions"][0]["comments"][0],
                        data["discussions"][0]["comments"][0]
                    ])
                }
            }
            assert_eq!(verify(&changed), Err(StreamError::Invalid), "{scenario}");
        }
    }

    #[test]
    fn forge_snapshot_refuses_missing_omissions_and_duplicate_identity() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("forge.json");
        let mut data = serde_json::json!({
            "repository_id":42,"full_name":"fixture/repo","has_wiki":false,
            "releases":[],"issues_and_pulls":[],"observed_at":1,
            "complete_backup":false,"omitted":OMITTED
        });
        fs::write(&path, data.to_string()).unwrap();
        assert_eq!(verify_forge_snapshot(&path), Ok(()));
        data["omitted"] = serde_json::json!([]);
        fs::write(&path, data.to_string()).unwrap();
        assert!(verify_forge_snapshot(&path).is_err());
        data["omitted"] = serde_json::json!(OMITTED);
        let issue = serde_json::json!({"id":1,"number":1,"title":"fixture","state":"open"});
        data["issues_and_pulls"] = serde_json::json!([issue.clone(), issue]);
        fs::write(&path, data.to_string()).unwrap();
        assert!(verify_forge_snapshot(&path).is_err());
    }
}
