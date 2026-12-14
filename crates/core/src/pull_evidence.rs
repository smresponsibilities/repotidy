//! Bounded exact-head evidence. REST cannot establish resolved-thread or required-check coverage.

use crate::attention::{Actor, Check, Observation, Review};
use crate::github::Github;
use crate::inventory::{valid_path, Failure};
use crate::pulls::PrObservation;
use crate::required_checks::{reconcile, CheckRow, PolicyObservation};
use crate::Evidence;
use reqwest::header::LINK;
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug)]
pub struct PullEvidence {
    pub check: Observation<Check>,
    pub review: Observation<Review>,
    pub mergeability: Option<Observation<bool>>,
    pub observed_checks: usize,
    pub observed_reviews: usize,
    pub required_checks_known: bool,
    pub resolved_threads_known: bool,
    pub head_revalidated: bool,
}

#[derive(Deserialize)]
struct CheckBatch {
    total_count: usize,
    check_runs: Vec<CheckRun>,
}
#[derive(Deserialize)]
struct CheckRun {
    id: u64,
    head_sha: String,
    status: String,
    conclusion: Option<String>,
    name: Option<String>,
    app: Option<CheckApp>,
}
#[derive(Deserialize)]
struct CheckApp {
    id: u64,
}
#[derive(Deserialize)]
struct StatusBatch {
    sha: String,
    total_count: usize,
    statuses: Vec<Status>,
}
#[derive(Deserialize)]
struct Status {
    id: u64,
    context: String,
    state: String,
}
#[derive(Deserialize)]
struct Reviewer {
    id: u64,
}
#[derive(Deserialize)]
struct ReviewRow {
    id: u64,
    user: Option<Reviewer>,
    state: String,
    commit_id: Option<String>,
    author_association: String,
}

fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}
fn sha_valid(sha: &str) -> bool {
    sha.len() == 40 && sha.bytes().all(|b| b.is_ascii_hexdigit())
}

// GitHub documents waiting as a deployment protection rule, not a running job.
// A timer or custom rule may be responsible; the approver is not inferred.
fn observed_check_state(failed: bool, waiting: bool, running: bool, unknown: bool) -> Check {
    if failed {
        Check::Failed(Actor::Unknown)
    } else if waiting {
        Check::Approval(Actor::Unknown)
    } else if running && !unknown {
        Check::Running
    } else {
        Check::Unknown
    }
}

impl Github {
    /// Uses only fixed GET endpoints and a single bounded page per evidence family.
    /// Any truncation, identity change or missing evidence is never a pass.
    pub fn exact_head_evidence(&self, pr: &PrObservation) -> Result<PullEvidence, Failure> {
        if pr.author != self.scope().actor
            || pr.upstream.host() != "github.com"
            || pr.number == 0
            || !valid_path(&pr.upstream_path)
            || !sha_valid(&pr.head_sha)
        {
            return Err(Failure::InvalidPath);
        }
        let prefix = format!("repos/{}", pr.upstream_path);
        let mut url = self.endpoint(&format!("{prefix}/commits/{}/check-runs", pr.head_sha))?;
        url.query_pairs_mut()
            .append_pair("filter", "latest")
            .append_pair("per_page", "100");
        let (checks, ch): (CheckBatch, _) = self.get(url)?;
        let mut url = self.endpoint(&format!("{prefix}/commits/{}/status", pr.head_sha))?;
        url.query_pairs_mut().append_pair("per_page", "100");
        let (statuses, sh): (StatusBatch, _) = self.get(url)?;
        let mut url = self.endpoint(&format!("{prefix}/pulls/{}/reviews", pr.number))?;
        url.query_pairs_mut().append_pair("per_page", "100");
        let (reviews, rh): (Vec<ReviewRow>, _) = self.get(url)?;
        if ch.contains_key(LINK)
            || sh.contains_key(LINK)
            || rh.contains_key(LINK)
            || checks.total_count != checks.check_runs.len()
            || statuses.total_count != statuses.statuses.len()
            || checks.check_runs.len() > 100
            || statuses.statuses.len() > 100
            || reviews.len() >= 100
        {
            return Err(Failure::PageBudget);
        }
        if !statuses.sha.eq_ignore_ascii_case(&pr.head_sha) {
            return Err(Failure::Malformed);
        }
        let mut ids = BTreeSet::new();
        let mut failed = false;
        let mut running = false;
        let mut waiting = false;
        let mut unknown = false;
        for check in &checks.check_runs {
            if check.id == 0
                || !ids.insert(check.id)
                || !check.head_sha.eq_ignore_ascii_case(&pr.head_sha)
            {
                return Err(Failure::Malformed);
            }
            match (check.status.as_str(), check.conclusion.as_deref()) {
                ("completed", Some("success")) => {}
                (
                    "completed",
                    Some("failure" | "timed_out" | "action_required" | "startup_failure"),
                ) => failed = true,
                ("waiting", None) => waiting = true,
                ("queued" | "in_progress" | "pending" | "requested", None) => running = true,
                _ => unknown = true,
            }
        }
        ids.clear();
        let mut contexts = BTreeSet::new();
        for status in &statuses.statuses {
            if status.id == 0
                || !ids.insert(status.id)
                || status.context.is_empty()
                || !contexts.insert(&status.context)
            {
                return Err(Failure::Malformed);
            }
            match status.state.as_str() {
                "success" => {}
                "failure" | "error" => failed = true,
                "pending" => running = true,
                _ => unknown = true,
            }
        }
        // Even all observed green checks do not prove required checks or merge readiness.
        let check = observed_check_state(failed, waiting, running, unknown);
        let mut latest = BTreeMap::<u64, &ReviewRow>::new();
        ids.clear();
        for review in &reviews {
            if review.id == 0 || !ids.insert(review.id) {
                return Err(Failure::Malformed);
            }
            let Some(user) = &review.user else {
                continue;
            };
            if user.id == 0 {
                return Err(Failure::Malformed);
            }
            if user.id == pr.author.provider_id() {
                continue;
            }
            if !matches!(
                review.state.as_str(),
                "APPROVED" | "CHANGES_REQUESTED" | "DISMISSED"
            ) {
                continue;
            }
            if latest.get(&user.id).is_none_or(|old| old.id < review.id) {
                latest.insert(user.id, review);
            }
        }
        let requested = latest.values().any(|review| {
            review.state == "CHANGES_REQUESTED"
                && review
                    .commit_id
                    .as_deref()
                    .is_some_and(|head| head.eq_ignore_ascii_case(&pr.head_sha))
                && matches!(
                    review.author_association.as_str(),
                    "OWNER" | "MEMBER" | "COLLABORATOR"
                )
        });
        // No positive approval claim without branch protection and resolved threads.
        let review = if requested {
            Review::ChangesRequested
        } else {
            Review::Unknown
        };
        let after = self.pull_detail(&pr.upstream_path, pr.number, &pr.author)?;
        if after.upstream != pr.upstream
            || after.provider_pr_id != pr.provider_pr_id
            || after.head_sha != pr.head_sha
            || after.state != pr.state
            || after.draft != pr.draft
            || after.stack_binding != pr.stack_binding
            || after.head_repository != pr.head_repository
        {
            return Err(Failure::EvidenceChanged);
        }
        let observed_at = now();
        Ok(PullEvidence {
            check: Observation {
                value: check,
                head: pr.head_sha.clone(),
                observed_at,
            },
            review: Observation {
                value: review,
                head: pr.head_sha.clone(),
                observed_at,
            },
            mergeability: after
                .mergeable
                .filter(|value| Some(*value) == pr.mergeable)
                .map(|value| Observation {
                    value,
                    head: pr.head_sha.clone(),
                    observed_at,
                }),
            observed_checks: checks.check_runs.len() + statuses.statuses.len(),
            observed_reviews: reviews.len(),
            required_checks_known: false,
            resolved_threads_known: false,
            head_revalidated: true,
        })
    }
}

