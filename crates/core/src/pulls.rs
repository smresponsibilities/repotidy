//! Authored pull request discovery, including external upstreams with deleted heads.
//! Search is a bounded credential-visible index, not an authoritative global history.

use crate::github::Github;
use crate::inventory::{valid_path, Failure, RepoId, Scope};
use reqwest::Url;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PrState {
    Open,
    ClosedUnmerged,
    Merged,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct PrObservation {
    pub upstream: RepoId,
    pub upstream_path: String,
    pub number: u64,
    pub provider_pr_id: u64,
    pub author: RepoId,
    pub head_sha: String,
    pub head_repository: Option<RepoId>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stack_binding: Option<StackBinding>,
    pub state: PrState,
    pub draft: bool,
    pub mergeable: Option<bool>,
    /// Provider-reported count at the observed head, not review effort or approval.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub observed_commit_count: Option<u64>,
    pub observed_at: u64,
}

/// Provider-observed exact branch/commit binding, not proof of stack completeness.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct StackBinding {
    pub base_ref: String,
    pub base_sha: String,
    pub head_ref: String,
}

#[derive(Debug, Serialize)]
pub struct PrDiscovery {
    pub scope: Scope,
    pub pulls: Vec<PrObservation>,
    pub search_pages: usize,
    pub detail_requests: usize,
    pub failure: Option<Failure>,
}

impl PrDiscovery {
    /// Complete traversal of the observed search index, never proof of absence.
    pub fn complete(&self) -> bool {
        self.failure.is_none()
    }

    pub fn json(&self) -> serde_json::Value {
        serde_json::json!({"schema_version":1,"scope":self.scope,
            "coverage":"credential-visible authored PR search index only",
            "completeness":if self.complete() {"complete"} else {"partial"},
            "search_pages":self.search_pages,"detail_requests":self.detail_requests,
            "pulls":self.pulls,"stack_graph":stack_graph(&self.pulls),"warnings":self.failure.into_iter().collect::<Vec<_>>(),
            "absence_proven":false,"remote_mutation":false})
    }
}

#[derive(Deserialize)]
struct User {
    id: u64,
}
#[derive(Deserialize)]
struct SearchPage {
    total_count: u64,
    incomplete_results: bool,
    items: Vec<SearchHit>,
}
#[derive(Deserialize)]
struct SearchHit {
    number: u64,
    repository_url: String,
    user: User,
    pull_request: Option<serde_json::Value>,
}
#[derive(Deserialize)]
struct BaseRepo {
    id: u64,
    full_name: String,
}
#[derive(Deserialize)]
struct Base {
    repo: BaseRepo,
    #[serde(rename = "ref")]
    branch: Option<String>,
    sha: Option<String>,
}
#[derive(Deserialize)]
struct HeadRepo {
    id: u64,
}
#[derive(Deserialize)]
struct Head {
    sha: String,
    repo: Option<HeadRepo>,
    #[serde(rename = "ref")]
    branch: Option<String>,
}
#[derive(Deserialize)]
struct Detail {
    id: u64,
    number: u64,
    user: User,
    state: String,
    merged: bool,
    draft: bool,
    mergeable: Option<bool>,
    #[serde(default)]
    commits: serde_json::Value,
    base: Base,
    head: Head,
}

fn repository_path(raw: &str) -> Result<String, Failure> {
    let url = Url::parse(raw).map_err(|_| Failure::Malformed)?;
    if url.scheme() != "https"
        || url.host_str() != Some("api.github.com")
        || url.port().is_some()
        || !url.username().is_empty()
        || url.password().is_some()
        || url.query().is_some()
        || url.fragment().is_some()
    {
        return Err(Failure::WrongHost);
    }
    let path = url
        .path()
        .strip_prefix("/repos/")
        .ok_or(Failure::Malformed)?;
    if !valid_path(path) || raw != format!("https://api.github.com/repos/{path}") {
        return Err(Failure::Malformed);
    }
    Ok(path.to_owned())
}

fn valid_login(login: &str) -> bool {
    !login.is_empty()
        && login.len() <= 39
        && !login.starts_with('-')
        && !login.ends_with('-')
        && login
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-')
}

fn observed_at() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

impl Github {
    /// Search all credential-visible authored PRs, not merely forks owned by the actor.
    /// The API caps each query at 1,000 results; cap and unstable counts are partial.
    /// Detail requests are bounded independently, and only canonical GET paths are used.
    pub fn authored_pulls(&self, page_budget: usize, detail_budget: usize) -> PrDiscovery {
        self.authored_pulls_filtered(page_budget, detail_budget, false)
    }

