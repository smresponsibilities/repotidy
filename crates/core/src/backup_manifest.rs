//! Explicit coverage declarations, not restore evidence or authorization.
//! Authenticate the encoded manifest before accepting any declaration.
use crate::backup::ArtifactDigest;
use serde::{Deserialize, Serialize};

const MAX_MANIFEST_BYTES: usize = 64 * 1024;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Component {
    GitObjects,
    WorkingTree,
    GitLocalState,
    Lfs,
    Ledger,
    ReleaseAssets,
    ForgeMetadata,
    Wiki,
}

pub const COMPONENTS: [Component; 8] = [
    Component::GitObjects,
    Component::WorkingTree,
    Component::GitLocalState,
    Component::Lfs,
    Component::Ledger,
    Component::ReleaseAssets,
    Component::ForgeMetadata,
    Component::Wiki,
];

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MissingReason {
    NotImplemented,
    NotSelected,
    PermissionLimited,
    Unsupported,
    Unknown,
    CaptureFailed,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case", deny_unknown_fields)]
pub enum Coverage {
    // Digest of the stored artifact, not proof of restore or authentication.
    Declared { artifact: ArtifactDigest },
    Missing { reason: MissingReason },
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ComponentRow {
    pub component: Component,
    pub coverage: Coverage,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BackupManifest {
    pub version: u32,
    pub snapshot: [u8; 32],
    pub components: Vec<ComponentRow>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub semantic_components: Vec<Component>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ManifestError {
    Invalid,
    Oversized,
    Missing,
    DigestMismatch,
}

impl BackupManifest {
    /// Begin with explicit unknowns. Omitting any required component is invalid.
    pub fn new(snapshot: [u8; 32]) -> Self {
        Self {
            version: 1,
            snapshot,
            components: COMPONENTS
                .iter()
                .map(|&component| ComponentRow {
                    component,
                    coverage: Coverage::Missing {
                        reason: MissingReason::Unknown,
                    },
                })
                .collect(),
            semantic_components: Vec::new(),
        }
    }

    pub fn validate(&self, expected_snapshot: &[u8; 32]) -> Result<(), ManifestError> {
        if !matches!(self.version, 1 | 2)
            || (self.version == 2) == self.semantic_components.is_empty()
            || &self.snapshot != expected_snapshot
            || self.snapshot == [0; 32]
            || self.components.len() != COMPONENTS.len()
        {
            return Err(ManifestError::Invalid);
        }
        for (row, expected) in self.components.iter().zip(COMPONENTS) {
            if row.component != expected {
                return Err(ManifestError::Invalid);
            }
            if let Coverage::Declared { artifact } = &row.coverage {
                if artifact.bytes == 0
                    || artifact.sha256.len() != 64
                    || !artifact
                        .sha256
                        .bytes()
                        .all(|b| b.is_ascii_digit() || matches!(b, b'a'..=b'f'))
                {
                    return Err(ManifestError::Invalid);
                }
            }
        }
        let expected: Vec<_> = [
            Component::ReleaseAssets,
            Component::ForgeMetadata,
            Component::Lfs,
        ]
            .into_iter()
            .filter(|component| self.semantic_components.contains(component))
            .collect();
        if expected != self.semantic_components
            || (expected.contains(&Component::Lfs)
                && !self.components.iter().any(|row| {
                    row.component == Component::GitObjects
                        && matches!(row.coverage, Coverage::Declared { .. })
                }))
            || expected.iter().any(|component| {
                !self.components.iter().any(|row| {
                    row.component == *component && matches!(row.coverage, Coverage::Declared { .. })
                })
            })
        {
            return Err(ManifestError::Invalid);
        }
        Ok(())
    }

    /// Parse bounded, already authenticated bytes. The function itself does
    /// not authenticate, and a valid declaration never proves restoration.
    pub fn parse(bytes: &[u8], expected_snapshot: &[u8; 32]) -> Result<Self, ManifestError> {
        if bytes.len() > MAX_MANIFEST_BYTES {
            return Err(ManifestError::Oversized);
        }
        let manifest: Self = serde_json::from_slice(bytes).map_err(|_| ManifestError::Invalid)?;
        manifest.validate(expected_snapshot)?;
        Ok(manifest)
    }

    /// Report missing coverage even when other components were declared.
    pub fn missing(&self, expected_snapshot: &[u8; 32]) -> Result<Vec<Component>, ManifestError> {
        self.validate(expected_snapshot)?;
        Ok(self
            .components
            .iter()
            .filter(|row| matches!(&row.coverage, Coverage::Missing { .. }))
            .map(|row| row.component)
            .collect())
    }

    /// Compare a separately measured artifact digest with the declaration.
    /// This does not measure the file or establish actual restore evidence.
    pub fn match_digest(
        &self,
        expected_snapshot: &[u8; 32],
        component: Component,
        actual: &ArtifactDigest,
    ) -> Result<(), ManifestError> {
        self.validate(expected_snapshot)?;
        let row = self
            .components
            .iter()
            .find(|row| row.component == component)
            .ok_or(ManifestError::Missing)?;
        match &row.coverage {
            Coverage::Declared { artifact } if artifact == actual => Ok(()),
            Coverage::Declared { .. } => Err(ManifestError::DigestMismatch),
            Coverage::Missing { .. } => Err(ManifestError::Missing),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn digest() -> ArtifactDigest {
        ArtifactDigest {
            bytes: 100,
            sha256: "a".repeat(64),
        }
    }

    #[test]
    fn partial_capture_keeps_every_missing_component_visible() {
        let snapshot = [1; 32];
        let mut manifest = BackupManifest::new(snapshot);
        manifest.components[0].coverage = Coverage::Declared { artifact: digest() };
        assert_eq!(manifest.missing(&snapshot).unwrap(), COMPONENTS[1..]);
        let serialized = serde_json::to_vec(&manifest).unwrap();
        assert_eq!(
            BackupManifest::parse(&serialized, &snapshot).unwrap(),
            manifest
        );
        assert_eq!(
            manifest.match_digest(&snapshot, Component::GitObjects, &digest()),
            Ok(())
        );
        assert_eq!(
            manifest.match_digest(&snapshot, Component::Ledger, &digest()),
            Err(ManifestError::Missing)
        );
        let mut different = digest();
        different.bytes += 1;
        assert_eq!(
            manifest.match_digest(&snapshot, Component::GitObjects, &different),
            Err(ManifestError::DigestMismatch)
        );
    }

    #[test]
    fn omissions_duplicates_reordering_and_wrong_snapshot_fail() {
        let snapshot = [2; 32];
        let original = BackupManifest::new(snapshot);
        assert!(original.validate(&[3; 32]).is_err());
        let mut missing = original.clone();
        missing.components.pop();
        assert!(missing.validate(&snapshot).is_err());
        let mut duplicate = original.clone();
        duplicate.components[1].component = Component::GitObjects;
        assert!(duplicate.validate(&snapshot).is_err());
        let mut reordered = original.clone();
        reordered.components.swap(0, 1);
        assert!(reordered.validate(&snapshot).is_err());
        let mut version = original;
        version.version = 2;
        assert!(version.validate(&snapshot).is_err());
    }

    #[test]
    fn malformed_digest_unknown_field_and_size_fail() {
        let snapshot = [4; 32];
        let mut manifest = BackupManifest::new(snapshot);
        let mut bad = digest();
        bad.sha256 = "Z".repeat(64);
        manifest.components[0].coverage = Coverage::Declared { artifact: bad };
        assert!(manifest.validate(&snapshot).is_err());
        let mut json = serde_json::to_value(BackupManifest::new(snapshot)).unwrap();
        json["complete_backup"] = serde_json::Value::Bool(true);
        assert!(BackupManifest::parse(&serde_json::to_vec(&json).unwrap(), &snapshot).is_err());
        assert_eq!(
            BackupManifest::parse(&vec![0; MAX_MANIFEST_BYTES + 1], &snapshot),
            Err(ManifestError::Oversized)
        );
    }
}