/// Evidence for the observed PR head only, not merge-commit or merge-queue
/// readiness. Review threads and permissions are separate unknowns.
#[derive(Debug)]
pub struct RequiredHeadEvidence {
    pub head: String,
    pub base_sha: String,
    pub policy: PolicyObservation,
    pub required_head_checks: Evidence,
    pub observed_at: u64,
    pub merge_authorized: bool,
}

#[derive(Debug, Deserialize, Eq, PartialEq)]
struct PolicyBinding {
    id: u64,
    number: u64,
    user: BindingUser,
    state: String,
    draft: bool,
    base: BindingBase,
    head: BindingHead,
}
#[derive(Debug, Deserialize, Eq, PartialEq)]
struct BindingUser {
    id: u64,
}
#[derive(Debug, Deserialize, Eq, PartialEq)]
struct BindingBase {
    #[serde(rename = "ref")]
    branch: String,
    sha: String,
    repo: BindingRepo,
}
#[derive(Debug, Deserialize, Eq, PartialEq)]
struct BindingRepo {
    id: u64,
    full_name: String,
}
#[derive(Debug, Deserialize, Eq, PartialEq)]
struct BindingHead {
    sha: String,
    #[serde(rename = "ref")]
    branch: Option<String>,
    repo: Option<BindingHeadRepo>,
}
#[derive(Debug, Deserialize, Eq, PartialEq)]
struct BindingHeadRepo {
    id: u64,
}

impl Github {
    fn check_policy_binding(&self, pr: &PrObservation) -> Result<PolicyBinding, Failure> {
        let url = self.endpoint(&format!("repos/{}/pulls/{}", pr.upstream_path, pr.number))?;
        let (binding, _): (PolicyBinding, _) = self.get(url)?;
        if binding.id != pr.provider_pr_id
            || binding.number != pr.number
            || binding.user.id != pr.author.provider_id()
            || binding.base.repo.id != pr.upstream.provider_id()
            || !binding
                .base
                .repo
                .full_name
                .eq_ignore_ascii_case(&pr.upstream_path)
            || binding.head.sha != pr.head_sha
            || binding.head.repo.as_ref().map(|repo| repo.id)
                != pr.head_repository.as_ref().map(|repo| repo.provider_id())
            || binding.state != "open"
            || binding.draft != pr.draft
            || !sha_valid(&binding.base.sha)
            || pr.stack_binding.as_ref().is_some_and(|observed| {
                binding.base.branch != observed.base_ref
                    || binding.base.sha != observed.base_sha
                    || binding.head.branch.as_deref() != Some(observed.head_ref.as_str())
            })
        {
            return Err(Failure::EvidenceChanged);
        }
        Ok(binding)
    }

    /// Revalidate both PR binding and branch policy before returning evidence.
    /// No success inference from absent policy, required workflows, skipped
    /// checks, incomplete pages, foreign application identity, or duplicates.
    pub fn required_head_evidence(
        &self,
        pr: &PrObservation,
    ) -> Result<RequiredHeadEvidence, Failure> {
        if pr.author != self.scope().actor
            || pr.upstream.host() != "github.com"
            || pr.state != crate::pulls::PrState::Open
            || pr.provider_pr_id == 0
            || pr.number == 0
            || !valid_path(&pr.upstream_path)
            || !sha_valid(&pr.head_sha)
        {
            return Err(Failure::InvalidPath);
        }
        let before = self.check_policy_binding(pr)?;
        let policy = self.required_policy(&pr.upstream_path, &before.base.branch)?;
        let prefix = format!("repos/{}/commits/{}", pr.upstream_path, pr.head_sha);
        let mut url = self.endpoint(&format!("{prefix}/check-runs"))?;
        url.query_pairs_mut()
            .append_pair("filter", "latest")
            .append_pair("per_page", "100");
        let (checks, ch): (CheckBatch, _) = self.get(url)?;
        let mut url = self.endpoint(&format!("{prefix}/status"))?;
        url.query_pairs_mut().append_pair("per_page", "100");
        let (statuses, sh): (StatusBatch, _) = self.get(url)?;
        if ch.contains_key(LINK)
            || sh.contains_key(LINK)
            || checks.total_count != checks.check_runs.len()
            || statuses.total_count != statuses.statuses.len()
            || checks.check_runs.len() >= 100
            || statuses.statuses.len() >= 100
        {
            return Err(Failure::PageBudget);
        }
        if !statuses.sha.eq_ignore_ascii_case(&pr.head_sha) {
            return Err(Failure::EvidenceChanged);
        }
        let mut rows = Vec::new();
        let mut ids = BTreeSet::new();
        for check in checks.check_runs {
            let context = check
                .name
                .filter(|s| !s.is_empty() && s.len() <= 512)
                .ok_or(Failure::Malformed)?;
            if check.id == 0
                || !ids.insert(check.id)
                || !check.head_sha.eq_ignore_ascii_case(&pr.head_sha)
            {
                return Err(Failure::Malformed);
            }
            let app_id = check.app.map(|app| app.id);
            if app_id == Some(0) {
                return Err(Failure::Malformed);
            }
            let success = match (check.status.as_str(), check.conclusion.as_deref()) {
                ("completed", Some("success")) => Evidence::Pass,
                (
                    "completed",
                    Some("failure" | "timed_out" | "action_required" | "startup_failure"),
                ) => Evidence::Fail,
                _ => Evidence::Unknown,
            };
            rows.push(CheckRow {
                context,
                app_id,
                head: check.head_sha,
                success,
            });
        }
        ids.clear();
        for status in statuses.statuses {
            if status.id == 0
                || !ids.insert(status.id)
                || status.context.is_empty()
                || status.context.len() > 512
            {
                return Err(Failure::Malformed);
            }
            let success = match status.state.as_str() {
                "success" => Evidence::Pass,
                "failure" | "error" => Evidence::Fail,
                _ => Evidence::Unknown,
            };
            rows.push(CheckRow {
                context: status.context,
                app_id: None,
                head: statuses.sha.clone(),
                success,
            });
        }
        // A matching context from both status and check APIs is ambiguous.
        // Do not pass an app-bound check when a same-name legacy status exists.
        let mut result = reconcile(&pr.head_sha, Some(&policy.requirements), &rows, true);
        if result == Evidence::Pass
            && (policy.required_workflows_present
                || policy.requirements.iter().any(|requirement| {
                    rows.iter()
                        .filter(|row| row.context == requirement.context)
                        .count()
                        != 1
                }))
        {
            result = Evidence::Unknown;
        }
        let after_policy = self.required_policy(&pr.upstream_path, &before.base.branch)?;
        if policy != after_policy || before != self.check_policy_binding(pr)? {
            return Err(Failure::EvidenceChanged);
        }
        Ok(RequiredHeadEvidence {
            head: pr.head_sha.clone(),
            base_sha: before.base.sha,
            policy,
            required_head_checks: result,
            observed_at: now(),
            merge_authorized: false,
        })
    }
}

