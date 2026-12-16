//! Preliminary, read-only retention classification. There is no mutation authority.

use crate::inventory::RepoId;
use ring::digest::{digest, SHA256};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub const POLICY_VERSION: u32 = 2;

#[derive(Deserialize, Serialize, Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum Gate {
    GenuineFork,
    StableIdentity,
    PermissionCoverage,
    AllHeadPulls,
    OtherProjects,
    Branches,
    Tags,
    Releases,
    UniqueWork,
    ChildForks,
    Workflows,
    Deployments,
    Pages,
    Packages,
    ExternalReferences,
    RecurringObligations,
    RegisteredMachines,
    LocalWorktrees,
    LocalChanges,
    Stashes,
    DetachedHeads,
    UnpushedWork,
    CloneCompleteness,
    UpstreamAccess,
    KnowledgeIntegrity,
    BackupManifest,
    RestoreVerified,
}

pub const GATES: [Gate; 27] = [
    Gate::GenuineFork,
    Gate::StableIdentity,
    Gate::PermissionCoverage,
    Gate::AllHeadPulls,
    Gate::OtherProjects,
    Gate::Branches,
    Gate::Tags,
    Gate::Releases,
    Gate::UniqueWork,
    Gate::ChildForks,
    Gate::Workflows,
    Gate::Deployments,
    Gate::Pages,
    Gate::Packages,
    Gate::ExternalReferences,
    Gate::RecurringObligations,
    Gate::RegisteredMachines,
    Gate::LocalWorktrees,
    Gate::LocalChanges,
    Gate::Stashes,
    Gate::DetachedHeads,
    Gate::UnpushedWork,
    Gate::CloneCompleteness,
    Gate::UpstreamAccess,
    Gate::KnowledgeIntegrity,
    Gate::BackupManifest,
    Gate::RestoreVerified,
];

#[derive(Deserialize, Serialize, Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum Protection {
    ControlRepo,
    Database,
    Backup,
    Infrastructure,
    ExplicitRetention,
    ActivePull,
    UniqueWork,
    Dependency,
    RecurringObligation,
}

#[derive(Deserialize, Serialize, Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum Verdict {
    Pass,
    Fail,
    Unknown,
    NotApplicable,
}

#[derive(Deserialize, Serialize, Clone, Debug, Eq, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Evidence {
    pub gate: Gate,
    pub target: RepoId,
    pub head: String,
    pub revision: String,
    pub verdict: Verdict,
    pub id: String,
    pub scope: String,
    pub observed_at: u64,
    pub expires_at: u64,
    /// Explicit applicability justification; only optional gates permit N/A.
    pub justification: Option<String>,
}

#[derive(Deserialize, Serialize, Clone, Debug, Eq, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Input {
    pub target: RepoId,
    pub scope: String,
    pub head: String,
    pub revision: String,
    pub protections: BTreeSet<Protection>,
    pub evidence: Vec<Evidence>,
}

#[derive(Serialize, Clone, Copy, Debug, Eq, PartialEq)]
pub enum Classification {
    Protected,
    Retain,
    Incomplete,
    PreliminaryCandidate,
}

#[derive(Serialize, Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum Reason {
    Protected(Protection),
    Missing(Gate),
    Duplicate(Gate),
    Failed(Gate),
    Unknown(Gate),
    Stale(Gate),
    InvalidEvidence(Gate),
    WrongScope(Gate),
    WrongBinding(Gate),
    InvalidIdentity,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Decision {
    pub target: RepoId,
    pub classification: Classification,
    pub reasons: BTreeSet<Reason>,
    pub evidence_ids: BTreeMap<Gate, String>,
    pub expires_at: Option<u64>,
    pub policy_version: u32,
    pub plan_sha256: Option<String>,
    // Exact structural binding, not a cryptographic approval token.
    binding: Input,
}

fn valid_text(value: &str) -> bool {
    !value.is_empty() && value.len() <= 1024 && !value.chars().any(char::is_control)
}
fn valid_head(value: &str) -> bool {
    (value.len() == 40 || value.len() == 64) && value.bytes().all(|b| b.is_ascii_hexdigit())
}
fn allows_na(gate: Gate) -> bool {
    matches!(
        gate,
        Gate::ChildForks
            | Gate::Workflows
            | Gate::Deployments
            | Gate::Pages
            | Gate::Packages
            | Gate::Releases
            | Gate::RecurringObligations
    )
}

