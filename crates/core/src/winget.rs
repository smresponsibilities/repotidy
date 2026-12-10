//! Read-only observation of the WinGet community repository at a pinned commit.
//! Manifest presence is NOT package publication, installer validity, or installation evidence.

use crate::github::Github;
use crate::inventory::Failure;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct ManifestFile {
    pub name: String,
    pub git_blob_sha: String,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct ManifestObservation {
    pub package: String,
    pub version: String,
    pub commit_sha: String,
    pub path: String,
    pub files: Vec<ManifestFile>,
    pub has_version_file: bool,
    pub has_installer_file: bool,
    pub observed_at: u64,
    pub publication_verified: bool,
    pub installation_verified: bool,
}

#[derive(Deserialize)]
struct Ref {
    #[serde(rename = "ref")]
    reference: String,
    object: RefObject,
}
#[derive(Deserialize)]
struct RefObject {
    #[serde(rename = "type")]
    kind: String,
    sha: String,
}
#[derive(Deserialize)]
struct Entry {
    name: String,
    path: String,
    #[serde(rename = "type")]
    kind: String,
    sha: String,
}

fn git_sha(s: &str) -> bool {
    s.len() == 40 && s.bytes().all(|b| b.is_ascii_hexdigit())
}

pub fn valid_package_version(package: &str, version: &str) -> bool {
    package_path(package, version).is_some()
}

impl ManifestObservation {
    pub fn json(&self) -> serde_json::Value {
        serde_json::json!({"schema_version":1,"completeness":"partial",
            "coverage":"pinned WinGet manifest files only","manifest":self,
            "remote_mutation":false,"publication_verified":false,"installation_verified":false})
    }
}

fn package_path(package: &str, version: &str) -> Option<String> {
    if package.len() > 128
        || version.is_empty()
        || version.len() > 128
        || !version
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_' | b'+'))
        || version == "."
        || version == ".."
    {
        return None;
    }
    let parts: Vec<_> = package.split('.').collect();
    if parts.len() < 2
        || parts.iter().any(|p| {
            p.is_empty()
                || p.len() > 64
                || !p.as_bytes()[0].is_ascii_alphanumeric()
                || !p
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
        })
    {
        return None;
    }
    let first = package.as_bytes()[0].to_ascii_lowercase() as char;
    Some(format!("manifests/{first}/{}/{version}", parts.join("/")))
}

impl Github {
    /// No arbitrary URLs, no installer download, no manifest write, no 404-to-absent conversion.
    pub fn winget_manifest(
        &self,
        package: &str,
        version: &str,
    ) -> Result<ManifestObservation, Failure> {
        let path = package_path(package, version).ok_or(Failure::InvalidPath)?;
        let (reference, _): (Ref, _) =
            self.get(self.endpoint("repos/microsoft/winget-pkgs/git/ref/heads/master")?)?;
        if reference.reference != "refs/heads/master"
            || reference.object.kind != "commit"
            || !git_sha(&reference.object.sha)
        {
            return Err(Failure::Malformed);
        }
        let mut url = self.endpoint(&format!("repos/microsoft/winget-pkgs/contents/{path}"))?;
        url.query_pairs_mut()
            .append_pair("ref", &reference.object.sha);
        let (entries, _): (Vec<Entry>, _) = self.get(url)?;
        if entries.len() >= 1000 {
            return Err(Failure::PageBudget);
        }
        let mut names = BTreeSet::new();
        let mut files = Vec::new();
        for entry in entries {
            if entry.name.is_empty()
                || entry.name.len() > 255
                || entry.name == "."
                || entry.name == ".."
                || !entry
                    .name
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
                || entry.path != format!("{path}/{}", entry.name)
                || !git_sha(&entry.sha)
            {
                return Err(Failure::Malformed);
            }
            if !names.insert(entry.name.to_ascii_lowercase()) {
                return Err(Failure::DuplicateIdentity);
            }
            if entry.kind != "file" {
                return Err(Failure::Malformed);
            }
            if entry.name.ends_with(".yaml") {
                files.push(ManifestFile {
                    name: entry.name,
                    git_blob_sha: entry.sha,
                });
            }
        }
        files.sort_by(|a, b| a.name.cmp(&b.name));
        let has_version_file = files.iter().any(|f| f.name == format!("{package}.yaml"));
        let has_installer_file = files
            .iter()
            .any(|f| f.name == format!("{package}.installer.yaml"));
        let observed_at = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        Ok(ManifestObservation {
            package: package.into(),
            version: version.into(),
            commit_sha: reference.object.sha,
            path,
            files,
            has_version_file,
            has_installer_file,
            observed_at,
            publication_verified: false,
            installation_verified: false,
        })
    }
}

/// Strict bounded decoder for GitHub's line-wrapped base64 blob response.
fn decode_blob(content: &str) -> Result<Vec<u8>, Failure> {
    const LIMIT: usize = 256 * 1024;
    if content.len() > LIMIT * 2 {
        return Err(Failure::Oversized);
    }
    let text: Vec<u8> = content
        .bytes()
        .filter(|b| !matches!(b, b'\r' | b'\n'))
        .collect();
    if !text.len().is_multiple_of(4) {
        return Err(Failure::Malformed);
    }
    let mut bytes = Vec::new();
    let value = |b| match b {
        b'A'..=b'Z' => Some(b - b'A'),
        b'a'..=b'z' => Some(b - b'a' + 26),
        b'0'..=b'9' => Some(b - b'0' + 52),
        b'+' => Some(62),
        b'/' => Some(63),
        _ => None,
    };
    let count = text.len() / 4;
    for (index, row) in text.chunks_exact(4).enumerate() {
        let a = value(row[0]).ok_or(Failure::Malformed)?;
        let b = value(row[1]).ok_or(Failure::Malformed)?;
        bytes.push((a << 2) | (b >> 4));
        if row[2] == b'=' {
            if index + 1 != count || row[3] != b'=' || b & 15 != 0 {
                return Err(Failure::Malformed);
            }
            continue;
        }
        let c = value(row[2]).ok_or(Failure::Malformed)?;
        bytes.push((b << 4) | (c >> 2));
        if row[3] == b'=' {
            if index + 1 != count || c & 3 != 0 {
                return Err(Failure::Malformed);
            }
            continue;
        }
        let d = value(row[3]).ok_or(Failure::Malformed)?;
        bytes.push((c << 6) | d);
    }
    if bytes.len() > LIMIT {
        return Err(Failure::Oversized);
    }
    Ok(bytes)
}

fn blob_id(bytes: &[u8]) -> String {
    // SHA-1 is required by Git's legacy object format, not an authenticity claim.
    let mut hash = ring::digest::Context::new(&ring::digest::SHA1_FOR_LEGACY_USE_ONLY);
    hash.update(format!("blob {}\0", bytes.len()).as_bytes());
    hash.update(bytes);
    hash.finish()
        .as_ref()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

#[derive(Deserialize)]
struct Blob {
    sha: String,
    size: usize,
    encoding: String,
    content: String,
}

impl Github {
    pub(crate) fn verified_manifest_blob(&self, repo: &str, sha: &str) -> Result<Vec<u8>, Failure> {
        if !git_sha(sha) {
            return Err(Failure::Malformed);
        }
        let (blob, _): (Blob, _) =
            self.get(self.endpoint(&format!("repos/{repo}/git/blobs/{sha}"))?)?;
        if blob.sha != sha || blob.encoding != "base64" || blob.size > 256 * 1024 {
            return Err(Failure::Malformed);
        }
        let bytes = decode_blob(&blob.content)?;
        if bytes.len() != blob.size || blob_id(&bytes) != sha {
            return Err(Failure::EvidenceChanged);
        }
        Ok(bytes)
    }

    /// Verify exact bytes of the pinned YAML blobs; never execute or parse YAML.
    pub fn winget_content_report(
        &self,
        package: &str,
        version: &str,
    ) -> Result<serde_json::Value, Failure> {
        let manifest = self.winget_manifest(package, version)?;
        if manifest.files.is_empty() || manifest.files.len() > 20 {
            return Err(Failure::PageBudget);
        }
        let mut rows = Vec::new();
        for file in &manifest.files {
            let bytes = self.verified_manifest_blob("microsoft/winget-pkgs", &file.git_blob_sha)?;
            rows.push(serde_json::json!({
                "name":file.name,
                "git_blob_sha":file.git_blob_sha,
                "bytes":bytes.len(),
                "blob_identity_verified":true
            }));
        }
        Ok(serde_json::json!({
            "schema_version":1,
            "completeness":"partial",
            "manifest":manifest,
            "files":rows,
            "manifest_schema_verified":false,
            "installer_bytes_verified":false,
            "publication_verified":false,
            "installation_verified":false,
            "remote_mutation":false
        }))
    }
}

pub fn valid_scoop_target(bucket: &str, package: &str) -> bool {
    matches!(bucket, "main" | "extras" | "versions")
        && !package.is_empty()
        && package.len() <= 128
        && package.as_bytes()[0].is_ascii_alphanumeric()
        && package
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
        && !package.ends_with('.')
        && !package.contains("..")
}

/// Metadata only. Script, URL and autoupdate expressions remain inert.
fn scoop_summary(bytes: &[u8]) -> Result<serde_json::Value, Failure> {
    let data: serde_json::Value = serde_json::from_slice(bytes).map_err(|_| Failure::Malformed)?;
    let version = data["version"]
        .as_str()
        .filter(|v| !v.is_empty() && v.len() <= 128 && !v.chars().any(char::is_control))
        .ok_or(Failure::Malformed)?;
    let mut rows = Vec::new();
    for arch in ["64bit", "32bit", "arm64"] {
        let specific = data["architecture"].get(arch);
        if data.get("architecture").is_some() && specific.is_none() {
            continue;
        }
        let hash = specific
            .and_then(|value| value.get("hash"))
            .or_else(|| data.get("hash"));
        let url = specific
            .and_then(|value| value.get("url"))
            .or_else(|| data.get("url"));
        if url.is_none() {
            continue;
        }
        let sha = hash
            .and_then(serde_json::Value::as_str)
            .filter(|hash| hash.len() == 64 && hash.bytes().all(|b| b.is_ascii_hexdigit()));
        rows.push(serde_json::json!({
            "architecture":arch,
            "declared_sha256":sha,
            "single_url_declared":url.is_some_and(serde_json::Value::is_string),
            "installer_bytes_verified":false
        }));
    }
    Ok(serde_json::json!({
        "version":version,
        "architectures":rows,
        "autoupdate_declared":data.get("autoupdate").is_some(),
        "checkver_declared":data.get("checkver").is_some(),
        "script_execution":false,
        "publication_verified":false,
        "installation_verified":false
    }))
}

impl Github {
    pub fn scoop_report(&self, bucket: &str, package: &str) -> Result<serde_json::Value, Failure> {
        if !valid_scoop_target(bucket, package) {
            return Err(Failure::InvalidPath);
        }
        let repo = match bucket {
            "main" => "ScoopInstaller/Main",
            "extras" => "ScoopInstaller/Extras",
            "versions" => "ScoopInstaller/Versions",
            _ => return Err(Failure::InvalidPath),
        };
        let (reference, _): (Ref, _) =
            self.get(self.endpoint(&format!("repos/{repo}/git/ref/heads/master"))?)?;
        if reference.reference != "refs/heads/master"
            || reference.object.kind != "commit"
            || !git_sha(&reference.object.sha)
        {
            return Err(Failure::Malformed);
        }
        let path = format!("bucket/{package}.json");
        let mut url = self.endpoint(&format!("repos/{repo}/contents/{path}"))?;
        url.query_pairs_mut()
            .append_pair("ref", &reference.object.sha);
        let (entry, _): (Entry, _) = self.get(url)?;
        if entry.path != path || entry.name != format!("{package}.json") || entry.kind != "file" {
            return Err(Failure::Malformed);
        }
        let bytes = self.verified_manifest_blob(repo, &entry.sha)?;
        let manifest = scoop_summary(&bytes)?;
        Ok(serde_json::json!({
            "schema_version":1,
            "completeness":"partial",
            "bucket":bucket,
            "package":package,
            "commit_sha":reference.object.sha,
            "git_blob_sha":entry.sha,
            "manifest":manifest,
            "blob_identity_verified":true,
            "remote_mutation":false
        }))
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ScoopUpdate {
    schema_version: u32,
    product: crate::inventory::RepoId,
    repository: String,
    version: String,
    asset_name: String,
    artifact: crate::backup::ArtifactDigest,
    existing_sha256: String,
    existing_manifest: String,
}

fn stable_version(value: &str) -> Option<[u32; 3]> {
    let mut parts = value.split('.');
    let mut result = [0; 3];
    for component in &mut result {
        let part = parts.next()?;
        if part.is_empty()
            || (part.starts_with('0') && part.len() > 1)
            || !part.bytes().all(|b| b.is_ascii_digit())
        {
            return None;
        }
        *component = part.parse().ok()?;
    }
    if parts.next().is_some() {
        return None;
    }
    Some(result)
}

fn sha256_hex(bytes: &[u8]) -> String {
    ring::digest::digest(&ring::digest::SHA256, bytes)
        .as_ref()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// Prepare an inert update to an explicitly supplied existing single-x64
/// Scoop definition. Only version, URL and hash may change. No ZIP extraction,
/// Ruby, PowerShell, network, package writes, or submission.
pub fn scoop_update_preview(
    bytes: &[u8],
    artifact: &std::path::Path,
) -> Result<serde_json::Value, Failure> {
    if bytes.len() > 512 * 1024 || !artifact.is_absolute() {
        return Err(Failure::InvalidPath);
    }
    let input: ScoopUpdate = serde_json::from_slice(bytes).map_err(|_| Failure::Malformed)?;
    if input.schema_version != 1
        || input.product.host() != "github.com"
        || !crate::inventory::valid_path(&input.repository)
        || input.asset_name.len() > 128
        || !input.asset_name.ends_with(".zip")
        || !input
            .asset_name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
        || input.asset_name.starts_with('.')
        || input.asset_name.contains("..")
        || input.artifact.bytes == 0
        || input.existing_manifest.len() > 256 * 1024
    {
        return Err(Failure::Malformed);
    }
    if sha256_hex(input.existing_manifest.as_bytes()) != input.existing_sha256 {
        return Err(Failure::EvidenceChanged);
    }
    let mut manifest: serde_json::Value =
        serde_json::from_str(&input.existing_manifest).map_err(|_| Failure::Malformed)?;
    let object = manifest.as_object().ok_or(Failure::Malformed)?;
    if object.keys().any(|key| {
        !matches!(
            key.as_str(),
            "version"
                | "description"
                | "homepage"
                | "license"
                | "architecture"
                | "bin"
                | "shortcuts"
                | "notes"
                | "checkver"
                | "autoupdate"
        )
    }) || object
        .get("license")
        .and_then(serde_json::Value::as_str)
        .is_none()
    {
        return Err(Failure::Malformed);
    }
    let previous = manifest["version"].as_str().ok_or(Failure::Malformed)?;
    let old = stable_version(previous).ok_or(Failure::Malformed)?;
    let new = stable_version(&input.version).ok_or(Failure::Malformed)?;
    let previous = previous.to_owned();
    let arch = manifest["architecture"]
        .as_object()
        .ok_or(Failure::Malformed)?;
    if arch.len() != 1 {
        return Err(Failure::Malformed);
    }
    let x64 = arch
        .get("64bit")
        .and_then(serde_json::Value::as_object)
        .ok_or(Failure::Malformed)?;
    if x64.len() != 2 {
        return Err(Failure::Malformed);
    }
    let url = |version: &str| {
        format!(
            "https://github.com/{}/releases/download/v{}/{}",
            input.repository, version, input.asset_name
        )
    };
    if x64.get("url").and_then(serde_json::Value::as_str) != Some(url(&previous).as_str()) {
        return Err(Failure::EvidenceChanged);
    }
    let old_hash = x64
        .get("hash")
        .and_then(serde_json::Value::as_str)
        .filter(|hash| hash.len() == 64 && hash.bytes().all(|b| b.is_ascii_hexdigit()))
        .ok_or(Failure::Malformed)?;
    // Existing autoupdate may use the same release pattern only. No checkver
    // expressions or other architecture-specific update rules are interpreted.
    if let Some(checkver) = object.get("checkver") {
        if *checkver
            != serde_json::json!({"github":format!("https://github.com/{}", input.repository)})
        {
            return Err(Failure::Malformed);
        }
    }
    if let Some(autoupdate) = object.get("autoupdate") {
        if *autoupdate != serde_json::json!({"architecture":{"64bit":{"url":url("$version")}}}) {
            return Err(Failure::Malformed);
        }
    }
    crate::backup::verify_artifact(artifact, &input.artifact, 1024 * 1024 * 1024)
        .map_err(|_| Failure::EvidenceChanged)?;
    let state = if new < old {
        "downgrade_refused"
    } else if new == old {
        if old_hash.eq_ignore_ascii_case(&input.artifact.sha256) {
            "unchanged"
        } else {
            "same_version_checksum_conflict"
        }
    } else {
        "manual_candidate_review"
    };
    let candidate = if state == "manual_candidate_review" {
        manifest["version"] = input.version.clone().into();
        manifest["architecture"]["64bit"]["url"] = url(&input.version).into();
        manifest["architecture"]["64bit"]["hash"] = input.artifact.sha256.clone().into();
        Some(manifest)
    } else {
        None
    };
    Ok(serde_json::json!({
        "schema_version":1,
        "completeness":"partial",
        "state":state,
        "product":input.product,
        "repository":input.repository,
        "previous_version":previous,
        "version":input.version,
        "existing_sha256":input.existing_sha256,
        "local_artifact":input.artifact,
        "local_artifact_bytes_verified":true,
        "candidate":candidate,
        "release_source_authenticated":false,
        "archive_layout_verified":false,
        "destination_revalidated":false,
        "duplicate_absence_proven":false,
        "installation_verified":false,
        "submission_authorized":false,
        "remote_mutation":false
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn path_mapping_and_injection_refusal() {
        assert_eq!(
            package_path("Microsoft.WindowsTerminal.Preview", "1.2.3+4").as_deref(),
            Some("manifests/m/Microsoft/WindowsTerminal/Preview/1.2.3+4")
        );
        for (package, version) in [
            ("a", "1"),
            ("a..b", "1"),
            ("a/b.c", "1"),
            ("a.b", ".."),
            ("a.b", "1?ref=evil"),
            ("a.b", "1/2"),
            ("a.b", "%2e%2e"),
        ] {
            assert!(package_path(package, version).is_none());
        }
    }

    #[test]
    fn blob_identity_and_scoop_metadata_are_bounded_and_inert() {
        assert_eq!(decode_blob("aGVs\nbG8=").unwrap(), b"hello");
        assert_eq!(
            blob_id(b"hello"),
            "b6fc4c620b67d95f953a5c1c1230aaab5db5a1b0"
        );
        for bad in ["a===", "aGV=", "aGVsbG8=AAAA", "aGVsbG8!", "a GVs"] {
            assert!(decode_blob(bad).is_err());
        }
        assert!(!valid_scoop_target("custom", "test"));
        assert!(!valid_scoop_target("main", "../bad"));
        let data = serde_json::json!({
            "version":"1.2.3",
            "architecture":{"64bit":{"url":"https://example.invalid/file","hash":"a".repeat(64)}},
            "autoupdate":{"url":"private-expression"},
            "post_install":"private-script"
        });
        let summary = scoop_summary(&serde_json::to_vec(&data).unwrap()).unwrap();
        assert_eq!(summary["architectures"].as_array().unwrap().len(), 1);
        assert_eq!(
            summary["architectures"][0]["declared_sha256"],
            "a".repeat(64)
        );
        assert_eq!(summary["autoupdate_declared"], true);
        assert_eq!(summary["installation_verified"], false);
        assert!(!summary.to_string().contains("private"));
    }

    #[test]
    fn scoop_update_preserves_metadata_and_refuses_downgrade_or_tampering() {
        let root = tempfile::tempdir().unwrap();
        let artifact = root.path().join("fixture.zip");
        std::fs::write(&artifact, b"fixture bytes, not a ZIP").unwrap();
        let digest = crate::backup::hash_artifact(&artifact, 1024).unwrap();
        let old = serde_json::json!({
            "version":"1.2.3","license":"MIT","bin":["fixture.exe"],
            "architecture":{"64bit":{
                "url":"https://github.com/fixture/product/releases/download/v1.2.3/fixture.zip",
                "hash":"a".repeat(64)
            }}
        });
        let old_text = old.to_string();
        let mut input = serde_json::json!({
            "schema_version":1,"product":{"host":"github.com","provider_id":42},
            "repository":"fixture/product","version":"1.2.4","asset_name":"fixture.zip",
            "artifact":digest,"existing_sha256":sha256_hex(old_text.as_bytes()),
            "existing_manifest":old_text
        });
        let run = |input: &serde_json::Value| {
            scoop_update_preview(input.to_string().as_bytes(), &artifact)
        };
        let report = run(&input).unwrap();
        assert_eq!(report["state"], "manual_candidate_review");
        assert_eq!(report["candidate"]["bin"], old["bin"]);
        assert_eq!(report["candidate"]["license"], old["license"]);
        assert_eq!(report["candidate"]["version"], "1.2.4");
        assert_eq!(report["submission_authorized"], false);
        assert_eq!(report["archive_layout_verified"], false);
        input["version"] = "1.2.2".into();
        assert_eq!(run(&input).unwrap()["state"], "downgrade_refused");
        input["version"] = "1.2.3".into();
        assert_eq!(
            run(&input).unwrap()["state"],
            "same_version_checksum_conflict"
        );
        input["existing_sha256"] = "b".repeat(64).into();
        assert_eq!(run(&input), Err(Failure::EvidenceChanged));
    }
}