/// Explicit authored-PR observation bound to the selected stable base ID.
impl Github {
    pub fn required_head_report(
        &self,
        path: &str,
        base_id: u64,
        number: u64,
    ) -> Result<serde_json::Value, Failure> {
        if !valid_path(path) || base_id == 0 || number == 0 {
            return Err(Failure::InvalidPath);
        }
        let pr = self.pull_detail(path, number, &self.scope().actor)?;
        if pr.upstream.provider_id() != base_id {
            return Err(Failure::EvidenceChanged);
        }
        let evidence = self.required_head_evidence(&pr)?;
        let state = match evidence.required_head_checks {
            Evidence::Pass => "pass",
            Evidence::Fail => "fail",
            Evidence::Unknown => "unknown",
        };
        Ok(serde_json::json!({
            "schema_version": 1,
            "scope": self.scope(),
            "completeness": "partial",
            "pull": pr,
            "url": format!("https://github.com/{path}/pull/{number}"),
            "head_sha": evidence.head,
            "base_sha": evidence.base_sha,
            "observed_at_unix": evidence.observed_at,
            "required_head_checks": state,
            "required_workflows_present": evidence.policy.required_workflows_present,
            "resolved_threads_known": false,
            "merge_authorized": false,
            "remote_mutation": false
        }))
    }
}

impl Github {
    /// Bounded authored-PR queue; never treats absent threads or stacks as clear.
    pub fn attention_queue(&self, detail_budget: usize) -> serde_json::Value {
        use crate::pulls::PrState;
        let discovery = self.authored_open_pulls(detail_budget.min(20));
        let mut rows = Vec::new();
        let mut drifted = BTreeSet::new();
        for pr in &discovery.pulls {
            let mut action = "insufficient_evidence";
            let mut actor = "unknown";
            let mut required = "unknown";
            let mut action_source = "pull";
            let mut action_observed_at = pr.observed_at;
            let mut warnings = Vec::new();
            let mut thread_report = serde_json::Value::Null;
            let mut threads_known = false;
            match pr.state {
                PrState::Merged => {
                    action = "merged";
                    actor = "none";
                }
                PrState::ClosedUnmerged => action = "closed_unmerged",
                PrState::Open if pr.draft => action = "draft",
                PrState::Open => {
                    let mut observed_check = None;
                    let mut observed_review = None;
                    let mut observed_mergeability = None;
                    let evidence = self.exact_head_evidence(pr).and_then(|evidence| {
                        observed_check = Some((evidence.check.value, evidence.check.observed_at));
                        observed_review =
                            Some((evidence.review.value, evidence.review.observed_at));
                        observed_mergeability = evidence
                            .mergeability
                            .as_ref()
                            .map(|row| (row.value, row.observed_at));
                        self.required_head_evidence(pr)
                            .map(|policy| (evidence, policy))
                    });
                    match evidence {
                        Ok((evidence, policy)) => {
                            required = match policy.required_head_checks {
                                Evidence::Pass => "pass",
                                Evidence::Fail => "fail",
                                Evidence::Unknown => "unknown",
                            };
                            if evidence.review.value == Review::ChangesRequested {
                                action = "review_requested";
                                actor = "contributor";
                                action_source = "review";
                                action_observed_at = evidence.review.observed_at;
                            } else if policy.required_head_checks == Evidence::Fail {
                                action = "required_head_check_failed";
                                action_source = "required_head_policy";
                                action_observed_at = policy.observed_at;
                            } else if evidence.check.value == Check::Failed(Actor::Unknown) {
                                action = "observed_head_check_failed";
                                action_source = "check";
                                action_observed_at = evidence.check.observed_at;
                            } else if evidence.check.value == Check::Approval(Actor::Unknown) {
                                action = "observed_head_deployment_waiting";
                                action_source = "check";
                                action_observed_at = evidence.check.observed_at;
                            } else if evidence.check.value == Check::Running {
                                action = "observed_head_check_running";
                                actor = "automation";
                                action_source = "check";
                                action_observed_at = evidence.check.observed_at;
                            }
                            match self.review_threads_report(
                                &pr.upstream_path,
                                pr.upstream.provider_id(),
                                pr.number,
                                2,
                            ) {
                                Ok(report) if thread_matches_pull(&report, pr) => {
                                    if report["warning"] == "evidence_changed" {
                                        warnings.push(Failure::EvidenceChanged);
                                    } else {
                                        threads_known = report["coverage_complete"] == true;
                                        thread_report = report;
                                    }
                                }
                                Ok(_) => warnings.push(Failure::EvidenceChanged),
                                Err(failure) => warnings.push(failure),
                            }
                        }
                        Err(failure) => {
                            // Missing branch-policy permission does not negate
                            // revalidated positive evidence. Required status
                            // and review addressee still remain unknown.
                            if let Some((Review::ChangesRequested, at)) =
                                observed_review.filter(|_| failure == Failure::Forbidden)
                            {
                                action = "review_requested";
                                actor = "contributor";
                                action_source = "review";
                                action_observed_at = at;
                            } else if let Some((check, at)) =
                                observed_check.filter(|_| failure == Failure::Forbidden)
                            {
                                match check {
                                    Check::Failed(Actor::Unknown) => {
                                        action = "observed_head_check_failed";
                                        action_source = "check";
                                        action_observed_at = at;
                                    }
                                    Check::Approval(Actor::Unknown) => {
                                        action = "observed_head_deployment_waiting";
                                        action_source = "check";
                                        action_observed_at = at;
                                    }
                                    _ => {}
                                }
                            }
                            warnings.push(failure);
                        }
                    }
                    if action == "insufficient_evidence"
                        && !warnings
                            .iter()
                            .any(|failure| *failure != Failure::Forbidden)
                    {
                        if let Some((false, at)) = observed_mergeability {
                            action = "automatic_merge_unavailable";
                            action_source = "mergeability";
                            action_observed_at = at;
                        }
                    }
                }
            }
            // Later observations can invalidate earlier exact-head evidence.
            // Do not present a stale recommendation alongside a drift warning.
            if warnings.contains(&Failure::EvidenceChanged) {
                drifted.insert(pr.provider_pr_id);
                action = "insufficient_evidence";
                actor = "unknown";
                required = "unknown";
                action_source = "pull";
                action_observed_at = pr.observed_at;
                threads_known = false;
                thread_report = serde_json::Value::Null;
            }
            rows.push(serde_json::json!({
                "pull": pr,
                "url": format!("https://github.com/{}/pull/{}", pr.upstream_path, pr.number),
                "action": action,
                "actor": actor,
                "action_source": action_source,
                "action_observed_at_unix": action_observed_at,
                "deployment_approver_known": false,
                "required_head_checks": required,
                "stack_known": false,
                "resolved_threads_known": threads_known,
                "review_thread_evidence": thread_report,
                "contributor_addressee_known": false,
                "warnings": warnings,
                "merge_authorized": false
            }));
        }
        serde_json::json!({
            "schema_version": 1,
            "scope": discovery.scope,
            "completeness": "partial",
            "search_filter": "open_authored",
            "search_pages": discovery.search_pages,
            "detail_requests": discovery.detail_requests,
            "search_failure": discovery.failure,
            "rows": rows,
            "stack_graph": attention_stack_graph(&discovery.pulls, &drifted),
            "absence_proven": false,
            "remote_mutation": false
        })
    }
}