/// Every gate is required, and N/A is allowed only for listed optional obligations.
/// Positive protection and observed failures survive incomplete or stale coverage.
pub fn evaluate(input: &Input, now: u64) -> Decision {
    let mut binding = input.clone();
    binding.evidence.sort_by(|a, b| {
        (
            a.gate,
            a.verdict,
            &a.id,
            &a.target,
            &a.head,
            &a.revision,
            &a.scope,
            a.observed_at,
            a.expires_at,
            &a.justification,
        )
            .cmp(&(
                b.gate,
                b.verdict,
                &b.id,
                &b.target,
                &b.head,
                &b.revision,
                &b.scope,
                b.observed_at,
                b.expires_at,
                &b.justification,
            ))
    });
    let mut reasons = BTreeSet::new();
    let mut evidence_ids = BTreeMap::new();
    let mut grouped: BTreeMap<Gate, Vec<&Evidence>> = BTreeMap::new();
    let mut expiry = None;
    if !valid_text(&input.scope) || !valid_head(&input.head) || !valid_text(&input.revision) {
        reasons.insert(Reason::InvalidIdentity);
    }
    for &p in &input.protections {
        reasons.insert(Reason::Protected(p));
    }
    for item in &input.evidence {
        grouped.entry(item.gate).or_default().push(item);
    }
    for gate in GATES {
        let Some(items) = grouped.get(&gate) else {
            reasons.insert(Reason::Missing(gate));
            continue;
        };
        if items.len() != 1 {
            reasons.insert(Reason::Duplicate(gate));
        }
        for item in items {
            if item.verdict == Verdict::Fail {
                reasons.insert(Reason::Failed(gate));
            }
            if item.target != input.target
                || item.head != input.head
                || item.revision != input.revision
            {
                reasons.insert(Reason::WrongBinding(gate));
                continue;
            }
            if item.scope != input.scope {
                reasons.insert(Reason::WrongScope(gate));
                continue;
            }
            if !valid_text(&item.id) || item.observed_at == 0 || item.expires_at <= item.observed_at
            {
                reasons.insert(Reason::InvalidEvidence(gate));
                continue;
            }
            if item.observed_at > now || item.expires_at <= now {
                reasons.insert(Reason::Stale(gate));
                continue;
            }
            match item.verdict {
                Verdict::Unknown => {
                    reasons.insert(Reason::Unknown(gate));
                }
                Verdict::Fail => {}
                Verdict::NotApplicable
                    if !allows_na(gate)
                        || !item.justification.as_deref().is_some_and(valid_text) =>
                {
                    reasons.insert(Reason::InvalidEvidence(gate));
                }
                Verdict::Pass | Verdict::NotApplicable => {
                    if items.len() == 1 {
                        evidence_ids.insert(gate, item.id.clone());
                        expiry =
                            Some(expiry.map_or(item.expires_at, |at: u64| at.min(item.expires_at)));
                    }
                }
            }
        }
    }
    // Independent restore evidence cannot be the capture observation itself
    // or predate that capture. These are necessary, not sufficient, conditions.
    if let (Some(backup), Some(restore)) = (
        grouped.get(&Gate::BackupManifest),
        grouped.get(&Gate::RestoreVerified),
    ) {
        if backup.len() == 1
            && restore.len() == 1
            && (backup[0].id == restore[0].id || restore[0].observed_at < backup[0].observed_at)
        {
            reasons.insert(Reason::InvalidEvidence(Gate::RestoreVerified));
            evidence_ids.remove(&Gate::RestoreVerified);
        }
    }
    let classification = if !input.protections.is_empty() {
        Classification::Protected
    } else if reasons.iter().any(|r| matches!(r, Reason::Failed(_))) {
        Classification::Retain
    } else if !reasons.is_empty() {
        Classification::Incomplete
    } else {
        Classification::PreliminaryCandidate
    };
    let plan_sha256 = if classification == Classification::PreliminaryCandidate {
        binding_digest(&binding)
    } else {
        None
    };
    Decision {
        target: input.target.clone(),
        classification,
        reasons,
        evidence_ids,
        expires_at: if classification == Classification::PreliminaryCandidate {
            expiry
        } else {
            None
        },
        policy_version: POLICY_VERSION,
        plan_sha256,
        binding,
    }
}

