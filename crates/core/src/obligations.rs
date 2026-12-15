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
    YankedVersion,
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

/// Family of the supplied evidence used to reach a decision. This is not
/// provider provenance; an imported observation remains unverified.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum EvidenceSource {
    Binding,
    Release,
    Observation,
    Publication,
    Submission,
    Installation,
    AutomationWindow,
    PublicationAndSubmission,
}

/// A manual follow-up suggestion, never authorization to publish or submit.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum NextAction {
    None,
    ReviewBinding,
    ReviewArtifact,
    ReviewYankedVersion,
    RefreshEvidence,
    ReviewManualException,
    VerifyPublication,
    VerifyInstallation,
    InvestigateInstallFailure,
    InspectExistingSubmission,
    InvestigateSubmissionConflict,
    ReviewRejection,
    WaitForAutomation,
    PrepareManualUpdate,
    RefreshSubmissionCoverage,
}

impl Reason {
    fn next_action(self) -> NextAction {
        match self {
            Self::IdentityMismatch => NextAction::ReviewBinding,
            Self::InvalidArtifact | Self::WrongArchitecture | Self::ChecksumMismatch => {
                NextAction::ReviewArtifact
            }
            Self::PrereleaseExcluded | Self::ExactInstallationVerified => NextAction::None,
            Self::StaleObservation => NextAction::RefreshEvidence,
            Self::ManualException => NextAction::ReviewManualException,
            Self::YankedVersion => NextAction::ReviewYankedVersion,
            Self::PublicationUnknown | Self::ArtifactUnknown | Self::MergedNotPublished => {
                NextAction::VerifyPublication
            }
            Self::InstallationMissingOrStale => NextAction::VerifyInstallation,
            Self::InstallationFailed => NextAction::InvestigateInstallFailure,
            Self::SubmissionCoverageUnknown => NextAction::RefreshSubmissionCoverage,
            Self::ExistingSubmission => NextAction::InspectExistingSubmission,
            Self::ConflictingSubmission => NextAction::InvestigateSubmissionConflict,
            Self::PreviousRejection => NextAction::ReviewRejection,
            Self::AutomaticUpdateWindow => NextAction::WaitForAutomation,
            Self::ManualUpdateNeeded => NextAction::PrepareManualUpdate,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
pub struct Decision {
    pub state: State,
    pub reason: Reason,
    pub actor: Actor,
    pub source: EvidenceSource,
    pub next_action: NextAction,
    pub observed_at: u64,
}

fn valid_evidence_text(value: &str) -> bool {
    !value.is_empty()
        && value.trim() == value
        && value.len() <= 256
        && !value.chars().any(char::is_control)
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
    use EvidenceSource as Source;
    let result = |state, reason: Reason, actor, source| Decision {
        state,
        reason,
        actor,
        source,
        next_action: reason.next_action(),
        observed_at: observed.observed_at,
    };
    if mapping.product != release.product
        || mapping.channel != observed.channel
        || !valid_evidence_text(&mapping.package)
        || mapping.package != observed.package
        || !valid_evidence_text(&release.version)
    {
        return result(
            State::Blocked,
            Reason::IdentityMismatch,
            Actor::Unknown,
            Source::Binding,
        );
    }
    if !release.artifact.valid() {
        return result(
            State::Blocked,
            Reason::InvalidArtifact,
            Actor::Contributor,
            Source::Release,
        );
    }
    if release.artifact.arch != mapping.arch {
        return result(
            State::Blocked,
            Reason::WrongArchitecture,
            Actor::Contributor,
            Source::Binding,
        );
    }
    if mapping.stable_only && release.prerelease {
        return result(
            State::NotApplicable,
            Reason::PrereleaseExcluded,
            Actor::None,
            Source::Release,
        );
    }
    if !fresh(observed.observed_at, now, max_age) {
        return result(
            State::Unknown,
            Reason::StaleObservation,
            Actor::Unknown,
            Source::Observation,
        );
    }
    if observed.manual_exception {
        return result(
            State::Blocked,
            Reason::ManualException,
            Actor::Unknown,
            Source::Observation,
        );
    }
    match &observed.publication {
        Publication::Unknown => {
            return result(
                State::Unknown,
                Reason::PublicationUnknown,
                Actor::Unknown,
                Source::Publication,
            );
        }
        Publication::Published { version, artifact } => {
            if !valid_evidence_text(version) {
                return result(
                    State::Unknown,
                    Reason::PublicationUnknown,
                    Actor::Unknown,
                    Source::Publication,
                );
            }
            if let Some(artifact) = artifact {
                if artifact.arch != mapping.arch {
                    return result(
                        State::Blocked,
                        Reason::WrongArchitecture,
                        Actor::Unknown,
                        Source::Publication,
                    );
                }
                if !artifact.valid() {
                    return result(
                        State::Blocked,
                        Reason::InvalidArtifact,
                        Actor::Unknown,
                        Source::Publication,
                    );
                }
            }
            if version == &release.version {
                let Some(artifact) = artifact else {
                    return result(
                        State::Unknown,
                        Reason::ArtifactUnknown,
                        Actor::Unknown,
                        Source::Publication,
                    );
                };
                if !artifact.matches(&release.artifact) {
                    return result(
                        State::Blocked,
                        Reason::ChecksumMismatch,
                        Actor::Unknown,
                        Source::Publication,
                    );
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
                                source: Source::Installation,
                                next_action: NextAction::None,
                                observed_at: install.observed_at,
                            }
                        } else {
                            Decision {
                                state: State::InstallFailed,
                                reason: Reason::InstallationFailed,
                                actor: Actor::Unknown,
                                source: Source::Installation,
                                next_action: NextAction::InvestigateInstallFailure,
                                observed_at: install.observed_at,
                            }
                        };
                    }
                }
                return result(
                    State::PublishedUnverified,
                    Reason::InstallationMissingOrStale,
                    Actor::Contributor,
                    Source::Installation,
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
                Source::Submission,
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
                    Source::Submission,
                );
            }
            return match state {
                SubmissionState::Open => result(
                    State::AwaitingMaintainer,
                    Reason::ExistingSubmission,
                    Actor::Unknown,
                    Source::Submission,
                ),
                SubmissionState::Merged => result(
                    State::MergedUnpublished,
                    Reason::MergedNotPublished,
                    Actor::Unknown,
                    Source::PublicationAndSubmission,
                ),
                SubmissionState::Rejected => result(
                    State::Blocked,
                    Reason::PreviousRejection,
                    Actor::Unknown,
                    Source::Submission,
                ),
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
                Source::AutomationWindow,
            ),
            None | Some(0) => result(
                State::Unknown,
                Reason::PublicationUnknown,
                Actor::Unknown,
                Source::AutomationWindow,
            ),
            Some(_) => result(
                State::Drift,
                Reason::ManualUpdateNeeded,
                Actor::Contributor,
                Source::AutomationWindow,
            ),
        };
    }
    result(
        State::Drift,
        Reason::ManualUpdateNeeded,
        Actor::Contributor,
        Source::PublicationAndSubmission,
    )
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct ManualInput {
    schema_version: u32,
    observed_now: u64,
    max_age: u64,
    mapping: Mapping,
    release: Release,
    observation: Observation,
}

fn parse_manual(bytes: &[u8]) -> Option<ManualInput> {
    if bytes.len() > 1024 * 1024 {
        return None;
    }
    let input: ManualInput = serde_json::from_slice(bytes).ok()?;
    // A historical row must not contain observations from after its own
    // as-of time: otherwise a later queue evaluation can promote evidence
    // that did not exist at the recorded snapshot.
    if input.schema_version != 1
        || input.observed_now == 0
        || !(1..=604800).contains(&input.max_age)
        || !valid_evidence_text(&input.mapping.package)
        || !valid_evidence_text(&input.release.version)
        || !valid_evidence_text(&input.observation.package)
        || input.observation.observed_at > input.observed_now
        || input
            .observation
            .install
            .as_ref()
            .is_some_and(|install| install.observed_at > input.observed_now)
    {
        return None;
    }
    Some(input)
}

/// Evaluate explicitly supplied local evidence, never verified provider facts.
pub fn manual_report(bytes: &[u8]) -> Option<serde_json::Value> {
    let input = parse_manual(bytes)?;
    Some(report_at(&input, input.observed_now))
}

fn report_at(input: &ManualInput, now: u64) -> serde_json::Value {
    let decision = evaluate(
        &input.mapping,
        &input.release,
        &input.observation,
        now,
        input.max_age,
    );
    serde_json::json!({
        "schema_version": 1,
        "scope": "manual_unverified_input",
        "completeness": "partial",
        "product": input.release.product,
        "channel": input.mapping.channel,
        "package": input.mapping.package,
        "version": input.release.version,
        "as_of": now,
        "input_as_of": input.observed_now,
        "architecture": input.mapping.arch,
        "decision": decision,
        "live_authority": false,
        "installation_verified": false,
        "submission_authorized": false,
        "remote_mutation": false
    })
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

/// Separate local release history. Imported evidence is never authenticated.
const RELEASE_SCHEMA: &str = "
CREATE TABLE release_observation (
    host TEXT NOT NULL, actor TEXT NOT NULL, selection TEXT NOT NULL,
    product TEXT NOT NULL, channel TEXT NOT NULL, package TEXT NOT NULL,
    architecture TEXT NOT NULL, version TEXT NOT NULL,
    as_of INTEGER NOT NULL, payload TEXT NOT NULL,
    PRIMARY KEY(host,actor,selection,product,channel,package,architecture,version,as_of)
);
PRAGMA application_id=1381256277;
PRAGMA user_version=1;";

const GITHUB_RELEASE_MIGRATION: &str = "
CREATE TABLE github_release_observation (
    scope TEXT NOT NULL, binding TEXT NOT NULL,
    as_of INTEGER NOT NULL, payload TEXT NOT NULL,
    PRIMARY KEY(scope,binding,as_of)
);
PRAGMA user_version=2;";

/// Explicit expected artifact identity, not inferred architecture or release ordering.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct GithubReleaseRequest {
    pub product: RepoId,
    pub path: String,
    pub release_id: u64,
    pub asset_id: u64,
    pub asset_name: String,
    pub tag: String,
    pub expected: Artifact,
}

impl GithubReleaseRequest {
    pub fn valid(&self) -> bool {
        self.product.host() == "github.com"
            && crate::inventory::valid_path(&self.path)
            && self.release_id != 0
            && self.asset_id != 0
            && crate::forge_capture::valid_release_asset_name(&self.asset_name)
            && valid_evidence_text(&self.tag)
            && self.expected.valid()
    }
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct GithubReleaseEvidence {
    scope: crate::inventory::Scope,
    request: GithubReleaseRequest,
    observed_at: u64,
    prerelease: bool,
    published_asset: bool,
    digest: Option<String>,
}

impl GithubReleaseEvidence {
    fn valid(&self) -> bool {
        valid_scope(&self.scope)
            && self.request.valid()
            && self.observed_at > 0
            && (self.published_asset || self.digest.is_none())
            && self.digest.as_ref().is_none_or(|digest| {
                digest.len() == 64 && digest.bytes().all(|b| b.is_ascii_hexdigit())
            })
    }

