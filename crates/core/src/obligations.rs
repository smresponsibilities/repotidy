//! Release and publication evidence is independent of the contribution workspace.
//! This policy recommends manual next actions, never sends requests or publishes.

use crate::inventory::RepoId;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Eq, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Channel {
    WinGet,
    GitHubReleases,
    Scoop,
    Homebrew,
    CratesIo,
    Manual,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Arch {
    X64,
    Arm64,
    Universal,
}

#[derive(Clone, Debug, Eq, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Artifact {
    pub arch: Arch,
    pub sha256: String,
}

impl Artifact {
    fn valid(&self) -> bool {
        self.sha256.len() == 64 && self.sha256.bytes().all(|b| b.is_ascii_hexdigit())
    }

    fn matches(&self, other: &Self) -> bool {
        self.arch == other.arch && self.sha256.eq_ignore_ascii_case(&other.sha256)
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Release {
    pub product: RepoId,
    pub version: String,
    pub prerelease: bool,
    pub artifact: Artifact,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Mapping {
    pub product: RepoId,
    pub channel: Channel,
    pub package: String,
    pub arch: Arch,
    pub stable_only: bool,
    pub automatic: bool,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Publication {
    Unknown,
    Absent,
    Published {
        version: String,
        artifact: Option<Artifact>,
    },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SubmissionState {
    Open,
    Merged,
    Rejected,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Submission {
    Unknown,
    NoneConfirmed,
    Present {
        version: String,
        artifact: Artifact,
        state: SubmissionState,
    },
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Installation {
    pub version: String,
    pub artifact: Artifact,
    pub observed_at: u64,
    pub succeeded: bool,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Observation {
    pub channel: Channel,
    pub package: String,
    pub observed_at: u64,
    pub publication: Publication,
    pub submission: Submission,
    pub install: Option<Installation>,
    pub auto_wait_until: Option<u64>,
    pub manual_exception: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum State {
    NotApplicable,
    Unknown,
    Blocked,
    Drift,
    AwaitingAutomation,
    AwaitingMaintainer,
    MergedUnpublished,
    PublishedUnverified,
    InstallFailed,
    Verified,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Reason {
    IdentityMismatch,
    InvalidArtifact,
    WrongArchitecture,
    PrereleaseExcluded,
    StaleObservation,
    ManualException,
    PublicationUnknown,
    ArtifactUnknown,
    ChecksumMismatch,
    InstallationMissingOrStale,
    InstallationFailed,
    ExactInstallationVerified,
    SubmissionCoverageUnknown,
    ExistingSubmission,
    ConflictingSubmission,
    MergedNotPublished,
    PreviousRejection,
    AutomaticUpdateWindow,
    ManualUpdateNeeded,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Actor {
    Contributor,
    Maintainer,
    Automation,
    Unknown,
    None,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
pub struct Decision {
    pub state: State,
    pub reason: Reason,
    pub actor: Actor,
    pub observed_at: u64,
}

fn fresh(at: u64, now: u64, age: u64) -> bool {
    at > 0 && at <= now && now - at <= age
}

/// Versions use exact channel-specific strings. Ordering or semantic-version
/// coercion is deliberately not inferred. Only a proven matching installation
/// at the current artifact may satisfy the verified state.
pub fn evaluate(
    mapping: &Mapping,
    release: &Release,
    observed: &Observation,
    now: u64,
    max_age: u64,
) -> Decision {
    let result = |state, reason, actor| Decision {
        state,
        reason,
        actor,
        observed_at: observed.observed_at,
    };
    if mapping.product != release.product
        || mapping.channel != observed.channel
        || mapping.package.is_empty()
        || mapping.package != observed.package
        || release.version.is_empty()
    {
        return result(State::Blocked, Reason::IdentityMismatch, Actor::Unknown);
    }
    if !release.artifact.valid() {
        return result(State::Blocked, Reason::InvalidArtifact, Actor::Contributor);
    }
    if release.artifact.arch != mapping.arch {
        return result(
            State::Blocked,
            Reason::WrongArchitecture,
            Actor::Contributor,
        );
    }
    if mapping.stable_only && release.prerelease {
        return result(
            State::NotApplicable,
            Reason::PrereleaseExcluded,
            Actor::None,
        );
    }
    if !fresh(observed.observed_at, now, max_age) {
        return result(State::Unknown, Reason::StaleObservation, Actor::Unknown);
    }
    if observed.manual_exception {
        return result(State::Blocked, Reason::ManualException, Actor::Unknown);
    }
    match &observed.publication {
        Publication::Unknown => {
            return result(State::Unknown, Reason::PublicationUnknown, Actor::Unknown);
        }
        Publication::Published { version, artifact } => {
            if let Some(artifact) = artifact {
                if artifact.arch != mapping.arch {
                    return result(State::Blocked, Reason::WrongArchitecture, Actor::Unknown);
                }
                if !artifact.valid() {
                    return result(State::Blocked, Reason::InvalidArtifact, Actor::Unknown);
                }
            }
            if version == &release.version {
                let Some(artifact) = artifact else {
                    return result(State::Unknown, Reason::ArtifactUnknown, Actor::Unknown);
                };
                if !artifact.matches(&release.artifact) {
                    return result(State::Blocked, Reason::ChecksumMismatch, Actor::Unknown);
                }
                if let Some(install) = &observed.install {
                    if install.version == release.version
                        && install.artifact.matches(&release.artifact)
                        && fresh(install.observed_at, now, max_age)
                    {
                        return if install.succeeded {
                            Decision {
                                state: State::Verified,
                                reason: Reason::ExactInstallationVerified,
                                actor: Actor::None,
                                observed_at: install.observed_at,
                            }
                        } else {
                            Decision {
                                state: State::InstallFailed,
                                reason: Reason::InstallationFailed,
                                actor: Actor::Unknown,
                                observed_at: install.observed_at,
                            }
                        };
                    }
                }
                return result(
                    State::PublishedUnverified,
                    Reason::InstallationMissingOrStale,
                    Actor::Contributor,
                );
            }
        }
        Publication::Absent => {}
    }

    match &observed.submission {
        Submission::Unknown => {
            return result(
                State::Unknown,
                Reason::SubmissionCoverageUnknown,
                Actor::Unknown,
            );
        }
        Submission::Present {
            version,
            artifact,
            state,
        } => {
            if version != &release.version || !artifact.matches(&release.artifact) {
                return result(
                    State::Blocked,
                    Reason::ConflictingSubmission,
                    Actor::Unknown,
                );
            }
            return match state {
                SubmissionState::Open => result(
                    State::AwaitingMaintainer,
                    Reason::ExistingSubmission,
                    Actor::Unknown,
                ),
                SubmissionState::Merged => result(
                    State::MergedUnpublished,
                    Reason::MergedNotPublished,
                    Actor::Unknown,
                ),
                SubmissionState::Rejected => {
                    result(State::Blocked, Reason::PreviousRejection, Actor::Unknown)
                }
            };
        }
        Submission::NoneConfirmed => {}
    }
    if mapping.automatic {
        return match observed.auto_wait_until {
            Some(deadline) if deadline > now => result(
                State::AwaitingAutomation,
                Reason::AutomaticUpdateWindow,
                Actor::Automation,
            ),
            None => result(State::Unknown, Reason::PublicationUnknown, Actor::Unknown),
            Some(_) => result(State::Drift, Reason::ManualUpdateNeeded, Actor::Contributor),
        };
    }
    result(State::Drift, Reason::ManualUpdateNeeded, Actor::Contributor)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ManualInput {
    schema_version: u32,
    observed_now: u64,
    max_age: u64,
    mapping: Mapping,
    release: Release,
    observation: Observation,
}

/// Evaluate explicitly supplied local evidence, never verified provider facts.
pub fn manual_report(bytes: &[u8]) -> Option<serde_json::Value> {
    if bytes.len() > 1024 * 1024 {
        return None;
    }
    let input: ManualInput = serde_json::from_slice(bytes).ok()?;
    let valid_text = |text: &str| {
        !text.is_empty() && text.len() <= 256 && !text.chars().any(char::is_control)
    };
    if input.schema_version != 1
        || input.observed_now == 0
        || !(1..=604800).contains(&input.max_age)
        || !valid_text(&input.mapping.package)
        || !valid_text(&input.release.version)
        || !valid_text(&input.observation.package)
    {
        return None;
    }
    let decision = evaluate(
        &input.mapping,
        &input.release,
        &input.observation,
        input.observed_now,
        input.max_age,
    );
    Some(serde_json::json!({
        "schema_version": 1,
        "scope": "manual_unverified_input",
        "completeness": "partial",
        "product": input.release.product,
        "channel": input.mapping.channel,
        "package": input.mapping.package,
        "version": input.release.version,
        "as_of": input.observed_now,
        "decision": decision,
        "live_authority": false,
        "installation_verified": false,
        "submission_authorized": false,
        "remote_mutation": false
    }))
}

pub fn demo_report() -> serde_json::Value {
    let mut rows = Vec::new();
    for product_id in [1, 2] {
        let product = RepoId::new("github.com", product_id).expect("fixed fixture identity");
        let package = format!("Fixture.Product{product_id}");
        let mapping = Mapping {
            product: product.clone(),
            channel: Channel::WinGet,
            package: package.clone(),
            arch: Arch::X64,
            stable_only: true,
            automatic: false,
        };
        let first = Artifact {
            arch: Arch::X64,
            sha256: "a".repeat(64),
        };
        let mut release = Release {
            product,
            version: "1.0.0".into(),
            prerelease: false,
            artifact: first.clone(),
        };
        let mut observation = Observation {
            channel: Channel::WinGet,
            package,
            observed_at: 95,
            publication: Publication::Published {
                version: release.version.clone(),
                artifact: Some(first.clone()),
            },
            submission: Submission::Unknown,
            install: Some(Installation {
                version: release.version.clone(),
                artifact: first,
                observed_at: 98,
                succeeded: true,
            }),
            auto_wait_until: None,
            manual_exception: false,
        };
        rows.push(serde_json::json!({
            "product": release.product,
            "version": release.version,
            "decision": evaluate(&mapping, &release, &observation, 100, 20)
        }));
        release.version = "1.1.0".into();
        release.artifact.sha256 = "b".repeat(64);
        observation.submission = Submission::Present {
            version: release.version.clone(),
            artifact: release.artifact.clone(),
            state: SubmissionState::Open,
        };
        rows.push(serde_json::json!({
            "product": release.product,
            "version": release.version,
            "decision": evaluate(&mapping, &release, &observation, 100, 20)
        }));
    }
    serde_json::json!({
        "schema_version": 1,
        "scope": "synthetic_two_product_repeat_release",
        "completeness": "partial",
        "rows": rows,
        "live_authority": false,
        "installation_verified": false,
        "submission_authorized": false,
        "remote_mutation": false
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> (Mapping, Release, Observation) {
        let product = RepoId::new("github.com", 1).unwrap();
        let artifact = Artifact {
            arch: Arch::X64,
            sha256: "a".repeat(64),
        };
        (
            Mapping {
                product: product.clone(),
                channel: Channel::WinGet,
                package: "Fixture.Product".into(),
                arch: Arch::X64,
                stable_only: true,
                automatic: false,
            },
            Release {
                product,
                version: "2026.12-r2".into(),
                prerelease: false,
                artifact,
            },
            Observation {
                channel: Channel::WinGet,
                package: "Fixture.Product".into(),
                observed_at: 95,
                publication: Publication::Absent,
                submission: Submission::NoneConfirmed,
                install: None,
                auto_wait_until: None,
                manual_exception: false,
            },
        )
    }

    #[test]
    fn version_drift_is_distinct_from_submission_and_publication() {
        let (map, release, mut observation) = fixture();
        assert_eq!(
            evaluate(&map, &release, &observation, 100, 20).state,
            State::Drift
        );
        observation.submission = Submission::Present {
            version: release.version.clone(),
            artifact: release.artifact.clone(),
            state: SubmissionState::Open,
        };
        assert_eq!(
            evaluate(&map, &release, &observation, 100, 20).reason,
            Reason::ExistingSubmission
        );
        observation.submission = Submission::Present {
            version: release.version.clone(),
            artifact: release.artifact.clone(),
            state: SubmissionState::Merged,
        };
        assert_eq!(
            evaluate(&map, &release, &observation, 100, 20).state,
            State::MergedUnpublished
        );
        observation.publication = Publication::Published {
            version: release.version.clone(),
            artifact: Some(release.artifact.clone()),
        };
        assert_eq!(
            evaluate(&map, &release, &observation, 100, 20).state,
            State::PublishedUnverified
        );
    }

    #[test]
    fn only_matching_fresh_install_is_verified() {
        let (map, release, mut observation) = fixture();
        observation.publication = Publication::Published {
            version: release.version.clone(),
            artifact: Some(release.artifact.clone()),
        };
        observation.install = Some(Installation {
            version: release.version.clone(),
            artifact: release.artifact.clone(),
            observed_at: 98,
            succeeded: true,
        });
        assert_eq!(
            evaluate(&map, &release, &observation, 100, 20).state,
            State::Verified
        );
        observation.install.as_mut().unwrap().succeeded = false;
        assert_eq!(
            evaluate(&map, &release, &observation, 100, 20).state,
            State::InstallFailed
        );
        observation.install.as_mut().unwrap().artifact.sha256 = "b".repeat(64);
        assert_eq!(
            evaluate(&map, &release, &observation, 100, 20).state,
            State::PublishedUnverified
        );
        observation.install.as_mut().unwrap().artifact = release.artifact.clone();
        observation.install.as_mut().unwrap().observed_at = 1;
        assert_eq!(
            evaluate(&map, &release, &observation, 100, 20).state,
            State::PublishedUnverified
        );
    }

    #[test]
    fn duplicate_ambiguity_and_rejection_block_new_submission() {
        let (map, release, mut observation) = fixture();
        observation.submission = Submission::Unknown;
        assert_eq!(
            evaluate(&map, &release, &observation, 100, 20).reason,
            Reason::SubmissionCoverageUnknown
        );
        observation.submission = Submission::Present {
            version: "different".into(),
            artifact: release.artifact.clone(),
            state: SubmissionState::Open,
        };
        assert_eq!(
            evaluate(&map, &release, &observation, 100, 20).reason,
            Reason::ConflictingSubmission
        );
        observation.submission = Submission::Present {
            version: release.version.clone(),
            artifact: release.artifact.clone(),
            state: SubmissionState::Rejected,
        };
        assert_eq!(
            evaluate(&map, &release, &observation, 100, 20).reason,
            Reason::PreviousRejection
        );
    }

    #[test]
    fn identity_architecture_and_checksum_fail_closed() {
        let (map, release, mut observation) = fixture();
        observation.package = "Fixture.Other".into();
        assert_eq!(
            evaluate(&map, &release, &observation, 100, 20).reason,
            Reason::IdentityMismatch
        );
        observation.package = map.package.clone();
        observation.publication = Publication::Published {
            version: release.version.clone(),
            artifact: Some(Artifact {
                arch: Arch::Arm64,
                sha256: "a".repeat(64),
            }),
        };
        assert_eq!(
            evaluate(&map, &release, &observation, 100, 20).reason,
            Reason::WrongArchitecture
        );
        observation.publication = Publication::Published {
            version: release.version.clone(),
            artifact: Some(Artifact {
                arch: Arch::X64,
                sha256: "b".repeat(64),
            }),
        };
        assert_eq!(
            evaluate(&map, &release, &observation, 100, 20).reason,
            Reason::ChecksumMismatch
        );
    }

    #[test]
    fn stale_missing_prerelease_and_automatic_updates() {
        let (mut map, mut release, mut observation) = fixture();
        release.prerelease = true;
        assert_eq!(
            evaluate(&map, &release, &observation, 100, 20).state,
            State::NotApplicable
        );
        release.prerelease = false;
        observation.observed_at = 1;
        assert_eq!(
            evaluate(&map, &release, &observation, 100, 20).reason,
            Reason::StaleObservation
        );
        observation.observed_at = 95;
        observation.publication = Publication::Unknown;
        assert_eq!(
            evaluate(&map, &release, &observation, 100, 20).reason,
            Reason::PublicationUnknown
        );
        observation.publication = Publication::Absent;
        map.automatic = true;
        observation.auto_wait_until = Some(120);
        assert_eq!(
            evaluate(&map, &release, &observation, 100, 20).state,
            State::AwaitingAutomation
        );
        observation.auto_wait_until = Some(99);
        assert_eq!(
            evaluate(&map, &release, &observation, 100, 20).state,
            State::Drift
        );
        observation.manual_exception = true;
        assert_eq!(
            evaluate(&map, &release, &observation, 100, 20).reason,
            Reason::ManualException
        );
    }

    #[test]
    fn manual_report_and_repeat_release_never_authorize() {
        let (mapping, release, mut observation) = fixture();
        let wire = serde_json::json!({
            "schema_version": 1,
            "observed_now": 100,
            "max_age": 20,
            "mapping": mapping,
            "release": release,
            "observation": observation
        });
        let report = manual_report(&serde_json::to_vec(&wire).unwrap()).unwrap();
        assert_eq!(report["decision"]["state"], "drift");
        assert_eq!(report["submission_authorized"], false);
        assert_eq!(report["live_authority"], false);
        let mut invalid = wire;
        invalid["unknown"] = true.into();
        assert!(manual_report(&serde_json::to_vec(&invalid).unwrap()).is_none());
        assert!(manual_report(b"not json").is_none());
        assert!(manual_report(&vec![b' '; 1024 * 1024 + 1]).is_none());
        observation.observed_at = 0;
        assert_eq!(
            evaluate(&mapping, &release, &observation, 10, 20).state,
            State::Unknown
        );
        let demo = demo_report();
        let rows = demo["rows"].as_array().unwrap();
        assert_eq!(rows.len(), 4);
        for pair in rows.chunks_exact(2) {
            assert_eq!(pair[0]["decision"]["state"], "verified");
            assert_eq!(pair[1]["decision"]["reason"], "existing_submission");
            assert_eq!(pair[0]["product"], pair[1]["product"]);
        }
        assert_eq!(demo["installation_verified"], false);
    }
}
