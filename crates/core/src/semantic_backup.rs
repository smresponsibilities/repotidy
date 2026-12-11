//! Strict semantic validation of selected release assets and forge observations.
//! A self-consistent imported observation is not independent provider authority.
use crate::backup_stream::{StreamError, MAX_ARTIFACT};
use crate::forge_capture::{Issue, Release, ReleaseAsset};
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
    observed_at: u64,
    complete_backup: bool,
    omitted: Vec<String>,
}

/// Validate a persisted ForgeObservation structurally. The fixed omission
/// contract prevents imported metadata from being mistaken for full coverage.
pub(crate) fn verify_forge_snapshot(path: &Path) -> Result<(), StreamError> {
    let observation: ForgeSnapshot = read_json(path)?;
    let omissions: BTreeSet<_> = observation.omitted.iter().map(String::as_str).collect();
    if observation.repository_id == 0
        || !crate::inventory::valid_path(&observation.full_name)
        || observation.observed_at == 0
        || observation.complete_backup
        || observation.releases.len() >= 100
        || observation.issues_and_pulls.len() >= 100
        || omissions.len() != observation.omitted.len()
        || omissions.len() > 64
        || OMITTED.iter().any(|item| !omissions.contains(item))
    {
        return Err(StreamError::Invalid);
    }
    let mut releases = BTreeSet::new();
    let mut assets = BTreeSet::new();
    for release in observation.releases {
        if release.id == 0
            || !releases.insert(release.id)
            || !label(&release.tag_name)
            || release.assets.len() >= 100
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
    for issue in observation.issues_and_pulls {
        if issue.id == 0
            || issue.number == 0
            || !issues.insert(issue.id)
            || !numbers.insert(issue.number)
            || !matches!(issue.state.as_str(), "open" | "closed")
            || issue.pull_request.is_some_and(|value| !value.is_object())
        {
            return Err(StreamError::Invalid);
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