fn binding_digest(input: &Input) -> Option<String> {
    // Domain separation and canonicalized structural serialization. This is
    // an integrity identifier only, not a signature or authorization.
    let bytes = serde_json::to_vec(&("repotidy-retention", POLICY_VERSION, input)).ok()?;
    Some(
        digest(&SHA256, &bytes)
            .as_ref()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect(),
    )
}

/// Positive observations protect a target even when some families failed.
/// Never convert a missing remote finding into a passing retention gate.
pub fn remote_protections(input: &mut Input, observation: &crate::deep_scan::DeepObservation) {
    if observation.target != input.target {
        return;
    }
    if !observation.open_pulls.is_empty() {
        input.protections.insert(Protection::ActivePull);
    }
    if observation.pages_enabled == Some(true)
        || !observation.release_ids.is_empty()
        || !observation.child_fork_ids.is_empty()
        || !observation.deployment_ids.is_empty()
        || !observation.workflow_ids.is_empty()
    {
        input.protections.insert(Protection::Dependency);
    }
}

/// A changed head, policy evidence, identity, scope, or dependency invalidates
/// the old classification. This is NOT an approval or a remote compare-and-swap.
pub fn still_matches(prior: &Decision, current: &Input, now: u64) -> bool {
    if prior.classification != Classification::PreliminaryCandidate
        || prior.policy_version != POLICY_VERSION
        || prior.expires_at.is_none_or(|at| at <= now)
    {
        return false;
    }
    let latest = evaluate(current, now);
    latest.classification == Classification::PreliminaryCandidate && &latest == prior
}

