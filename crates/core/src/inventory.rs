//! Scope-bound inventory accumulation. The transport is deliberately abstract;
//! a complete result describes only the explicitly requested visible scope.

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Serialize, Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct RepoId {
    host: String,
    provider_id: u64,
}

impl<'de> Deserialize<'de> for RepoId {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct WireId {
            host: String,
            provider_id: u64,
        }
        let raw = WireId::deserialize(deserializer)?;
        let id = Self::new(&raw.host, raw.provider_id)
            .ok_or_else(|| serde::de::Error::custom("invalid provider identity"))?;
        if id.host() != raw.host {
            return Err(serde::de::Error::custom("noncanonical provider identity"));
        }
        Ok(id)
    }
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

#[derive(Deserialize, Serialize, Clone, Debug, Eq, PartialEq)]
pub struct Scope {
    pub actor: RepoId,
    /// Non-secret scope identifier, not an authentication token.
    pub selection: u64,
}

#[derive(Deserialize, Serialize, Clone, Debug, Eq, PartialEq)]
pub struct Repository {
    pub id: RepoId,
    pub path: String,
    pub fork: bool,
    pub archived: bool,
}

#[derive(Deserialize, Serialize, Clone, Debug, Eq, PartialEq)]
pub enum Continuation {
    End,
    Next(String),
    Missing,
    Invalid(Failure),
}

#[derive(Clone, Debug)]
pub struct Page {
    pub repositories: Vec<Repository>,
    pub continuation: Continuation,
}

#[derive(Deserialize, Serialize, Clone, Copy, Debug, Eq, PartialEq)]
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
    CacheMiss,
    Oversized,
    SearchIncomplete,
    EvidenceChanged,
    InvalidBudget,
    RequestBudget,
    Deadline,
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

    pub fn json(&self) -> serde_json::Value {
        serde_json::json!({
            "schema_version": 1,
            "scope": self.scope,
            "coverage": "selected credential-visible owner affiliation only",
            "completeness": if self.complete() { "complete" } else { "partial" },
            "observed_at_unix": observed_at(),
            "pages": self.pages,
            "warnings": self.failure.into_iter().collect::<Vec<_>>(),
            "repositories": self.repositories.values().collect::<Vec<_>>(),
            "remote_mutation": false,
        })
    }
}

pub fn valid_path(path: &str) -> bool {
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

/// An inventory traversal owns its provider borrow and cursor history. Only a
/// locally requested page boundary can be resumed, never a provider failure.
pub struct ScanSession<'a, P: ReadPages> {
    provider: &'a mut P,
    inventory: Inventory,
    seen: BTreeSet<String>,
    paths: BTreeSet<String>,
    cursor: Option<String>,
    paused: bool,
    terminal: bool,
}

impl<'a, P: ReadPages> ScanSession<'a, P> {
    pub fn new(provider: &'a mut P, scope: Scope) -> Self {
        Self {
            provider,
            inventory: Inventory {
                scope,
                repositories: BTreeMap::new(),
                pages: 0,
                failure: Some(Failure::PageBudget),
            },
            seen: BTreeSet::new(),
            paths: BTreeSet::new(),
            cursor: None,
            paused: true,
            terminal: false,
        }
    }