    fn report(&self, now: u64, live: bool) -> serde_json::Value {
        let request = &self.request;
        let mapping = Mapping {
            product: request.product.clone(),
            channel: Channel::GitHubReleases,
            package: request.asset_name.clone(),
            arch: request.expected.arch,
            stable_only: true,
            automatic: false,
        };
        let release = Release {
            product: request.product.clone(),
            version: request.tag.clone(),
            prerelease: self.prerelease,
            artifact: request.expected.clone(),
        };
        let publication = if self.published_asset {
            Publication::Published {
                version: request.tag.clone(),
                artifact: self.digest.as_ref().map(|digest| Artifact {
                    arch: request.expected.arch,
                    sha256: digest.clone(),
                }),
            }
        } else {
            Publication::Unknown
        };
        let observation = Observation {
            channel: mapping.channel,
            package: mapping.package.clone(),
            observed_at: self.observed_at,
            publication,
            submission: Submission::Unknown,
            install: None,
            auto_wait_until: None,
            manual_exception: false,
        };
        let decision = evaluate(&mapping, &release, &observation, now, 86400);
        serde_json::json!({
            "schema_version":1,
            "scope":if live {"github_authenticated_release_metadata"} else {"historical_github_unverified_storage"},
            "account_scope":self.scope,
            "product":request.product,"channel":mapping.channel,"package":mapping.package,
            "version":request.tag,"architecture":request.expected.arch,
            "repository_path":request.path,"release_id":request.release_id,"asset_id":request.asset_id,
            "as_of":now,"input_as_of":self.observed_at,"decision":decision,
            "expected_sha256":request.expected.sha256,"declared_sha256":self.digest,
            "architecture_provider_verified":false,"artifact_bytes_verified":false,
            "live_authority":false,"installation_verified":false,"submission_authorized":false,
            "remote_mutation":false,"completeness":"partial"
        })
    }
}

/// A caller-selected package mapping, not proof of upstream ownership.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ScoopReleaseRequest {
    pub product: RepoId,
    pub path: String,
    pub bucket: String,
    pub package: String,
    pub version: String,
    pub expected: Artifact,
}

impl ScoopReleaseRequest {
    pub fn valid(&self) -> bool {
        self.product.host() == "github.com"
            && crate::inventory::valid_path(&self.path)
            && crate::winget::valid_scoop_target(&self.bucket, &self.package)
            && valid_evidence_text(&self.version)
            && self.expected.valid()
            && matches!(self.expected.arch, Arch::X64 | Arch::Arm64)
    }
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct ScoopReleaseEvidence {
    scope: crate::inventory::Scope,
    request: ScoopReleaseRequest,
    observed_at: u64,
    manifest_version: String,
    commit_sha: String,
    git_blob_sha: String,
    declared_sha256: Option<String>,
    autoupdate_declared: bool,
}

impl ScoopReleaseEvidence {
    fn valid(&self) -> bool {
        let sha = |value: &str, length| {
            value.len() == length && value.bytes().all(|b| b.is_ascii_hexdigit())
        };
        valid_scope(&self.scope)
            && self.request.valid()
            && self.observed_at > 0
            && valid_evidence_text(&self.manifest_version)
            && sha(&self.commit_sha, 40)
            && sha(&self.git_blob_sha, 40)
            && self
                .declared_sha256
                .as_ref()
                .is_none_or(|digest| sha(digest, 64))
    }

    fn report(&self, now: u64, live: bool) -> serde_json::Value {
        let request = &self.request;
        let assessment = if now < self.observed_at || now - self.observed_at > 86400 {
            "stale"
        } else if self.manifest_version != request.version {
            "version_mismatch"
        } else if let Some(digest) = &self.declared_sha256 {
            if digest.eq_ignore_ascii_case(&request.expected.sha256) {
                "declared_checksum_matches"
            } else {
                "declared_checksum_mismatch"
            }
        } else {
            "checksum_unknown"
        };
        let mapping = Mapping {
            product: request.product.clone(),
            channel: Channel::Scoop,
            package: request.package.clone(),
            arch: request.expected.arch,
            stable_only: false,
            automatic: false,
        };
        let release = Release {
            product: request.product.clone(),
            version: request.version.clone(),
            prerelease: false,
            artifact: request.expected.clone(),
        };
        let observation = Observation {
            channel: Channel::Scoop,
            package: request.package.clone(),
            observed_at: self.observed_at,
            publication: Publication::Unknown,
            submission: Submission::Unknown,
            install: None,
            auto_wait_until: None,
            manual_exception: false,
        };
        serde_json::json!({
            "schema_version":1,
            "scope":if live {"github_authenticated_scoop_manifest"} else {"historical_scoop_unverified_storage"},
            "account_scope":self.scope,"product":request.product,"channel":Channel::Scoop,
            "package":request.package,"bucket":request.bucket,"repository_path":request.path,
            "version":request.version,"architecture":request.expected.arch,
            "as_of":now,"input_as_of":self.observed_at,
            "decision":evaluate(&mapping,&release,&observation,now,86400),
            "manifest_assessment":assessment,"manifest_version":self.manifest_version,
            "commit_sha":self.commit_sha,"git_blob_sha":self.git_blob_sha,
            "declared_sha256":self.declared_sha256,"expected_sha256":request.expected.sha256,
            "autoupdate_declared":self.autoupdate_declared,"automatic_deadline_verified":false,
            "publication_verified":false,"product_mapping_verified":false,
            "artifact_bytes_verified":false,"live_authority":false,"installation_verified":false,
            "submission_authorized":false,"remote_mutation":false,"completeness":"partial"
        })
    }
}

/// Expected release mapping; the repository recipe itself is not publication.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct WingetReleaseRequest {
    pub product: RepoId,
    pub path: String,
    pub package: String,
    pub version: String,
    pub expected: Artifact,
}

impl WingetReleaseRequest {
    pub fn valid(&self) -> bool {
        self.product.host() == "github.com"
            && crate::inventory::valid_path(&self.path)
            && crate::winget::valid_package_version(&self.package, &self.version)
            && self.expected.valid()
    }
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct WingetReleaseEvidence {
    scope: crate::inventory::Scope,
    request: WingetReleaseRequest,
    observed_at: u64,
    commit_sha: String,
    files: Vec<(String, String)>,
}

impl WingetReleaseEvidence {
    fn valid(&self) -> bool {
        let sha = |value: &str| value.len() == 40 && value.bytes().all(|b| b.is_ascii_hexdigit());
        let mut names = std::collections::BTreeSet::new();
        valid_scope(&self.scope)
            && self.request.valid()
            && self.observed_at > 0
            && sha(&self.commit_sha)
            && !self.files.is_empty()
            && self.files.len() <= 20
            && self.files.iter().all(|(name, blob)| {
                !name.is_empty()
                    && name.len() <= 255
                    && name.ends_with(".yaml")
                    && name
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
                    && names.insert(name.to_ascii_lowercase())
                    && sha(blob)
            })
    }

    fn report(&self, now: u64, live: bool) -> serde_json::Value {
        let request = &self.request;
        let mapping = Mapping {
            product: request.product.clone(),
            channel: Channel::WinGet,
            package: request.package.clone(),
            arch: request.expected.arch,
            stable_only: false,
            automatic: false,
        };
        let release = Release {
            product: request.product.clone(),
            version: request.version.clone(),
            prerelease: false,
            artifact: request.expected.clone(),
        };
        let observation = Observation {
            channel: Channel::WinGet,
            package: request.package.clone(),
            observed_at: self.observed_at,
            publication: Publication::Unknown,
            submission: Submission::Unknown,
            install: None,
            auto_wait_until: None,
            manual_exception: false,
        };
        serde_json::json!({
            "schema_version":1,
            "scope":if live {"github_authenticated_winget_manifest"} else {"historical_winget_unverified_storage"},
            "account_scope":self.scope,"product":request.product,"channel":Channel::WinGet,
            "package":request.package,"repository_path":request.path,
            "version":request.version,"architecture":request.expected.arch,
            "as_of":now,"input_as_of":self.observed_at,
            "decision":evaluate(&mapping,&release,&observation,now,86400),
            "manifest_assessment":if fresh(self.observed_at,now,86400) {"pinned_files_observed"} else {"stale"},
            "commit_sha":self.commit_sha,"manifest_files":self.files,
            "expected_sha256":request.expected.sha256,
            "manifest_schema_verified":false,"declared_checksum_verified":false,
            "publication_verified":false,"product_mapping_verified":false,
            "artifact_bytes_verified":false,"live_authority":false,"installation_verified":false,
            "submission_authorized":false,"remote_mutation":false,"completeness":"partial"
        })
    }
}

/// Homebrew tap definition identity, distinct from the built bottle or cask.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct BrewReleaseRequest {
    pub product: RepoId,
    pub path: String,
    pub tap: RepoId,
    pub tap_path: String,
    pub branch: String,
    pub file: String,
    pub version: String,
    pub expected: Artifact,
}

impl BrewReleaseRequest {
    pub fn valid(&self) -> bool {
        self.product.host() == "github.com"
            && self.tap.host() == "github.com"
            && crate::inventory::valid_path(&self.path)
            && crate::inventory::valid_path(&self.tap_path)
            && crate::forge_capture::valid_package_target(&self.branch, &self.file)
            && self.file.ends_with(".rb")
            && valid_evidence_text(&self.version)
            && self.expected.valid()
    }
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct BrewReleaseEvidence {
    scope: crate::inventory::Scope,
    request: BrewReleaseRequest,
    observed_at: u64,
    base_commit: String,
    git_blob_sha: String,
    recipe_sha256: String,
    overlapping: Vec<u64>,
}

impl BrewReleaseEvidence {
    fn valid(&self) -> bool {
        let sha =
            |value: &str, len| value.len() == len && value.bytes().all(|b| b.is_ascii_hexdigit());
        valid_scope(&self.scope)
            && self.request.valid()
            && self.observed_at > 0
            && sha(&self.base_commit, 40)
            && sha(&self.git_blob_sha, 40)
            && sha(&self.recipe_sha256, 64)
            && self.overlapping.len() <= 100
            && self.overlapping.iter().all(|number| *number > 0)
            && self.overlapping.windows(2).all(|pair| pair[0] < pair[1])
    }

    fn report(&self, now: u64, live: bool) -> serde_json::Value {
        let request = &self.request;
        let package = format!("{}/{}", request.tap_path, request.file);
        let mapping = Mapping {
            product: request.product.clone(),
            channel: Channel::Homebrew,
            package: package.clone(),
            arch: request.expected.arch,
            stable_only: false,
            automatic: false,
        };
        let release = Release {
            product: request.product.clone(),
            version: request.version.clone(),
            prerelease: false,
            artifact: request.expected.clone(),
        };
        let observation = Observation {
            channel: Channel::Homebrew,
            package,
            observed_at: self.observed_at,
            publication: Publication::Unknown,
            submission: Submission::Unknown,
            install: None,
            auto_wait_until: None,
            manual_exception: false,
        };
        let assessment = if !fresh(self.observed_at, now, 86400) {
            "stale"
        } else if self.overlapping.is_empty() {
            "pinned_recipe_observed"
        } else {
            "overlap_review_required"
        };
        serde_json::json!({
            "schema_version":1,
            "scope":if live {"github_authenticated_brew_recipe"} else {"historical_brew_unverified_storage"},
            "account_scope":self.scope,"product":request.product,"channel":Channel::Homebrew,
            "package":mapping.package,"repository_path":request.path,
            "tap":request.tap,"tap_path":request.tap_path,"branch":request.branch,"file":request.file,
            "version":request.version,"architecture":request.expected.arch,
            "as_of":now,"input_as_of":self.observed_at,
            "decision":evaluate(&mapping,&release,&observation,now,86400),
            "recipe_assessment":assessment,"base_commit":self.base_commit,
            "git_blob_sha":self.git_blob_sha,"recipe_sha256":self.recipe_sha256,
            "expected_sha256":request.expected.sha256,"overlapping_open_pulls":self.overlapping,
            "duplicate_absence_proven":false,"definition_executed":false,
            "recipe_version_verified":false,"publication_verified":false,"product_mapping_verified":false,
            "artifact_bytes_verified":false,"live_authority":false,"installation_verified":false,
            "submission_authorized":false,"remote_mutation":false,"completeness":"partial"
        })
    }
}

/// A caller-selected public source archive mapping, not authenticated ownership.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct CrateReleaseRequest {
    pub product: RepoId,
    pub package: String,
    pub version: String,
    pub expected_sha256: String,
}

impl CrateReleaseRequest {
    pub fn valid(&self) -> bool {
        self.product.host() == "github.com"
            && crate::registry::valid_crate(&self.package, &self.version)
            && self.expected_sha256.len() == 64
            && self.expected_sha256.bytes().all(|b| b.is_ascii_hexdigit())
    }
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct CrateReleaseEvidence {
    scope: crate::inventory::Scope,
    request: CrateReleaseRequest,
    observed_at: u64,
    declared_sha256: String,
    yanked: bool,
}

impl CrateReleaseEvidence {
    fn valid(&self) -> bool {
        valid_scope(&self.scope)
            && self.request.valid()
            && self.observed_at > 0
            && self.declared_sha256.len() == 64
            && self.declared_sha256.bytes().all(|b| b.is_ascii_hexdigit())
    }