/// A later identity change invalidates the discovery-time graph as a whole:
/// removing just one candidate could turn an ambiguous parent into an exact one.
fn attention_stack_graph(pulls: &[PrObservation], drifted: &BTreeSet<u64>) -> serde_json::Value {
    let mut graph = crate::pulls::stack_graph(pulls);
    if !drifted.is_empty() {
        if let Some(rows) = graph["rows"].as_array_mut() {
            for row in rows {
                row["status"] = "evidence_changed".into();
                row["candidate_parent_ids"] = serde_json::json!([]);
            }
        }
        graph["warning"] = "evidence_changed".into();
        graph["drifted_pull_ids"] = serde_json::json!(drifted);
    }
    graph
}

pub type HistoricalAttentionReport = serde_json::Value;

/// Import only a bounded, scope-bound, explicitly historical display projection.
/// The caller's JSON is not authenticated provider evidence or current authority.
pub fn historical_attention(
    scope: &crate::inventory::Scope,
    bytes: &[u8],
) -> Result<serde_json::Value, Failure> {
    if bytes.len() > 1024 * 1024 {
        return Err(Failure::Oversized);
    }
    let report: serde_json::Value =
        serde_json::from_slice(bytes).map_err(|_| Failure::Malformed)?;
    let actual: crate::inventory::Scope =
        serde_json::from_value(report["scope"].clone()).map_err(|_| Failure::Malformed)?;
    if &actual != scope {
        return Err(Failure::Forbidden);
    }
    if report["schema_version"] != 1
        || report["completeness"] != "partial"
        || report["search_filter"] != "open_authored"
        || report["remote_mutation"] != false
        || report["absence_proven"] != false
    {
        return Err(Failure::Malformed);
    }
    let rows = report["rows"].as_array().ok_or(Failure::Malformed)?;
    if rows.len() > 20 {
        return Err(Failure::Oversized);
    }
    let mut projected = Vec::new();
    let mut seen = BTreeSet::new();
    let mut locations = BTreeSet::new();
    let mut paths_by_repo = BTreeMap::new();
    let mut repos_by_path = BTreeMap::new();
    for row in rows {
        let pull = &row["pull"];
        let path = pull["upstream_path"]
            .as_str()
            .filter(|p| valid_path(p))
            .ok_or(Failure::Malformed)?;
        let upstream: crate::inventory::RepoId =
            serde_json::from_value(pull["upstream"].clone()).map_err(|_| Failure::Malformed)?;
        let author: crate::inventory::RepoId =
            serde_json::from_value(pull["author"].clone()).map_err(|_| Failure::Malformed)?;
        let number = pull["number"]
            .as_u64()
            .filter(|n| *n > 0)
            .ok_or(Failure::Malformed)?;
        let id = pull["provider_pr_id"]
            .as_u64()
            .filter(|n| *n > 0)
            .ok_or(Failure::Malformed)?;
        let head = pull["head_sha"]
            .as_str()
            .filter(|h| sha_valid(h))
            .ok_or(Failure::Malformed)?;
        let observed = pull["observed_at"]
            .as_u64()
            .filter(|n| *n > 0)
            .ok_or(Failure::Malformed)?;
        if author != scope.actor
            || upstream.host() != scope.actor.host()
            || !seen.insert(id)
            || !locations.insert((upstream.clone(), number))
            || row["merge_authorized"] != false
        {
            return Err(Failure::Malformed);
        }
        let normalized_path = path.to_ascii_lowercase();
        if paths_by_repo
            .insert(upstream.clone(), normalized_path.clone())
            .is_some_and(|old| old != normalized_path)
            || repos_by_path
                .insert(normalized_path, upstream.clone())
                .is_some_and(|old| old != upstream)
        {
            return Err(Failure::Malformed);
        }
        let actor = row["actor"]
            .as_str()
            .filter(|a| {
                matches!(
                    *a,
                    "contributor" | "maintainer" | "external" | "automation" | "unknown" | "none"
                )
            })
            .ok_or(Failure::Malformed)?;
        let action = row["action"]
            .as_str()
            .filter(|a| {
                matches!(
                    *a,
                    "insufficient_evidence"
                        | "merged"
                        | "closed_unmerged"
                        | "draft"
                        | "review_requested"
                        | "required_head_check_failed"
                        | "observed_head_check_failed"
                        | "observed_head_check_running"
                        | "observed_head_deployment_waiting"
                        | "automatic_merge_unavailable"
                )
            })
            .ok_or(Failure::Malformed)?;
        let (expected_source, expected_actor) = match action {
            "review_requested" => ("review", "contributor"),
            "automatic_merge_unavailable" => ("mergeability", "unknown"),
            "required_head_check_failed" => ("required_head_policy", "unknown"),
            "observed_head_check_failed" => ("check", "unknown"),
            "observed_head_check_running" => ("check", "automation"),
            "observed_head_deployment_waiting" => ("check", "unknown"),
            "merged" => ("pull", "none"),
            _ => ("pull", "unknown"),
        };
        if actor != expected_actor {
            return Err(Failure::Malformed);
        }
        let mut projection = serde_json::json!({
            "path":path,"upstream":upstream,"number":number,"provider_pr_id":id,"head":head,
            "observed_at_unix":observed,"historical_actor":actor,
            "historical_action":action,"current_actor":"unknown","merge_authorized":false
        });
        // Legacy actions may lack provenance. New observed failure and
        // deployment waiting actions have no legacy exception.
        if matches!(
            action,
            "observed_head_deployment_waiting"
                | "observed_head_check_failed"
                | "automatic_merge_unavailable"
        ) || row.get("action_source").is_some()
            || row.get("action_observed_at_unix").is_some()
        {
            let action_time = row["action_observed_at_unix"]
                .as_u64()
                .filter(|time| *time >= observed)
                .ok_or(Failure::Malformed)?;
            if row["action_source"] != expected_source
                || (expected_source == "pull" && action_time != observed)
            {
                return Err(Failure::Malformed);
            }
            projection["historical_action_source"] = expected_source.into();
            projection["historical_action_observed_at_unix"] = action_time.into();
        }
        projected.push(projection);
    }
    Ok(serde_json::json!({
        "schema_version":1,"scope":scope,"completeness":"historical",
        "provenance":"unverified_import","rows":projected,"observed_count":projected.len(),
        "live_authority":false,"absence_proven":false,"remote_mutation":false
    }))
}

