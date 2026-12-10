//! Bounded exact-head evidence. REST cannot establish resolved-thread or required-check coverage.

use crate::attention::{Actor, Check, Observation, Review};
use crate::github::Github;
use crate::inventory::{valid_path, Failure};
use crate::pulls::PrObservation;
use reqwest::header::LINK;
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug)]
pub struct PullEvidence {
    pub check: Observation<Check>,
    pub review: Observation<Review>,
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
                ("queued" | "in_progress" | "waiting" | "pending" | "requested", None) => {
                    running = true
                }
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
        let check = if failed {
            Check::Failed(Actor::Unknown)
        } else if running && !unknown {
            Check::Running
        } else {
            Check::Unknown
        };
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
            observed_checks: checks.check_runs.len() + statuses.statuses.len(),
            observed_reviews: reviews.len(),
            required_checks_known: false,
            resolved_threads_known: false,
            head_revalidated: true,
        })
    }
}