    fn from_report(
        scope: &crate::inventory::Scope,
        request: &CrateReleaseRequest,
        observed_at: u64,
        report: &serde_json::Value,
    ) -> Result<Self, crate::inventory::Failure> {
        use crate::inventory::Failure;
        if report["package"].as_str() != Some(request.package.as_str())
            || report["version"].as_str() != Some(request.version.as_str())
            || report["source"] != "crates.io_sparse_index"
            || report["version_record_observed"] != true
        {
            return Err(Failure::EvidenceChanged);
        }
        let evidence = Self {
            scope: scope.clone(),
            request: request.clone(),
            observed_at,
            declared_sha256: report["declared_archive_sha256"]
                .as_str()
                .ok_or(Failure::Malformed)?
                .to_owned(),
            yanked: report["yanked"].as_bool().ok_or(Failure::Malformed)?,
        };
        if !evidence.valid() {
            return Err(Failure::Malformed);
        }
        Ok(evidence)
    }

    fn report(&self, now: u64, live: bool) -> serde_json::Value {
        let request = &self.request;
        let current = fresh(self.observed_at, now, 86400);
        let matches = self
            .declared_sha256
            .eq_ignore_ascii_case(&request.expected_sha256);
        let assessment = if !current {
            "stale"
        } else if self.yanked {
            "yanked"
        } else if !matches {
            "checksum_mismatch"
        } else {
            "matching_archive_declaration"
        };
        // The archive declaration does not establish a build architecture,
        // product ownership, an installation or an authorized submission.
        let decision = if !current {
            (
                State::Unknown,
                Reason::StaleObservation,
                EvidenceSource::Observation,
            )
        } else if self.yanked {
            (
                State::Blocked,
                Reason::YankedVersion,
                EvidenceSource::Publication,
            )
        } else if !matches {
            (
                State::Blocked,
                Reason::ChecksumMismatch,
                EvidenceSource::Publication,
            )
        } else {
            (
                State::Unknown,
                Reason::PublicationUnknown,
                EvidenceSource::Publication,
            )
        };
        serde_json::json!({
            "schema_version":1,
            "scope":if live {"public_crate_index_observation"} else {"historical_crate_unverified_storage"},
            "account_scope":self.scope,"product":request.product,"channel":Channel::CratesIo,
            "package":request.package,"version":request.version,"architecture":null,
            "as_of":now,"input_as_of":self.observed_at,
            "decision":Decision {
                state:decision.0,reason:decision.1,actor:Actor::Unknown,
                source:decision.2,next_action:decision.1.next_action(),observed_at:self.observed_at
            },
            "registry_assessment":assessment,"yanked":self.yanked,
            "declared_archive_sha256":self.declared_sha256,"expected_sha256":request.expected_sha256,
            "declared_checksum_matches":matches,"version_record_observed":true,
            "account_scope_authenticated":false,"product_mapping_verified":false,
            "publication_verified":false,"artifact_bytes_verified":false,
            "installation_verified":false,"submission_authorized":false,
            "live_authority":false,"remote_mutation":false,"completeness":"partial"
        })
    }
}

#[derive(Deserialize)]
#[serde(untagged)]
enum StoredGithubEvidence {
    Release(GithubReleaseEvidence),
    Scoop(ScoopReleaseEvidence),
    Winget(WingetReleaseEvidence),
    Brew(BrewReleaseEvidence),
    Crate(CrateReleaseEvidence),
}

impl StoredGithubEvidence {
    fn report(
        self,
        scope: &crate::inventory::Scope,
        binding: Option<&str>,
        at: i64,
        now: u64,
    ) -> Result<serde_json::Value, ReleaseStoreError> {
        let (valid, actual_scope, key, observed_at) = match &self {
            Self::Release(e) => (e.valid(), &e.scope, wire_key(&e.request)?, e.observed_at),
            Self::Scoop(e) => (e.valid(), &e.scope, wire_key(&e.request)?, e.observed_at),
            Self::Winget(e) => (e.valid(), &e.scope, wire_key(&e.request)?, e.observed_at),
            Self::Brew(e) => (e.valid(), &e.scope, wire_key(&e.request)?, e.observed_at),
            Self::Crate(e) => (e.valid(), &e.scope, wire_key(&e.request)?, e.observed_at),
        };
        if !valid
            || actual_scope != scope
            || binding != Some(key.as_str())
            || i64::try_from(observed_at).ok() != Some(at)
        {
            return Err(ReleaseStoreError::Invalid);
        }
        Ok(match self {
            Self::Release(e) => e.report(now, false),
            Self::Scoop(e) => e.report(now, false),
            Self::Winget(e) => e.report(now, false),
            Self::Brew(e) => e.report(now, false),
            Self::Crate(e) => e.report(now, false),
        })
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ReleaseStoreError {
    Invalid,
    Conflict,
    Database,
}

impl From<rusqlite::Error> for ReleaseStoreError {
    fn from(_: rusqlite::Error) -> Self {
        Self::Database
    }
}

pub struct ReleaseStore {
    conn: rusqlite::Connection,
}

fn validate_release_schema(conn: &rusqlite::Connection) -> Result<i64, ReleaseStoreError> {
    let canonical = rusqlite::Connection::open_in_memory()?;
    canonical.execute_batch(RELEASE_SCHEMA)?;
    let version: i64 = conn.query_row("PRAGMA user_version", [], |row| row.get(0))?;
    let app: i64 = conn.query_row("PRAGMA application_id", [], |row| row.get(0))?;
    if version == 2 {
        canonical.execute_batch(GITHUB_RELEASE_MIGRATION)?;
    }
    if !matches!(version, 1 | 2)
        || app != 1381256277
        || crate::db_guard::schema_objects(conn)? != crate::db_guard::schema_objects(&canonical)?
    {
        return Err(ReleaseStoreError::Invalid);
    }
    Ok(version)
}

fn wire_key<T: Serialize>(value: &T) -> Result<String, ReleaseStoreError> {
    serde_json::to_string(value).map_err(|_| ReleaseStoreError::Invalid)
}

fn valid_scope(scope: &crate::inventory::Scope) -> bool {
    scope.actor.host() == "github.com" && scope.selection != 0
}

fn valid_record_binding(input: &ManualInput, scope: &crate::inventory::Scope) -> bool {
    valid_scope(scope)
        && input.mapping.product == input.release.product
        && input.release.product.host() == scope.actor.host()
        && input.mapping.package == input.observation.package
        && input.mapping.channel == input.observation.channel
        && input.mapping.arch == input.release.artifact.arch
        && input.release.artifact.valid()
}

/// Explicit same-product, same-version mappings for a five-channel refresh.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ReleaseSyncRequest {
    pub github: GithubReleaseRequest,
    pub scoop: ScoopReleaseRequest,
    pub winget: WingetReleaseRequest,
    pub brew: BrewReleaseRequest,
    pub crates_io: CrateReleaseRequest,
}

impl ReleaseSyncRequest {
    pub fn parse(bytes: &[u8]) -> Option<Self> {
        if bytes.len() > 65536 {
            return None;
        }
        let request: Self = serde_json::from_slice(bytes).ok()?;
        request.valid().then_some(request)
    }

    pub fn valid(&self) -> bool {
        self.github.valid()
            && self.scoop.valid()
            && self.winget.valid()
            && self.brew.valid()
            && self.crates_io.valid()
            && self.github.product == self.scoop.product
            && self.github.product == self.winget.product
            && self.github.product == self.brew.product
            && self.github.product == self.crates_io.product
            && self.github.path == self.scoop.path
            && self.github.path == self.winget.path
            && self.github.path == self.brew.path
            && self.scoop.version == self.winget.version
            && self.scoop.version == self.brew.version
            && self.scoop.version == self.crates_io.version
            && (self.github.tag == self.scoop.version
                || self.github.tag.strip_prefix('v') == Some(self.scoop.version.as_str()))
    }
}

fn sync_channel_reports(
    mut observe: impl FnMut(Channel) -> Result<serde_json::Value, crate::inventory::Failure>,
) -> serde_json::Value {
    let mut rows = Vec::new();
    let mut observed = 0;
    for channel in [
        Channel::GitHubReleases,
        Channel::Scoop,
        Channel::WinGet,
        Channel::Homebrew,
        Channel::CratesIo,
    ] {
        rows.push(match observe(channel) {
            Ok(evidence) => {
                observed += 1;
                serde_json::json!({"channel":channel,"observation":evidence,"failure":null})
            }
            Err(failure) => {
                serde_json::json!({"channel":channel,"observation":null,"failure":failure})
            }
        });
    }
    serde_json::json!({
        "schema_version":1,"completeness":"partial","rows":rows,
        "channels_observed":observed,"channels_requested":5,
        "atomic_snapshot":false,"installation_verified":false,
        "submission_authorized":false,"remote_mutation":false
    })
}

pub(crate) fn historical_queue_matches_scope(
    report: &serde_json::Value,
    scope: &crate::inventory::Scope,
) -> bool {
    report["scope"] == serde_json::json!(scope)
        && report["completeness"] == "partial"
        && report["live_authority"] == false
        && report["installation_verified"] == false
        && report["submission_authorized"] == false
        && report["remote_mutation"] == false
        && report["rows"].is_array()
}

impl ReleaseStore {
    /// Refresh all five explicitly mapped channels through their existing
    /// acquisition and persistent evidence boundaries. A failed observation is
    /// returned as unknown, never replaced with a historical success.
    pub fn sync_all(
        path: &std::path::Path,
        provider: &crate::github::Github,
        request: &ReleaseSyncRequest,
    ) -> Result<serde_json::Value, crate::inventory::Failure> {
        Self::sync_all_with(path, provider, request, crate::registry::crate_report)
    }

    pub(crate) fn sync_all_with(
        path: &std::path::Path,
        provider: &crate::github::Github,
        request: &ReleaseSyncRequest,
        mut read_crate: impl FnMut(&str, &str) -> Result<serde_json::Value, crate::inventory::Failure>,
    ) -> Result<serde_json::Value, crate::inventory::Failure> {
        use crate::inventory::Failure;
        let scope = provider.scope();
        if !path.is_absolute() || !request.valid() || !valid_scope(&scope) {
            return Err(Failure::InvalidPath);
        }
        let mut report = sync_channel_reports(|channel| match channel {
            Channel::GitHubReleases => Self::acquire_github(path, provider, &request.github),
            Channel::Scoop => Self::acquire_scoop(path, provider, &request.scoop),
            Channel::WinGet => Self::acquire_winget(path, provider, &request.winget),
            Channel::Homebrew => Self::acquire_brew(path, provider, &request.brew),
            Channel::CratesIo => {
                Self::acquire_crate_with(path, &scope, &request.crates_io, &mut read_crate)
            }
            Channel::Manual => Err(Failure::InvalidPath),
        });
        report["scope"] = serde_json::json!(scope);
        Ok(report)
    }

    pub fn open(path: &std::path::Path) -> Result<Self, ReleaseStoreError> {
        let mut conn =
            crate::db_guard::open(path, true, true).map_err(|_| ReleaseStoreError::Database)?;
        conn.busy_timeout(std::time::Duration::from_secs(3))?;
        let tx = conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let version: i64 = tx.query_row("PRAGMA user_version", [], |row| row.get(0))?;
        let app: i64 = tx.query_row("PRAGMA application_id", [], |row| row.get(0))?;
        if version == 0 && app == 0 && crate::db_guard::schema_objects(&tx)?.is_empty() {
            tx.execute_batch(RELEASE_SCHEMA)?;
        }
        if validate_release_schema(&tx)? == 1 {
            tx.execute_batch(GITHUB_RELEASE_MIGRATION)?;
            validate_release_schema(&tx)?;
        }
        tx.commit()?;
        Ok(Self { conn })
    }

    pub fn open_read_only(path: &std::path::Path) -> Result<Self, ReleaseStoreError> {
        let conn =
            crate::db_guard::open(path, false, false).map_err(|_| ReleaseStoreError::Database)?;
        conn.busy_timeout(std::time::Duration::from_secs(3))?;
        validate_release_schema(&conn)?;
        Ok(Self { conn })
    }