/// Re-evaluate the private structural binding before consuming a decision.
/// The public display fields must not be treated as independent authority.
pub(crate) fn decision_is_intact(decision: &Decision, now: u64) -> bool {
    still_matches(decision, &decision.binding, now)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ManualPreview {
    schema_version: u32,
    policy_version: u32,
    input: Input,
}

/// Inspect supplied evidence against the current policy, never issue a plan.
/// Caller-supplied passes are not independent observations.
pub fn manual_preview(bytes: &[u8], now: u64) -> Option<serde_json::Value> {
    if bytes.len() > 512 * 1024 || now == 0 {
        return None;
    }
    let manual: ManualPreview = serde_json::from_slice(bytes).ok()?;
    if manual.schema_version != 1
        || manual.policy_version != POLICY_VERSION
        || manual.input.evidence.len() > 108
        || manual.input.target.host() != "github.com"
    {
        return None;
    }
    let decision = evaluate(&manual.input, now);
    let gates: Vec<_> = GATES
        .iter()
        .map(|gate| {
            let count = manual
                .input
                .evidence
                .iter()
                .filter(|e| e.gate == *gate)
                .count();
            serde_json::json!({
                "gate":gate,
                "supplied_observation_count":count,
                "claimed_pass_accepted_by_policy":decision.evidence_ids.contains_key(gate)
            })
        })
        .collect();
    Some(serde_json::json!({
        "schema_version":1,
        "policy_version":POLICY_VERSION,
        "target":decision.target,
        "as_of":now,
        "completeness":"partial",
        "provenance":"manual_unverified_input",
        "hypothetical_classification":decision.classification,
        "reasons":decision.reasons,
        "gates":gates,
        "independent_evidence_verified":false,
        "retention_authorized":false,
        "plan_issued":false,
        "remote_mutation":false
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture() -> Input {
        Input {
            target: RepoId::new("github.com", 7).unwrap(),
            scope: "actor-1/selection-1".into(),
            head: "a".repeat(40),
            revision: "fixture-v1".into(),
            protections: BTreeSet::new(),
            evidence: GATES
                .iter()
                .map(|&gate| Evidence {
                    gate,
                    target: RepoId::new("github.com", 7).unwrap(),
                    head: "a".repeat(40),
                    revision: "fixture-v1".into(),
                    verdict: Verdict::Pass,
                    id: format!("fixture-{gate:?}"),
                    scope: "actor-1/selection-1".into(),
                    observed_at: 10,
                    expires_at: 100,
                    justification: None,
                })
                .collect(),
        }
    }
    #[test]
    fn each_gate_independently_blocks_for_unknown_fail_missing_or_stale() {
        for i in 0..GATES.len() {
            for verdict in [Verdict::Unknown, Verdict::Fail] {
                let mut f = fixture();
                f.evidence[i].verdict = verdict;
                assert_ne!(
                    evaluate(&f, 20).classification,
                    Classification::PreliminaryCandidate
                );
            }
            let mut f = fixture();
            f.evidence.remove(i);
            assert_eq!(evaluate(&f, 20).classification, Classification::Incomplete);
            let mut f = fixture();
            f.evidence[i].expires_at = 20;
            assert_eq!(evaluate(&f, 20).classification, Classification::Incomplete);
        }
    }
    #[test]
    fn hard_and_positive_protection_win_over_partial_evidence() {
        let mut f = fixture();
        f.evidence.clear();
        f.protections.insert(Protection::ControlRepo);
        assert_eq!(evaluate(&f, 20).classification, Classification::Protected);
        f.protections.clear();
        f.protections.insert(Protection::ActivePull);
        assert_eq!(evaluate(&f, 20).classification, Classification::Protected);
        f.protections.clear();
        let mut f = fixture();
        f.evidence[0].verdict = Verdict::Fail;
        f.evidence[0].expires_at = 20;
        f.evidence.pop();
        assert_eq!(evaluate(&f, 20).classification, Classification::Retain);
    }
    #[test]
    fn duplicate_scope_and_unjustified_na_block() {
        let mut f = fixture();
        f.evidence.push(f.evidence[0].clone());
        assert!(evaluate(&f, 20)
            .reasons
            .contains(&Reason::Duplicate(Gate::GenuineFork)));
        let mut f = fixture();
        f.evidence[0].scope = "different".into();
        assert!(evaluate(&f, 20)
            .reasons
            .contains(&Reason::WrongScope(Gate::GenuineFork)));
        let mut f = fixture();
        f.evidence[0].verdict = Verdict::NotApplicable;
        f.evidence[0].justification = Some("not needed".into());
        assert_eq!(evaluate(&f, 20).classification, Classification::Incomplete);
        let mut f = fixture();
        let page = f
            .evidence
            .iter_mut()
            .find(|e| e.gate == Gate::Pages)
            .unwrap();
        page.verdict = Verdict::NotApplicable;
        page.justification = Some("fixture proves disabled".into());
        assert_eq!(
            evaluate(&f, 20).classification,
            Classification::PreliminaryCandidate
        );
    }
    #[test]
    fn wrong_target_head_or_revision_evidence_cannot_be_reused() {
        let mut f = fixture();
        f.evidence[0].target = RepoId::new("github.com", 8).unwrap();
        assert!(evaluate(&f, 20)
            .reasons
            .contains(&Reason::WrongBinding(Gate::GenuineFork)));
        let mut f = fixture();
        f.evidence[0].head = "b".repeat(40);
        assert_eq!(evaluate(&f, 20).classification, Classification::Incomplete);
        let mut f = fixture();
        f.evidence[0].revision = "other".into();
        assert_eq!(evaluate(&f, 20).classification, Classification::Incomplete);
    }

    #[test]
    fn all_gates_reject_malformed_or_rebound_evidence() {
        let prior = evaluate(&fixture(), 20);
        assert_eq!(prior.classification, Classification::PreliminaryCandidate);
        assert!(still_matches(&prior, &fixture(), 20));
        for (i, gate) in GATES.into_iter().enumerate() {
            for case in 0..9 {
                let mut input = fixture();
                let expected = match case {
                    0 => {
                        input.evidence[i].target = RepoId::new("github.com", 8).unwrap();
                        Reason::WrongBinding(gate)
                    }
                    1 => {
                        input.evidence[i].head = "b".repeat(40);
                        Reason::WrongBinding(gate)
                    }
                    2 => {
                        input.evidence[i].revision = "other".into();
                        Reason::WrongBinding(gate)
                    }
                    3 => {
                        input.evidence[i].scope = "other-scope".into();
                        Reason::WrongScope(gate)
                    }
                    4 => {
                        input.evidence[i].id.clear();
                        Reason::InvalidEvidence(gate)
                    }
                    5 => {
                        input.evidence[i].observed_at = 0;
                        Reason::InvalidEvidence(gate)
                    }
                    6 => {
                        input.evidence[i].expires_at = input.evidence[i].observed_at;
                        Reason::InvalidEvidence(gate)
                    }
                    7 => {
                        input.evidence[i].observed_at = 21;
                        Reason::Stale(gate)
                    }
                    _ => {
                        let duplicate = input.evidence[i].clone();
                        input.evidence.push(duplicate);
                        Reason::Duplicate(gate)
                    }
                };
                let decision = evaluate(&input, 20);
                assert_eq!(decision.classification, Classification::Incomplete);
                assert!(decision.reasons.contains(&expected));
                assert!(!decision.evidence_ids.contains_key(&gate));
                assert!(decision.plan_sha256.is_none());
                assert!(decision.expires_at.is_none());
                assert!(!still_matches(&prior, &input, 20));
            }
        }
    }

    #[test]
    fn digest_is_order_independent_and_changes_with_bound_observations() {
        let mut f = fixture();
        let prior = evaluate(&f, 20);
        let hash = prior.plan_sha256.as_ref().unwrap();
        assert_eq!(hash.len(), 64);
        f.evidence.reverse();
        assert_eq!(evaluate(&f, 20).plan_sha256, prior.plan_sha256);
        f.evidence[0].id = "replacement".into();
        assert_ne!(evaluate(&f, 20).plan_sha256, prior.plan_sha256);
        f.evidence[0].verdict = Verdict::Unknown;
        assert!(evaluate(&f, 20).plan_sha256.is_none());
    }

    #[test]
    fn order_independent_binding_and_changed_evidence_invalidates() {
        let mut f = fixture();
        let prior = evaluate(&f, 20);
        assert_eq!(prior.classification, Classification::PreliminaryCandidate);
        f.evidence.reverse();
        assert!(still_matches(&prior, &f, 21));
        f.head = "b".repeat(40);
        assert!(!still_matches(&prior, &f, 21));
        f = fixture();
        f.revision = "new-revision".into();
        assert!(!still_matches(&prior, &f, 21));
        f = fixture();
        f.evidence[0].id = "new-observation".into();
        assert!(!still_matches(&prior, &f, 21));
        assert!(!still_matches(&prior, &fixture(), 100));
    }

    #[test]
    fn restore_evidence_cannot_reuse_capture_identity_or_predate_capture() {
        let mut input = fixture();
        let backup = input
            .evidence
            .iter_mut()
            .find(|row| row.gate == Gate::BackupManifest)
            .unwrap();
        backup.observed_at = 15;
        let capture_id = backup.id.clone();
        let decision = evaluate(&input, 20);
        assert!(decision.plan_sha256.is_none());
        assert!(!decision.evidence_ids.contains_key(&Gate::RestoreVerified));
        let restore = input
            .evidence
            .iter_mut()
            .find(|row| row.gate == Gate::RestoreVerified)
            .unwrap();
        restore.observed_at = 16;
        restore.id = capture_id;
        let decision = evaluate(&input, 20);
        assert!(decision.plan_sha256.is_none());
        assert!(!decision.evidence_ids.contains_key(&Gate::RestoreVerified));
        let bytes = serde_json::to_vec(&serde_json::json!({
            "schema_version":1,"policy_version":POLICY_VERSION,"input":&input
        }))
        .unwrap();
        let report = manual_preview(&bytes, 20).unwrap();
        let rows = report["gates"].as_array().unwrap();
        let restore_row = rows
            .iter()
            .find(|row| row["gate"] == "RestoreVerified")
            .unwrap();
        assert_eq!(restore_row["claimed_pass_accepted_by_policy"], false);
        let restore = input
            .evidence
            .iter_mut()
            .find(|row| row.gate == Gate::RestoreVerified)
            .unwrap();
        restore.id = "separate-rehearsal".into();
        let decision = evaluate(&input, 20);
        assert!(decision.plan_sha256.is_some());
        assert!(decision.evidence_ids.contains_key(&Gate::RestoreVerified));
    }

    #[test]
    fn backup_and_restore_expiry_or_binding_change_invalidates_prior_plan() {
        let original = fixture();
        let prior = evaluate(&original, 20);
        assert!(still_matches(&prior, &original, 21));
        for gate in [Gate::BackupManifest, Gate::RestoreVerified] {
            let mut current = original.clone();
            let row = current
                .evidence
                .iter_mut()
                .find(|row| row.gate == gate)
                .unwrap();
            row.expires_at = 21;
            let decision = evaluate(&current, 21);
            assert!(decision.reasons.contains(&Reason::Stale(gate)));
            assert!(decision.plan_sha256.is_none());
            assert!(!still_matches(&prior, &current, 21));
            let mut current = original.clone();
            let row = current
                .evidence
                .iter_mut()
                .find(|row| row.gate == gate)
                .unwrap();
            row.head = "b".repeat(40);
            assert!(evaluate(&current, 21)
                .reasons
                .contains(&Reason::WrongBinding(gate)));
            assert!(!still_matches(&prior, &current, 21));
            let mut current = original.clone();
            let row = current
                .evidence
                .iter_mut()
                .find(|row| row.gate == gate)
                .unwrap();
            row.id = "replacement-backup-evidence".into();
            assert!(!still_matches(&prior, &current, 21));
        }
    }

    #[test]
    fn manual_preview_never_issues_plan_even_for_all_passes() {
        let mut input = fixture();
        let report = |input: &Input, now| {
            let bytes = serde_json::to_vec(&serde_json::json!({
                "schema_version":1,"policy_version":POLICY_VERSION,"input":input
            }))
            .unwrap();
            manual_preview(&bytes, now).unwrap()
        };
        let result = report(&input, 20);
        assert_eq!(result["gates"].as_array().unwrap().len(), 27);
        assert_eq!(
            result["hypothetical_classification"],
            "PreliminaryCandidate"
        );
        assert_eq!(result["retention_authorized"], false);
        assert_eq!(result["plan_issued"], false);
        assert!(result.get("plan_sha256").is_none());
        input.evidence.pop();
        assert_eq!(
            report(&input, 20)["hypothetical_classification"],
            "Incomplete"
        );
        input.protections.insert(Protection::ControlRepo);
        assert_eq!(
            report(&input, 20)["hypothetical_classification"],
            "Protected"
        );
        assert!(manual_preview(b"{}", 20).is_none());
    }

    #[test]
    fn every_hard_protection_and_pull_or_obligation_change_invalidates_plan() {
        let protections = [
            Protection::ControlRepo,
            Protection::Database,
            Protection::Backup,
            Protection::Infrastructure,
            Protection::ExplicitRetention,
            Protection::ActivePull,
            Protection::UniqueWork,
            Protection::Dependency,
            Protection::RecurringObligation,
        ];
        let prior = evaluate(&fixture(), 20);
        for protection in protections {
            let mut input = fixture();
            input.protections.insert(protection);
            assert_eq!(
                evaluate(&input, 21).classification,
                Classification::Protected
            );
            assert!(!still_matches(&prior, &input, 21));
        }
        for gate in [Gate::AllHeadPulls, Gate::RecurringObligations] {
            let mut input = fixture();
            let row = input
                .evidence
                .iter_mut()
                .find(|row| row.gate == gate)
                .unwrap();
            row.id = "changed-observation".into();
            assert!(!still_matches(&prior, &input, 21));
            let row = input
                .evidence
                .iter_mut()
                .find(|row| row.gate == gate)
                .unwrap();
            row.verdict = Verdict::Unknown;
            assert!(evaluate(&input, 21).plan_sha256.is_none());
        }
    }
}