/// Saved presentation preferences only; the complete observed queue stays intact.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AttentionView {
    schema_version: u32,
    scope: crate::inventory::Scope,
    actors: Vec<String>,
    upstream_ids: Vec<crate::inventory::RepoId>,
    #[serde(default)]
    expand_descriptions: bool,
}

impl AttentionView {
    pub fn parse(bytes: &[u8]) -> Result<Self, Failure> {
        if bytes.len() > 16384 {
            return Err(Failure::Oversized);
        }
        let view: Self = serde_json::from_slice(bytes).map_err(|_| Failure::Malformed)?;
        if view.schema_version != 1
            || view.scope.actor.host() != "github.com"
            || view.scope.selection == 0
            || view.actors.len() > 6
            || view.upstream_ids.len() > 100
            || view.actors.iter().any(|actor| {
                !matches!(
                    actor.as_str(),
                    "contributor" | "maintainer" | "external" | "automation" | "unknown" | "none"
                )
            })
            || view.upstream_ids.iter().any(|id| id.host() != "github.com")
            || view.actors.iter().collect::<BTreeSet<_>>().len() != view.actors.len()
            || view.upstream_ids.iter().collect::<BTreeSet<_>>().len() != view.upstream_ids.len()
        {
            return Err(Failure::Malformed);
        }
        Ok(view)
    }

    pub fn matches_scope(&self, scope: &crate::inventory::Scope) -> bool {
        &self.scope == scope
    }

    pub fn apply(&self, report: &mut serde_json::Value) -> Result<(), Failure> {
        let scope =
            serde_json::from_value(report["scope"].clone()).map_err(|_| Failure::Malformed)?;
        if !self.matches_scope(&scope) {
            return Err(Failure::Forbidden);
        }
        let rows = report["rows"].as_array().ok_or(Failure::Malformed)?;
        if rows.len() > 20 {
            return Err(Failure::Oversized);
        }
        let mut visible = Vec::new();
        let mut unknown = 0;
        for (index, row) in rows.iter().enumerate() {
            let actor = row["actor"].as_str().ok_or(Failure::Malformed)?;
            let upstream = serde_json::from_value(row["pull"]["upstream"].clone())
                .map_err(|_| Failure::Malformed)?;
            if actor == "unknown" {
                unknown += 1;
            }
            let actor_match = self.actors.is_empty() || self.actors.iter().any(|a| a == actor);
            let repo_match = self.upstream_ids.is_empty() || self.upstream_ids.contains(&upstream);
            if actor_match && repo_match {
                visible.push(index);
            }
        }
        report["presentation"] = serde_json::json!({
            "visible_row_indices":visible,
            "visible_count":visible.len(),
            "hidden_count":rows.len()-visible.len(),
            "unknown_actor_count_before_filter":unknown,
            "observed_count":rows.len(),
            "presentation_only":true
        });
        Ok(())
    }

    /// Explicit opt-in, fresh provider reads for visible rows only.
    /// Description text is display-only and is not projected into history.
    pub fn apply_with_descriptions(
        &self,
        provider: &Github,
        report: &mut serde_json::Value,
    ) -> Result<(), Failure> {
        if !self.matches_scope(&provider.scope()) {
            return Err(Failure::Forbidden);
        }
        if report["schema_version"] != 1
            || report["search_filter"] != "open_authored"
            || report["completeness"] != "partial"
            || report["remote_mutation"] != false
            || report["absence_proven"] != false
        {
            return Err(Failure::Malformed);
        }
        self.apply(report)?;
        if !self.expand_descriptions {
            return Ok(());
        }
        let indices = report["presentation"]["visible_row_indices"]
            .as_array()
            .ok_or(Failure::Malformed)?;
        let mut descriptions = Vec::new();
        for index in indices {
            let index = index.as_u64().ok_or(Failure::Malformed)? as usize;
            let pull = &report["rows"][index]["pull"];
            let result = provider.observed_description(pull);
            let description = match result {
                Ok(value) => value,
                Err(failure) => serde_json::json!({"state":"unknown","failure":failure}),
            };
            descriptions.push(serde_json::json!({
                "row_index":index,"description":description
            }));
        }
        report["presentation"]["descriptions_expanded"] = true.into();
        report["presentation"]["descriptions"] = descriptions.into();
        Ok(())
    }
}