    pub(crate) fn authored_open_pulls(&self, detail_budget: usize) -> PrDiscovery {
        self.authored_pulls_filtered(10, detail_budget, true)
    }

    fn authored_pulls_filtered(
        &self,
        page_budget: usize,
        detail_budget: usize,
        open_only: bool,
    ) -> PrDiscovery {
        let mut result = PrDiscovery {
            scope: self.scope(),
            pulls: Vec::new(),
            search_pages: 0,
            detail_requests: 0,
            failure: None,
        };
        let Some(login) = self
            .actor_login
            .as_deref()
            .filter(|login| valid_login(login))
        else {
            result.failure = Some(Failure::Malformed);
            return result;
        };
        let mut total = None;
        let mut seen_paths = BTreeSet::new();
        let mut identities = PullIdentities::default();
        let actor = result.scope.actor.provider_id();
        for page in 1..=page_budget.min(10) {
            let mut url = match self.endpoint("search/issues") {
                Ok(url) => url,
                Err(e) => {
                    result.failure = Some(e);
                    return result;
                }
            };
            let query = if open_only {
                format!("is:pr is:open author:{login}")
            } else {
                format!("is:pr author:{login}")
            };
            url.query_pairs_mut()
                .append_pair("q", &query)
                .append_pair("sort", "created")
                .append_pair("order", "asc")
                .append_pair("per_page", "100")
                .append_pair("page", &page.to_string());
            let (batch, _): (SearchPage, _) = match self.get(url) {
                Ok(value) => value,
                Err(e) => {
                    result.failure = Some(e);
                    return result;
                }
            };
            result.search_pages += 1;
            if batch.items.len() > 100 {
                result.failure = Some(Failure::Malformed);
                return result;
            }
            if batch.incomplete_results
                || batch.total_count > 1000
                || total.is_some_and(|n| n != batch.total_count)
            {
                result.failure = Some(Failure::SearchIncomplete);
            }
            total = Some(batch.total_count);
            let count = batch.items.len();
            for item in batch.items {
                if item.number == 0
                    || item.user.id != actor
                    || !item.pull_request.is_some_and(|v| v.is_object())
                {
                    result.failure = Some(Failure::Forbidden);
                    return result;
                }
                let path = match repository_path(&item.repository_url) {
                    Ok(path) => path,
                    Err(e) => {
                        result.failure = Some(e);
                        return result;
                    }
                };
                if !seen_paths.insert((path.to_ascii_lowercase(), item.number)) {
                    result.failure = Some(Failure::DuplicateIdentity);
                    return result;
                }
                if result.detail_requests >= detail_budget.min(1000) {
                    result.failure = Some(Failure::PageBudget);
                    return result;
                }
                result.detail_requests += 1;
                let detail = match self.pull_detail(&path, item.number, &result.scope.actor) {
                    Ok(detail) => detail,
                    Err(e) => {
                        result.failure = Some(e);
                        return result;
                    }
                };
                if open_only && detail.state != PrState::Open {
                    result.failure = Some(Failure::EvidenceChanged);
                }
                if !identities.insert(&detail) {
                    result.failure = Some(Failure::DuplicateIdentity);
                    return result;
                }
                result.pulls.push(detail);
            }
            if count < 100 || result.pulls.len() as u64 >= batch.total_count {
                if result.pulls.len() as u64 != batch.total_count {
                    result.failure.get_or_insert(Failure::SearchIncomplete);
                }
                return result;
            }
        }
        result.failure.get_or_insert(Failure::PageBudget);
        result
    }

