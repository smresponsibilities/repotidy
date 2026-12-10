//! Bounded, credential-visible remote dependency observations. Absence is not
//! established by a successful page or by an authored-PR search.

use crate::github::Github;
use crate::inventory::{valid_path, Failure, RepoId};
use reqwest::header::LINK;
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
struct WorkflowRows {
    total_count: usize,
    workflows: Vec<IdRow>,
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

    // Fixed next page is never followed without a separate coverage implementation.
    // Retain accepted rows even if a Link or full page makes coverage partial.
    fn deep_page<T: serde::de::DeserializeOwned>(
        &self,
        path: &str,
    ) -> Result<(Vec<T>, bool), Failure> {
        let mut url = self.endpoint(path)?;
        url.query_pairs_mut()
            .append_pair("per_page", "100")
            .append_pair("page", "1");
        if path.ends_with("/pulls") {
            url.query_pairs_mut().append_pair("state", "open");
        }
        let (rows, headers): (Vec<T>, _) = self.get(url)?;
        if rows.len() > 100 {
            return Err(Failure::Malformed);
        }
        let partial = rows.len() == 100 || headers.contains_key(LINK);
        Ok((rows, partial))
    }

    pub fn deep_observation(&self, target: &RepoId, path: &str) -> DeepObservation {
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
            out.requests += 1;
            match self.deep_page::<RefRow>(&format!("{prefix}/{suffix}")) {
                Ok((rows, partial)) => {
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
                    if partial {
                        out.errors.entry(family).or_insert(Failure::PageBudget);
                    }
                }
                Err(e) => {
                    out.errors.insert(family, e);
                }
            }
        }
        for (family, suffix) in [
            (Family::Releases, "releases"),
            (Family::ChildForks, "forks"),
            (Family::Deployments, "deployments"),
        ] {
            out.requests += 1;
            match self.deep_page::<IdRow>(&format!("{prefix}/{suffix}")) {
                Ok((rows, partial)) => {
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
                    if partial {
                        out.errors.entry(family).or_insert(Failure::PageBudget);
                    }
                }
                Err(e) => {
                    out.errors.insert(family, e);
                }
            }
        }
        out.requests += 1;
        let workflows = (|| {
            let mut url = self.endpoint(&format!("{prefix}/actions/workflows"))?;
            url.query_pairs_mut().append_pair("per_page", "100");
            self.get::<WorkflowRows>(url)
        })();
        match workflows {
            Ok((rows, headers)) => {
                let mut ids = BTreeSet::new();
                if rows.workflows.len() > 100 {
                    out.errors.insert(Family::Workflows, Failure::Malformed);
                } else {
                    for row in rows.workflows {
                        if row.id == 0 || !ids.insert(row.id) {
                            out.errors.insert(Family::Workflows, Failure::Malformed);
                        }
                    }
                    if rows.total_count != ids.len()
                        || ids.len() == 100
                        || headers.contains_key(LINK)
                    {
                        out.errors
                            .entry(Family::Workflows)
                            .or_insert(Failure::PageBudget);
                    }
                    out.workflow_ids.extend(ids);
                }
            }
            Err(e) => {
                out.errors.insert(Family::Workflows, e);
            }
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
            out.requests += 1;
            match self.deep_page::<PullRow>(&format!("repos/{}/pulls", base.full_name)) {
                Ok((rows, partial)) => {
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
                    if partial {
                        out.errors.entry(family).or_insert(Failure::PageBudget);
                    }
                }
                Err(e) => {
                    out.errors.insert(family, e);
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
}
