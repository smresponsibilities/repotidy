//! Bounded, credential-visible remote dependency observations. Absence is not
//! established by a successful page or by an authored-PR search.

use crate::github::Github;
use crate::inventory::{valid_path, Failure, RepoId, Scope};
use crate::snapshots::Snapshot;
use reqwest::header::{HeaderMap, LINK};
use reqwest::Url;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Family {
    Identity,
    Branches,
    Tags,
    Releases,
    ChildForks,
    Deployments,
    Workflows,
    OwnPulls,
    ParentPulls,
    SourcePulls,
    Revalidation,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct RefObservation {
    pub name: String,
    pub sha: String,
}

#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd, Serialize)]
pub struct OpenPull {
    pub upstream: RepoId,
    pub number: u64,
    pub head_sha: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct DeepObservation {
    pub target: RepoId,
    pub path: String,
    pub fork: Option<bool>,
    pub pages_enabled: Option<bool>,
    pub branches: Vec<RefObservation>,
    pub tags: Vec<RefObservation>,
    pub release_ids: Vec<u64>,
    pub child_fork_ids: Vec<u64>,
    pub deployment_ids: Vec<u64>,
    pub workflow_ids: Vec<u64>,
    pub open_pulls: BTreeSet<OpenPull>,
    pub errors: BTreeMap<Family, Failure>,
    pub requests: usize,
    pub identity_revalidated: bool,
    pub absence_proven: bool,
}

/// Explicitly bounded wider fork-network observation. No network-wide absence proof.
#[derive(Clone, Debug, Serialize)]
pub struct NetworkObservation {
    pub target: RepoId,
    pub root: Option<RepoId>,
    pub members_checked: usize,
    pub open_pulls: BTreeSet<OpenPull>,
    pub warnings: BTreeSet<String>,
    pub requests: usize,
    pub absence_proven: bool,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq)]
struct Identity {
    id: u64,
    full_name: String,
}
#[derive(Clone, Debug, Deserialize, Eq, PartialEq)]
struct Owner {
    id: u64,
}
#[derive(Clone, Debug, Deserialize, Eq, PartialEq)]
struct Repo {
    id: u64,
    full_name: String,
    owner: Owner,
    fork: bool,
    has_pages: bool,
    default_branch: String,
    parent: Option<Identity>,
    source: Option<Identity>,
}
#[derive(Deserialize)]
struct Commit {
    sha: String,
}
#[derive(Deserialize)]
struct RefRow {
    name: String,
    commit: Commit,
}
#[derive(Deserialize)]
struct IdRow {
    id: u64,
}
#[derive(Deserialize)]
struct WorkflowRows<T> {
    total_count: usize,
    workflows: Vec<T>,
}
#[derive(Deserialize)]
struct Head {
    sha: String,
    repo: Option<Identity>,
}
#[derive(Deserialize)]
struct PullRow {
    number: u64,
    state: String,
    head: Head,
}

fn sha(s: &str) -> bool {
    s.len() == 40 && s.bytes().all(|b| b.is_ascii_hexdigit())
}
fn ref_name(s: &str) -> bool {
    !s.is_empty() && s.len() <= 1024 && !s.chars().any(char::is_control)
}

impl Github {
    fn deep_repo(&self, path: &str) -> Result<Repo, Failure> {
        if !valid_path(path) {
            return Err(Failure::InvalidPath);
        }
        let (value, _): (Repo, _) = self.get(self.endpoint(&format!("repos/{path}"))?)?;
        if value.id == 0
            || !value.full_name.eq_ignore_ascii_case(path)
            || !ref_name(&value.default_branch)
        {
            return Err(Failure::Malformed);
        }
        Ok(value)
    }

    pub(crate) fn deep_url(&self, path: &str, page: usize) -> Result<Url, Failure> {
        let mut url = self.endpoint(path)?;
        url.query_pairs_mut()
            .append_pair("per_page", "100")
            .append_pair("page", &page.to_string());
        if path.ends_with("/pulls") {
            url.query_pairs_mut().append_pair("state", "open");
        } else if path.ends_with("/issues") {
            url.query_pairs_mut().append_pair("state", "all");
        }
        Ok(url)
    }

    // Never follow a server-provided URL; verify its fixed next-page identity,
    // including GitHub's numeric repository alias, and reconstruct locally.
    pub(crate) fn deep_next(
        &self,
        path: &str,
        repository_id: u64,
        page: usize,
        count: usize,
        headers: &HeaderMap,
    ) -> Result<bool, Failure> {
        let canonical = self.deep_url(path, page + 1)?;
        let suffix = path.splitn(4, '/').nth(3).ok_or(Failure::InvalidPath)?;
        let alias = format!("/repositories/{repository_id}/{suffix}");
        let expected: BTreeMap<_, _> = canonical.query_pairs().collect();
        let mut next = false;
        for header in headers.get_all(LINK) {
            let raw = header.to_str().map_err(|_| Failure::Malformed)?;
            for item in raw.split(',') {
                let (target, params) = item.trim().split_once('>').ok_or(Failure::Malformed)?;
                let target = target.strip_prefix('<').ok_or(Failure::Malformed)?;
                let mut relation = None;
                for param in params.split(';').map(str::trim).filter(|p| !p.is_empty()) {
                    let (key, value) = param.split_once('=').ok_or(Failure::Malformed)?;
                    if key == "rel" && relation.replace(value.trim_matches('"')).is_some() {
                        return Err(Failure::Malformed);
                    }
                }
                if !relation
                    .ok_or(Failure::Malformed)?
                    .split_ascii_whitespace()
                    .any(|r| r == "next")
                {
                    continue;
                }
                let url = Url::parse(target).map_err(|_| Failure::Malformed)?;
                if url.origin() != canonical.origin()
                    || !url.username().is_empty()
                    || url.password().is_some()
                    || url.fragment().is_some()
                {
                    return Err(Failure::WrongHost);
                }
                if url.path() != canonical.path() && url.path() != alias {
                    return Err(Failure::MissingCursor);
                }
                let actual: BTreeMap<_, _> = url.query_pairs().collect();
                if next || actual != expected || url.query_pairs().count() != expected.len() {
                    return Err(Failure::MissingCursor);
                }
                next = true;
            }
        }
        Ok(next || count == 100)
    }

    fn deep_pages<T: serde::de::DeserializeOwned>(
        &self,
        path: &str,
        repository_id: u64,
    ) -> (Vec<T>, Option<Failure>, usize) {
        let mut result = Vec::new();
        let mut requests = 0;
        let mut total = None;
        let counted = path.ends_with("/actions/workflows");
        for page in 1..=10 {
            let url = match self.deep_url(path, page) {
                Ok(url) => url,
                Err(e) => return (result, Some(e), requests),
            };
            requests += 1;
            let fetched = if counted {
                self.get::<WorkflowRows<T>>(url)
                    .map(|(rows, headers)| (rows.workflows, Some(rows.total_count), headers))
            } else {
                self.get::<Vec<T>>(url)
                    .map(|(rows, headers)| (rows, None, headers))
            };
            let (rows, reported, headers) = match fetched {
                Ok(value) => value,
                Err(e) => return (result, Some(e), requests),
            };
            let count = rows.len();
            if count > 100 {
                return (result, Some(Failure::Malformed), requests);
            }
            result.extend(rows);
            if let Some(reported) = reported {
                if total.is_some_and(|old| old != reported) || result.len() > reported {
                    return (result, Some(Failure::EvidenceChanged), requests);
                }
                total = Some(reported);
            }
            let next = match self.deep_next(path, repository_id, page, count, &headers) {
                Ok(next) => next,
                Err(e) => return (result, Some(e), requests),
            };
            if !next {
                if total.is_some_and(|n| n != result.len()) {
                    return (result, Some(Failure::MissingCursor), requests);
                }
                return (result, None, requests);
            }
        }
        (result, Some(Failure::PageBudget), requests)
    }

    pub fn deep_observation(&self, target: &RepoId, path: &str) -> DeepObservation {
        let before = self.request_progress().attempted;
        let mut result = self.deep_observation_inner(target, path);
        result.requests = self.request_progress().attempted - before;
        result
    }

    fn deep_observation_inner(&self, target: &RepoId, path: &str) -> DeepObservation {
        let mut out = DeepObservation {
            target: target.clone(),
            path: path.into(),
            fork: None,
            pages_enabled: None,
            branches: vec![],
            tags: vec![],
            release_ids: vec![],
            child_fork_ids: vec![],
            deployment_ids: vec![],
            workflow_ids: vec![],
            open_pulls: BTreeSet::new(),
            errors: BTreeMap::new(),
            requests: 0,
            identity_revalidated: false,
            absence_proven: false,
        };
        if target.host() != "github.com" || !valid_path(path) {
            out.errors.insert(Family::Identity, Failure::InvalidPath);
            return out;
        }
        out.requests += 1;
        let repo = match self.deep_repo(path) {
            Ok(repo) => repo,
            Err(e) => {
                out.errors.insert(Family::Identity, e);
                return out;
            }
        };
        if repo.id != target.provider_id() || repo.owner.id != self.scope().actor.provider_id() {
            out.errors.insert(Family::Identity, Failure::Forbidden);
            return out;
        }
        out.fork = Some(repo.fork);
        out.pages_enabled = Some(repo.has_pages);
        let prefix = format!("repos/{path}");
        for (family, suffix) in [(Family::Branches, "branches"), (Family::Tags, "tags")] {
            let (rows, error, requests) =
                self.deep_pages::<RefRow>(&format!("{prefix}/{suffix}"), repo.id);
            out.requests += requests;
            {
                let mut seen = BTreeSet::new();
                let result = if family == Family::Branches {
                    &mut out.branches
                } else {
                    &mut out.tags
                };
                for row in rows {
                    if !ref_name(&row.name)
                        || !sha(&row.commit.sha)
                        || !seen.insert(row.name.clone())
                    {
                        out.errors.insert(family, Failure::Malformed);
                        continue;
                    }
                    result.push(RefObservation {
                        name: row.name,
                        sha: row.commit.sha,
                    });
                }
                result.sort_by(|a, b| a.name.cmp(&b.name));
                if let Some(error) = error {
                    out.errors.entry(family).or_insert(error);
                }
            }
        }
        for (family, suffix) in [
            (Family::Releases, "releases"),
            (Family::ChildForks, "forks"),
            (Family::Deployments, "deployments"),
        ] {
            let (rows, error, requests) =
                self.deep_pages::<IdRow>(&format!("{prefix}/{suffix}"), repo.id);
            out.requests += requests;
            {
                let mut ids = BTreeSet::new();
                for row in rows {
                    if row.id == 0 || !ids.insert(row.id) {
                        out.errors.insert(family, Failure::Malformed);
                    }
                }
                let result = if family == Family::Releases {
                    &mut out.release_ids
                } else if family == Family::ChildForks {
                    &mut out.child_fork_ids
                } else {
                    &mut out.deployment_ids
                };
                result.extend(ids);
                if let Some(error) = error {
                    out.errors.entry(family).or_insert(error);
                }
            }
        }
        let (rows, error, requests) =
            self.deep_pages::<IdRow>(&format!("{prefix}/actions/workflows"), repo.id);
        out.requests += requests;
        let mut ids = BTreeSet::new();
        for row in rows {
            if row.id == 0 || !ids.insert(row.id) {
                out.errors.insert(Family::Workflows, Failure::Malformed);
            }
        }
        out.workflow_ids.extend(ids);
        if let Some(error) = error {
            out.errors.entry(Family::Workflows).or_insert(error);
        }
        let mut bases = vec![(
            Family::OwnPulls,
            Identity {
                id: repo.id,
                full_name: repo.full_name.clone(),
            },
        )];
        if repo.fork {
            if let Some(parent) = repo.parent.clone() {
                bases.push((Family::ParentPulls, parent));
            } else {
                out.errors.insert(Family::ParentPulls, Failure::Malformed);
            }
            if let Some(source) = repo.source.clone() {
                if !bases.iter().any(|(_, id)| {
                    id.id == source.id && id.full_name.eq_ignore_ascii_case(&source.full_name)
                }) {
                    bases.push((Family::SourcePulls, source));
                }
            } else {
                out.errors.insert(Family::SourcePulls, Failure::Malformed);
            }
        }
        for (family, base) in bases {
            if base.id == 0 || !valid_path(&base.full_name) {
                out.errors.insert(family, Failure::Malformed);
                continue;
            }
            // Verify upstream path identity before querying open pulls of every author.
            if family != Family::OwnPulls {
                out.requests += 1;
                match self.deep_repo(&base.full_name) {
                    Ok(value) if value.id == base.id => {}
                    Ok(_) => {
                        out.errors.insert(family, Failure::EvidenceChanged);
                        continue;
                    }
                    Err(e) => {
                        out.errors.insert(family, e);
                        continue;
                    }
                }
            }
            let (rows, error, requests) =
                self.deep_pages::<PullRow>(&format!("repos/{}/pulls", base.full_name), base.id);
            out.requests += requests;
            {
                let mut numbers = BTreeSet::new();
                for row in rows {
                    if row.number == 0
                        || row.state != "open"
                        || !sha(&row.head.sha)
                        || !numbers.insert(row.number)
                    {
                        out.errors.insert(family, Failure::Malformed);
                        continue;
                    }
                    if family == Family::OwnPulls
                        || row
                            .head
                            .repo
                            .as_ref()
                            .is_some_and(|head| head.id == target.provider_id())
                    {
                        if let Some(upstream) = RepoId::new("github.com", base.id) {
                            out.open_pulls.insert(OpenPull {
                                upstream,
                                number: row.number,
                                head_sha: row.head.sha,
                            });
                        }
                    }
                }
                if let Some(error) = error {
                    out.errors.entry(family).or_insert(error);
                }
            }
        }
        out.requests += 1;
        match self.deep_repo(path) {
            Ok(after) if after == repo => out.identity_revalidated = true,
            Ok(_) => {
                out.errors
                    .insert(Family::Revalidation, Failure::EvidenceChanged);
            }
            Err(e) => {
                out.errors.insert(Family::Revalidation, e);
            }
        }
        out
    }

    /// Explicit bounded expansion beyond direct parent/source. Inspect visible forks
    /// listed by the verified source and verify each identity before reading PRs.
    /// No proof of network completeness: private or nested forks may be invisible.
    pub fn network_observation(
        &self,
        target: &RepoId,
        path: &str,
        member_budget: usize,
    ) -> NetworkObservation {
        let before = self.request_progress().attempted;
        let mut result = self.network_observation_inner(target, path, member_budget);
        result.requests = self.request_progress().attempted - before;
        result
    }

    fn network_observation_inner(
        &self,
        target: &RepoId,
        path: &str,
        member_budget: usize,
    ) -> NetworkObservation {
        let mut out = NetworkObservation {
            target: target.clone(),
            root: None,
            members_checked: 0,
            open_pulls: BTreeSet::new(),
            warnings: BTreeSet::new(),
            requests: 0,
            absence_proven: false,
        };
        if target.host() != "github.com" || !valid_path(path) || !(1..=20).contains(&member_budget)
        {
            out.warnings.insert("invalid_selection".into());
            return out;
        }
        out.requests += 1;
        let repo = match self.deep_repo(path) {
            Ok(repo) => repo,
            Err(_) => {
                out.warnings.insert("target_unavailable".into());
                return out;
            }
        };
        if repo.id != target.provider_id()
            || repo.owner.id != self.scope().actor.provider_id()
            || !repo.fork
        {
            out.warnings
                .insert("target_identity_or_fork_mismatch".into());
            return out;
        }
        let Some(source) = repo.source else {
            out.warnings.insert("source_missing".into());
            return out;
        };
        if source.id == 0 || !valid_path(&source.full_name) || source.id == repo.id {
            out.warnings.insert("source_invalid".into());
            return out;
        }
        out.requests += 1;
        match self.deep_repo(&source.full_name) {
            Ok(value) if value.id == source.id => {}
            _ => {
                out.warnings.insert("source_identity_unverified".into());
                return out;
            }
        }
        out.root = RepoId::new("github.com", source.id);
        let (members, error, requests) =
            self.deep_pages::<Identity>(&format!("repos/{}/forks", source.full_name), source.id);
        out.requests += requests;
        if error.is_some() {
            out.warnings.insert("fork_listing_partial".into());
        }
        let mut ids = BTreeSet::new();
        let mut paths = BTreeSet::new();
        let mut members: Vec<_> = members
            .into_iter()
            .filter(|m| {
                if m.id == 0
                    || !valid_path(&m.full_name)
                    || !ids.insert(m.id)
                    || !paths.insert(m.full_name.to_ascii_lowercase())
                {
                    out.warnings.insert("invalid_or_duplicate_member".into());
                    false
                } else {
                    m.id != repo.id && m.id != source.id
                }
            })
            .collect();
        members.sort_by_key(|m| m.id);
        if members.len() > member_budget {
            out.warnings.insert("member_budget".into());
            members.truncate(member_budget);
        }
        for member in members {
            out.requests += 1;
            match self.deep_repo(&member.full_name) {
                Ok(value)
                    if value.id == member.id
                        && value.fork
                        && value.source.as_ref().is_some_and(|s| s.id == source.id) => {}
                _ => {
                    out.warnings.insert("member_identity_unverified".into());
                    continue;
                }
            }
            out.members_checked += 1;
            let (rows, error, requests) =
                self.deep_pages::<PullRow>(&format!("repos/{}/pulls", member.full_name), member.id);
            out.requests += requests;
            if error.is_some() {
                out.warnings.insert("member_pulls_partial".into());
            }
            let mut numbers = BTreeSet::new();
            for row in rows {
                if row.number == 0
                    || row.state != "open"
                    || !sha(&row.head.sha)
                    || !numbers.insert(row.number)
                {
                    out.warnings.insert("invalid_or_duplicate_pull".into());
                    continue;
                }
                if row
                    .head
                    .repo
                    .as_ref()
                    .is_some_and(|head| head.id == target.provider_id())
                {
                    if let Some(upstream) = RepoId::new("github.com", member.id) {
                        out.open_pulls.insert(OpenPull {
                            upstream,
                            number: row.number,
                            head_sha: row.head.sha,
                        });
                    }
                }
            }
        }
        out
    }
}

pub fn deep_json(value: &DeepObservation) -> serde_json::Value {
    serde_json::json!({"schema_version":1,"completeness":"partial","scope":"credential-visible repository dependencies",
        "observation":value,"absence_proven":false,"remote_mutation":false})
}
pub fn network_json(value: &NetworkObservation) -> serde_json::Value {
    serde_json::json!({"schema_version":1,"completeness":"partial","scope":"bounded credential-visible sibling forks",
        "observation":value,"absence_proven":false,"remote_mutation":false})
}

/// Read-only triage classification for forks in a snapshot. Never authorizes deletion.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ForkTriageStatus {
    UnverifiedOffline,
    RemoteBlocked,
    RemoteClearNeedsLocalAndBackup,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct ForkRemoteSummary {
    pub fork_confirmed: Option<bool>,
    pub identity_revalidated: bool,
    pub pages_enabled: Option<bool>,
    pub branches_count: usize,
    pub tags_count: usize,
    pub releases_count: usize,
    pub child_forks_count: usize,
    pub deployments_count: usize,
    pub workflows_count: usize,
    pub open_pulls_count: usize,
    pub open_pulls: BTreeSet<OpenPull>,
    pub errors: BTreeMap<Family, Failure>,
    pub requests: usize,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct ForkTriageRow {
    pub id: RepoId,
    pub path: String,
    pub archived: bool,
    pub status: ForkTriageStatus,
    pub remote_blockers: Vec<String>,
    pub missing_gates: Vec<&'static str>,
    pub remote: Option<ForkRemoteSummary>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct ForkTriageReport {
    pub scope: Scope,
    pub observed_at_unix: u64,
    pub source_complete: bool,
    pub total_forks: usize,
    pub offset: usize,
    pub next_offset: Option<usize>,
    pub live_inspected: bool,
    pub stopped: Option<Failure>,
    pub forks: Vec<ForkTriageRow>,
}

fn sorted_snapshot_forks(snapshot: &Snapshot) -> Option<Vec<&crate::inventory::Repository>> {
    if !snapshot.validate() {
        return None;
    }
    let mut forks: Vec<_> = snapshot
        .repositories
        .iter()
        .filter(|repo| repo.fork)
        .collect();
    forks.sort_by(|a, b| a.id.cmp(&b.id));
    Some(forks)
}

/// Lists forks from an explicitly selected historical snapshot without network requests.
pub fn offline_fork_triage(
    snapshot: &Snapshot,
    offset: usize,
    limit: usize,
) -> Option<ForkTriageReport> {
    let all_forks = sorted_snapshot_forks(snapshot)?;
    if offset > 100_000 || offset > all_forks.len() || limit == 0 || limit > 100 {
        return None;
    }
    let end = (offset + limit).min(all_forks.len());
    let rows = all_forks[offset..end]
        .iter()
        .map(|repo| ForkTriageRow {
            id: repo.id.clone(),
            path: repo.path.clone(),
            archived: repo.archived,
            status: ForkTriageStatus::UnverifiedOffline,
            remote_blockers: Vec::new(),
            missing_gates: vec![
                "remote_deep_observation",
                "sibling_fork_network",
                "local_clone_discovery",
                "upstream_knowledge",
                "backup_and_restore_rehearsal",
            ],
            remote: None,
        })
        .collect();
    Some(ForkTriageReport {
        scope: snapshot.scope.clone(),
        observed_at_unix: snapshot.observed_at,
        source_complete: snapshot.failure.is_none(),
        total_forks: all_forks.len(),
        offset,
        next_offset: (end < all_forks.len()).then_some(end),
        live_inspected: false,
        stopped: None,
        forks: rows,
    })
}

fn summarize_deep(deep: DeepObservation) -> (ForkTriageStatus, Vec<String>, ForkRemoteSummary) {
    let mut blockers = Vec::new();
    if deep.fork != Some(true) {
        blockers.push("not_a_fork".into());
    }
    if !deep.identity_revalidated {
        blockers.push("identity_not_revalidated".into());
    }
    if !deep.errors.is_empty() {
        blockers.push("incomplete_family_observation".into());
    }
    if !deep.open_pulls.is_empty() {
        blockers.push("open_pull_requests".into());
    }
    if deep.pages_enabled != Some(false) {
        blockers.push("has_pages".into());
    }
    if !deep.release_ids.is_empty() {
        blockers.push("has_releases".into());
    }
    if !deep.deployment_ids.is_empty() {
        blockers.push("has_deployments".into());
    }
    if !deep.workflow_ids.is_empty() {
        blockers.push("has_workflows".into());
    }
    if !deep.child_fork_ids.is_empty() {
        blockers.push("has_child_forks".into());
    }
    if deep.branches.len() > 1 {
        blockers.push("multiple_branches".into());
    }
    if !deep.tags.is_empty() {
        blockers.push("has_tags".into());
    }
    let status = if blockers.is_empty() {
        ForkTriageStatus::RemoteClearNeedsLocalAndBackup
    } else {
        ForkTriageStatus::RemoteBlocked
    };
    let summary = ForkRemoteSummary {
        fork_confirmed: deep.fork,
        identity_revalidated: deep.identity_revalidated,
        pages_enabled: deep.pages_enabled,
        branches_count: deep.branches.len(),
        tags_count: deep.tags.len(),
        releases_count: deep.release_ids.len(),
        child_forks_count: deep.child_fork_ids.len(),
        deployments_count: deep.deployment_ids.len(),
        workflows_count: deep.workflow_ids.len(),
        open_pulls_count: deep.open_pulls.len(),
        open_pulls: deep.open_pulls,
        errors: deep.errors,
        requests: deep.requests,
    };
    (status, blockers, summary)
}

impl Github {
    /// Inspects a bounded slice of forks from an actor-matched snapshot using read-only GETs.
    /// Preserves partial findings on rate limits or budget stops; never authorizes deletion.
    pub fn remote_fork_triage(
        &self,
        snapshot: &Snapshot,
        offset: usize,
        limit: usize,
    ) -> Result<ForkTriageReport, Failure> {
        if self.scope().actor != snapshot.scope.actor {
            return Err(Failure::Forbidden);
        }
        let all_forks = sorted_snapshot_forks(snapshot).ok_or(Failure::Malformed)?;
        if offset > 100_000 || offset > all_forks.len() || limit == 0 || limit > 15 {
            return Err(Failure::Malformed);
        }
        let end = (offset + limit).min(all_forks.len());
        let mut rows = Vec::new();
        let mut stopped = None;
        for repo in &all_forks[offset..end] {
            let deep = self.deep_observation(&repo.id, &repo.path);
            let (status, remote_blockers, summary) = summarize_deep(deep);
            rows.push(ForkTriageRow {
                id: repo.id.clone(),
                path: repo.path.clone(),
                archived: repo.archived,
                status,
                remote_blockers,
                missing_gates: vec![
                    "sibling_fork_network",
                    "local_clone_discovery",
                    "upstream_knowledge",
                    "backup_and_restore_rehearsal",
                ],
                remote: Some(summary),
            });
            if let Some(reason) = self.request_progress().stopped {
                stopped = Some(reason);
                break;
            }
        }
        let next_index = offset + rows.len();
        Ok(ForkTriageReport {
            scope: snapshot.scope.clone(),
            observed_at_unix: snapshot.observed_at,
            source_complete: snapshot.failure.is_none(),
            total_forks: all_forks.len(),
            offset,
            next_offset: (next_index < all_forks.len()).then_some(next_index),
            live_inspected: true,
            stopped,
            forks: rows,
        })
    }
}

pub fn fork_triage_json(report: &ForkTriageReport) -> serde_json::Value {
    serde_json::json!({
        "schema_version": 1,
        "completeness": if report.live_inspected { "partial" } else { "historical" },
        "scope": report.scope,
        "observed_at_unix": report.observed_at_unix,
        "source_complete": report.source_complete,
        "total_forks": report.total_forks,
        "offset": report.offset,
        "next_offset": report.next_offset,
        "live_inspected": report.live_inspected,
        "stopped": report.stopped,
        "forks": report.forks,
        "live_authority": false,
        "absence_proven": false,
        "retention_authorized": false,
        "remote_mutation": false
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::inventory::Repository;

    #[test]
    fn fork_triage_offline_never_authorizes_and_paginates() {
        let actor = RepoId::new("github.com", 1).unwrap();
        let snapshot = Snapshot {
            scope: Scope {
                actor,
                selection: 2,
            },
            observed_at: 100,
            pages: 1,
            failure: None,
            repositories: vec![
                Repository {
                    id: RepoId::new("github.com", 10).unwrap(),
                    path: "fixture/orig".into(),
                    fork: false,
                    archived: false,
                },
                Repository {
                    id: RepoId::new("github.com", 30).unwrap(),
                    path: "fixture/fork-b".into(),
                    fork: true,
                    archived: true,
                },
                Repository {
                    id: RepoId::new("github.com", 20).unwrap(),
                    path: "fixture/fork-a".into(),
                    fork: true,
                    archived: false,
                },
            ],
        };
        let page1 = offline_fork_triage(&snapshot, 0, 1).unwrap();
        assert_eq!(page1.total_forks, 2);
        assert_eq!(page1.next_offset, Some(1));
        assert_eq!(page1.forks[0].path, "fixture/fork-a");
        assert_eq!(page1.forks[0].status, ForkTriageStatus::UnverifiedOffline);
        let json = fork_triage_json(&page1);
        assert_eq!(json["completeness"], "historical");
        assert_eq!(json["retention_authorized"], false);
        assert_eq!(json["remote_mutation"], false);
        assert_eq!(json["live_authority"], false);
        let page2 = offline_fork_triage(&snapshot, 1, 1).unwrap();
        assert_eq!(page2.next_offset, None);
        assert_eq!(page2.forks[0].path, "fixture/fork-b");
        assert!(offline_fork_triage(&snapshot, 0, 0).is_none());
        assert!(offline_fork_triage(&snapshot, 3, 1).is_none());
    }
}