    pub(crate) fn pull_detail(
        &self,
        path: &str,
        number: u64,
        actor: &RepoId,
    ) -> Result<PrObservation, Failure> {
        let url = self.endpoint(&format!("repos/{path}/pulls/{number}"))?;
        let (detail, _): (Detail, _) = self.get(url)?;
        if detail.user.id != actor.provider_id() {
            return Err(Failure::Forbidden);
        }
        if detail.id == 0
            || detail.number != number
            || !detail.base.repo.full_name.eq_ignore_ascii_case(path)
            || !valid_path(&detail.base.repo.full_name)
            || detail.head.sha.len() != 40
            || !detail.head.sha.bytes().all(|b| b.is_ascii_hexdigit())
        {
            return Err(Failure::Malformed);
        }
        let state = match (detail.state.as_str(), detail.merged) {
            ("open", false) => PrState::Open,
            ("closed", false) => PrState::ClosedUnmerged,
            ("closed", true) => PrState::Merged,
            _ => return Err(Failure::Malformed),
        };
        let head_repository = detail
            .head
            .repo
            .map(|repo| RepoId::new("github.com", repo.id).ok_or(Failure::Malformed))
            .transpose()?;
        let stack_binding = match (detail.base.branch, detail.base.sha, detail.head.branch) {
            (Some(base_ref), Some(base_sha), Some(head_ref))
                if valid_stack_ref(&base_ref)
                    && valid_stack_ref(&head_ref)
                    && base_sha.len() == 40
                    && base_sha.bytes().all(|b| b.is_ascii_hexdigit()) =>
            {
                Some(StackBinding {
                    base_ref,
                    base_sha,
                    head_ref,
                })
            }
            _ => None,
        };
        Ok(PrObservation {
            upstream: RepoId::new("github.com", detail.base.repo.id).ok_or(Failure::Malformed)?,
            upstream_path: detail.base.repo.full_name,
            number,
            provider_pr_id: detail.id,
            author: actor.clone(),
            head_sha: detail.head.sha,
            head_repository,
            stack_binding,
            state,
            draft: detail.draft,
            mergeable: detail.mergeable,
            observed_commit_count: detail.commits.as_u64(),
            observed_at: observed_at(),
        })
    }
}

fn valid_stack_ref(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 256
        && !value.starts_with('/')
        && !value.ends_with('/')
        && !value.contains("..")
        && !value.contains("@{")
        && value.split('/').all(|part| {
            !part.is_empty()
                && !part.starts_with('.')
                && !part.ends_with('.')
                && !part.ends_with(".lock")
        })
        && value.bytes().all(|b| {
            b.is_ascii_graphic() && !matches!(b, b'~' | b'^' | b':' | b'?' | b'*' | b'[' | b'\\')
        })
}

// A single discovery must not bind contradictory stable IDs or locations.
#[derive(Default)]
struct PullIdentities {
    ids: BTreeSet<u64>,
    locations: BTreeSet<(RepoId, u64)>,
    paths_by_repo: BTreeMap<RepoId, String>,
    repos_by_path: BTreeMap<String, RepoId>,
}

impl PullIdentities {
    fn insert(&mut self, pull: &PrObservation) -> bool {
        let path = pull.upstream_path.to_ascii_lowercase();
        pull.provider_pr_id != 0
            && pull.number != 0
            && valid_path(&pull.upstream_path)
            && self.ids.insert(pull.provider_pr_id)
            && self.locations.insert((pull.upstream.clone(), pull.number))
            && self
                .paths_by_repo
                .insert(pull.upstream.clone(), path.clone())
                .is_none_or(|old| old == path)
            && self
                .repos_by_path
                .insert(path, pull.upstream.clone())
                .is_none_or(|old| old == pull.upstream)
    }
}

/// Only observed open authored PRs are included. Exact repository, ref and
/// commit matching establishes a candidate dependency, never merge authority.
/// An unmatched, ambiguous or drifting branch is not evidence of independence.
pub fn stack_graph(pulls: &[PrObservation]) -> serde_json::Value {
    let mut heads: BTreeMap<(&RepoId, &str), Vec<&PrObservation>> = BTreeMap::new();
    let mut identities = PullIdentities::default();
    let mut unique = true;
    for pull in pulls {
        unique &= identities.insert(pull);
        if pull.state == PrState::Open {
            if let (Some(repo), Some(binding)) = (&pull.head_repository, &pull.stack_binding) {
                heads
                    .entry((repo, &binding.head_ref))
                    .or_default()
                    .push(pull);
            }
        }
    }
    let mut parents = BTreeMap::new();
    let mut rows = Vec::new();
    for pull in pulls.iter().filter(|pull| pull.state == PrState::Open) {
        let mut status = "binding_unknown";
        let mut candidates = Vec::new();
        if unique {
            if let Some(binding) = &pull.stack_binding {
                let matches = heads
                    .get(&(&pull.upstream, binding.base_ref.as_str()))
                    .map_or(&[][..], Vec::as_slice);
                candidates.extend(matches.iter().map(|parent| parent.provider_pr_id));
                candidates.sort_unstable();
                status = match matches {
                    [] => "parent_not_observed",
                    [parent] if parent.head_sha.eq_ignore_ascii_case(&binding.base_sha) => {
                        parents.insert(pull.provider_pr_id, parent.provider_pr_id);
                        "observed_exact_dependency"
                    }
                    [_] => "branch_commit_mismatch",
                    _ => "ambiguous_parent",
                };
            }
        } else {
            status = "duplicate_identity";
        }
        rows.push(serde_json::json!({
            "pull_id": pull.provider_pr_id,
            "status": status,
            "candidate_parent_ids": candidates,
            "absence_proven": false,
            "merge_authorized": false
        }));
    }
    // All edges are single-parent exact observations. Flag cycles (including
    // self-loops) and every downstream node whose chain reaches such a cycle.
    for row in &mut rows {
        let Some(mut id) = row["pull_id"].as_u64() else {
            continue;
        };
        let mut visited = BTreeSet::new();
        while let Some(parent) = parents.get(&id) {
            if !visited.insert(id) {
                row["status"] = "dependency_cycle".into();
                break;
            }
            id = *parent;
        }
    }
    serde_json::json!({
        "coverage": "observed_open_authored_only",
        "rows": rows,
        "complete": false,
        "absence_proven": false,
        "merge_authorized": false
    })
}