impl Github {
    fn observed_description(&self, pull: &serde_json::Value) -> Result<serde_json::Value, Failure> {
        let path = pull["upstream_path"]
            .as_str()
            .filter(|path| valid_path(path))
            .ok_or(Failure::Malformed)?;
        let number = pull["number"]
            .as_u64()
            .filter(|n| *n > 0)
            .ok_or(Failure::Malformed)?;
        let id = pull["provider_pr_id"]
            .as_u64()
            .filter(|n| *n > 0)
            .ok_or(Failure::Malformed)?;
        let head = pull["head_sha"]
            .as_str()
            .filter(|head| sha_valid(head))
            .ok_or(Failure::Malformed)?;
        let upstream: crate::inventory::RepoId =
            serde_json::from_value(pull["upstream"].clone()).map_err(|_| Failure::Malformed)?;
        if upstream.host() != "github.com"
            || pull["author"] != serde_json::json!(self.scope().actor)
        {
            return Err(Failure::Forbidden);
        }
        let url = self.endpoint(&format!("repos/{path}/pulls/{number}"))?;
        let (detail, _): (serde_json::Value, _) = self.get(url)?;
        if detail["id"].as_u64() != Some(id)
            || detail["number"].as_u64() != Some(number)
            || detail["head"]["sha"].as_str() != Some(head)
            || detail["base"]["repo"]["id"].as_u64() != Some(upstream.provider_id())
            || !detail["base"]["repo"]["full_name"]
                .as_str()
                .is_some_and(|name| name.eq_ignore_ascii_case(path))
            || detail["user"]["id"].as_u64() != Some(self.scope().actor.provider_id())
        {
            return Err(Failure::EvidenceChanged);
        }
        let observed_at = now();
        if observed_at == 0 {
            return Err(Failure::Malformed);
        }
        match detail.get("body") {
            Some(serde_json::Value::Null) => Ok(serde_json::json!({
                "state":"empty","head":head,"observed_at_unix":observed_at
            })),
            Some(serde_json::Value::String(body)) => {
                let mut chars = body.chars();
                let text: String = chars
                    .by_ref()
                    .take(2048)
                    .map(|c| {
                        if c.is_ascii_graphic() || matches!(c, ' ' | '\n') {
                            c
                        } else {
                            '?'
                        }
                    })
                    .collect();
                Ok(serde_json::json!({
                    "state":"observed","head":head,"text":text,
                    "observed_at_unix":observed_at,"truncated":chars.next().is_some()
                }))
            }
            _ => Err(Failure::Malformed),
        }
    }
}

fn thread_matches_pull(report: &serde_json::Value, pull: &PrObservation) -> bool {
    report["pull"]["provider_pr_id"].as_u64() == Some(pull.provider_pr_id)
        && report["pull"]["head_sha"].as_str() == Some(pull.head_sha.as_str())
        && report["pull"]["number"].as_u64() == Some(pull.number)
        && report["pull"]["upstream"]["provider_id"].as_u64() == Some(pull.upstream.provider_id())
        && report["pull"]["upstream"]["host"].as_str() == Some(pull.upstream.host())
        && report["pull"]["draft"].as_bool() == Some(pull.draft)
        && report["pull"]["state"] == serde_json::json!(pull.state)
        && report["pull"]["head_repository"] == serde_json::json!(pull.head_repository)
        && report["pull"]["stack_binding"] == serde_json::json!(pull.stack_binding)
}

impl Github {
    /// Independently page thread summaries; no inference of addressee or readiness.
    pub fn review_threads_report(
        &self,
        path: &str,
        base_id: u64,
        number: u64,
        page_budget: usize,
    ) -> Result<serde_json::Value, Failure> {
        use crate::pulls::PrState;
        if !valid_path(path) || base_id == 0 || number == 0 || !(1..=20).contains(&page_budget) {
            return Err(Failure::InvalidPath);
        }
        let pr = self.pull_detail(path, number, &self.scope().actor)?;
        if pr.upstream.provider_id() != base_id || pr.state != PrState::Open {
            return Err(Failure::EvidenceChanged);
        }
        let mut cursors = BTreeSet::new();
        let mut ids = BTreeSet::new();
        let mut cursor: Option<String> = None;
        let mut expected = None;
        let mut unresolved = 0usize;
        let mut outdated = 0usize;
        let mut pages = 0usize;
        let mut failure = Some(Failure::PageBudget);
        for _ in 0..page_budget {
            let page = match self.review_thread_page(path, number, cursor.as_deref()) {
                Ok(page) => page,
                Err(e) => {
                    failure = Some(e);
                    break;
                }
            };
            if page
                .get("errors")
                .is_some_and(|errors| !errors.as_array().is_some_and(|rows| rows.is_empty()))
            {
                failure = Some(Failure::SearchIncomplete);
                break;
            }
            let repo = &page["data"]["repository"];
            let pull = &repo["pullRequest"];
            if crate::github::positive_id(&repo["fullDatabaseId"]) != Some(base_id)
                || !repo["nameWithOwner"]
                    .as_str()
                    .is_some_and(|name| name.eq_ignore_ascii_case(path))
                || crate::github::positive_id(&pull["fullDatabaseId"]) != Some(pr.provider_pr_id)
                || pull["number"].as_u64() != Some(number)
                || pull["headRefOid"].as_str() != Some(pr.head_sha.as_str())
                || pull["state"] != "OPEN"
                || pull["isDraft"].as_bool() != Some(pr.draft)
            {
                failure = Some(Failure::EvidenceChanged);
                break;
            }
            let connection = &pull["reviewThreads"];
            let Some(total) = connection["totalCount"].as_u64() else {
                failure = Some(Failure::Malformed);
                break;
            };
            let Some(nodes) = connection["nodes"].as_array() else {
                failure = Some(Failure::Malformed);
                break;
            };
            if nodes.len() > 50 || expected.is_some_and(|old| old != total) {
                failure = Some(Failure::EvidenceChanged);
                break;
            }
            expected = Some(total);
            let mut valid = true;
            for node in nodes {
                let fields = (
                    node["id"].as_str(),
                    node["isResolved"].as_bool(),
                    node["isOutdated"].as_bool(),
                );
                match fields {
                    (Some(id), Some(resolved), Some(old))
                        if !id.is_empty() && id.len() <= 512 && ids.insert(id.to_owned()) =>
                    {
                        unresolved += usize::from(!resolved);
                        outdated += usize::from(old);
                    }
                    _ => {
                        valid = false;
                        break;
                    }
                }
            }
            if !valid {
                failure = Some(Failure::Malformed);
                break;
            }
            pages += 1;
            let info = &connection["pageInfo"];
            match info["hasNextPage"].as_bool() {
                Some(false) => {
                    failure = if ids.len() as u64 == total {
                        None
                    } else {
                        Some(Failure::SearchIncomplete)
                    };
                    break;
                }
                Some(true) => {
                    let Some(next) = info["endCursor"].as_str() else {
                        failure = Some(Failure::MissingCursor);
                        break;
                    };
                    if nodes.is_empty() || next.is_empty() || next.len() > 2048 {
                        failure = Some(Failure::MissingCursor);
                        break;
                    }
                    if !cursors.insert(next.to_owned()) {
                        failure = Some(Failure::RepeatedCursor);
                        break;
                    }
                    cursor = Some(next.to_owned());
                }
                None => {
                    failure = Some(Failure::Malformed);
                    break;
                }
            }
        }
        let after = self.pull_detail(path, number, &pr.author)?;
        if after.upstream != pr.upstream
            || after.provider_pr_id != pr.provider_pr_id
            || after.head_sha != pr.head_sha
            || after.state != pr.state
            || after.draft != pr.draft
            || after.stack_binding != pr.stack_binding
            || after.head_repository != pr.head_repository
        {
            return Err(Failure::EvidenceChanged);
        }
        Ok(serde_json::json!({
            "schema_version":1,
            "scope":self.scope(),
            "pull":pr,
            "completeness":"partial",
            "coverage_complete":failure.is_none(),
            "observed_threads":ids.len(),
            "unresolved":unresolved,
            "outdated":outdated,
            "pages":pages,
            "warning":failure,
            "contributor_addressee_known":false,
            "merge_authorized":false,
            "remote_mutation":false
        }))
    }
}