    /// Acquire from the authenticated read-only transport before opening storage.
    /// Imported manual evidence cannot enter this path.
    pub fn acquire_github(
        path: &std::path::Path,
        provider: &crate::github::Github,
        request: &GithubReleaseRequest,
    ) -> Result<serde_json::Value, crate::inventory::Failure> {
        use crate::inventory::Failure;
        if !path.is_absolute() || !request.valid() || !valid_scope(&provider.scope()) {
            return Err(Failure::InvalidPath);
        }
        let report =
            provider.release_report(&request.product, &request.path, request.release_id)?;
        if report["release"]["tag_name"].as_str() != Some(request.tag.as_str()) {
            return Err(Failure::EvidenceChanged);
        }
        let assets = report["assets"].as_array().ok_or(Failure::Malformed)?;
        let asset = assets
            .iter()
            .find(|asset| asset["id"].as_u64() == Some(request.asset_id));
        if asset.is_some_and(|asset| asset["name"].as_str() != Some(request.asset_name.as_str()))
            || assets.iter().any(|asset| {
                asset["id"].as_u64() != Some(request.asset_id)
                    && asset["name"].as_str() == Some(request.asset_name.as_str())
            })
        {
            return Err(Failure::EvidenceChanged);
        }
        let draft = report["release"]["draft"]
            .as_bool()
            .ok_or(Failure::Malformed)?;
        let prerelease = report["release"]["prerelease"]
            .as_bool()
            .ok_or(Failure::Malformed)?;
        let published_asset = !draft
            && report["release"]["published_at"]
                .as_str()
                .is_some_and(|at| !at.is_empty())
            && asset.is_some_and(|asset| {
                asset["state"] == "uploaded" && asset["size"].as_u64().is_some_and(|size| size > 0)
            });
        let digest = if published_asset {
            asset
                .and_then(|asset| asset["digest"].as_str())
                .and_then(|digest| digest.strip_prefix("sha256:"))
                .filter(|digest| {
                    digest.len() == 64 && digest.bytes().all(|b| b.is_ascii_hexdigit())
                })
                .map(str::to_ascii_lowercase)
        } else {
            None
        };
        let evidence = GithubReleaseEvidence {
            scope: provider.scope(),
            request: request.clone(),
            observed_at: report["observed_at_unix"]
                .as_u64()
                .ok_or(Failure::Malformed)?,
            prerelease,
            published_asset,
            digest,
        };
        if !evidence.valid() {
            return Err(Failure::Malformed);
        }
        let mut store = Self::open(path).map_err(|_| Failure::Unavailable)?;
        store
            .record_github(&evidence)
            .map_err(|_| Failure::EvidenceChanged)?;
        Ok(evidence.report(evidence.observed_at, true))
    }

    /// Observe an inert Scoop manifest at a repeated pinned commit. A matching
    /// declaration is not evidence of package publication or installation.
    pub fn acquire_scoop(
        path: &std::path::Path,
        provider: &crate::github::Github,
        request: &ScoopReleaseRequest,
    ) -> Result<serde_json::Value, crate::inventory::Failure> {
        use crate::inventory::Failure;
        if !path.is_absolute() || !request.valid() || !valid_scope(&provider.scope()) {
            return Err(Failure::InvalidPath);
        }
        let identity = provider.git_identity(&request.product, &request.path)?;
        let report = provider.scoop_report(&request.bucket, &request.package)?;
        let after = provider.scoop_report(&request.bucket, &request.package)?;
        if report != after || identity != provider.git_identity(&request.product, &request.path)? {
            return Err(Failure::EvidenceChanged);
        }
        let manifest = &report["manifest"];
        let arch = match request.expected.arch {
            Arch::X64 => "64bit",
            Arch::Arm64 => "arm64",
            Arch::Universal => return Err(Failure::InvalidPath),
        };
        let rows = manifest["architectures"]
            .as_array()
            .ok_or(Failure::Malformed)?;
        let declared_sha256 = rows
            .iter()
            .find(|row| row["architecture"] == arch)
            .and_then(|row| row["declared_sha256"].as_str())
            .map(str::to_ascii_lowercase);
        let evidence = ScoopReleaseEvidence {
            scope: provider.scope(),
            request: request.clone(),
            observed_at: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_err(|_| Failure::Unavailable)?
                .as_secs(),
            manifest_version: manifest["version"]
                .as_str()
                .ok_or(Failure::Malformed)?
                .into(),
            commit_sha: report["commit_sha"]
                .as_str()
                .ok_or(Failure::Malformed)?
                .into(),
            git_blob_sha: report["git_blob_sha"]
                .as_str()
                .ok_or(Failure::Malformed)?
                .into(),
            declared_sha256,
            autoupdate_declared: manifest["autoupdate_declared"]
                .as_bool()
                .ok_or(Failure::Malformed)?,
        };
        if !evidence.valid() {
            return Err(Failure::Malformed);
        }
        let mut store = Self::open(path).map_err(|_| Failure::Unavailable)?;
        store
            .record_provider(
                &evidence.scope,
                &evidence.request,
                evidence.observed_at,
                &evidence,
            )
            .map_err(|_| Failure::EvidenceChanged)?;
        Ok(evidence.report(evidence.observed_at, true))
    }

    /// Verify exact manifest blobs twice, bound to the selected product.
    /// YAML is inert: no installer digest, schema, or publication inference.
    pub fn acquire_winget(
        path: &std::path::Path,
        provider: &crate::github::Github,
        request: &WingetReleaseRequest,
    ) -> Result<serde_json::Value, crate::inventory::Failure> {
        use crate::inventory::Failure;
        if !path.is_absolute() || !request.valid() || !valid_scope(&provider.scope()) {
            return Err(Failure::InvalidPath);
        }
        let identity = provider.git_identity(&request.product, &request.path)?;
        let report = provider.winget_content_report(&request.package, &request.version)?;
        let after = provider.winget_content_report(&request.package, &request.version)?;
        let mut before_manifest = report["manifest"].clone();
        let mut after_manifest = after["manifest"].clone();
        let before_at = before_manifest["observed_at"]
            .as_u64()
            .ok_or(Failure::Malformed)?;
        let after_at = after_manifest["observed_at"]
            .as_u64()
            .ok_or(Failure::Malformed)?;
        before_manifest["observed_at"] = serde_json::Value::Null;
        after_manifest["observed_at"] = serde_json::Value::Null;
        if before_at == 0
            || after_at < before_at
            || before_manifest != after_manifest
            || report["files"] != after["files"]
            || identity != provider.git_identity(&request.product, &request.path)?
        {
            return Err(Failure::EvidenceChanged);
        }
        let files = report["files"].as_array().ok_or(Failure::Malformed)?;
        let files = files
            .iter()
            .map(|file| {
                if file["blob_identity_verified"] != true {
                    return Err(Failure::Malformed);
                }
                Ok((
                    file["name"].as_str().ok_or(Failure::Malformed)?.to_owned(),
                    file["git_blob_sha"]
                        .as_str()
                        .ok_or(Failure::Malformed)?
                        .to_owned(),
                ))
            })
            .collect::<Result<Vec<_>, Failure>>()?;
        let evidence = WingetReleaseEvidence {
            scope: provider.scope(),
            request: request.clone(),
            observed_at: after_at,
            commit_sha: report["manifest"]["commit_sha"]
                .as_str()
                .ok_or(Failure::Malformed)?
                .into(),
            files,
        };
        if !evidence.valid() {
            return Err(Failure::Malformed);
        }
        let mut store = Self::open(path).map_err(|_| Failure::Unavailable)?;
        store
            .record_provider(
                &evidence.scope,
                &evidence.request,
                evidence.observed_at,
                &evidence,
            )
            .map_err(|_| Failure::EvidenceChanged)?;
        Ok(evidence.report(evidence.observed_at, true))
    }

    /// Authenticate the product and exact tap recipe; never execute Ruby.
    pub fn acquire_brew(
        path: &std::path::Path,
        provider: &crate::github::Github,
        request: &BrewReleaseRequest,
    ) -> Result<serde_json::Value, crate::inventory::Failure> {
        use crate::inventory::Failure;
        if !path.is_absolute() || !request.valid() || !valid_scope(&provider.scope()) {
            return Err(Failure::InvalidPath);
        }
        let identity = provider.git_identity(&request.product, &request.path)?;
        let report = provider.package_target_report(
            &request.tap,
            &request.tap_path,
            &request.branch,
            &request.file,
        )?;
        if identity != provider.git_identity(&request.product, &request.path)? {
            return Err(Failure::EvidenceChanged);
        }
        let text = |field: &str| {
            report[field]
                .as_str()
                .map(str::to_owned)
                .ok_or(Failure::Malformed)
        };
        let mut overlapping = report["overlapping_open_pull_numbers"]
            .as_array()
            .ok_or(Failure::Malformed)?
            .iter()
            .map(|value| value.as_u64().ok_or(Failure::Malformed))
            .collect::<Result<Vec<_>, _>>()?;
        overlapping.sort_unstable();
        let evidence = BrewReleaseEvidence {
            scope: provider.scope(),
            request: request.clone(),
            observed_at: report["observed_at_unix"]
                .as_u64()
                .ok_or(Failure::Malformed)?,
            base_commit: text("base_commit")?,
            git_blob_sha: text("git_blob_sha")?,
            recipe_sha256: text("file_sha256")?,
            overlapping,
        };
        if !evidence.valid() {
            return Err(Failure::Malformed);
        }
        let mut store = Self::open(path).map_err(|_| Failure::Unavailable)?;
        store
            .record_provider(
                &evidence.scope,
                &evidence.request,
                evidence.observed_at,
                &evidence,
            )
            .map_err(|_| Failure::EvidenceChanged)?;
        Ok(evidence.report(evidence.observed_at, true))
    }

    /// Acquire only public index metadata, twice to detect observed drift.
    /// No credential, archive download, package submission or install.
    pub fn acquire_crate(
        path: &std::path::Path,
        scope: &crate::inventory::Scope,
        request: &CrateReleaseRequest,
    ) -> Result<serde_json::Value, crate::inventory::Failure> {
        Self::acquire_crate_with(path, scope, request, crate::registry::crate_report)
    }

    fn acquire_crate_with(
        path: &std::path::Path,
        scope: &crate::inventory::Scope,
        request: &CrateReleaseRequest,
        mut read: impl FnMut(&str, &str) -> Result<serde_json::Value, crate::inventory::Failure>,
    ) -> Result<serde_json::Value, crate::inventory::Failure> {
        use crate::inventory::Failure;
        if !path.is_absolute() || !request.valid() || !valid_scope(scope) {
            return Err(Failure::InvalidPath);
        }
        let first = read(&request.package, &request.version)?;
        let second = read(&request.package, &request.version)?;
        if first != second {
            return Err(Failure::EvidenceChanged);
        }
        let observed_at = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(|_| Failure::Unavailable)?
            .as_secs();
        let evidence = CrateReleaseEvidence::from_report(scope, request, observed_at, &second)?;
        let mut store = Self::open(path).map_err(|_| Failure::Unavailable)?;
        store
            .record_provider(scope, request, observed_at, &evidence)
            .map_err(|_| Failure::EvidenceChanged)?;
        Ok(evidence.report(observed_at, true))
    }

    fn record_github(&mut self, evidence: &GithubReleaseEvidence) -> Result<(), ReleaseStoreError> {
        if !evidence.valid() {
            return Err(ReleaseStoreError::Invalid);
        }
        self.record_provider(
            &evidence.scope,
            &evidence.request,
            evidence.observed_at,
            evidence,
        )
    }

