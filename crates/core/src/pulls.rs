//! Authored pull request discovery, including external upstreams with deleted heads.
//! Search is a bounded credential-visible index, not an authoritative global history.

use crate::github::Github;
use crate::inventory::{valid_path, Failure, RepoId, Scope};
use reqwest::Url;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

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
    pub state: PrState,
    pub draft: bool,
    pub mergeable: Option<bool>,
    pub observed_at: u64,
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
            "pulls":self.pulls,"warnings":self.failure.into_iter().collect::<Vec<_>>(),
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
}
#[derive(Deserialize)]
struct HeadRepo {
    id: u64,
}
#[derive(Deserialize)]
struct Head {
    sha: String,
    repo: Option<HeadRepo>,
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
        let mut seen_prs = BTreeSet::new();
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
                if !seen_prs.insert((detail.upstream.clone(), detail.number)) {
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
        Ok(PrObservation {
            upstream: RepoId::new("github.com", detail.base.repo.id).ok_or(Failure::Malformed)?,
            upstream_path: detail.base.repo.full_name,
            number,
            provider_pr_id: detail.id,
            author: actor.clone(),
            head_sha: detail.head.sha,
            head_repository,
            state,
            draft: detail.draft,
            mergeable: detail.mergeable,
            observed_at: observed_at(),
        })
    }
}