#[cfg(test)]
mod thread_binding_tests {
    use super::*;

    #[test]
    fn attention_stack_drift_never_promotes_an_ambiguous_parent() {
        let repo = crate::inventory::RepoId::new("github.com", 42).unwrap();
        let parent = PrObservation {
            upstream: repo.clone(),
            upstream_path: "fixture/repo".into(),
            number: 1,
            provider_pr_id: 1,
            author: crate::inventory::RepoId::new("github.com", 9).unwrap(),
            head_sha: "a".repeat(40),
            head_repository: Some(repo),
            stack_binding: Some(crate::pulls::StackBinding {
                base_ref: "main".into(),
                base_sha: "b".repeat(40),
                head_ref: "parent".into(),
            }),
            state: crate::pulls::PrState::Open,
            draft: false,
            mergeable: None,
            observed_commit_count: None,
            observed_at: 10,
        };
        let mut child = parent.clone();
        child.number = 2;
        child.provider_pr_id = 2;
        child.head_sha = "c".repeat(40);
        child.stack_binding = Some(crate::pulls::StackBinding {
            base_ref: "parent".into(),
            base_sha: parent.head_sha.clone(),
            head_ref: "child".into(),
        });
        let mut duplicate = parent.clone();
        duplicate.number = 3;
        duplicate.provider_pr_id = 3;
        let pulls = [parent, child, duplicate];
        let graph = attention_stack_graph(&pulls, &BTreeSet::new());
        assert_eq!(graph["rows"][1]["status"], "ambiguous_parent");
        for id in [1, 2, 3] {
            let graph = attention_stack_graph(&pulls, &BTreeSet::from([id]));
            assert_eq!(graph["warning"], "evidence_changed");
            assert_eq!(graph["drifted_pull_ids"], serde_json::json!([id]));
            let rows = graph["rows"].as_array().unwrap();
            assert_eq!(rows.len(), 3);
            for row in rows {
                assert_eq!(row["status"], "evidence_changed");
                assert_eq!(row["candidate_parent_ids"], serde_json::json!([]));
                assert_eq!(row["absence_proven"], false);
                assert_eq!(row["merge_authorized"], false);
            }
        }
    }

    #[test]
    fn saved_attention_view_never_discards_unknown_or_changes_coverage() {
        let scope =
            serde_json::json!({"actor":{"host":"github.com","provider_id":1},"selection":2});
        let upstream = serde_json::json!({"host":"github.com","provider_id":42});
        let input = serde_json::json!({
            "schema_version":1,"scope":scope,"actors":["contributor"],"upstream_ids":[upstream]
        });
        let view = AttentionView::parse(input.to_string().as_bytes()).unwrap();
        let mut report = serde_json::json!({
            "scope":scope,"search_failure":"rate_limited","absence_proven":false,
            "stack_graph":{"complete":false,"absence_proven":false,"merge_authorized":false,
                "rows":[{"pull_id":7,"status":"observed_exact_dependency","candidate_parent_ids":[8]},
                    {"pull_id":8,"status":"parent_not_observed","candidate_parent_ids":[]}]},
            "rows":[
                {"actor":"contributor","pull":{"upstream":upstream},"merge_authorized":false},
                {"actor":"unknown","pull":{"upstream":upstream},"warnings":["forbidden"]},
                {"actor":"contributor","pull":{"upstream":{"host":"github.com","provider_id":43}}}
            ]
        });
        let original = report.clone();
        view.apply(&mut report).unwrap();
        assert_eq!(report["rows"], original["rows"]);
        assert_eq!(report["stack_graph"], original["stack_graph"]);
        assert_eq!(report["search_failure"], original["search_failure"]);
        assert_eq!(report["absence_proven"], false);
        assert_eq!(
            report["presentation"]["visible_row_indices"],
            serde_json::json!([0])
        );
        assert_eq!(report["presentation"]["hidden_count"], 2);
        assert_eq!(
            report["presentation"]["unknown_actor_count_before_filter"],
            1
        );
        report["scope"]["selection"] = 3.into();
        assert_eq!(view.apply(&mut report), Err(Failure::Forbidden));
        let mut invalid = input.clone();
        invalid["actors"] = serde_json::json!(["unknown", "unknown"]);
        assert!(AttentionView::parse(invalid.to_string().as_bytes()).is_err());
        invalid["actors"] = serde_json::json!(["contributor"]);
        invalid["token"] = "forbidden".into();
        assert!(AttentionView::parse(invalid.to_string().as_bytes()).is_err());
    }

    #[test]
    fn attention_thread_binding_rejects_old_head_and_other_pr() {
        let pull = PrObservation {
            upstream: crate::inventory::RepoId::new("github.com", 42).unwrap(),
            upstream_path: "fixture/repo".into(),
            number: 7,
            provider_pr_id: 71,
            author: crate::inventory::RepoId::new("github.com", 9).unwrap(),
            head_sha: "a".repeat(40),
            head_repository: None,
            stack_binding: None,
            state: crate::pulls::PrState::Open,
            draft: false,
            mergeable: None,
            observed_commit_count: None,
            observed_at: 10,
        };
        let mut report = serde_json::json!({"pull":pull});
        assert!(thread_matches_pull(&report, &pull));
        report["pull"]["head_sha"] = "b".repeat(40).into();
        assert!(!thread_matches_pull(&report, &pull));
        report["pull"]["head_sha"] = pull.head_sha.clone().into();
        report["pull"]["provider_pr_id"] = 72.into();
        assert!(!thread_matches_pull(&report, &pull));
    }
}

#[cfg(test)]
mod historical_attention_tests {
    use super::*;

