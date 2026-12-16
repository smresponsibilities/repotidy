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

pub(crate) fn package_path(package: &str, version: &str) -> Option<String> {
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
        .filter(|v| {
            !v.is_empty() && v.trim() == *v && v.len() <= 128 && !v.chars().any(char::is_control)
        })
        .ok_or(Failure::Malformed)?;
    if let Some(architecture) = data.get("architecture") {
        let architecture = architecture.as_object().ok_or(Failure::Malformed)?;
        if architecture.len() > 16 {
            return Err(Failure::Oversized);
        }
        if architecture.values().any(|entry| !entry.is_object()) {
            return Err(Failure::Malformed);
        }
    }
    let mut rows = Vec::new();
    for arch in ["64bit", "32bit", "arm64"] {
        let specific = data["architecture"].get(arch);
        if data.get("architecture").is_some() && specific.is_none() {
            continue;
        }
        // An architecture-specific URL may designate different bytes.
        // A missing local hash cannot safely inherit the global digest.
        let hash = specific.and_then(|value| value.get("hash")).or_else(|| {
            if specific.is_some_and(|value| value.get("url").is_some()) {
                None
            } else {
                data.get("hash")
            }
        });
        let url = specific
            .and_then(|value| value.get("url"))
            .or_else(|| data.get("url"));
        if url.is_none() {
            continue;
        }
        // A lone digest is not an unambiguous artifact declaration when
        // the URL is a list, null, empty or otherwise malformed.
        let single = url
            .and_then(serde_json::Value::as_str)
            .is_some_and(|value| {
                !value.is_empty() && value.trim() == value && !value.chars().any(char::is_control)
            });
        let sha = hash.and_then(serde_json::Value::as_str).filter(|hash| {
            single && hash.len() == 64 && hash.bytes().all(|b| b.is_ascii_hexdigit())
        });
        rows.push(serde_json::json!({
            "architecture":arch,
            "declared_sha256":sha,
            "single_url_declared":single,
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

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BrewUpdate {
    schema_version: u32,
    product: crate::inventory::RepoId,
    repository: String,
    kind: String,
    identity: String,
    version: String,
    asset_name: String,
    artifact: crate::backup::ArtifactDigest,
    existing_sha256: String,
    existing_definition: String,
}

fn quoted_line<'a>(line: &'a str, prefix: &str) -> Option<&'a str> {
    line.strip_prefix(prefix)?.strip_suffix('"')
}

/// Deliberately limited textual preview for one-asset definitions. Never
/// evaluate Ruby, infer platform mapping, or claim native installation.
pub fn brew_update_preview(
    bytes: &[u8],
    artifact: &std::path::Path,
) -> Result<serde_json::Value, Failure> {
    if bytes.len() > 512 * 1024 || !artifact.is_absolute() {
        return Err(Failure::InvalidPath);
    }
    let input: BrewUpdate = serde_json::from_slice(bytes).map_err(|_| Failure::Malformed)?;
    if input.schema_version != 1
        || input.product.host() != "github.com"
        || !crate::inventory::valid_path(&input.repository)
        || input.identity.is_empty()
        || input.identity.len() > 128
        || !input.identity.as_bytes()[0].is_ascii_alphabetic()
        || !input
            .identity
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
        || input.asset_name.len() > 128
        || !input
            .asset_name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
        || input.asset_name.starts_with('.')
        || input.asset_name.contains("..")
        || input.artifact.bytes == 0
        || input.existing_definition.len() > 256 * 1024
        || input.existing_definition.contains('\r')
        || !input.existing_definition.ends_with('\n')
    {
        return Err(Failure::Malformed);
    }
    let cask = match input.kind.as_str() {
        "cask" if input.asset_name.ends_with(".zip") => true,
        "formula" if input.asset_name.ends_with(".tar.gz") => false,
        _ => return Err(Failure::Malformed),
    };
    if sha256_hex(input.existing_definition.as_bytes()) != input.existing_sha256 {
        return Err(Failure::EvidenceChanged);
    }
    let header = if cask {
        format!("cask \"{}\" do", input.identity)
    } else {
        format!("class {} < Formula", input.identity)
    };
    let lines: Vec<_> = input.existing_definition.lines().collect();
    if lines.first().copied() != Some(header.as_str()) || lines.last().copied() != Some("end") {
        return Err(Failure::Malformed);
    }
    let mut version = None;
    let mut hash = None;
    let mut url = None;
    for (index, line) in lines.iter().enumerate() {
        let trimmed = line.trim_start();
        for (prefix, slot) in [
            ("version \"", &mut version),
            ("sha256 \"", &mut hash),
            ("url \"", &mut url),
        ] {
            if trimmed.starts_with(prefix.trim_end_matches('"')) {
                let value = quoted_line(trimmed, prefix).ok_or(Failure::Malformed)?;
                if *line != format!("  {trimmed}") || slot.replace((index, value)).is_some() {
                    return Err(Failure::Malformed);
                }
            }
        }
    }
    let (version_line, previous) = version.ok_or(Failure::Malformed)?;
    let (hash_line, previous_hash) = hash.ok_or(Failure::Malformed)?;
    let (url_line, previous_url) = url.ok_or(Failure::Malformed)?;
    let old = stable_version(previous).ok_or(Failure::Malformed)?;
    let new = stable_version(&input.version).ok_or(Failure::Malformed)?;
    if previous_hash.len() != 64 || !previous_hash.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(Failure::Malformed);
    }
    let release_url = |version: &str| {
        format!(
            "https://github.com/{}/releases/download/v{}/{}",
            input.repository, version, input.asset_name
        )
    };
    let expected_url = release_url(if cask { "#{version}" } else { previous });
    if previous_url != expected_url {
        return Err(Failure::EvidenceChanged);
    }
    crate::backup::verify_artifact(artifact, &input.artifact, 1024 * 1024 * 1024)
        .map_err(|_| Failure::EvidenceChanged)?;
    let state = if new < old {
        "downgrade_refused"
    } else if new == old {
        if previous_hash.eq_ignore_ascii_case(&input.artifact.sha256) {
            "unchanged"
        } else {
            "same_version_checksum_conflict"
        }
    } else {
        "manual_candidate_review"
    };
    let mut other_version_references = 0;
    let candidate = if state == "manual_candidate_review" {
        let mut result = String::new();
        for (index, line) in lines.iter().enumerate() {
            if index == version_line {
                result.push_str(&format!("  version \"{}\"\n", input.version));
            } else if index == hash_line {
                result.push_str(&format!("  sha256 \"{}\"\n", input.artifact.sha256));
            } else if index == url_line && !cask {
                result.push_str(&format!("  url \"{}\"\n", release_url(&input.version)));
            } else {
                if line.contains(previous) {
                    other_version_references += 1;
                }
                result.push_str(line);
                result.push('\n');
            }
        }
        Some(result)
    } else {
        None
    };
    Ok(serde_json::json!({
        "schema_version":1,
        "completeness":"partial",
        "state":state,
        "product":input.product,
        "repository":input.repository,
        "kind":input.kind,
        "identity":input.identity,
        "previous_version":previous,
        "version":input.version,
        "existing_sha256":input.existing_sha256,
        "local_artifact":input.artifact,
        "local_artifact_bytes_verified":true,
        "candidate":candidate,
        "other_old_version_references":other_version_references,
        "ruby_executed":false,
        "ruby_syntax_verified":false,
        "release_source_authenticated":false,
        "archive_layout_verified":false,
        "destination_revalidated":false,
        "duplicate_absence_proven":false,
        "installation_verified":false,
        "submission_authorized":false,
        "remote_mutation":false
    }))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PlatformAsset {
    target: String,
    asset_name: String,
    artifact: crate::backup::ArtifactDigest,
    path: std::path::PathBuf,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BrewMulti {
    schema_version: u32,
    product: crate::inventory::RepoId,
    repository: String,
    identity: String,
    version: String,
    existing_sha256: String,
    existing_definition: String,
    platforms: Vec<PlatformAsset>,
}

fn platform_blocks(target: &str) -> Option<(&'static str, &'static str)> {
    match target {
        "aarch64-apple-darwin" => Some(("on_macos", "on_arm")),
        "x86_64-apple-darwin" => Some(("on_macos", "on_intel")),
        "aarch64-unknown-linux-gnu" => Some(("on_linux", "on_arm")),
        "x86_64-unknown-linux-gnu" => Some(("on_linux", "on_intel")),
        _ => None,
    }
}

/// Inert preview of explicit nested six-line OS/architecture blocks only.
/// Every platform must be independently bound to a local artifact digest.
pub fn brew_multi_preview(bytes: &[u8]) -> Result<serde_json::Value, Failure> {
    if bytes.len() > 512 * 1024 {
        return Err(Failure::Oversized);
    }
    let input: BrewMulti = serde_json::from_slice(bytes).map_err(|_| Failure::Malformed)?;
    let definition = &input.existing_definition;
    if input.schema_version != 1
        || input.product.host() != "github.com"
        || !crate::inventory::valid_path(&input.repository)
        || input.identity.is_empty()
        || input.identity.len() > 128
        || !input.identity.as_bytes()[0].is_ascii_uppercase()
        || !input.identity.bytes().all(|b| b.is_ascii_alphanumeric())
        || !(2..=4).contains(&input.platforms.len())
        || definition.len() > 256 * 1024
        || definition.contains('\r')
        || !definition.ends_with('\n')
    {
        return Err(Failure::Malformed);
    }
    if sha256_hex(definition.as_bytes()) != input.existing_sha256 {
        return Err(Failure::EvidenceChanged);
    }
    let lines: Vec<_> = definition.lines().collect();
    let header = format!("class {} < Formula", input.identity);
    if lines.first().copied() != Some(header.as_str()) || lines.last() != Some(&"end") {
        return Err(Failure::Malformed);
    }
    let versions: Vec<_> = lines
        .iter()
        .enumerate()
        .filter(|(_, line)| line.trim_start().starts_with("version "))
        .collect();
    let [(version_line, version_text)] = versions.as_slice() else {
        return Err(Failure::Malformed);
    };
    let previous = quoted_line(version_text, "  version \"").ok_or(Failure::Malformed)?;
    let old = stable_version(previous).ok_or(Failure::Malformed)?;
    let new = stable_version(&input.version).ok_or(Failure::Malformed)?;
    let mut patches = std::collections::BTreeMap::new();
    let mut targets = std::collections::BTreeSet::new();
    let mut names = std::collections::BTreeSet::new();
    let mut paths = std::collections::BTreeSet::new();
    let mut digests = std::collections::BTreeSet::new();
    let mut platform_rows = Vec::new();
    let mut equal_hashes = true;
    for asset in &input.platforms {
        let (os, arch) = platform_blocks(&asset.target).ok_or(Failure::Malformed)?;
        if !targets.insert(&asset.target)
            || !names.insert(&asset.asset_name)
            || !paths.insert(&asset.path)
            || !digests.insert(&asset.artifact.sha256)
            || !asset.path.is_absolute()
            || asset.asset_name.len() > 128
            || !asset
                .asset_name
                .ends_with(&format!("-{}.tar.gz", asset.target))
            || asset.asset_name.starts_with('.')
            || asset.asset_name.contains("..")
            || !asset
                .asset_name
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
        {
            return Err(Failure::Malformed);
        }
        let release_url = |version: &str| {
            format!(
                "https://github.com/{}/releases/download/v{}/{}",
                input.repository, version, asset.asset_name
            )
        };
        let os_line = format!("  {os} do");
        let arch_line = format!("    {arch} do");
        let url_line = format!("      url \"{}\"", release_url(previous));
        let hits: Vec<_> = lines
            .windows(6)
            .enumerate()
            .filter(|(_, block)| {
                block[0] == os_line
                    && block[1] == arch_line
                    && block[2] == url_line
                    && block[4] == "    end"
                    && block[5] == "  end"
            })
            .collect();
        let [(index, block)] = hits.as_slice() else {
            return Err(Failure::EvidenceChanged);
        };
        let hash = quoted_line(block[3], "      sha256 \"").ok_or(Failure::Malformed)?;
        if hash.len() != 64 || !hash.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(Failure::Malformed);
        }
        crate::backup::verify_artifact(&asset.path, &asset.artifact, 1024 * 1024 * 1024)
            .map_err(|_| Failure::EvidenceChanged)?;
        equal_hashes &= hash.eq_ignore_ascii_case(&asset.artifact.sha256);
        patches.insert(
            index + 2,
            format!("      url \"{}\"", release_url(&input.version)),
        );
        patches.insert(
            index + 3,
            format!("      sha256 \"{}\"", asset.artifact.sha256),
        );
        platform_rows.push(serde_json::json!({
            "target":asset.target,"asset_name":asset.asset_name,"artifact":asset.artifact
        }));
    }
    // Refuse any URL/hash outside the mapped blocks, including resources.
    for (index, line) in lines.iter().enumerate() {
        let trimmed = line.trim_start();
        if (trimmed.starts_with("url ") || trimmed.starts_with("sha256 "))
            && !patches.contains_key(&index)
        {
            return Err(Failure::Malformed);
        }
    }
    let state = if new < old {
        "downgrade_refused"
    } else if new == old && equal_hashes {
        "unchanged"
    } else if new == old {
        "same_version_checksum_conflict"
    } else {
        "manual_candidate_review"
    };
    patches.insert(*version_line, format!("  version \"{}\"", input.version));
    let mut candidate = String::new();
    let mut other_version_references = 0;
    if state == "manual_candidate_review" {
        for (index, line) in lines.iter().enumerate() {
            if let Some(replacement) = patches.get(&index) {
                candidate.push_str(replacement);
            } else {
                other_version_references += usize::from(line.contains(previous));
                candidate.push_str(line);
            }
            candidate.push('\n');
        }
    }
    Ok(serde_json::json!({
        "schema_version":1,"completeness":"partial","state":state,
        "product":input.product,"repository":input.repository,"identity":input.identity,
        "previous_version":previous,"version":input.version,
        "existing_sha256":input.existing_sha256,"platforms":platform_rows,
        "local_artifact_bytes_verified":true,
        "candidate":(state=="manual_candidate_review").then_some(candidate),
        "other_old_version_references":other_version_references,
        "release_source_authenticated":false,"archive_layout_verified":false,
        "ruby_executed":false,"destination_revalidated":false,
        "installation_verified":false,"submission_authorized":false,"remote_mutation":false
    }))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PortableInstaller {
    executable: String,
    alias: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WinGetPreview {
    schema_version: u32,
    product: crate::inventory::RepoId,
    repository: String,
    package: String,
    version: String,
    asset_name: String,
    artifact: crate::backup::ArtifactDigest,
    publisher: String,
    name: String,
    license: String,
    description: String,
    executables: Vec<PortableInstaller>,
    dependencies: Vec<String>,
}

fn portable_name(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 128
        && value.as_bytes()[0].is_ascii_alphanumeric()
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
        && !value.contains("..")
        && !value.ends_with('.')
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ScoopFirstAdd {
    schema_version: u32,
    product: crate::inventory::RepoId,
    repository: String,
    package: String,
    version: String,
    asset_name: String,
    artifact: crate::backup::ArtifactDigest,
    description: String,
    license: String,
    executables: Vec<String>,
}

/// Create inert single-x64 portable Scoop candidate metadata, never execute
/// package scripts or infer a license, ZIP layout, or repository identity.
fn scoop_first_add_preview(
    bytes: &[u8],
    artifact: &std::path::Path,
) -> Result<serde_json::Value, Failure> {
    if bytes.len() > 64 * 1024 || !artifact.is_absolute() {
        return Err(Failure::InvalidPath);
    }
    let input: ScoopFirstAdd = serde_json::from_slice(bytes).map_err(|_| Failure::Malformed)?;
    let file = format!("bucket/{}.json", input.package);
    if input.schema_version != 1
        || input.product.host() != "github.com"
        || !crate::inventory::valid_path(&input.repository)
        || !crate::forge_capture::valid_package_target("main", &file)
        || stable_version(&input.version).is_none()
        || !portable_name(&input.asset_name)
        || !input.asset_name.ends_with(".zip")
        || input.artifact.bytes == 0
        || manifest_text(&input.description).is_none()
        || manifest_text(&input.license).is_none()
        || input.executables.is_empty()
        || input.executables.len() > 16
    {
        return Err(Failure::Malformed);
    }
    let mut seen = BTreeSet::new();
    for executable in &input.executables {
        if !portable_name(executable)
            || !executable.ends_with(".exe")
            || !seen.insert(executable.to_ascii_lowercase())
        {
            return Err(Failure::Malformed);
        }
    }
    crate::backup::verify_artifact(artifact, &input.artifact, 1024 * 1024 * 1024)
        .map_err(|_| Failure::EvidenceChanged)?;
    let candidate = serde_json::json!({
        "version":input.version,
        "description":input.description,
        "homepage":format!("https://github.com/{}",input.repository),
        "license":input.license,
        "architecture":{"64bit":{
            "url":format!("https://github.com/{}/releases/download/v{}/{}",input.repository,input.version,input.asset_name),
            "hash":input.artifact.sha256
        }},
        "bin":input.executables
    });
    Ok(serde_json::json!({
        "schema_version":1,
        "completeness":"partial",
        "state":"manual_candidate_review",
        "product":input.product,
        "repository":input.repository,
        "version":input.version,
        "package":input.package,
        "file":file,
        "local_artifact":input.artifact,
        "candidate":candidate,
        "local_artifact_bytes_verified":true,
        "license_verified":false,
        "archive_layout_verified":false,
        "release_source_authenticated":false,
        "destination_revalidated":false,
        "duplicate_absence_proven":false,
        "installation_verified":false,
        "submission_authorized":false,
        "remote_mutation":false
    }))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BrewFirstAdd {
    schema_version: u32,
    product: crate::inventory::RepoId,
    repository: String,
    package: String,
    version: String,
    asset_name: String,
    artifact: crate::backup::ArtifactDigest,
    name: String,
    description: String,
    app: String,
}

fn ruby_literal(value: &str) -> Option<String> {
    if value.trim().is_empty()
        || value.len() > 128
        || !value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b" -_.,()/&+".contains(&byte))
    {
        return None;
    }
    Some(format!("\"{value}\""))
}

/// Narrow first-add app-bundle cask. No Ruby evaluation or inferred binary
/// paths, architecture, dependencies, signatures, or uninstall behavior.
fn brew_first_add_preview(
    bytes: &[u8],
    artifact: &std::path::Path,
) -> Result<serde_json::Value, Failure> {
    if bytes.len() > 64 * 1024 || !artifact.is_absolute() {
        return Err(Failure::InvalidPath);
    }
    let input: BrewFirstAdd = serde_json::from_slice(bytes).map_err(|_| Failure::Malformed)?;
    let file = format!("Casks/{}.rb", input.package);
    if input.schema_version != 1
        || input.product.host() != "github.com"
        || !crate::inventory::valid_path(&input.repository)
        || !crate::forge_capture::valid_package_target("main", &file)
        || !input
            .package
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        || stable_version(&input.version).is_none()
        || !portable_name(&input.asset_name)
        || !input.asset_name.ends_with(".zip")
        || !portable_name(&input.app)
        || !input.app.ends_with(".app")
        || input.artifact.bytes == 0
    {
        return Err(Failure::Malformed);
    }
    let name = ruby_literal(&input.name).ok_or(Failure::Malformed)?;
    let desc = ruby_literal(&input.description).ok_or(Failure::Malformed)?;
    crate::backup::verify_artifact(artifact, &input.artifact, 1024 * 1024 * 1024)
        .map_err(|_| Failure::EvidenceChanged)?;
    let candidate = format!(
        "cask \"{}\" do\n  version \"{}\"\n  sha256 \"{}\"\n\n  url \"https://github.com/{}/releases/download/v{}/{}\"\n  name {name}\n  desc {desc}\n  homepage \"https://github.com/{}\"\n\n  app \"{}\"\nend\n",
        input.package,
        input.version,
        input.artifact.sha256,
        input.repository,
        input.version,
        input.asset_name,
        input.repository,
        input.app
    );
    Ok(serde_json::json!({
        "schema_version":1,
        "completeness":"partial",
        "state":"manual_candidate_review",
        "product":input.product,
        "repository":input.repository,
        "version":input.version,
        "package":input.package,
        "file":file,
        "local_artifact":input.artifact,
        "candidate":candidate,
        "local_artifact_bytes_verified":true,
        "ruby_executed":false,
        "ruby_syntax_verified":false,
        "archive_layout_verified":false,
        "signature_verified":false,
        "architecture_verified":false,
        "release_source_authenticated":false,
        "destination_revalidated":false,
        "duplicate_absence_proven":false,
        "installation_verified":false,
        "submission_authorized":false,
        "remote_mutation":false
    }))
}

fn manifest_text(value: &str) -> Option<String> {
    if value.trim().is_empty() || value.len() > 256 || value.chars().any(char::is_control) {
        return None;
    }
    serde_json::to_string(value).ok()
}

/// Build a narrow, inert x64 portable ZIP multi-file candidate from explicit
/// metadata and a verified local digest. Native schema/ZIP/PE and publication
/// evidence are separate gates; no files are written or executed.
pub fn winget_preview(
    bytes: &[u8],
    artifact: &std::path::Path,
) -> Result<serde_json::Value, Failure> {
    if bytes.len() > 64 * 1024 || !artifact.is_absolute() {
        return Err(Failure::InvalidPath);
    }
    let input: WinGetPreview = serde_json::from_slice(bytes).map_err(|_| Failure::Malformed)?;
    if input.schema_version != 1
        || input.product.host() != "github.com"
        || !crate::inventory::valid_path(&input.repository)
        || stable_version(&input.version).is_none()
        || !portable_name(&input.asset_name)
        || !input.asset_name.ends_with(".zip")
        || input.artifact.bytes == 0
        || input.executables.is_empty()
        || input.executables.len() > 16
        || input.dependencies.len() > 16
    {
        return Err(Failure::Malformed);
    }
    let path = package_path(&input.package, &input.version).ok_or(Failure::InvalidPath)?;
    let publisher = manifest_text(&input.publisher).ok_or(Failure::Malformed)?;
    let name = manifest_text(&input.name).ok_or(Failure::Malformed)?;
    let license = manifest_text(&input.license).ok_or(Failure::Malformed)?;
    let description = manifest_text(&input.description).ok_or(Failure::Malformed)?;
    let mut executable_names = BTreeSet::new();
    let mut aliases = BTreeSet::new();
    for row in &input.executables {
        if !portable_name(&row.executable)
            || !row.executable.ends_with(".exe")
            || !portable_name(&row.alias)
            || !executable_names.insert(row.executable.to_ascii_lowercase())
            || !aliases.insert(row.alias.to_ascii_lowercase())
        {
            return Err(Failure::Malformed);
        }
    }
    let mut dependencies = BTreeSet::new();
    for dependency in &input.dependencies {
        if package_path(dependency, "1").is_none()
            || dependency.eq_ignore_ascii_case(&input.package)
            || !dependencies.insert(dependency.to_ascii_lowercase())
        {
            return Err(Failure::Malformed);
        }
    }
    crate::backup::verify_artifact(artifact, &input.artifact, 1024 * 1024 * 1024)
        .map_err(|_| Failure::EvidenceChanged)?;
    let schema = "1.6.0";
    let common = format!(
        "PackageIdentifier: {}\nPackageVersion: {}\n",
        input.package, input.version
    );
    let footer = |kind: &str| format!("ManifestType: {kind}\nManifestVersion: {schema}\n");
    let mut installer = format!(
        "{common}Installers:\n  - Architecture: x64\n    InstallerType: zip\n    NestedInstallerType: portable\n    NestedInstallerFiles:\n"
    );
    for row in &input.executables {
        installer.push_str(&format!(
            "      - RelativeFilePath: {}\n        PortableCommandAlias: {}\n",
            row.executable, row.alias
        ));
    }
    if !input.dependencies.is_empty() {
        installer.push_str("    Dependencies:\n      PackageDependencies:\n");
        for dependency in &input.dependencies {
            installer.push_str(&format!("        - PackageIdentifier: {dependency}\n"));
        }
    }
    installer.push_str(&format!(
        "    InstallerUrl: https://github.com/{}/releases/download/v{}/{}\n    InstallerSha256: {}\n{}",
        input.repository,
        input.version,
        input.asset_name,
        input.artifact.sha256.to_ascii_uppercase(),
        footer("installer")
    ));
    let locale = format!(
        "{common}PackageLocale: en-US\nPublisher: {publisher}\nPackageName: {name}\nLicense: {license}\nShortDescription: {description}\n{}",
        footer("defaultLocale")
    );
    let version = format!("{common}DefaultLocale: en-US\n{}", footer("version"));
    let files = std::collections::BTreeMap::from([
        (format!("{}.yaml", input.package), version),
        (format!("{}.installer.yaml", input.package), installer),
        (format!("{}.locale.en-US.yaml", input.package), locale),
    ]);
    Ok(serde_json::json!({
        "schema_version":1,
        "completeness":"partial",
        "state":"manual_candidate_review",
        "product":input.product,
        "repository":input.repository,
        "package":input.package,
        "version":input.version,
        "path":path,
        "manifest_version":schema,
        "files":files,
        "local_artifact":input.artifact,
        "local_artifact_bytes_verified":true,
        "archive_layout_verified":false,
        "pe_architecture_verified":false,
        "manifest_schema_verified":false,
        "release_source_authenticated":false,
        "version_order_verified":false,
        "destination_revalidated":false,
        "duplicate_absence_proven":false,
        "installation_verified":false,
        "submission_authorized":false,
        "remote_mutation":false
    }))
}

/// Run the existing generators and authenticated release verifier in one
/// read-only session. Caller supplies an explicit private, quiescent staging
/// directory; no external JSON report is accepted as provider evidence.
impl Github {
    pub fn verified_package_preview(
        &self,
        kind: &str,
        release_id: u64,
        asset_id: u64,
        files: (&std::path::Path, &std::path::Path),
        bytes: &[u8],
    ) -> Result<serde_json::Value, Failure> {
        if bytes.len() > 512 * 1024 || release_id == 0 || asset_id == 0 {
            return Err(Failure::Malformed);
        }
        let (artifact, sums) = files;
        let preview = match kind {
            "scoop" => scoop_update_preview(bytes, artifact),
            "scoop-new" => scoop_first_add_preview(bytes, artifact),
            "brew-new" => brew_first_add_preview(bytes, artifact),
            "brew" => brew_update_preview(bytes, artifact),
            "winget" => winget_preview(bytes, artifact),
            _ => return Err(Failure::InvalidPath),
        }?;
        let input: serde_json::Value =
            serde_json::from_slice(bytes).map_err(|_| Failure::Malformed)?;
        let repo: crate::inventory::RepoId =
            serde_json::from_value(preview["product"].clone()).map_err(|_| Failure::Malformed)?;
        let repository = preview["repository"].as_str().ok_or(Failure::Malformed)?;
        let version = preview["version"].as_str().ok_or(Failure::Malformed)?;
        let name = input["asset_name"].as_str().ok_or(Failure::Malformed)?;
        let evidence = self.release_asset_report(
            &repo,
            repository,
            release_id,
            asset_id,
            name,
            (artifact, sums),
        )?;
        validate_preview_binding(&preview, &evidence)?;
        let digest: crate::backup::ArtifactDigest =
            serde_json::from_value(preview["local_artifact"].clone())
                .map_err(|_| Failure::Malformed)?;
        crate::backup::verify_artifact(artifact, &digest, 1024 * 1024 * 1024)
            .map_err(|_| Failure::EvidenceChanged)?;
        Ok(serde_json::json!({
            "schema_version":1,
            "completeness":"partial",
            "channel":kind,
            "version":version,
            "preview":preview,
            "release_evidence":evidence,
            "release_asset_binding_verified":true,
            "archive_layout_verified":false,
            "destination_revalidated":false,
            "duplicate_absence_proven":false,
            "installation_verified":false,
            "submission_authorized":false,
            "remote_mutation":false
        }))
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct MultiReleasePlan {
    schema_version: u32,
    asset_ids: std::collections::BTreeMap<String, u64>,
    preview: serde_json::Value,
}

fn multi_release_ids(plan: &MultiReleasePlan, input: &BrewMulti) -> Result<(), Failure> {
    let ids: std::collections::BTreeSet<_> = plan.asset_ids.values().copied().collect();
    if plan.schema_version != 1
        || !(2..=4).contains(&input.platforms.len())
        || plan.asset_ids.len() != input.platforms.len()
        || ids.len() != plan.asset_ids.len()
        || ids.contains(&0)
        || input
            .platforms
            .iter()
            .any(|p| !plan.asset_ids.contains_key(&p.target))
    {
        return Err(Failure::Malformed);
    }
    Ok(())
}

fn multi_release_binding(
    release: &serde_json::Value,
    evidence: &serde_json::Value,
    name: &str,
    id: u64,
) -> Result<(), Failure> {
    if release["release"] != evidence["release"]
        || release["repository"] != evidence["repository"]
        || release["repository_path"] != evidence["repository_path"]
        || evidence["asset"]["id"].as_u64() != Some(id)
        || evidence["asset"]["name"].as_str() != Some(name)
        || !release["assets"]
            .as_array()
            .is_some_and(|rows| rows.contains(&evidence["asset"]))
    {
        return Err(Failure::EvidenceChanged);
    }
    let checksum = release["assets"]
        .as_array()
        .and_then(|rows| rows.iter().find(|row| row["name"] == "SHA256SUMS.txt"))
        .ok_or(Failure::EvidenceChanged)?;
    if evidence["checksums_asset_id"] != checksum["id"]
        || evidence["checksums_digest"] != checksum["digest"]
    {
        return Err(Failure::EvidenceChanged);
    }
    Ok(())
}

impl Github {
    /// Authenticate all platform artifacts against one release observation.
    pub fn verified_brew_multi(
        &self,
        release_id: u64,
        sums: &std::path::Path,
        bytes: &[u8],
    ) -> Result<serde_json::Value, Failure> {
        if bytes.len() > 512 * 1024 || release_id == 0 || !sums.is_absolute() {
            return Err(Failure::Malformed);
        }
        let plan: MultiReleasePlan =
            serde_json::from_slice(bytes).map_err(|_| Failure::Malformed)?;
        let config = serde_json::to_vec(&plan.preview).map_err(|_| Failure::Malformed)?;
        let input: BrewMulti = serde_json::from_slice(&config).map_err(|_| Failure::Malformed)?;
        multi_release_ids(&plan, &input)?;
        let preview = brew_multi_preview(&config)?;
        let before = self.release_report(&input.product, &input.repository, release_id)?;
        let mut evidence_rows = Vec::new();
        for asset in &input.platforms {
            let asset_id = plan.asset_ids[&asset.target];
            let evidence = self.release_asset_report(
                &input.product,
                &input.repository,
                release_id,
                asset_id,
                &asset.asset_name,
                (&asset.path, sums),
            )?;
            let binding = serde_json::json!({
                "product":input.product,"repository":input.repository,
                "version":input.version,"local_artifact":asset.artifact
            });
            validate_preview_binding(&binding, &evidence)?;
            multi_release_binding(&before, &evidence, &asset.asset_name, asset_id)?;
            evidence_rows.push(serde_json::json!({
                "target":asset.target,"evidence":evidence
            }));
        }
        let after = self.release_report(&input.product, &input.repository, release_id)?;
        if !crate::forge_capture::same_release_observation(&before, &after)
            || preview != brew_multi_preview(&config)?
        {
            return Err(Failure::EvidenceChanged);
        }
        Ok(serde_json::json!({
            "schema_version":1,"completeness":"partial","channel":"brew-multi",
            "preview":preview,"release":before,"platform_evidence":evidence_rows,
            "release_asset_bindings_verified":true,"release_observations_agree":true,
            "archive_layout_verified":false,"destination_revalidated":false,
            "duplicate_absence_proven":false,"installation_verified":false,
            "submission_authorized":false,"remote_mutation":false
        }))
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Destination {
    repository: crate::inventory::RepoId,
    path: String,
    branch: String,
    file: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PackagePlan {
    schema_version: u32,
    destination: Destination,
    preview: serde_json::Value,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct MultiDestinationPlan {
    schema_version: u32,
    destination: Destination,
    release_plan: serde_json::Value,
}

fn multi_destination_matches(destination: &Destination) -> bool {
    destination.repository.host() == "github.com"
        && crate::inventory::valid_path(&destination.path)
        && crate::forge_capture::valid_package_target(&destination.branch, &destination.file)
        && destination.file.starts_with("Formula/")
        && destination.file.ends_with(".rb")
}

fn reconcile_destination(
    preview: &serde_json::Value,
    before: &serde_json::Value,
    after: &serde_json::Value,
    destination: &Destination,
) -> Result<&'static str, Failure> {
    let state = destination_review_state(preview, before, destination)?;
    let final_state = destination_review_state(preview, after, destination)?;
    let keys = [
        "repository",
        "path",
        "branch",
        "base_commit",
        "file",
        "git_blob_sha",
        "file_sha256",
        "overlapping_open_pull_numbers",
        "open_pull_count_observed",
        "open_pull_bindings_sha256",
    ];
    if state != final_state || keys.iter().any(|key| before[*key] != after[*key]) {
        return Err(Failure::EvidenceChanged);
    }
    Ok(state)
}

impl Github {
    /// Verify the complete release first, then reconcile the actual selected
    /// formula and its open PR bindings. No imported evidence is accepted.
    pub fn brew_multi_plan(
        &self,
        release_id: u64,
        sums: &std::path::Path,
        bytes: &[u8],
    ) -> Result<serde_json::Value, Failure> {
        if bytes.len() > 512 * 1024 {
            return Err(Failure::Oversized);
        }
        let plan: MultiDestinationPlan =
            serde_json::from_slice(bytes).map_err(|_| Failure::Malformed)?;
        let destination = &plan.destination;
        if plan.schema_version != 1 || !multi_destination_matches(destination) {
            return Err(Failure::InvalidPath);
        }
        let config = serde_json::to_vec(&plan.release_plan).map_err(|_| Failure::Malformed)?;
        let mut verified = self.verified_brew_multi(release_id, sums, &config)?;
        let observe = || {
            self.package_target_report(
                &destination.repository,
                &destination.path,
                &destination.branch,
                &destination.file,
            )
        };
        let before = observe()?;
        let after = observe()?;
        let state = reconcile_destination(&verified["preview"], &before, &after, destination)?;
        // Never expose a ready-to-copy candidate in a blocked destination plan.
        if state != "manual_candidate_review" {
            verified["preview"]["candidate"] = serde_json::Value::Null;
        }
        Ok(serde_json::json!({
            "schema_version":1,"completeness":"partial","state":state,
            "verified_preview":verified,"destination":after,
            "existing_definition_binding_verified":true,
            "destination_observations_agree":true,
            "duplicate_absence_proven":false,"installation_verified":false,
            "submission_authorized":false,"remote_mutation":false
        }))
    }
}

impl Github {
    /// First-add Scoop candidate review, gated by fresh release and destination
    /// evidence. Never return a candidate for a known collision or overlap.
    pub fn first_add_plan(
        &self,
        kind: &str,
        release_id: u64,
        asset_id: u64,
        files: (&std::path::Path, &std::path::Path),
        bytes: &[u8],
    ) -> Result<serde_json::Value, Failure> {
        if bytes.len() > 128 * 1024 || !matches!(kind, "scoop-new" | "brew-new") {
            return Err(Failure::Malformed);
        }
        let plan: PackagePlan = serde_json::from_slice(bytes).map_err(|_| Failure::Malformed)?;
        let destination = &plan.destination;
        if plan.schema_version != 1
            || !crate::inventory::valid_path(&destination.path)
            || destination.repository.host() != "github.com"
            || !crate::forge_capture::valid_package_target(&destination.branch, &destination.file)
            || (kind == "scoop-new" && !destination.file.starts_with("bucket/"))
            || (kind == "brew-new" && !destination.file.starts_with("Casks/"))
        {
            return Err(Failure::InvalidPath);
        }
        let config = serde_json::to_vec(&plan.preview).map_err(|_| Failure::Malformed)?;
        let mut result =
            self.verified_package_preview(kind, release_id, asset_id, files, &config)?;
        if result["preview"]["file"].as_str() != Some(destination.file.as_str()) {
            return Err(Failure::EvidenceChanged);
        }
        let review = self.package_first_add_report(
            &destination.repository,
            &destination.path,
            &destination.branch,
            &destination.file,
        )?;
        let state = review["state"].as_str().ok_or(Failure::Malformed)?;
        let candidate_retained = state == "manual_first_add_review_required";
        if !candidate_retained {
            result["preview"]["candidate"] = serde_json::Value::Null;
        }
        Ok(serde_json::json!({
            "schema_version":1,
            "completeness":"partial",
            "state":state,
            "verified_preview":result,
            "first_add_review":review,
            "candidate_retained":candidate_retained,
            "duplicate_absence_proven":false,
            "installation_verified":false,
            "submission_authorized":false,
            "remote_mutation":false
        }))
    }

    /// WinGet review uses the official fixed repository and exact version
    /// directory; no imported destination or provider report is accepted.
    pub fn winget_plan_report(
        &self,
        release_id: u64,
        asset_id: u64,
        files: (&std::path::Path, &std::path::Path),
        bytes: &[u8],
    ) -> Result<serde_json::Value, Failure> {
        if bytes.len() > 64 * 1024 || release_id == 0 || asset_id == 0 {
            return Err(Failure::Malformed);
        }
        let input: WinGetPreview = serde_json::from_slice(bytes).map_err(|_| Failure::Malformed)?;
        let before = self.winget_presence_report(&input.package, &input.version)?;
        let result = self.verified_package_preview("winget", release_id, asset_id, files, bytes)?;
        let overlaps = self.winget_overlap_report(&input.package, &input.version)?;
        let after = self.winget_presence_report(&input.package, &input.version)?;
        let mut report = winget_destination_review(result, &before, &after)?;
        apply_winget_overlap_review(&mut report, overlaps)?;
        Ok(report)
    }

    /// Existing custom tap/bucket update review only. Both provider observations
    /// are made within this call; no imported verification flags are trusted.
    pub fn package_plan_report(
        &self,
        kind: &str,
        release_id: u64,
        asset_id: u64,
        files: (&std::path::Path, &std::path::Path),
        bytes: &[u8],
    ) -> Result<serde_json::Value, Failure> {
        if bytes.len() > 512 * 1024 || !matches!(kind, "scoop" | "brew") {
            return Err(Failure::Malformed);
        }
        let plan: PackagePlan = serde_json::from_slice(bytes).map_err(|_| Failure::Malformed)?;
        if plan.schema_version != 1 {
            return Err(Failure::Malformed);
        }
        let destination = &plan.destination;
        if !crate::inventory::valid_path(&destination.path)
            || destination.repository.host() != "github.com"
            || !crate::forge_capture::valid_package_target(&destination.branch, &destination.file)
            || !destination_kind_matches(kind, &destination.file, &plan.preview)
        {
            return Err(Failure::InvalidPath);
        }
        let config = serde_json::to_vec(&plan.preview).map_err(|_| Failure::Malformed)?;
        let result = self.verified_package_preview(kind, release_id, asset_id, files, &config)?;
        let before = self.package_target_report(
            &destination.repository,
            &destination.path,
            &destination.branch,
            &destination.file,
        )?;
        let after = self.package_target_report(
            &destination.repository,
            &destination.path,
            &destination.branch,
            &destination.file,
        )?;
        let state = reconcile_destination(&result["preview"], &before, &after, destination)?;
        let mut result = result;
        let candidate_retained = retain_update_candidate(&mut result, state);
        Ok(serde_json::json!({
            "schema_version":1,
            "completeness":"partial",
            "state":state,
            "verified_preview":result,
            "destination":after,
            "candidate_retained":candidate_retained,
            "existing_definition_binding_verified":true,
            "destination_observations_agree":true,
            "duplicate_absence_proven":false,
            "installation_verified":false,
            "submission_authorized":false,
            "remote_mutation":false
        }))
    }
}

fn retain_update_candidate(result: &mut serde_json::Value, state: &str) -> bool {
    if state != "manual_candidate_review" {
        result["preview"]["candidate"] = serde_json::Value::Null;
    }
    !result["preview"]["candidate"].is_null()
}

fn apply_winget_overlap_review(
    report: &mut serde_json::Value,
    overlaps: serde_json::Value,
) -> Result<(), Failure> {
    if report["destination"]["path"].as_str().is_none()
        || report["destination"]["path"] != overlaps["path"]
        || overlaps["search_bindings_rechecked"] != true
    {
        return Err(Failure::EvidenceChanged);
    }
    let hits = overlaps["matching_pulls"]
        .as_array()
        .ok_or(Failure::Malformed)?;
    let incomplete = overlaps["incomplete_file_lists"]
        .as_array()
        .ok_or(Failure::Malformed)?;
    let partial = overlaps["search_incomplete"]
        .as_bool()
        .ok_or(Failure::Malformed)?;
    if report["candidate_retained"] == true {
        let state = if !hits.is_empty() {
            Some("historical_overlap_review_required")
        } else if partial || !incomplete.is_empty() {
            Some("incomplete_history_review_required")
        } else {
            None
        };
        if let Some(state) = state {
            report["state"] = state.into();
            report["candidate_retained"] = false.into();
            report["verified_preview"]["preview"]["files"] = serde_json::Value::Null;
        }
    }
    report["overlap_evidence"] = overlaps;
    Ok(())
}

fn winget_destination_review(
    mut result: serde_json::Value,
    before: &serde_json::Value,
    after: &serde_json::Value,
) -> Result<serde_json::Value, Failure> {
    if before != after
        || after["repository_id"] != 197275551_u64
        || result["preview"]["package"] != after["package"]
        || result["preview"]["version"] != after["version"]
        || result["preview"]["path"] != after["path"]
        || result["release_asset_binding_verified"] != true
    {
        return Err(Failure::EvidenceChanged);
    }
    let state = match after["state"].as_str() {
        Some("version_directory_present") => "existing_version_review_required",
        Some("path_collision_review_required") => "path_collision_review_required",
        Some("version_path_absent_at_pinned_base") => "manual_version_review_required",
        _ => return Err(Failure::Malformed),
    };
    let retained = state == "manual_version_review_required";
    if !retained {
        result["preview"]["files"] = serde_json::Value::Null;
    }
    Ok(serde_json::json!({
        "schema_version":1,
        "completeness":"partial",
        "state":state,
        "verified_preview":result,
        "destination":after,
        "destination_observations_agree":true,
        "candidate_retained":retained,
        "open_pull_coverage_complete":false,
        "historical_pull_coverage_complete":false,
        "duplicate_absence_proven":false,
        "version_order_verified":false,
        "manifest_schema_verified":false,
        "installation_verified":false,
        "submission_authorized":false,
        "remote_mutation":false
    }))
}

fn destination_kind_matches(kind: &str, file: &str, preview: &serde_json::Value) -> bool {
    match kind {
        "scoop" => file.starts_with("bucket/") && file.ends_with(".json"),
        "brew" => match preview["kind"].as_str() {
            Some("cask") => preview["identity"]
                .as_str()
                .is_some_and(|identity| file == format!("Casks/{identity}.rb")),
            Some("formula") => file.starts_with("Formula/") || !file.contains('/'),
            _ => false,
        },
        _ => false,
    }
}

fn destination_review_state(
    preview: &serde_json::Value,
    evidence: &serde_json::Value,
    destination: &Destination,
) -> Result<&'static str, Failure> {
    let expected = serde_json::to_value(&destination.repository).map_err(|_| Failure::Malformed)?;
    let digest = preview["existing_sha256"]
        .as_str()
        .ok_or(Failure::Malformed)?;
    if evidence["repository"] != expected
        || evidence["path"] != destination.path
        || evidence["branch"] != destination.branch
        || evidence["file"] != destination.file
        || evidence["file_sha256"].as_str() != Some(digest)
        || evidence["open_pull_bindings_rechecked"] != true
    {
        return Err(Failure::EvidenceChanged);
    }
    let overlaps = evidence["overlapping_open_pull_numbers"]
        .as_array()
        .ok_or(Failure::Malformed)?;
    if !overlaps.is_empty() {
        return Ok("overlapping_pull_review_required");
    }
    match preview["state"].as_str() {
        Some("manual_candidate_review") => Ok("manual_candidate_review"),
        Some("unchanged") => Ok("unchanged"),
        Some("downgrade_refused") => Ok("downgrade_refused"),
        Some("same_version_checksum_conflict") => Ok("same_version_checksum_conflict"),
        _ => Err(Failure::Malformed),
    }
}

fn validate_preview_binding(
    preview: &serde_json::Value,
    evidence: &serde_json::Value,
) -> Result<(), Failure> {
    let version = preview["version"].as_str().ok_or(Failure::Malformed)?;
    let digest = preview["local_artifact"]["sha256"]
        .as_str()
        .ok_or(Failure::Malformed)?;
    let repo: crate::inventory::RepoId =
        serde_json::from_value(preview["product"].clone()).map_err(|_| Failure::Malformed)?;
    let repository = preview["repository"].as_str().ok_or(Failure::Malformed)?;
    let size = preview["local_artifact"]["bytes"]
        .as_u64()
        .ok_or(Failure::Malformed)?;
    if repo.host() != "github.com"
        || !crate::inventory::valid_path(repository)
        || version.is_empty()
        || digest.len() != 64
        || !digest.bytes().all(|b| b.is_ascii_hexdigit())
    {
        return Err(Failure::Malformed);
    }
    let tag = format!("v{version}");
    let provider_digest = format!("sha256:{digest}");
    if preview["product"] != evidence["repository"]
        || preview["repository"] != evidence["repository_path"]
        || evidence["release"]["tag_name"].as_str() != Some(tag.as_str())
        || evidence["asset"]["size"].as_u64() != Some(size)
        || evidence["asset"]["digest"].as_str() != Some(provider_digest.as_str())
        || evidence["asset_bytes_verified"] != true
        || evidence["checksum_list_verified"] != true
        || evidence["release_metadata_rechecked"] != true
    {
        return Err(Failure::EvidenceChanged);
    }
    Ok(())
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
    fn scoop_malformed_architecture_never_inherits_a_global_checksum() {
        let mut data = serde_json::json!({
            "version":"1.2.3","url":"https://example.invalid/global",
            "hash":"a".repeat(64),
            "architecture":{"64bit":{"url":"https://example.invalid/x64","hash":null}}
        });
        let report = scoop_summary(data.to_string().as_bytes()).unwrap();
        assert_eq!(
            report["architectures"][0]["declared_sha256"],
            serde_json::Value::Null
        );
        for value in [
            serde_json::Value::Null,
            serde_json::json!([]),
            serde_json::json!({"64bit":null}),
            serde_json::json!({"64bit":"bad"}),
        ] {
            data["architecture"] = value;
            assert_eq!(
                scoop_summary(data.to_string().as_bytes()),
                Err(Failure::Malformed)
            );
        }
        data["architecture"] = serde_json::json!({"64bit":{"url":"https://example.invalid/x64"}});
        let report = scoop_summary(data.to_string().as_bytes()).unwrap();
        assert_eq!(
            report["architectures"][0]["declared_sha256"],
            serde_json::Value::Null
        );
        assert_eq!(report["architectures"][0]["single_url_declared"], true);
        data["architecture"] = serde_json::json!({"64bit":{"url":" https://example.invalid/x64"}});
        let report = scoop_summary(data.to_string().as_bytes()).unwrap();
        assert_eq!(
            report["architectures"][0]["declared_sha256"],
            serde_json::Value::Null
        );
        assert_eq!(report["architectures"][0]["single_url_declared"], false);
        data["version"] = " 1.2.3 ".into();
        assert_eq!(
            scoop_summary(data.to_string().as_bytes()),
            Err(Failure::Malformed)
        );
    }

    #[test]
    fn scoop_false_current_and_autoupdate_declarations_never_prove_installation() {
        use crate::obligations::{
            evaluate, Arch, Artifact, Channel, Mapping, Observation, Publication, Reason, Release,
            State, Submission,
        };
        let product = crate::inventory::RepoId::new("github.com", 42).unwrap();
        let mapping = Mapping {
            product: product.clone(),
            channel: Channel::Scoop,
            package: "fixture".into(),
            arch: Arch::X64,
            stable_only: true,
            automatic: true,
        };
        let release = Release {
            product,
            version: "2.0.0".into(),
            prerelease: false,
            artifact: Artifact {
                arch: Arch::X64,
                sha256: "b".repeat(64),
            },
        };
        let mut data = serde_json::json!({
            "version":"2.0.0",
            "architecture":{"64bit":{"url":"https://example.invalid/fixture.zip","hash":"a".repeat(64)}},
            "autoupdate":{"url":"inert-$version"},
            "checkver":"inert"
        });
        let summary =
            |data: &serde_json::Value| scoop_summary(&serde_json::to_vec(data).unwrap()).unwrap();
        let projected = summary(&data);
        assert_eq!(projected["publication_verified"], false);
        assert_eq!(projected["installation_verified"], false);
        assert_eq!(projected["autoupdate_declared"], true);
        let mut observed = Observation {
            channel: Channel::Scoop,
            package: "fixture".into(),
            observed_at: 95,
            publication: Publication::Published {
                version: projected["version"].as_str().unwrap().into(),
                artifact: Some(Artifact {
                    arch: Arch::X64,
                    sha256: projected["architectures"][0]["declared_sha256"]
                        .as_str()
                        .unwrap()
                        .into(),
                }),
            },
            submission: Submission::NoneConfirmed,
            install: None,
            auto_wait_until: Some(120),
            manual_exception: false,
        };
        let decision = evaluate(&mapping, &release, &observed, 100, 20);
        assert_eq!(decision.state, State::Blocked);
        assert_eq!(decision.reason, Reason::ChecksumMismatch);
        data["version"] = "1.0.0".into();
        let projected = summary(&data);
        if let Publication::Published { version, .. } = &mut observed.publication {
            *version = projected["version"].as_str().unwrap().into();
        }
        assert_eq!(
            evaluate(&mapping, &release, &observed, 100, 20).state,
            State::AwaitingAutomation
        );
        assert_eq!(
            evaluate(&mapping, &release, &observed, 120, 30).state,
            State::Drift
        );
        observed.submission = Submission::Unknown;
        assert_eq!(
            evaluate(&mapping, &release, &observed, 100, 20).state,
            State::Unknown
        );

        for url in [
            serde_json::json!(["https://example.invalid/a", "https://example.invalid/b"]),
            serde_json::Value::Null,
            serde_json::json!(""),
            serde_json::json!(42),
        ] {
            data["architecture"]["64bit"]["url"] = url;
            let report = summary(&data);
            assert_eq!(
                report["architectures"][0]["declared_sha256"],
                serde_json::Value::Null
            );
            assert_eq!(report["architectures"][0]["single_url_declared"], false);
            assert_eq!(report["publication_verified"], false);
            assert_eq!(report["installation_verified"], false);
        }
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

    #[test]
    fn multi_destination_reconciliation_preserves_conflicts_and_detects_drift() {
        let destination = Destination {
            repository: crate::inventory::RepoId::new("github.com", 42).unwrap(),
            path: "fixture/tap".into(),
            branch: "main".into(),
            file: "Formula/fixture.rb".into(),
        };
        assert!(multi_destination_matches(&destination));
        let preview = serde_json::json!({
            "existing_sha256":"fixture-hash","state":"manual_candidate_review"
        });
        let before = serde_json::json!({
            "repository":destination.repository,"path":destination.path,
            "branch":destination.branch,"file":destination.file,
            "file_sha256":"fixture-hash","base_commit":"fixture-base",
            "git_blob_sha":"fixture-blob","open_pull_bindings_rechecked":true,
            "overlapping_open_pull_numbers":[],"open_pull_count_observed":0,
            "open_pull_bindings_sha256":"fixture-bindings"
        });
        assert_eq!(
            reconcile_destination(&preview, &before, &before, &destination),
            Ok("manual_candidate_review")
        );
        let mut after = before.clone();
        after["open_pull_bindings_sha256"] = "different".into();
        assert_eq!(
            reconcile_destination(&preview, &before, &after, &destination),
            Err(Failure::EvidenceChanged)
        );
        after["overlapping_open_pull_numbers"] = serde_json::json!([7]);
        assert_eq!(
            reconcile_destination(&preview, &after, &after, &destination),
            Ok("overlapping_pull_review_required")
        );
    }

    #[test]
    fn multi_release_binding_rejects_cross_release_and_checksum_drift() {
        let asset = serde_json::json!({"id":7,"name":"fixture.tar.gz","digest":"sha256:asset"});
        let sums = serde_json::json!({"id":8,"name":"SHA256SUMS.txt","digest":"sha256:sums"});
        let release = serde_json::json!({
            "repository":{"host":"github.com","provider_id":42},
            "repository_path":"fixture/repo","release":{"id":3,"tag_name":"v1.0.0"},
            "assets":[asset,sums]
        });
        let mut evidence = serde_json::json!({
            "repository":release["repository"],"repository_path":release["repository_path"],
            "release":release["release"],"asset":asset,
            "checksums_asset_id":8,"checksums_digest":"sha256:sums"
        });
        assert!(multi_release_binding(&release, &evidence, "fixture.tar.gz", 7).is_ok());
        assert!(multi_release_binding(&release, &evidence, "fixture.tar.gz", 9).is_err());
        evidence["release"]["id"] = 4.into();
        assert!(multi_release_binding(&release, &evidence, "fixture.tar.gz", 7).is_err());
        evidence["release"] = release["release"].clone();
        evidence["checksums_digest"] = "sha256:changed".into();
        assert!(multi_release_binding(&release, &evidence, "fixture.tar.gz", 7).is_err());
    }

    #[test]
    fn brew_multi_requires_all_platforms_and_distinct_verified_bytes() {
        let root = tempfile::tempdir().unwrap();
        let arm = root.path().join("arm.tar.gz");
        let linux = root.path().join("linux.tar.gz");
        std::fs::write(&arm, b"arm fixture").unwrap();
        std::fs::write(&linux, b"linux fixture").unwrap();
        let old_hash = "a".repeat(64);
        let definition = format!(
            "class Fixture < Formula\n  version \"1.0.0\"\n  on_macos do\n    on_arm do\n      url \"https://github.com/fixture/repo/releases/download/v1.0.0/repo-aarch64-apple-darwin.tar.gz\"\n      sha256 \"{old_hash}\"\n    end\n  end\n  on_linux do\n    on_intel do\n      url \"https://github.com/fixture/repo/releases/download/v1.0.0/repo-x86_64-unknown-linux-gnu.tar.gz\"\n      sha256 \"{old_hash}\"\n    end\n  end\nend\n"
        );
        let mut input = serde_json::json!({
            "schema_version":1,"product":{"host":"github.com","provider_id":42},
            "repository":"fixture/repo","identity":"Fixture","version":"1.1.0",
            "existing_sha256":sha256_hex(definition.as_bytes()),"existing_definition":definition,
            "platforms":[
                {"target":"aarch64-apple-darwin","asset_name":"repo-aarch64-apple-darwin.tar.gz",
                 "path":arm,"artifact":{"bytes":11,"sha256":sha256_hex(b"arm fixture")}},
                {"target":"x86_64-unknown-linux-gnu","asset_name":"repo-x86_64-unknown-linux-gnu.tar.gz",
                 "path":linux,"artifact":{"bytes":13,"sha256":sha256_hex(b"linux fixture")}}
            ]
        });
        let result = brew_multi_preview(input.to_string().as_bytes()).unwrap();
        assert_eq!(result["state"], "manual_candidate_review");
        assert_eq!(result["platforms"].as_array().unwrap().len(), 2);
        assert_eq!(result["submission_authorized"], false);
        assert_eq!(result["release_source_authenticated"], false);
        let candidate = result["candidate"].as_str().unwrap();
        assert_eq!(candidate.matches("/v1.1.0/").count(), 2);
        assert!(candidate.contains(&sha256_hex(b"arm fixture")));
        assert!(candidate.contains(&sha256_hex(b"linux fixture")));
        input["platforms"][1]["artifact"]["sha256"] = "b".repeat(64).into();
        assert!(brew_multi_preview(input.to_string().as_bytes()).is_err());
        input["platforms"][1]["artifact"]["sha256"] = sha256_hex(b"linux fixture").into();
        input["platforms"].as_array_mut().unwrap().pop();
        assert!(brew_multi_preview(input.to_string().as_bytes()).is_err());
    }

    #[test]
    fn brew_preview_preserves_ruby_and_reports_stale_test_references() {
        let root = tempfile::tempdir().unwrap();
        let artifact = root.path().join("fixture.tar.gz");
        std::fs::write(&artifact, b"not an archive").unwrap();
        let digest = crate::backup::hash_artifact(&artifact, 1024).unwrap();
        let definition = format!(
            "class Fixture < Formula\n  version \"1.0.0\"\n  url \"https://github.com/fixture/product/releases/download/v1.0.0/fixture.tar.gz\"\n  sha256 \"{}\"\n  test do\n    assert_match \"fixture 1.0.0\", shell_output(\"fixture --version\")\n  end\nend\n",
            "a".repeat(64)
        );
        let mut input = serde_json::json!({
            "schema_version":1,"product":{"host":"github.com","provider_id":42},
            "repository":"fixture/product","kind":"formula","identity":"Fixture",
            "version":"1.0.1","asset_name":"fixture.tar.gz","artifact":digest,
            "existing_sha256":sha256_hex(definition.as_bytes()),
            "existing_definition":definition
        });
        let run = |input: &serde_json::Value| {
            brew_update_preview(input.to_string().as_bytes(), &artifact)
        };
        let report = run(&input).unwrap();
        assert_eq!(report["state"], "manual_candidate_review");
        assert_eq!(report["other_old_version_references"], 1);
        assert_eq!(report["ruby_executed"], false);
        assert_eq!(report["submission_authorized"], false);
        let candidate = report["candidate"].as_str().unwrap();
        assert!(candidate.contains("/v1.0.1/fixture.tar.gz"));
        assert!(candidate.contains("assert_match \"fixture 1.0.0\""));
        input["version"] = "0.9.9".into();
        assert_eq!(run(&input).unwrap()["state"], "downgrade_refused");
        input["existing_sha256"] = "b".repeat(64).into();
        assert_eq!(run(&input), Err(Failure::EvidenceChanged));
    }

    #[test]
    fn winget_preview_binds_three_files_and_refuses_duplicate_aliases() {
        let root = tempfile::tempdir().unwrap();
        let artifact = root.path().join("fixture.zip");
        std::fs::write(&artifact, b"not an archive").unwrap();
        let digest = crate::backup::hash_artifact(&artifact, 1024).unwrap();
        let mut input = serde_json::json!({
            "schema_version":1,"product":{"host":"github.com","provider_id":42},
            "repository":"fixture/product","package":"Fixture.Product","version":"1.0.1",
            "asset_name":"fixture.zip","artifact":digest,"publisher":"Fixture",
            "name":"Fixture","license":"MIT","description":"Fixture: portable",
            "executables":[{"executable":"fixture.exe","alias":"fixture"}],
            "dependencies":["Microsoft.VCRedist"]
        });
        let run =
            |input: &serde_json::Value| winget_preview(input.to_string().as_bytes(), &artifact);
        let report = run(&input).unwrap();
        assert_eq!(report["files"].as_object().unwrap().len(), 3);
        assert_eq!(report["path"], "manifests/f/Fixture/Product/1.0.1");
        assert_eq!(report["manifest_schema_verified"], false);
        assert_eq!(report["submission_authorized"], false);
        let installer = report["files"]["Fixture.Product.installer.yaml"]
            .as_str()
            .unwrap();
        assert!(installer.contains("Architecture: x64"));
        assert!(installer.contains("/v1.0.1/fixture.zip"));
        input["executables"]
            .as_array_mut()
            .unwrap()
            .push(serde_json::json!({
                "executable":"other.exe","alias":"FIXTURE"
            }));
        assert_eq!(run(&input), Err(Failure::Malformed));
        input["executables"].as_array_mut().unwrap().pop();
        input["artifact"]["sha256"] = "a".repeat(64).into();
        assert_eq!(run(&input), Err(Failure::EvidenceChanged));
    }

    #[test]
    fn verified_preview_binding_rejects_release_and_asset_drift() {
        let preview = serde_json::json!({
            "product":{"host":"github.com","provider_id":42},
            "repository":"fixture/product","version":"1.2.3",
            "local_artifact":{"bytes":12,"sha256":"a".repeat(64)}
        });
        let evidence = serde_json::json!({
            "repository":preview["product"],"repository_path":"fixture/product",
            "release":{"tag_name":"v1.2.3"},
            "asset":{"size":12,"digest":format!("sha256:{}", "a".repeat(64))},
            "asset_bytes_verified":true,"checksum_list_verified":true,
            "release_metadata_rechecked":true
        });
        assert!(validate_preview_binding(&preview, &evidence).is_ok());
        for (key, value) in [
            ("repository_path", serde_json::json!("fixture/other")),
            ("release", serde_json::json!({"tag_name":"v1.2.4"})),
            (
                "asset",
                serde_json::json!({"size":13,"digest":format!("sha256:{}", "a".repeat(64))}),
            ),
            ("checksum_list_verified", serde_json::json!(false)),
        ] {
            let mut changed = evidence.clone();
            changed[key] = value;
            assert_eq!(
                validate_preview_binding(&preview, &changed),
                Err(Failure::EvidenceChanged)
            );
        }
    }

    #[test]
    fn preview_binding_rejects_missing_identity_size_digest_and_verification_flags() {
        let preview = serde_json::json!({
            "product":{"host":"github.com","provider_id":42},
            "repository":"fixture/product","version":"1.2.3",
            "local_artifact":{"bytes":12,"sha256":"a".repeat(64)}
        });
        let evidence = serde_json::json!({
            "repository":preview["product"],"repository_path":"fixture/product",
            "release":{"tag_name":"v1.2.3"},
            "asset":{"size":12,"digest":format!("sha256:{}", "a".repeat(64))},
            "asset_bytes_verified":true,"checksum_list_verified":true,
            "release_metadata_rechecked":true
        });
        for (field, counterpart) in [("product", "repository"), ("repository", "repository_path")] {
            let mut bad = preview.clone();
            let mut observed = evidence.clone();
            bad.as_object_mut().unwrap().remove(field);
            observed.as_object_mut().unwrap().remove(counterpart);
            assert_eq!(
                validate_preview_binding(&bad, &observed),
                Err(Failure::Malformed)
            );
        }
        let mut bad = preview.clone();
        let mut observed = evidence.clone();
        bad["local_artifact"]["bytes"] = serde_json::Value::Null;
        observed["asset"]["size"] = serde_json::Value::Null;
        assert_eq!(
            validate_preview_binding(&bad, &observed),
            Err(Failure::Malformed)
        );
        bad = preview.clone();
        bad["local_artifact"]["sha256"] = "not-a-hash".into();
        observed = evidence.clone();
        observed["asset"]["digest"] = "sha256:not-a-hash".into();
        assert_eq!(
            validate_preview_binding(&bad, &observed),
            Err(Failure::Malformed)
        );
        for field in [
            "asset_bytes_verified",
            "checksum_list_verified",
            "release_metadata_rechecked",
        ] {
            let mut changed = evidence.clone();
            changed.as_object_mut().unwrap().remove(field);
            assert_eq!(
                validate_preview_binding(&preview, &changed),
                Err(Failure::EvidenceChanged)
            );
        }
        let mut changed = evidence.clone();
        changed["asset"]["digest"] = format!("sha256:{}", "b".repeat(64)).into();
        assert_eq!(
            validate_preview_binding(&preview, &changed),
            Err(Failure::EvidenceChanged)
        );
    }

    #[test]
    fn winget_plan_withholds_candidate_on_overlap_or_incomplete_search() {
        for (hits, incomplete, partial, expected) in [
            (vec![7], vec![], false, "historical_overlap_review_required"),
            (vec![], vec![8], false, "incomplete_history_review_required"),
            (vec![], vec![], true, "incomplete_history_review_required"),
        ] {
            let mut report = serde_json::json!({
                "destination":{"path":"manifests/f/Fixture/Package/1.0"},
                "candidate_retained":true,"verified_preview":{"preview":{"files":[{}]}}
            });
            let overlaps = serde_json::json!({
                "path":report["destination"]["path"],"matching_pulls":hits,
                "incomplete_file_lists":incomplete,"search_incomplete":partial,
                "search_bindings_rechecked":true
            });
            apply_winget_overlap_review(&mut report, overlaps).unwrap();
            assert_eq!(report["state"], expected);
            assert_eq!(report["candidate_retained"], false);
            assert!(report["verified_preview"]["preview"]["files"].is_null());
        }
    }

    #[test]
    fn custom_update_plan_withholds_overlapping_or_blocked_candidates() {
        for candidate in [
            serde_json::json!({"version":"2"}),
            serde_json::json!("formula"),
        ] {
            for state in [
                "overlapping_pull_review_required",
                "unchanged",
                "downgrade_refused",
                "same_version_checksum_conflict",
                "manual_candidate_review",
            ] {
                let mut report = serde_json::json!({"preview":{"candidate":candidate.clone()}});
                let retained = retain_update_candidate(&mut report, state);
                assert_eq!(retained, state == "manual_candidate_review");
                assert_eq!(report["preview"]["candidate"].is_null(), !retained);
            }
        }
    }

    #[test]
    fn destination_review_refuses_stale_definition_and_flags_overlap() {
        let destination: Destination = serde_json::from_value(serde_json::json!({
            "repository":{"host":"github.com","provider_id":51},
            "path":"fixture/tap","branch":"main","file":"Formula/fixture.rb"
        }))
        .unwrap();
        let preview = serde_json::json!({
            "existing_sha256":"a".repeat(64),"state":"manual_candidate_review",
            "kind":"formula","identity":"Fixture"
        });
        assert!(destination_kind_matches(
            "brew",
            &destination.file,
            &preview
        ));
        assert!(!destination_kind_matches(
            "scoop",
            &destination.file,
            &preview
        ));
        assert!(!destination_kind_matches(
            "brew",
            "Casks/fixture.rb",
            &preview
        ));
        let mut evidence = serde_json::json!({
            "repository":destination.repository,"path":destination.path,
            "branch":destination.branch,"file":destination.file,
            "file_sha256":"a".repeat(64),"open_pull_bindings_rechecked":true,
            "overlapping_open_pull_numbers":[7]
        });
        assert_eq!(
            destination_review_state(&preview, &evidence, &destination),
            Ok("overlapping_pull_review_required")
        );
        evidence["overlapping_open_pull_numbers"] = serde_json::json!([]);
        assert_eq!(
            destination_review_state(&preview, &evidence, &destination),
            Ok("manual_candidate_review")
        );
        evidence["file_sha256"] = "b".repeat(64).into();
        assert_eq!(
            destination_review_state(&preview, &evidence, &destination),
            Err(Failure::EvidenceChanged)
        );
    }

    #[test]
    fn scoop_first_add_candidate_refuses_duplicate_executables() {
        let root = tempfile::tempdir().unwrap();
        let artifact = root.path().join("fixture.zip");
        std::fs::write(&artifact, b"fixture").unwrap();
        let digest = crate::backup::hash_artifact(&artifact, 1024).unwrap();
        let mut input = serde_json::json!({
            "schema_version":1,"product":{"host":"github.com","provider_id":42},
            "repository":"fixture/product","package":"fixture","version":"1.0.0",
            "asset_name":"fixture.zip","artifact":digest,"description":"Fixture",
            "license":"MIT","executables":["fixture.exe"]
        });
        let report = scoop_first_add_preview(input.to_string().as_bytes(), &artifact).unwrap();
        assert_eq!(report["file"], "bucket/fixture.json");
        assert_eq!(
            report["candidate"]["bin"],
            serde_json::json!(["fixture.exe"])
        );
        assert_eq!(report["submission_authorized"], false);
        assert_eq!(report["license_verified"], false);
        input["executables"] = serde_json::json!(["fixture.exe", "FIXTURE.exe"]);
        assert_eq!(
            scoop_first_add_preview(input.to_string().as_bytes(), &artifact),
            Err(Failure::Malformed)
        );
    }

    #[test]
    fn brew_first_add_refuses_ruby_interpolation_and_unsafe_app_paths() {
        let root = tempfile::tempdir().unwrap();
        let artifact = root.path().join("fixture.zip");
        std::fs::write(&artifact, b"fixture").unwrap();
        let digest = crate::backup::hash_artifact(&artifact, 1024).unwrap();
        let mut input = serde_json::json!({
            "schema_version":1,"product":{"host":"github.com","provider_id":42},
            "repository":"fixture/product","package":"fixture","version":"1.0.0",
            "asset_name":"fixture.zip","artifact":digest,"name":"Fixture",
            "description":"Desktop fixture","app":"Fixture.app"
        });
        let report = brew_first_add_preview(input.to_string().as_bytes(), &artifact).unwrap();
        assert_eq!(report["file"], "Casks/fixture.rb");
        assert_eq!(report["submission_authorized"], false);
        assert_eq!(report["ruby_executed"], false);
        assert!(report["candidate"]
            .as_str()
            .unwrap()
            .contains("app \"Fixture.app\""));
        input["description"] = "#{system('id')}".into();
        assert_eq!(
            brew_first_add_preview(input.to_string().as_bytes(), &artifact),
            Err(Failure::Malformed)
        );
        input["description"] = "Fixture".into();
        input["app"] = "../Fixture.app".into();
        assert_eq!(
            brew_first_add_preview(input.to_string().as_bytes(), &artifact),
            Err(Failure::Malformed)
        );
    }

    #[test]
    fn winget_destination_review_withholds_existing_and_drifting_candidates() {
        let preview = serde_json::json!({
            "release_asset_binding_verified":true,
            "preview":{"package":"Fixture.Product","version":"1.0.0",
                "path":"manifests/f/Fixture/Product/1.0.0",
                "files":{"Fixture.Product.yaml":"fixture"}}
        });
        let mut evidence = serde_json::json!({
            "repository_id":197275551,"package":"Fixture.Product","version":"1.0.0",
            "path":"manifests/f/Fixture/Product/1.0.0",
            "base_commit":"a".repeat(40),"state":"version_path_absent_at_pinned_base"
        });
        let report = winget_destination_review(preview.clone(), &evidence, &evidence).unwrap();
        assert_eq!(report["candidate_retained"], true);
        assert_eq!(report["open_pull_coverage_complete"], false);
        assert_eq!(report["submission_authorized"], false);
        evidence["state"] = "version_directory_present".into();
        let report = winget_destination_review(preview.clone(), &evidence, &evidence).unwrap();
        assert_eq!(report["candidate_retained"], false);
        assert!(report["verified_preview"]["preview"]["files"].is_null());
        let mut changed = evidence.clone();
        changed["base_commit"] = "b".repeat(40).into();
        assert_eq!(
            winget_destination_review(preview, &evidence, &changed),
            Err(Failure::EvidenceChanged)
        );
    }
}
