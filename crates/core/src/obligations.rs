//! Release and publication evidence is independent of the contribution workspace.
//! This policy recommends manual next actions, never sends requests or publishes.

use crate::inventory::RepoId;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Channel {
    WinGet,
    Scoop,
    Homebrew,
    CratesIo,
    Manual,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Arch {
    X64,
    Arm64,
    Universal,
}

#[derive(Clone, Debug, Eq, PartialEq)]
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

#[derive(Clone, Debug)]
pub struct Release {
    pub product: RepoId,
    pub version: String,
    pub prerelease: bool,
    pub artifact: Artifact,
}

#[derive(Clone, Debug)]
pub struct Mapping {
    pub product: RepoId,
    pub channel: Channel,
    pub package: String,
    pub arch: Arch,
    pub stable_only: bool,
    pub automatic: bool,
}

#[derive(Clone, Debug)]
pub enum Publication {
    Unknown,
    Absent,
    Published {
        version: String,
        artifact: Option<Artifact>,
    },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SubmissionState {
    Open,
    Merged,
    Rejected,
}

#[derive(Clone, Debug)]
pub enum Submission {
    Unknown,
    NoneConfirmed,
    Present {
        version: String,
        artifact: Artifact,
        state: SubmissionState,
    },
}

#[derive(Clone, Debug)]
pub struct Installation {
    pub version: String,
    pub artifact: Artifact,
    pub observed_at: u64,
    pub succeeded: bool,
}

#[derive(Clone, Debug)]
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

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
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

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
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

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Actor {
    Contributor,
    Maintainer,
    Automation,
    Unknown,
    None,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Decision {
    pub state: State,
    pub reason: Reason,
    pub actor: Actor,
    pub observed_at: u64,
}

fn fresh(at: u64, now: u64, age: u64) -> bool {
    at <= now && now - at <= age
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
}
