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
}