    #[test]
    fn historical_attention_rejects_scope_and_authority_and_projects_only_known_fields() {
        let scope = crate::report::demo().scope;
        let mut report = serde_json::json!({
            "schema_version":1,"scope":scope,"completeness":"partial",
            "search_filter":"open_authored","remote_mutation":false,"absence_proven":false,
            "rows":[{"pull":{"upstream_path":"fixture/repo","upstream":{"host":"github.com","provider_id":42},
                "author":scope.actor,"number":7,"provider_pr_id":71,"head_sha":"a".repeat(40),"observed_at":10},
                "actor":"contributor","action":"review_requested","merge_authorized":false,"secret":"not projected"}]
        });
        let parse =
            |value: &serde_json::Value| historical_attention(&scope, value.to_string().as_bytes());
        let view = parse(&report).unwrap();
        assert_eq!(view["rows"][0]["historical_actor"], "contributor");
        assert_eq!(view["rows"][0]["current_actor"], "unknown");
        assert_eq!(view["live_authority"], false);
        assert!(!view.to_string().contains("not projected"));
        // Reject conflicting identities before projecting them into any interface.
        let mut second = report["rows"][0].clone();
        second["pull"]["provider_pr_id"] = 72.into();
        let mut duplicate = report.clone();
        duplicate["rows"]
            .as_array_mut()
            .unwrap()
            .push(second.clone());
        assert_eq!(parse(&duplicate), Err(Failure::Malformed));
        second["pull"]["number"] = 8.into();
        duplicate["rows"][1] = second.clone();
        assert!(parse(&duplicate).is_ok());
        duplicate["rows"][1]["pull"]["upstream_path"] = "Fixture/Repo".into();
        assert!(parse(&duplicate).is_ok());
        duplicate["rows"][1]["pull"]["upstream_path"] = "fixture/renamed".into();
        assert_eq!(parse(&duplicate), Err(Failure::Malformed));
        duplicate["rows"][1] = second;
        duplicate["rows"][1]["pull"]["upstream"]["provider_id"] = 43.into();
        assert_eq!(parse(&duplicate), Err(Failure::Malformed));
        report["rows"][0]["actor"] = "maintainer".into();
        assert_eq!(parse(&report), Err(Failure::Malformed));
        report["rows"][0]["actor"] = "contributor".into();
        report["rows"][0]["merge_authorized"] = true.into();
        assert!(parse(&report).is_err());
        report["rows"][0]["merge_authorized"] = false.into();
        report["scope"]["selection"] = (scope.selection + 1).into();
        assert_eq!(parse(&report), Err(Failure::Forbidden));
    }
}

#[cfg(test)]
mod deployment_wait_tests {
    use super::*;

    #[test]
    fn historical_action_provenance_rejects_inconsistent_actor_source_and_time() {
        let scope = crate::report::demo().scope;
        for (action, source, actor) in [
            ("insufficient_evidence", "pull", "unknown"),
            ("merged", "pull", "none"),
            ("closed_unmerged", "pull", "unknown"),
            ("draft", "pull", "unknown"),
            ("review_requested", "review", "contributor"),
            (
                "required_head_check_failed",
                "required_head_policy",
                "unknown",
            ),
            ("observed_head_check_running", "check", "automation"),
            ("observed_head_check_failed", "check", "unknown"),
            ("observed_head_deployment_waiting", "check", "unknown"),
            ("automatic_merge_unavailable", "mergeability", "unknown"),
        ] {
            let mut report = serde_json::json!({
                "schema_version":1,"scope":scope,"completeness":"partial",
                "search_filter":"open_authored","remote_mutation":false,"absence_proven":false,
                "rows":[{"pull":{"upstream_path":"fixture/repo",
                    "upstream":{"host":"github.com","provider_id":42},
                    "author":scope.actor,"number":7,"provider_pr_id":71,
                    "head_sha":"a".repeat(40),"observed_at":10},
                    "actor":actor,"action":action,"merge_authorized":false,
                    "action_source":source,"action_observed_at_unix":10}]
            });
            let parse = |value: &serde_json::Value| {
                historical_attention(&scope, value.to_string().as_bytes())
            };
            let projected = parse(&report).unwrap();
            assert_eq!(projected["rows"][0]["historical_action_source"], source);
            assert_eq!(projected["rows"][0]["current_actor"], "unknown");
            assert_eq!(projected["live_authority"], false);
            report["rows"][0]["actor"] = "maintainer".into();
            assert_eq!(parse(&report), Err(Failure::Malformed));
            report["rows"][0]["actor"] = actor.into();
            report["rows"][0]["action_source"] = "forged".into();
            assert_eq!(parse(&report), Err(Failure::Malformed));
            report["rows"][0]["action_source"] = source.into();
            report["rows"][0]["action_observed_at_unix"] = 9.into();
            assert_eq!(parse(&report), Err(Failure::Malformed));
            report["rows"][0]["action_observed_at_unix"] = 11.into();
            if source == "pull" {
                assert_eq!(parse(&report), Err(Failure::Malformed));
            } else {
                assert!(parse(&report).is_ok());
            }
            report["rows"][0]["action_observed_at_unix"] = 10.into();
            let mut missing_source = report.clone();
            missing_source["rows"][0]
                .as_object_mut()
                .unwrap()
                .remove("action_source");
            assert_eq!(parse(&missing_source), Err(Failure::Malformed));
            let mut missing_time = report.clone();
            missing_time["rows"][0]
                .as_object_mut()
                .unwrap()
                .remove("action_observed_at_unix");
            assert_eq!(parse(&missing_time), Err(Failure::Malformed));
            missing_source["rows"][0]
                .as_object_mut()
                .unwrap()
                .remove("action_observed_at_unix");
            if matches!(
                action,
                "observed_head_deployment_waiting"
                    | "observed_head_check_failed"
                    | "automatic_merge_unavailable"
            ) {
                assert_eq!(parse(&missing_source), Err(Failure::Malformed));
            } else {
                let legacy = parse(&missing_source).unwrap();
                assert!(legacy["rows"][0].get("historical_action_source").is_none());
                assert_eq!(legacy["rows"][0]["current_actor"], "unknown");
            }
        }
    }

    #[test]
    fn waiting_deployment_never_guesses_approver_or_hides_failure() {
        for running in [false, true] {
            for unknown in [false, true] {
                assert_eq!(
                    observed_check_state(false, true, running, unknown),
                    Check::Approval(Actor::Unknown)
                );
                assert_eq!(
                    observed_check_state(true, true, running, unknown),
                    Check::Failed(Actor::Unknown)
                );
            }
        }
        assert_eq!(
            observed_check_state(false, false, true, false),
            Check::Running
        );
        assert_eq!(
            observed_check_state(false, false, true, true),
            Check::Unknown
        );
    }
}