    fn record_provider(
        &mut self,
        account: &crate::inventory::Scope,
        request: &impl Serialize,
        observed_at: u64,
        evidence: &impl Serialize,
    ) -> Result<(), ReleaseStoreError> {
        use rusqlite::{params, OptionalExtension};
        let scope = wire_key(account)?;
        let binding = wire_key(request)?;
        let payload = wire_key(evidence)?;
        let at = i64::try_from(observed_at).map_err(|_| ReleaseStoreError::Invalid)?;
        let tx = self
            .conn
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        if validate_release_schema(&tx)? != 2 {
            return Err(ReleaseStoreError::Invalid);
        }
        let prior: Option<bool> = tx
            .query_row(
                "SELECT typeof(payload)='text' AND CAST(payload AS BLOB)=CAST(?4 AS BLOB)
                 FROM github_release_observation WHERE scope=?1 AND binding=?2 AND as_of=?3",
                params![scope, binding, at, payload],
                |row| row.get(0),
            )
            .optional()?;
        match prior {
            Some(true) => {}
            Some(false) => return Err(ReleaseStoreError::Conflict),
            None => {
                tx.execute(
                    "INSERT INTO github_release_observation VALUES (?1,?2,?3,?4)",
                    params![scope, binding, at, payload],
                )?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    fn github_queue(
        &self,
        scope: &crate::inventory::Scope,
        now: u64,
    ) -> Result<Vec<serde_json::Value>, ReleaseStoreError> {
        if validate_release_schema(&self.conn)? == 1 {
            return Ok(Vec::new());
        }
        let now_sql = i64::try_from(now).map_err(|_| ReleaseStoreError::Invalid)?;
        let mut stmt = self.conn.prepare(
            "SELECT CASE WHEN typeof(binding)='text' AND length(CAST(binding AS BLOB))<=4096
                         THEN binding ELSE NULL END,as_of,
                    CASE WHEN typeof(payload)='text' AND length(CAST(payload AS BLOB))<=8192
                         THEN payload ELSE NULL END
             FROM (SELECT *,row_number() OVER (PARTITION BY binding ORDER BY as_of DESC) AS ordinal
                   FROM github_release_observation WHERE scope=?1 AND as_of<=?2)
             WHERE ordinal=1 ORDER BY as_of DESC,binding LIMIT 101",
        )?;
        let mut rows = stmt.query(rusqlite::params![wire_key(scope)?, now_sql])?;
        let mut reports = Vec::new();
        while let Some(row) = rows.next()? {
            let binding: Option<String> = row.get(0)?;
            let at: i64 = row.get(1)?;
            let payload: Option<String> = row.get(2)?;
            let payload = payload.ok_or(ReleaseStoreError::Invalid)?;
            let evidence: StoredGithubEvidence =
                serde_json::from_str(&payload).map_err(|_| ReleaseStoreError::Invalid)?;
            reports.push(evidence.report(scope, binding.as_deref(), at, now)?);
        }
        Ok(reports)
    }

    /// Exact observation identity, immutable history, idempotent retry.
    pub fn record(
        &mut self,
        scope: &crate::inventory::Scope,
        bytes: &[u8],
    ) -> Result<(), ReleaseStoreError> {
        use rusqlite::{params, OptionalExtension};
        let input = parse_manual(bytes).ok_or(ReleaseStoreError::Invalid)?;
        if !valid_record_binding(&input, scope) {
            return Err(ReleaseStoreError::Invalid);
        }
        let payload = wire_key(&input)?;
        if payload.len() > 1024 * 1024 {
            return Err(ReleaseStoreError::Invalid);
        }
        let actor = scope.actor.provider_id().to_string();
        let selection = scope.selection.to_string();
        let product = input.release.product.provider_id().to_string();
        let channel = wire_key(&input.mapping.channel)?;
        let architecture = wire_key(&input.mapping.arch)?;
        let at = i64::try_from(input.observed_now).map_err(|_| ReleaseStoreError::Invalid)?;
        let tx = self
            .conn
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        // Compare immutable evidence inside SQLite. Never decode an
        // existing oversized or non-text payload to decide an idempotent retry.
        let prior: Option<i64> = tx.query_row(
            "SELECT CASE
                WHEN typeof(payload)!='text' OR length(CAST(payload AS BLOB))>1048576 THEN -1
                WHEN CAST(payload AS BLOB)=CAST(?10 AS BLOB) THEN 1 ELSE 0 END
             FROM release_observation WHERE host=?1 AND actor=?2 AND selection=?3 AND product=?4 AND channel=?5 AND package=?6 AND architecture=?7 AND version=?8 AND as_of=?9",
            params![scope.actor.host(),actor,selection,product,channel,input.mapping.package,architecture,input.release.version,at,payload],
            |row| row.get(0),
        ).optional()?;
        match prior {
            Some(1) => {}
            Some(-1) => return Err(ReleaseStoreError::Invalid),
            Some(_) => return Err(ReleaseStoreError::Conflict),
            None => {
                tx.execute(
                    "INSERT INTO release_observation VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10)",
                    params![
                        scope.actor.host(),
                        actor,
                        selection,
                        product,
                        channel,
                        input.mapping.package,
                        architecture,
                        input.release.version,
                        at,
                        payload
                    ],
                )?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    /// Latest observation for each exact release/channel/architecture, re-evaluated
    /// at a caller-specified time. Version ordering and submission authority are unknown.
    pub fn queue(
        &self,
        scope: &crate::inventory::Scope,
        now: u64,
    ) -> Result<serde_json::Value, ReleaseStoreError> {
        if !valid_scope(scope) || now == 0 {
            return Err(ReleaseStoreError::Invalid);
        }
        let now_sql = i64::try_from(now).map_err(|_| ReleaseStoreError::Invalid)?;
        let mut stmt = self.conn.prepare(
            "SELECT product,channel,package,architecture,version,as_of,
                CASE WHEN typeof(payload)='text' AND length(CAST(payload AS BLOB))<=1048576
                    AND length(CAST(product AS BLOB))<=20
                    AND length(CAST(channel AS BLOB))<=32
                    AND length(CAST(package AS BLOB))<=256
                    AND length(CAST(architecture AS BLOB))<=32
                    AND length(CAST(version AS BLOB))<=256
                    THEN payload ELSE NULL END FROM (
                SELECT *,row_number() OVER (
                    PARTITION BY product,channel,package,architecture,version ORDER BY as_of DESC
                ) AS ordinal FROM release_observation
                WHERE host=?1 AND actor=?2 AND selection=?3 AND as_of<=?4
            ) WHERE ordinal=1
            ORDER BY as_of DESC,product,channel,package,architecture,version LIMIT 101",
        )?;
        let mut rows = stmt.query(rusqlite::params![
            scope.actor.host(),
            scope.actor.provider_id().to_string(),
            scope.selection.to_string(),
            now_sql
        ])?;
        let mut reports = Vec::new();
        while let Some(row) = rows.next()? {
            // Reject oversized persisted evidence before allocating Rust strings.
            // This bounds decoding, not SQLite's internal query memory.
            let payload: Option<String> = row.get(6)?;
            let payload = payload.ok_or(ReleaseStoreError::Invalid)?;
            let product: String = row.get(0)?;
            let channel: String = row.get(1)?;
            let package: String = row.get(2)?;
            let architecture: String = row.get(3)?;
            let version: String = row.get(4)?;
            let at: i64 = row.get(5)?;
            let input = parse_manual(payload.as_bytes()).ok_or(ReleaseStoreError::Invalid)?;
            if !valid_record_binding(&input, scope)
                || input.release.product.provider_id().to_string() != product
                || wire_key(&input.mapping.channel)? != channel
                || input.mapping.package != package
                || wire_key(&input.mapping.arch)? != architecture
                || input.release.version != version
                || i64::try_from(input.observed_now).ok() != Some(at)
            {
                return Err(ReleaseStoreError::Invalid);
            }
            reports.push(report_at(&input, now));
        }
        let provider_rows = self.github_queue(scope, now)?;
        let mixed = !provider_rows.is_empty();
        reports.extend(provider_rows);
        reports.sort_by_key(|row| std::cmp::Reverse(row["input_as_of"].as_u64().unwrap_or(0)));
        let truncated = reports.len() > 100;
        reports.truncate(100);
        Ok(serde_json::json!({
            "schema_version":1,
            "scope":scope,
            "as_of":now,
            "completeness":"partial",
            "provenance":if mixed {"historical_mixed_unverified_storage"} else {"historical_manual_unverified_input"},
            "rows":reports,
            "truncated":truncated,
            "latest_version_known":false,
            "live_authority":false,
            "installation_verified":false,
            "submission_authorized":false,
            "remote_mutation":false
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn five_channel_refresh_preserves_failures_and_never_substitutes_history() {
        use crate::inventory::Failure;
        let mut calls = Vec::new();
        let report = sync_channel_reports(|channel| {
            calls.push(channel);
            match channel {
                Channel::WinGet => Err(Failure::SearchIncomplete),
                Channel::Homebrew => Err(Failure::EvidenceChanged),
                _ => Ok(serde_json::json!({"decision":{"state":"unknown"}})),
            }
        });
        assert_eq!(
            calls,
            [
                Channel::GitHubReleases,
                Channel::Scoop,
                Channel::WinGet,
                Channel::Homebrew,
                Channel::CratesIo
            ]
        );
        assert_eq!(report["channels_observed"], 3);
        assert_eq!(report["rows"][2]["failure"], "search_incomplete");
        assert_eq!(report["rows"][3]["failure"], "evidence_changed");
        assert!(report["rows"][2]["observation"].is_null());
        assert!(report["rows"][3]["observation"].is_null());
        assert_eq!(report["submission_authorized"], false);
        assert_eq!(report["remote_mutation"], false);
    }

    #[test]
    fn five_channel_store_reconciles_same_product_and_preserves_idempotence() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("sync.db");
        let scope = crate::inventory::Scope {
            actor: RepoId::new("github.com", 9).unwrap(),
            selection: 1,
        };
        let product = RepoId::new("github.com", 42).unwrap();
        let artifact = Artifact {
            arch: Arch::X64,
            sha256: "a".repeat(64),
        };
        let request = ReleaseSyncRequest {
            github: GithubReleaseRequest {
                product: product.clone(),
                path: "fixture/repo".into(),
                release_id: 7,
                asset_id: 9,
                asset_name: "fixture.zip".into(),
                tag: "v1.0.0".into(),
                expected: artifact.clone(),
            },
            scoop: ScoopReleaseRequest {
                product: product.clone(),
                path: "fixture/repo".into(),
                bucket: "main".into(),
                package: "fixture".into(),
                version: "1.0.0".into(),
                expected: artifact.clone(),
            },
            winget: WingetReleaseRequest {
                product: product.clone(),
                path: "fixture/repo".into(),
                package: "Fixture.Package".into(),
                version: "1.0.0".into(),
                expected: artifact.clone(),
            },
            brew: BrewReleaseRequest {
                product: product.clone(),
                path: "fixture/repo".into(),
                tap: RepoId::new("github.com", 43).unwrap(),
                tap_path: "fixture/tap".into(),
                branch: "main".into(),
                file: "Formula/fixture.rb".into(),
                version: "1.0.0".into(),
                expected: artifact.clone(),
            },
            crates_io: CrateReleaseRequest {
                product: product.clone(),
                package: "fixture".into(),
                version: "1.0.0".into(),
                expected_sha256: artifact.sha256.clone(),
            },
        };
        assert!(request.valid());
        assert!(ReleaseSyncRequest::parse(&serde_json::to_vec(&request).unwrap()).is_some());
        assert!(ReleaseSyncRequest::parse(b"{}").is_none());
        assert!(ReleaseSyncRequest::parse(&vec![b' '; 65537]).is_none());
        let mut invalid = request.clone();
        invalid.crates_io.version = "2.0.0".into();
        assert!(!invalid.valid());
        assert!(ReleaseSyncRequest::parse(&serde_json::to_vec(&invalid).unwrap()).is_none());
        invalid = request.clone();
        invalid.brew.product = RepoId::new("github.com", 44).unwrap();
        assert!(!invalid.valid());
        let github = GithubReleaseEvidence {
            scope: scope.clone(),
            request: request.github,
            observed_at: 100,
            prerelease: false,
            published_asset: true,
            digest: Some(artifact.sha256.clone()),
        };
        let scoop = ScoopReleaseEvidence {
            scope: scope.clone(),
            request: request.scoop,
            observed_at: 100,
            manifest_version: "1.0.0".into(),
            commit_sha: "b".repeat(40),
            git_blob_sha: "c".repeat(40),
            declared_sha256: Some(artifact.sha256.clone()),
            autoupdate_declared: false,
        };
        let winget = WingetReleaseEvidence {
            scope: scope.clone(),
            request: request.winget,
            observed_at: 100,
            commit_sha: "b".repeat(40),
            files: vec![("Fixture.Package.installer.yaml".into(), "c".repeat(40))],
        };
        let brew = BrewReleaseEvidence {
            scope: scope.clone(),
            request: request.brew,
            observed_at: 100,
            base_commit: "b".repeat(40),
            git_blob_sha: "c".repeat(40),
            recipe_sha256: "d".repeat(64),
            overlapping: vec![7],
        };
        let registry = CrateReleaseEvidence::from_report(
            &scope,
            &request.crates_io,
            100,
            &serde_json::json!({
                "source":"crates.io_sparse_index","version_record_observed":true,
                "package":"fixture","version":"1.0.0",
                "declared_archive_sha256":artifact.sha256,"yanked":false
            }),
        )
        .unwrap();
        assert!(github.valid() && scoop.valid() && winget.valid() && brew.valid());
        let mut store = ReleaseStore::open(&path).unwrap();
        for _ in 0..2 {
            store.record_github(&github).unwrap();
            store
                .record_provider(&scope, &scoop.request, 100, &scoop)
                .unwrap();
            store
                .record_provider(&scope, &winget.request, 100, &winget)
                .unwrap();
            store
                .record_provider(&scope, &brew.request, 100, &brew)
                .unwrap();
            store
                .record_provider(&scope, &registry.request, 100, &registry)
                .unwrap();
        }
        drop(store);
        let store = ReleaseStore::open_read_only(&path).unwrap();
        let history = store.queue(&scope, 100).unwrap();
        let rows = history["rows"].as_array().unwrap();
        assert_eq!(rows.len(), 5);
        for channel in [
            Channel::GitHubReleases,
            Channel::Scoop,
            Channel::WinGet,
            Channel::Homebrew,
            Channel::CratesIo,
        ] {
            let channel = serde_json::to_value(channel).unwrap();
            let row = rows.iter().find(|row| row["channel"] == channel).unwrap();
            assert_eq!(row["product"], serde_json::to_value(&product).unwrap());
            assert_eq!(row["installation_verified"], false);
            assert_eq!(row["submission_authorized"], false);
            assert_eq!(row["remote_mutation"], false);
            assert!(row["decision"]["reason"].is_string());
        }
    }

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

        for channel in [
            Channel::WinGet,
            Channel::GitHubReleases,
            Channel::Scoop,
            Channel::Homebrew,
            Channel::CratesIo,
            Channel::Manual,
        ] {
            let (mut map, release, mut observation) = fixture();
            map.channel = channel;
            observation.channel = channel;
            observation.publication = Publication::Published {
                version: release.version.clone(),
                artifact: Some(release.artifact.clone()),
            };
            for (at, succeeded, state, reason, actor, next_action) in [
                (
                    80,
                    true,
                    State::Verified,
                    Reason::ExactInstallationVerified,
                    Actor::None,
                    NextAction::None,
                ),
                (
                    100,
                    false,
                    State::InstallFailed,
                    Reason::InstallationFailed,
                    Actor::Unknown,
                    NextAction::InvestigateInstallFailure,
                ),
                (
                    79,
                    true,
                    State::PublishedUnverified,
                    Reason::InstallationMissingOrStale,
                    Actor::Contributor,
                    NextAction::VerifyInstallation,
                ),
                (
                    101,
                    true,
                    State::PublishedUnverified,
                    Reason::InstallationMissingOrStale,
                    Actor::Contributor,
                    NextAction::VerifyInstallation,
                ),
                (
                    0,
                    false,
                    State::PublishedUnverified,
                    Reason::InstallationMissingOrStale,
                    Actor::Contributor,
                    NextAction::VerifyInstallation,
                ),
            ] {
                observation.install = Some(Installation {
                    version: release.version.clone(),
                    artifact: release.artifact.clone(),
                    observed_at: at,
                    succeeded,
                });
                assert_eq!(
                    evaluate(&map, &release, &observation, 100, 20),
                    Decision {
                        state,
                        reason,
                        actor,
                        source: EvidenceSource::Installation,
                        next_action,
                        observed_at: if (80..=100).contains(&at) { at } else { 95 },
                    }
                );
            }
        }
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
    fn false_current_manifest_never_accepts_wrong_artifact_or_channel() {
        for channel in [
            Channel::Scoop,
            Channel::Homebrew,
            Channel::WinGet,
            Channel::CratesIo,
        ] {
            let (mut map, release, mut observation) = fixture();
            map.channel = channel;
            observation.channel = channel;
            map.automatic = true;
            observation.auto_wait_until = Some(120);
            observation.install = Some(Installation {
                version: release.version.clone(),
                artifact: release.artifact.clone(),
                observed_at: 98,
                succeeded: true,
            });
            observation.publication = Publication::Published {
                version: release.version.clone(),
                artifact: Some(Artifact {
                    arch: release.artifact.arch,
                    sha256: "b".repeat(64),
                }),
            };
            assert_eq!(
                evaluate(&map, &release, &observation, 100, 20).reason,
                Reason::ChecksumMismatch
            );
            observation.publication = Publication::Published {
                version: release.version.clone(),
                artifact: None,
            };
            assert_eq!(
                evaluate(&map, &release, &observation, 100, 20).reason,
                Reason::ArtifactUnknown
            );
            observation.publication = Publication::Unknown;
            assert_eq!(
                evaluate(&map, &release, &observation, 100, 20).reason,
                Reason::PublicationUnknown
            );
            observation.publication = Publication::Published {
                version: " ".into(),
                artifact: Some(release.artifact.clone()),
            };
            assert_eq!(
                evaluate(&map, &release, &observation, 100, 20).reason,
                Reason::PublicationUnknown
            );
            observation.publication = Publication::Published {
                version: "older".into(),
                artifact: Some(release.artifact.clone()),
            };
            assert_eq!(
                evaluate(&map, &release, &observation, 100, 20).state,
                State::AwaitingAutomation
            );
            observation.package = "other/tap/package".into();
            assert_eq!(
                evaluate(&map, &release, &observation, 100, 20).reason,
                Reason::IdentityMismatch
            );
        }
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
    fn automatic_deadline_and_exception_precedence_is_channel_independent() {
        for channel in [
            Channel::Scoop,
            Channel::Homebrew,
            Channel::WinGet,
            Channel::CratesIo,
        ] {
            let (mut mapping, release, mut observation) = fixture();
            mapping.channel = channel;
            mapping.automatic = true;
            observation.channel = channel;
            for (deadline, state, reason, actor, action) in [
                (
                    None,
                    State::Unknown,
                    Reason::PublicationUnknown,
                    Actor::Unknown,
                    NextAction::VerifyPublication,
                ),
                (
                    Some(0),
                    State::Unknown,
                    Reason::PublicationUnknown,
                    Actor::Unknown,
                    NextAction::VerifyPublication,
                ),
                (
                    Some(101),
                    State::AwaitingAutomation,
                    Reason::AutomaticUpdateWindow,
                    Actor::Automation,
                    NextAction::WaitForAutomation,
                ),
                (
                    Some(100),
                    State::Drift,
                    Reason::ManualUpdateNeeded,
                    Actor::Contributor,
                    NextAction::PrepareManualUpdate,
                ),
                (
                    Some(99),
                    State::Drift,
                    Reason::ManualUpdateNeeded,
                    Actor::Contributor,
                    NextAction::PrepareManualUpdate,
                ),
            ] {
                observation.auto_wait_until = deadline;
                assert_eq!(
                    evaluate(&mapping, &release, &observation, 100, 20),
                    Decision {
                        state,
                        reason,
                        actor,
                        source: EvidenceSource::AutomationWindow,
                        next_action: action,
                        observed_at: 95,
                    }
                );
                observation.manual_exception = true;
                assert_eq!(
                    evaluate(&mapping, &release, &observation, 100, 20),
                    Decision {
                        state: State::Blocked,
                        reason: Reason::ManualException,
                        actor: Actor::Unknown,
                        source: EvidenceSource::Observation,
                        next_action: NextAction::ReviewManualException,
                        observed_at: 95,
                    }
                );
                observation.manual_exception = false;
                observation.observed_at = 79;
                assert_eq!(
                    evaluate(&mapping, &release, &observation, 100, 20),
                    Decision {
                        state: State::Unknown,
                        reason: Reason::StaleObservation,
                        actor: Actor::Unknown,
                        source: EvidenceSource::Observation,
                        next_action: NextAction::RefreshEvidence,
                        observed_at: 79,
                    }
                );
                observation.observed_at = 95;
            }
        }
    }

    #[test]
    fn publication_and_submission_followups_preserve_exact_decisions_across_channels() {
        for channel in [
            Channel::GitHubReleases,
            Channel::Scoop,
            Channel::Homebrew,
            Channel::WinGet,
            Channel::CratesIo,
        ] {
            let (mut mapping, release, mut observation) = fixture();
            mapping.channel = channel;
            mapping.automatic = true;
            observation.channel = channel;
            observation.auto_wait_until = Some(120);
            for (submission, state, reason, source, action) in [
                (
                    Submission::Unknown,
                    State::Unknown,
                    Reason::SubmissionCoverageUnknown,
                    EvidenceSource::Submission,
                    NextAction::RefreshSubmissionCoverage,
                ),
                (
                    Submission::Present {
                        version: release.version.clone(),
                        artifact: release.artifact.clone(),
                        state: SubmissionState::Open,
                    },
                    State::AwaitingMaintainer,
                    Reason::ExistingSubmission,
                    EvidenceSource::Submission,
                    NextAction::InspectExistingSubmission,
                ),
                (
                    Submission::Present {
                        version: release.version.clone(),
                        artifact: release.artifact.clone(),
                        state: SubmissionState::Merged,
                    },
                    State::MergedUnpublished,
                    Reason::MergedNotPublished,
                    EvidenceSource::PublicationAndSubmission,
                    NextAction::VerifyPublication,
                ),
                (
                    Submission::Present {
                        version: release.version.clone(),
                        artifact: release.artifact.clone(),
                        state: SubmissionState::Rejected,
                    },
                    State::Blocked,
                    Reason::PreviousRejection,
                    EvidenceSource::Submission,
                    NextAction::ReviewRejection,
                ),
                (
                    Submission::Present {
                        version: release.version.clone(),
                        artifact: Artifact {
                            arch: release.artifact.arch,
                            sha256: "b".repeat(64),
                        },
                        state: SubmissionState::Open,
                    },
                    State::Blocked,
                    Reason::ConflictingSubmission,
                    EvidenceSource::Submission,
                    NextAction::InvestigateSubmissionConflict,
                ),
            ] {
                observation.submission = submission;
                assert_eq!(
                    evaluate(&mapping, &release, &observation, 100, 20),
                    Decision {
                        state,
                        reason,
                        actor: Actor::Unknown,
                        source,
                        next_action: action,
                        observed_at: 95,
                    }
                );
                observation.publication = Publication::Unknown;
                assert_eq!(
                    evaluate(&mapping, &release, &observation, 100, 20),
                    Decision {
                        state: State::Unknown,
                        reason: Reason::PublicationUnknown,
                        actor: Actor::Unknown,
                        source: EvidenceSource::Publication,
                        next_action: NextAction::VerifyPublication,
                        observed_at: 95,
                    }
                );
                observation.publication = Publication::Absent;
            }
            observation.publication = Publication::Published {
                version: release.version.clone(),
                artifact: Some(release.artifact.clone()),
            };
            for (succeeded, state, reason, actor, action) in [
                (
                    true,
                    State::Verified,
                    Reason::ExactInstallationVerified,
                    Actor::None,
                    NextAction::None,
                ),
                (
                    false,
                    State::InstallFailed,
                    Reason::InstallationFailed,
                    Actor::Unknown,
                    NextAction::InvestigateInstallFailure,
                ),
            ] {
                observation.install = Some(Installation {
                    version: release.version.clone(),
                    artifact: release.artifact.clone(),
                    observed_at: 98,
                    succeeded,
                });
                assert_eq!(
                    evaluate(&mapping, &release, &observation, 100, 20),
                    Decision {
                        state,
                        reason,
                        actor,
                        source: EvidenceSource::Installation,
                        next_action: action,
                        observed_at: 98,
                    }
                );
            }
            observation.install.as_mut().unwrap().observed_at = 79;
            assert_eq!(
                evaluate(&mapping, &release, &observation, 100, 20),
                Decision {
                    state: State::PublishedUnverified,
                    reason: Reason::InstallationMissingOrStale,
                    actor: Actor::Contributor,
                    source: EvidenceSource::Installation,
                    next_action: NextAction::VerifyInstallation,
                    observed_at: 95,
                }
            );
        }
    }

    #[test]
    fn exact_release_followup_source_action_and_time_remain_non_authoritative() {
        let (mut mapping, mut release, mut observation) = fixture();
        let decision = |mapping: &Mapping, release: &Release, observation: &Observation| {
            serde_json::to_value(evaluate(mapping, release, observation, 100, 20)).unwrap()
        };
        assert_eq!(
            decision(&mapping, &release, &observation),
            serde_json::json!({
                "state":"drift","reason":"manual_update_needed","actor":"contributor",
                "source":"publication_and_submission","next_action":"prepare_manual_update",
                "observed_at":95
            })
        );
        observation.submission = Submission::Present {
            version: release.version.clone(),
            artifact: release.artifact.clone(),
            state: SubmissionState::Open,
        };
        assert_eq!(
            decision(&mapping, &release, &observation),
            serde_json::json!({
                "state":"awaiting_maintainer","reason":"existing_submission","actor":"unknown",
                "source":"submission","next_action":"inspect_existing_submission",
                "observed_at":95
            })
        );
        observation.submission = Submission::NoneConfirmed;
        mapping.channel = Channel::Scoop;
        observation.channel = Channel::Scoop;
        mapping.automatic = true;
        observation.auto_wait_until = Some(120);
        assert_eq!(
            decision(&mapping, &release, &observation),
            serde_json::json!({
                "state":"awaiting_automation","reason":"automatic_update_window","actor":"automation",
                "source":"automation_window","next_action":"wait_for_automation","observed_at":95
            })
        );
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
            decision(&mapping, &release, &observation),
            serde_json::json!({
                "state":"verified","reason":"exact_installation_verified","actor":"none",
                "source":"installation","next_action":"none","observed_at":98
            })
        );
        release.artifact.sha256 = "b".repeat(64);
        assert_eq!(
            decision(&mapping, &release, &observation),
            serde_json::json!({
                "state":"blocked","reason":"checksum_mismatch","actor":"unknown",
                "source":"publication","next_action":"review_artifact","observed_at":95
            })
        );
        let wire = serde_json::json!({
            "schema_version":1,"observed_now":100,"max_age":20,
            "mapping":mapping,"release":release,"observation":observation
        });
        let report = manual_report(wire.to_string().as_bytes()).unwrap();
        assert_eq!(report["scope"], "manual_unverified_input");
        assert_eq!(report["live_authority"], false);
        assert_eq!(report["installation_verified"], false);
        assert_eq!(report["submission_authorized"], false);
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

    #[test]
    fn historical_release_evidence_cannot_mature_after_its_recorded_time() {
        let root = tempfile::tempdir().unwrap();
        let scope = crate::inventory::Scope {
            actor: RepoId::new("github.com", 9).unwrap(),
            selection: 1,
        };
        let mut store = ReleaseStore::open(&root.path().join("releases.db")).unwrap();
        for channel in [
            Channel::Scoop,
            Channel::Homebrew,
            Channel::WinGet,
            Channel::CratesIo,
        ] {
            let (mut mapping, release, mut observation) = fixture();
            mapping.channel = channel;
            observation.channel = channel;
            observation.publication = Publication::Published {
                version: release.version.clone(),
                artifact: Some(release.artifact.clone()),
            };
            observation.install = Some(Installation {
                version: release.version.clone(),
                artifact: release.artifact.clone(),
                observed_at: 110,
                succeeded: true,
            });
            let mut input = ManualInput {
                schema_version: 1,
                observed_now: 100,
                max_age: 20,
                mapping,
                release,
                observation,
            };
            let bytes = serde_json::to_vec(&input).unwrap();
            assert!(manual_report(&bytes).is_none());
            assert_eq!(
                store.record(&scope, &bytes),
                Err(ReleaseStoreError::Invalid)
            );
            input.observation.install.as_mut().unwrap().observed_at = 98;
            input.observation.observed_at = 110;
            let bytes = serde_json::to_vec(&input).unwrap();
            assert!(manual_report(&bytes).is_none());
            assert_eq!(
                store.record(&scope, &bytes),
                Err(ReleaseStoreError::Invalid)
            );
            input.observation.observed_at = 95;
            let bytes = serde_json::to_vec(&input).unwrap();
            assert_eq!(
                manual_report(&bytes).unwrap()["decision"]["state"],
                "verified"
            );
            store.record(&scope, &bytes).unwrap();
        }
        assert!(store.queue(&scope, 99).unwrap()["rows"]
            .as_array()
            .unwrap()
            .is_empty());
        let report = store.queue(&scope, 110).unwrap();
        let rows = report["rows"].as_array().unwrap();
        assert_eq!(rows.len(), 4);
        for row in rows {
            assert_eq!(row["decision"]["state"], "verified");
            assert_eq!(row["decision"]["observed_at"], 98);
            assert_eq!(row["input_as_of"], 100);
            assert_eq!(row["installation_verified"], false);
            assert_eq!(row["submission_authorized"], false);
        }
    }

    #[test]
    fn historical_release_queue_refuses_payload_binding_tampering() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("releases.db");
        let scope = crate::inventory::Scope {
            actor: RepoId::new("github.com", 9).unwrap(),
            selection: 1,
        };
        let (mapping, release, observation) = fixture();
        let input = ManualInput {
            schema_version: 1,
            observed_now: 100,
            max_age: 20,
            mapping,
            release,
            observation,
        };
        let mut store = ReleaseStore::open(&path).unwrap();
        let original = serde_json::to_value(&input).unwrap();
        store
            .record(&scope, &serde_json::to_vec(&input).unwrap())
            .unwrap();
        for (section, field, value) in [
            ("observation", "package", serde_json::json!("Other.Package")),
            ("observation", "channel", serde_json::json!("scoop")),
        ] {
            let mut changed = original.clone();
            changed[section][field] = value;
            let bytes = serde_json::to_vec(&changed).unwrap();
            assert_eq!(
                store.record(&scope, &bytes),
                Err(ReleaseStoreError::Invalid)
            );
            store
                .conn
                .execute(
                    "UPDATE release_observation SET payload=?1",
                    [changed.to_string()],
                )
                .unwrap();
            assert_eq!(store.queue(&scope, 100), Err(ReleaseStoreError::Invalid));
        }
        for (field, value) in [
            ("arch", serde_json::json!("arm64")),
            ("sha256", serde_json::json!("invalid")),
        ] {
            let mut changed = original.clone();
            changed["release"]["artifact"][field] = value;
            let bytes = serde_json::to_vec(&changed).unwrap();
            assert_eq!(
                store.record(&scope, &bytes),
                Err(ReleaseStoreError::Invalid)
            );
            store
                .conn
                .execute(
                    "UPDATE release_observation SET payload=?1",
                    [changed.to_string()],
                )
                .unwrap();
            assert_eq!(store.queue(&scope, 100), Err(ReleaseStoreError::Invalid));
        }
        // The byte bound must also apply to retries, multibyte text and non-text blobs.
        let retry = serde_json::to_vec(&input).unwrap();
        // Value serializes maps in a different order than the typed wire record.
        // Restore the exact canonical bytes, not just a semantically equal object.
        let canonical = wire_key(&input).unwrap();
        for oversized in ["x".repeat(1024 * 1024 + 1), "é".repeat(524_289)] {
            store
                .conn
                .execute("UPDATE release_observation SET payload=?1", [oversized])
                .unwrap();
            assert_eq!(store.queue(&scope, 100), Err(ReleaseStoreError::Invalid));
            assert_eq!(
                store.record(&scope, &retry),
                Err(ReleaseStoreError::Invalid)
            );
        }
        store
            .conn
            .execute("UPDATE release_observation SET payload=x'7b7d'", [])
            .unwrap();
        assert_eq!(store.queue(&scope, 100), Err(ReleaseStoreError::Invalid));
        assert_eq!(
            store.record(&scope, &retry),
            Err(ReleaseStoreError::Invalid)
        );
        store
            .conn
            .execute("UPDATE release_observation SET payload=?1", [canonical])
            .unwrap();
        store.record(&scope, &retry).unwrap();
        assert_eq!(
            store.queue(&scope, 100).unwrap()["rows"][0]["decision"]["state"],
            "drift"
        );
    }

    #[test]
    fn crate_acquisition_rejects_partial_reads_and_drift_before_storage() {
        use crate::inventory::{Failure, Scope};
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("crate.db");
        let scope = Scope {
            actor: RepoId::new("github.com", 9).unwrap(),
            selection: 1,
        };
        let request = CrateReleaseRequest {
            product: RepoId::new("github.com", 42).unwrap(),
            package: "fixture".into(),
            version: "1.0.0".into(),
            expected_sha256: "a".repeat(64),
        };
        let good = serde_json::json!({
            "source":"crates.io_sparse_index","version_record_observed":true,
            "package":"fixture","version":"1.0.0","declared_archive_sha256":"a".repeat(64),
            "yanked":false
        });
        let mut yanked = good.clone();
        yanked["yanked"] = true.into();
        let mut malformed = good.clone();
        malformed["declared_archive_sha256"] = "invalid".into();
        let mut wrong = good.clone();
        wrong["version"] = "2.0.0".into();
        let scenarios = [
            (vec![Err(Failure::RateLimited)], Failure::RateLimited, 1),
            (
                vec![Ok(good.clone()), Err(Failure::Unavailable)],
                Failure::Unavailable,
                2,
            ),
            (
                vec![Ok(good.clone()), Ok(yanked)],
                Failure::EvidenceChanged,
                2,
            ),
            (
                vec![Ok(malformed.clone()), Ok(malformed)],
                Failure::Malformed,
                2,
            ),
            (
                vec![Ok(wrong.clone()), Ok(wrong)],
                Failure::EvidenceChanged,
                2,
            ),
        ];
        for (responses, failure, count) in scenarios {
            let mut responses = responses.into_iter();
            let mut calls = 0;
            let result =
                ReleaseStore::acquire_crate_with(&path, &scope, &request, |name, version| {
                    calls += 1;
                    assert_eq!(name, "fixture");
                    assert_eq!(version, "1.0.0");
                    responses.next().expect("unexpected extra registry read")
                });
            assert_eq!(result, Err(failure));
            assert_eq!(calls, count);
            assert!(!path.exists());
        }
        let mut invalid = request.clone();
        invalid.package = "../bad".into();
        assert_eq!(
            ReleaseStore::acquire_crate_with(&path, &scope, &invalid, |_, _| {
                panic!("invalid request must not reach registry")
            }),
            Err(Failure::InvalidPath)
        );
        let mut calls = 0;
        let live = ReleaseStore::acquire_crate_with(&path, &scope, &request, |_, _| {
            calls += 1;
            Ok(good.clone())
        })
        .unwrap();
        assert_eq!(calls, 2);
        assert_eq!(live["scope"], "public_crate_index_observation");
        assert_eq!(live["submission_authorized"], false);
        let at = live["input_as_of"].as_u64().unwrap();
        let before = std::fs::read(&path).unwrap();
        let mut calls = 0;
        let result = ReleaseStore::acquire_crate_with(&path, &scope, &request, |_, _| {
            calls += 1;
            if calls == 1 {
                Ok(good.clone())
            } else {
                Err(Failure::RateLimited)
            }
        });
        assert_eq!(result, Err(Failure::RateLimited));
        assert_eq!(calls, 2);
        assert_eq!(std::fs::read(&path).unwrap(), before);
        let history = ReleaseStore::open_read_only(&path)
            .unwrap()
            .queue(&scope, at)
            .unwrap();
        assert_eq!(history["rows"].as_array().unwrap().len(), 1);
        assert_eq!(
            history["rows"][0]["scope"],
            "historical_crate_unverified_storage"
        );
        assert_eq!(
            history["rows"][0]["declared_archive_sha256"],
            "a".repeat(64)
        );
    }

    #[test]
    fn crate_history_preserves_yank_checksum_scope_and_idempotence() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("crate.db");
        let mut store = ReleaseStore::open(&path).unwrap();
        let scope = crate::inventory::Scope {
            actor: RepoId::new("github.com", 9).unwrap(),
            selection: 1,
        };
        let request = CrateReleaseRequest {
            product: RepoId::new("github.com", 42).unwrap(),
            package: "fixture".into(),
            version: "1.0.0".into(),
            expected_sha256: "a".repeat(64),
        };
        let report = serde_json::json!({
            "source":"crates.io_sparse_index","version_record_observed":true,
            "package":"fixture","version":"1.0.0","declared_archive_sha256":"a".repeat(64),
            "yanked":false
        });
        let mut evidence =
            CrateReleaseEvidence::from_report(&scope, &request, 100, &report).unwrap();
        for _ in 0..2 {
            store
                .record_provider(&scope, &request, 100, &evidence)
                .unwrap();
        }
        let history = store.queue(&scope, 100).unwrap();
        assert_eq!(history["rows"].as_array().unwrap().len(), 1);
        let row = &history["rows"][0];
        assert_eq!(row["scope"], "historical_crate_unverified_storage");
        assert_eq!(row["registry_assessment"], "matching_archive_declaration");
        assert_eq!(row["publication_verified"], false);
        assert_eq!(row["installation_verified"], false);
        assert_eq!(row["account_scope_authenticated"], false);
        let mut other = scope.clone();
        other.selection = 2;
        assert!(store.queue(&other, 100).unwrap()["rows"]
            .as_array()
            .unwrap()
            .is_empty());
        evidence.yanked = true;
        assert!(store
            .record_provider(&scope, &request, 100, &evidence)
            .is_err());
        evidence.observed_at = 101;
        store
            .record_provider(&scope, &request, 101, &evidence)
            .unwrap();
        let yanked = store.queue(&scope, 101).unwrap();
        let row = &yanked["rows"][0];
        assert_eq!(row["registry_assessment"], "yanked");
        assert_eq!(row["decision"]["state"], "blocked");
        assert_eq!(row["decision"]["reason"], "yanked_version");
        assert_eq!(row["decision"]["next_action"], "review_yanked_version");
        evidence.declared_sha256 = "b".repeat(64);
        let both = evidence.report(101, false);
        assert_eq!(both["decision"]["reason"], "yanked_version");
        assert_eq!(both["declared_checksum_matches"], false);
        let stale = evidence.report(86502, false);
        assert_eq!(stale["decision"]["reason"], "stale_observation");
        assert_eq!(stale["yanked"], true);
        evidence.yanked = false;
        evidence.declared_sha256 = "b".repeat(64);
        evidence.observed_at = 102;
        store
            .record_provider(&scope, &request, 102, &evidence)
            .unwrap();
        drop(store);
        let store = ReleaseStore::open_read_only(&path).unwrap();
        let history = store.queue(&scope, 102).unwrap();
        assert_eq!(
            history["rows"][0]["decision"]["reason"],
            "checksum_mismatch"
        );
        assert_eq!(
            history["rows"][0]["registry_assessment"],
            "checksum_mismatch"
        );
        assert_eq!(
            store.queue(&scope, 86503).unwrap()["rows"][0]["registry_assessment"],
            "stale"
        );
        let mut invalid = report;
        invalid["version"] = "2.0.0".into();
        assert!(CrateReleaseEvidence::from_report(&scope, &request, 103, &invalid).is_err());
    }

    #[test]
    fn brew_history_distinguishes_recipe_overlap_from_submission_or_installation() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("brew.db");
        let mut store = ReleaseStore::open(&path).unwrap();
        let scope = crate::inventory::Scope {
            actor: RepoId::new("github.com", 9).unwrap(),
            selection: 1,
        };
        let mut evidence = BrewReleaseEvidence {
            scope: scope.clone(),
            request: BrewReleaseRequest {
                product: RepoId::new("github.com", 42).unwrap(),
                path: "fixture/repo".into(),
                tap: RepoId::new("github.com", 43).unwrap(),
                tap_path: "fixture/tap".into(),
                branch: "main".into(),
                file: "Formula/fixture.rb".into(),
                version: "1.0.0".into(),
                expected: Artifact {
                    arch: Arch::Arm64,
                    sha256: "a".repeat(64),
                },
            },
            observed_at: 100,
            base_commit: "b".repeat(40),
            git_blob_sha: "c".repeat(40),
            recipe_sha256: "d".repeat(64),
            overlapping: vec![7],
        };
        assert!(evidence.valid());
        store
            .record_provider(&scope, &evidence.request, 100, &evidence)
            .unwrap();
        let history = store.queue(&scope, 100).unwrap();
        let row = &history["rows"][0];
        assert_eq!(row["scope"], "historical_brew_unverified_storage");
        assert_eq!(row["recipe_assessment"], "overlap_review_required");
        assert_eq!(row["decision"]["reason"], "publication_unknown");
        assert_eq!(row["duplicate_absence_proven"], false);
        assert_eq!(row["definition_executed"], false);
        assert_eq!(row["installation_verified"], false);
        evidence.overlapping.clear();
        evidence.observed_at = 101;
        store
            .record_provider(&scope, &evidence.request, 101, &evidence)
            .unwrap();
        let history = store.queue(&scope, 101).unwrap();
        assert_eq!(
            history["rows"][0]["recipe_assessment"],
            "pinned_recipe_observed"
        );
        assert_eq!(history["rows"][0]["duplicate_absence_proven"], false);
        evidence.overlapping = vec![7, 7];
        assert!(!evidence.valid());
    }

    #[test]
    fn winget_history_preserves_pinned_blobs_without_publication_authority() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("winget.db");
        let mut store = ReleaseStore::open(&path).unwrap();
        let scope = crate::inventory::Scope {
            actor: RepoId::new("github.com", 9).unwrap(),
            selection: 1,
        };
        let mut evidence = WingetReleaseEvidence {
            scope: scope.clone(),
            request: WingetReleaseRequest {
                product: RepoId::new("github.com", 42).unwrap(),
                path: "fixture/repo".into(),
                package: "Fixture.Package".into(),
                version: "1.0.0".into(),
                expected: Artifact {
                    arch: Arch::X64,
                    sha256: "a".repeat(64),
                },
            },
            observed_at: 100,
            commit_sha: "b".repeat(40),
            files: vec![("Fixture.Package.installer.yaml".into(), "c".repeat(40))],
        };
        assert!(evidence.valid());
        store
            .record_provider(&scope, &evidence.request, 100, &evidence)
            .unwrap();
        let history = store.queue(&scope, 100).unwrap();
        let row = &history["rows"][0];
        assert_eq!(row["scope"], "historical_winget_unverified_storage");
        assert_eq!(row["manifest_assessment"], "pinned_files_observed");
        assert_eq!(row["decision"]["reason"], "publication_unknown");
        assert_eq!(row["publication_verified"], false);
        assert_eq!(row["declared_checksum_verified"], false);
        assert_eq!(row["installation_verified"], false);
        assert_eq!(
            store.queue(&scope, 86501).unwrap()["rows"][0]["manifest_assessment"],
            "stale"
        );
        evidence
            .files
            .push(("fixture.package.installer.yaml".into(), "d".repeat(40)));
        assert!(!evidence.valid());
        drop(store);
        let db = rusqlite::Connection::open(&path).unwrap();
        db.execute("UPDATE github_release_observation SET binding='{}'", [])
            .unwrap();
        drop(db);
        assert!(ReleaseStore::open_read_only(&path)
            .unwrap()
            .queue(&scope, 100)
            .is_err());
    }

    #[test]
    fn github_release_schema_migrates_v1_and_preserves_unverified_evidence() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("release.db");
        let old = rusqlite::Connection::open(&path).unwrap();
        old.execute_batch(RELEASE_SCHEMA).unwrap();
        drop(old);
        let scope = crate::inventory::Scope {
            actor: RepoId::new("github.com", 9).unwrap(),
            selection: 1,
        };
        let store = ReleaseStore::open_read_only(&path).unwrap();
        assert_eq!(validate_release_schema(&store.conn).unwrap(), 1);
        assert!(store.queue(&scope, 100).unwrap()["rows"]
            .as_array()
            .unwrap()
            .is_empty());
        drop(store);
        let mut store = ReleaseStore::open(&path).unwrap();
        assert_eq!(validate_release_schema(&store.conn).unwrap(), 2);
        let (mapping, release, observation) = fixture();
        let manual = ManualInput {
            schema_version: 1,
            observed_now: 100,
            max_age: 20,
            mapping,
            release,
            observation,
        };
        store
            .record(&scope, &serde_json::to_vec(&manual).unwrap())
            .unwrap();
        let mut evidence = GithubReleaseEvidence {
            scope: scope.clone(),
            request: GithubReleaseRequest {
                product: RepoId::new("github.com", 42).unwrap(),
                path: "fixture/repo".into(),
                release_id: 7,
                asset_id: 9,
                asset_name: "fixture.zip".into(),
                tag: "v1".into(),
                expected: Artifact {
                    arch: Arch::X64,
                    sha256: "a".repeat(64),
                },
            },
            observed_at: 100,
            prerelease: false,
            published_asset: true,
            digest: Some("b".repeat(64)),
        };
        store.record_github(&evidence).unwrap();
        store.record_github(&evidence).unwrap();
        let history = store.queue(&scope, 100).unwrap();
        assert_eq!(history["rows"].as_array().unwrap().len(), 2);
        assert_eq!(
            evidence.report(100, false)["decision"]["reason"],
            "checksum_mismatch"
        );
        evidence.digest = None;
        assert_eq!(
            store.record_github(&evidence),
            Err(ReleaseStoreError::Conflict)
        );
        assert_eq!(
            evidence.report(100, false)["decision"]["reason"],
            "artifact_unknown"
        );
        evidence.published_asset = false;
        assert_eq!(
            evidence.report(100, false)["decision"]["reason"],
            "publication_unknown"
        );
        evidence.prerelease = true;
        assert_eq!(
            evidence.report(100, false)["decision"]["state"],
            "not_applicable"
        );
        evidence.digest = Some("a".repeat(64));
        assert_eq!(
            store.record_github(&evidence),
            Err(ReleaseStoreError::Invalid)
        );
        drop(store);
        let conn = rusqlite::Connection::open(&path).unwrap();
        conn.execute_batch("CREATE TRIGGER hostile AFTER INSERT ON github_release_observation BEGIN SELECT 1; END;")
            .unwrap();
        drop(conn);
        assert!(ReleaseStore::open(&path).is_err());
        assert!(ReleaseStore::open_read_only(&path).is_err());
    }

    #[test]
    fn release_history_is_scope_bound_idempotent_and_rechecks_freshness() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("releases.db");
        let scope = crate::inventory::Scope {
            actor: RepoId::new("github.com", 9).unwrap(),
            selection: 1,
        };
        let (mapping, release, observation) = fixture();
        let mut input = ManualInput {
            schema_version: 1,
            observed_now: 100,
            max_age: 20,
            mapping,
            release,
            observation,
        };
        let mut store = ReleaseStore::open(&path).unwrap();
        let bytes = serde_json::to_vec(&input).unwrap();
        store.record(&scope, &bytes).unwrap();
        store.record(&scope, &bytes).unwrap();
        input.observation.manual_exception = true;
        assert_eq!(
            store.record(&scope, &serde_json::to_vec(&input).unwrap()),
            Err(ReleaseStoreError::Conflict)
        );
        input.observed_now = 101;
        store
            .record(&scope, &serde_json::to_vec(&input).unwrap())
            .unwrap();
        input.release.version = "2027.1".into();
        input.observed_now = 102;
        store
            .record(&scope, &serde_json::to_vec(&input).unwrap())
            .unwrap();
        drop(store);
        let store = ReleaseStore::open_read_only(&path).unwrap();
        let historical = store.queue(&scope, 100).unwrap();
        assert_eq!(historical["rows"].as_array().unwrap().len(), 1);
        assert_eq!(historical["rows"][0]["decision"]["state"], "drift");
        let report = store.queue(&scope, 103).unwrap();
        assert_eq!(report["rows"].as_array().unwrap().len(), 2);
        assert_eq!(report["rows"][0]["decision"]["state"], "blocked");
        let stale = store.queue(&scope, 200).unwrap();
        assert_eq!(stale["rows"][0]["decision"]["state"], "unknown");
        assert_eq!(stale["submission_authorized"], false);
        let mut other = scope.clone();
        other.selection = 2;
        assert!(store.queue(&other, 200).unwrap()["rows"]
            .as_array()
            .unwrap()
            .is_empty());
        assert!(ReleaseStore::open_read_only(&root.path().join("missing.db")).is_err());
    }
}