#[cfg(test)]
mod stack_tests {
    use super::*;

    fn pull(id: u64, base: &str, head: &str, base_sha: char, head_sha: char) -> PrObservation {
        let repo = RepoId::new("github.com", 42).unwrap();
        PrObservation {
            upstream: repo.clone(),
            upstream_path: "fixture/repo".into(),
            number: id,
            provider_pr_id: id,
            author: RepoId::new("github.com", 9).unwrap(),
            head_sha: head_sha.to_string().repeat(40),
            head_repository: Some(repo),
            stack_binding: Some(StackBinding {
                base_ref: base.into(),
                base_sha: base_sha.to_string().repeat(40),
                head_ref: head.into(),
            }),
            state: PrState::Open,
            draft: false,
            mergeable: None,
            observed_commit_count: None,
            observed_at: 10,
        }
    }

    #[test]
    fn observed_stack_reports_exact_edges_drift_ambiguity_and_cycles() {
        let a = pull(1, "main", "one", 'a', 'b');
        let b = pull(2, "one", "two", 'b', 'c');
        let mut c = pull(3, "two", "three", 'd', 'e');
        let report = stack_graph(&[a.clone(), b.clone(), c.clone()]);
        assert_eq!(report["rows"][0]["status"], "parent_not_observed");
        assert_eq!(report["rows"][1]["status"], "observed_exact_dependency");
        assert_eq!(
            report["rows"][1]["candidate_parent_ids"],
            serde_json::json!([1])
        );
        assert_eq!(report["rows"][2]["status"], "branch_commit_mismatch");
        assert_eq!(report["complete"], false);
        assert_eq!(report["merge_authorized"], false);
        c.stack_binding.as_mut().unwrap().head_ref = "one".into();
        assert_eq!(
            stack_graph(&[a, b, c])["rows"][1]["status"],
            "ambiguous_parent"
        );
        let x = pull(4, "y", "x", 'd', 'c');
        let y = pull(5, "x", "y", 'c', 'd');
        assert_eq!(
            stack_graph(&[x.clone(), y])["rows"][0]["status"],
            "dependency_cycle"
        );
        assert_eq!(
            stack_graph(&[x.clone(), x])["rows"][0]["status"],
            "duplicate_identity"
        );
        let original = pull(6, "main", "six", 'a', 'b');
        let mut conflicting = pull(7, "six", "seven", 'b', 'c');
        conflicting.number = original.number;
        assert_eq!(
            stack_graph(&[original.clone(), conflicting.clone()])["rows"][0]["status"],
            "duplicate_identity"
        );
        conflicting.number = 7;
        conflicting.upstream_path = "Fixture/Repo".into();
        assert_eq!(
            stack_graph(&[original.clone(), conflicting.clone()])["rows"][1]["status"],
            "observed_exact_dependency"
        );
        conflicting.upstream_path = "fixture/renamed".into();
        assert_eq!(
            stack_graph(&[original.clone(), conflicting.clone()])["rows"][1]["status"],
            "duplicate_identity"
        );
        conflicting.upstream_path = original.upstream_path.clone();
        conflicting.upstream = RepoId::new("github.com", 43).unwrap();
        assert_eq!(
            stack_graph(&[original, conflicting])["rows"][1]["status"],
            "duplicate_identity"
        );
        assert!(!valid_stack_ref("../malicious"));
        assert!(!valid_stack_ref("bad\\ref"));
    }
}
