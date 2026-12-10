//! Scope-bound inventory accumulation. The transport is deliberately abstract;
//! a complete result describes only the explicitly requested visible scope.

use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Serialize, Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct RepoId {
    host: String,
    provider_id: u64,
}

impl RepoId {
    pub fn host(&self) -> &str {
        &self.host
    }
    pub fn provider_id(&self) -> u64 {
        self.provider_id
    }

    pub fn new(host: &str, provider_id: u64) -> Option<Self> {
        if provider_id == 0
            || host.is_empty()
            || host.len() > 253
            || !host.split('.').all(|label| {
                !label.is_empty()
                    && label.len() <= 63
                    && !label.starts_with('-')
                    && !label.ends_with('-')
                    && label
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b == b'-')
            })
        {
            return None;
        }
        Some(Self {
            host: host.to_ascii_lowercase(),
            provider_id,
        })
    }
}

#[derive(Serialize, Clone, Debug, Eq, PartialEq)]
pub struct Scope {
    pub actor: RepoId,
    /// Non-secret scope identifier, not an authentication token.
    pub selection: u64,
}

#[derive(Serialize, Clone, Debug, Eq, PartialEq)]
pub struct Repository {
    pub id: RepoId,
    pub path: String,
    pub fork: bool,
    pub archived: bool,
}

#[derive(Serialize, Clone, Debug, Eq, PartialEq)]
pub enum Continuation {
    End,
    Next(String),
    Missing,
}

#[derive(Clone, Debug)]
pub struct Page {
    pub repositories: Vec<Repository>,
    pub continuation: Continuation,
}

#[derive(Serialize, Clone, Copy, Debug, Eq, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum Failure {
    Unauthorized,
    Forbidden,
    RateLimited,
    NotFound,
    Unavailable,
    Malformed,
    Cancelled,
    MissingCursor,
    RepeatedCursor,
    DuplicateIdentity,
    WrongHost,
    PageBudget,
    InvalidPath,
}

pub trait ReadPages {
    fn page(&mut self, scope: &Scope, cursor: Option<&str>) -> Result<Page, Failure>;
}

#[derive(Debug)]
pub struct Inventory {
    pub scope: Scope,
    pub repositories: BTreeMap<RepoId, Repository>,
    pub pages: usize,
    pub failure: Option<Failure>,
}

impl Inventory {
    pub fn complete(&self) -> bool {
        self.failure.is_none()
    }
}

fn valid_path(path: &str) -> bool {
    let mut parts = path.split('/');
    let valid = |part: &str| {
        !part.is_empty()
            && part != "."
            && part != ".."
            && part.len() <= 100
            && part
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
    };
    matches!((parts.next(), parts.next(), parts.next()), (Some(a), Some(b), None) if valid(a) && valid(b))
}

/// A bounded scan; an interrupted or ambiguous page never establishes absence.
/// Previously accepted rows survive failures. No mutation or authentication API.
pub fn scan(provider: &mut impl ReadPages, scope: Scope, page_budget: usize) -> Inventory {
    let mut inventory = Inventory {
        scope,
        repositories: BTreeMap::new(),
        pages: 0,
        failure: None,
    };
    let mut seen = BTreeSet::new();
    let mut cursor: Option<String> = None;
    loop {
        if inventory.pages >= page_budget {
            inventory.failure = Some(Failure::PageBudget);
            break;
        }
        let page = match provider.page(&inventory.scope, cursor.as_deref()) {
            Ok(page) => page,
            Err(failure) => {
                inventory.failure = Some(failure);
                break;
            }
        };
        inventory.pages += 1;
        for repo in page.repositories {
            if repo.id.host != inventory.scope.actor.host {
                inventory.failure = Some(Failure::WrongHost);
                return inventory;
            }
            if !valid_path(&repo.path) {
                inventory.failure = Some(Failure::InvalidPath);
                return inventory;
            }
            if inventory.repositories.contains_key(&repo.id) {
                inventory.failure = Some(Failure::DuplicateIdentity);
                return inventory;
            }
            inventory.repositories.insert(repo.id.clone(), repo);
        }
        match page.continuation {
            Continuation::End => break,
            Continuation::Missing => {
                inventory.failure = Some(Failure::MissingCursor);
                break;
            }
            Continuation::Next(next) => {
                if next.is_empty() || next.len() > 2048 {
                    inventory.failure = Some(Failure::MissingCursor);
                    break;
                }
                if !seen.insert(next.clone()) {
                    inventory.failure = Some(Failure::RepeatedCursor);
                    break;
                }
                cursor = Some(next);
            }
        }
    }
    inventory
}