    pub fn advance(&mut self, page_budget: usize) -> &Inventory {
        if self.terminal {
            return &self.inventory;
        }
        self.paused = false;
        self.inventory.failure = None;
        if self.inventory.scope.selection == 0 {
            self.stop(Some(Failure::Forbidden));
            return &self.inventory;
        }
        for _ in 0..page_budget {
            if self.inventory.pages >= 10000 {
                self.stop(Some(Failure::PageBudget));
                return &self.inventory;
            }
            let page = match self
                .provider
                .page(&self.inventory.scope, self.cursor.as_deref())
            {
                Ok(page) => page,
                Err(failure) => {
                    self.stop(Some(failure));
                    return &self.inventory;
                }
            };
            self.inventory.pages += 1;
            for repo in page.repositories {
                let failure = if repo.id.host != self.inventory.scope.actor.host {
                    Some(Failure::WrongHost)
                } else if !valid_path(&repo.path) {
                    Some(Failure::InvalidPath)
                } else if self.inventory.repositories.contains_key(&repo.id)
                    || !self.paths.insert(repo.path.to_ascii_lowercase())
                {
                    Some(Failure::DuplicateIdentity)
                } else {
                    None
                };
                if let Some(failure) = failure {
                    self.stop(Some(failure));
                    return &self.inventory;
                }
                self.inventory.repositories.insert(repo.id.clone(), repo);
            }
            match page.continuation {
                Continuation::End => {
                    self.stop(None);
                    return &self.inventory;
                }
                Continuation::Invalid(failure) => self.stop(Some(failure)),
                Continuation::Missing => self.stop(Some(Failure::MissingCursor)),
                Continuation::Next(next) => {
                    if next.is_empty() || next.len() > 2048 || next.chars().any(char::is_control) {
                        self.stop(Some(Failure::MissingCursor));
                    } else if !self.seen.insert(next.clone()) {
                        self.stop(Some(Failure::RepeatedCursor));
                    } else {
                        self.cursor = Some(next);
                    }
                }
            }
            if self.terminal {
                return &self.inventory;
            }
        }
        self.inventory.failure = Some(Failure::PageBudget);
        self.paused = true;
        &self.inventory
    }

    fn stop(&mut self, failure: Option<Failure>) {
        self.inventory.failure = failure;
        self.terminal = true;
        self.paused = false;
    }

    /// Compare saved observations with a freshly replayed prefix. A match
    /// permits continuing this traversal, not trusting saved cursor/authority.
    pub fn prefix_matches(&self, scope: &Scope, pages: usize, rows: &[Repository]) -> bool {
        let unique = rows.iter().map(|r| &r.id).collect::<BTreeSet<_>>().len();
        let same = rows
            .iter()
            .all(|r| self.inventory.repositories.get(&r.id) == Some(r));
        self.paused
            && pages > 0
            && &self.inventory.scope == scope
            && self.inventory.pages == pages
            && rows.len() == self.inventory.repositories.len()
            && unique == rows.len()
            && same
    }

    /// Cancel a still-active traversal at a page boundary. Accepted rows
    /// remain partial evidence; cancellation cannot be resumed.
    pub fn cancel(&mut self) {
        if !self.terminal {
            self.stop(Some(Failure::Cancelled));
        }
    }

    pub fn is_paused(&self) -> bool {
        self.paused
    }

    pub fn finish(self) -> Inventory {
        self.inventory
    }
}

/// A bounded scan; an interrupted or ambiguous page never establishes absence.
/// Previously accepted rows survive failures. No mutation or authentication API.
pub fn scan(provider: &mut impl ReadPages, scope: Scope, page_budget: usize) -> Inventory {
    let mut session = ScanSession::new(provider, scope);
    session.advance(page_budget);
    session.finish()
}

fn observed_at() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |duration| duration.as_secs())
}

/// Redacted, versioned output when account identity could not be verified.
pub fn failed_scan_json(failure: Failure) -> String {
    serde_json::json!({
        "schema_version": 1,
        "scope": null,
        "completeness": "partial",
        "observed_at_unix": observed_at(),
        "pages": 0,
        "warnings": [failure],
        "repositories": [],
        "remote_mutation": false,
    })
    .to_string()
}

#[cfg(test)]
mod serialization_tests {
    use super::*;

    #[test]
    fn deserialization_preserves_identity_invariants() {
        for invalid in [
            r#"{"host":"github.com","provider_id":0}"#,
            r#"{"host":"GITHUB.COM","provider_id":1}"#,
            r#"{"host":"https://github.com","provider_id":1}"#,
            r#"{"host":"github.com","provider_id":1,"extra":true}"#,
        ] {
            assert!(serde_json::from_str::<RepoId>(invalid).is_err());
        }
        let id = RepoId::new("github.com", 1).unwrap();
        assert_eq!(
            serde_json::from_str::<RepoId>(&serde_json::to_string(&id).unwrap()).unwrap(),
            id
        );
    }
}
