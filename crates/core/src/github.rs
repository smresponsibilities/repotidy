//! Narrow GitHub.com inventory transport. Fixed GraphQL query, no mutation methods,
//! redirects, implicit proxies, credential persistence, or server error bodies.

use crate::credentials::{CredentialSlot, CredentialSource, SessionToken};
use crate::inventory::{Continuation, Failure, Page, ReadPages, RepoId, Repository, Scope};
use reqwest::blocking::Client;
use reqwest::header::{HeaderMap, HeaderValue, AUTHORIZATION, ETAG, IF_NONE_MATCH, LINK};
use reqwest::Url;
use serde::de::DeserializeOwned;
use serde::Deserialize;
use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};
use std::io::Read;
use std::time::{Duration, Instant};

const LIMIT: u64 = 4 * 1024 * 1024;
const PAGE_SIZE: usize = 100;
const API_VERSION: &str = "2026-03-10";

pub fn valid_author_prefix(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 39
        && !value.starts_with('-')
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
}
const HOST: &str = "github.com";
const REVIEW_THREADS_QUERY: &str = "query ReviewThreads($owner:String!,$name:String!,$number:Int!,$cursor:String){repository(owner:$owner,name:$name){fullDatabaseId nameWithOwner pullRequest(number:$number){fullDatabaseId number headRefOid state isDraft reviewThreads(first:50,after:$cursor){totalCount nodes{id isResolved isOutdated} pageInfo{hasNextPage endCursor}}}}}";
const REVIEW_THREAD_COMMENTS_QUERY: &str = "query ReviewThreadComments($id:ID!,$cursor:String){node(id:$id){... on PullRequestReviewThread{id isResolved isOutdated repository{fullDatabaseId} pullRequest{fullDatabaseId number headRefOid state isDraft} comments(first:50,after:$cursor){totalCount nodes{fullDatabaseId pullRequest{fullDatabaseId}} pageInfo{hasNextPage endCursor}}}}}";

fn read_query_allowed(body: &serde_json::Value) -> bool {
    body.as_object().is_some_and(|fields| fields.len() == 2)
        && body["variables"].is_object()
        && matches!(
            body["query"].as_str(),
            Some(
                PERSONAL_INVENTORY
                    | ORGANIZATION_INVENTORY
                    | ORGANIZATION_MEMBERSHIPS
                    | REVIEW_THREADS_QUERY
                    | REVIEW_THREAD_COMMENTS_QUERY
            )
        )
}

#[derive(Deserialize)]
struct Actor {
    id: u64,
    login: Option<String>,
}

#[derive(Deserialize)]
struct WireRepo {
    id: u64,
    full_name: String,
    fork: bool,
    archived: bool,
}

/// Session budget includes authentication. A stopped session cannot silently
/// resume or bypass a rate limit. No automatic retries or sleep loops.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RequestLimits {
    pub max_requests: usize,
    pub max_duration: Duration,
}
impl Default for RequestLimits {
    fn default() -> Self {
        Self {
            max_requests: 256,
            max_duration: Duration::from_secs(120),
        }
    }
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Serialize)]
pub struct RequestProgress {
    pub attempted: usize,
    pub max_requests: usize,
    pub stopped: Option<Failure>,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, serde::Serialize)]
pub struct RateLimitHint {
    pub retry_after_seconds: Option<u64>,
    pub reset_unix: Option<u64>,
}

pub type ProgressJson = serde_json::Value;

pub struct Github {
    client: Client,
    base: Url,
    authorization: HeaderValue,
    scope: Scope,
    pub(crate) actor_login: Option<String>,
    pages: BTreeMap<u64, CachedPage>,
    limits: RequestLimits,
    deadline: Instant,
    attempted: Cell<usize>,
    stopped: Cell<Option<Failure>>,
    rate_hint: Cell<Option<RateLimitHint>>,
    conditional_reused: usize,
}

#[derive(Clone)]
struct CachedPage {
    etag: HeaderValue,
    page: Page,
}

#[derive(Deserialize, serde::Serialize)]
struct CacheWire {
    version: u32,
    scope: Scope,
    origin: String,
    api: String,
    pages: Vec<CachePageWire>,
}

#[derive(Deserialize, serde::Serialize)]
struct CachePageWire {
    number: u64,
    etag: String,
    repositories: Vec<Repository>,
    continuation: Continuation,
}

impl Github {
    /// Session-only credential, supplied explicitly by the caller.
    pub fn connect(token: &str) -> Result<Self, Failure> {
        Self::connect_with_limits(token, RequestLimits::default())
    }

    /// Explicitly selected slot, no fallback to another account or plaintext.
    pub fn connect_from(
        source: &impl CredentialSource,
        slot: &CredentialSlot,
    ) -> Result<Self, Failure> {
        let token = source.load(slot).map_err(|_| Failure::Unauthorized)?;
        let mut session = Self::connect(token.expose())?;
        session.bind_slot(slot)?;
        Ok(session)
    }

    fn bind_slot(&mut self, slot: &CredentialSlot) -> Result<(), Failure> {
        if &self.scope.actor != slot.actor() {
            return Err(Failure::Forbidden);
        }
        self.scope.selection = slot.selection();
        Ok(())
    }

    pub fn connect_token(token: &SessionToken) -> Result<Self, Failure> {
        Self::connect(token.expose())
    }

    pub fn connect_with_limits(token: &str, limits: RequestLimits) -> Result<Self, Failure> {
        Self::connect_at_with_limits(
            token,
            Url::parse("https://api.github.com/").map_err(|_| Failure::Malformed)?,
            limits,
        )
    }

    #[cfg(test)]
    fn connect_at(token: &str, base: Url) -> Result<Self, Failure> {
        Self::connect_at_with_limits(token, base, RequestLimits::default())
    }

    fn connect_at_with_limits(
        token: &str,
        base: Url,
        limits: RequestLimits,
    ) -> Result<Self, Failure> {
        if !(1..=2048).contains(&limits.max_requests)
            || limits.max_duration.is_zero()
            || limits.max_duration > Duration::from_secs(900)
        {
            return Err(Failure::InvalidBudget);
        }
        let deadline = Instant::now() + limits.max_duration;
        if token.is_empty() || token.len() > 4096 || !token.bytes().all(|b| b.is_ascii_graphic()) {
            return Err(Failure::Unauthorized);
        }
        let temporary = zeroize::Zeroizing::new(format!("Bearer {token}"));
        let mut authorization =
            HeaderValue::from_str(&temporary).map_err(|_| Failure::Unauthorized)?;
        drop(temporary);
        authorization.set_sensitive(true);
        let client = Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .retry(reqwest::retry::never())
            .no_proxy()
            .referer(false)
            .timeout(Duration::from_secs(15))
            .connect_timeout(Duration::from_secs(5))
            .build()
            .map_err(|_| Failure::Unavailable)?;
        let mut result = Self {
            client,
            base,
            authorization,
            scope: Scope {
                actor: RepoId::new(HOST, 1).ok_or(Failure::Malformed)?,
                selection: 1,
            },
            actor_login: None,
            pages: BTreeMap::new(),
            limits,
            deadline,
            attempted: Cell::new(0),
            stopped: Cell::new(None),
            rate_hint: Cell::new(None),
            conditional_reused: 0,
        };
        let (actor, _): (Actor, _) = result.get(result.endpoint("user")?)?;
        result.scope.actor = RepoId::new(HOST, actor.id).ok_or(Failure::Malformed)?;
        result.actor_login = actor.login;
        Ok(result)
    }

    pub fn request_progress(&self) -> RequestProgress {
        let stopped = self.stopped.get().or_else(|| {
            if self.attempted.get() >= self.limits.max_requests {
                Some(Failure::RequestBudget)
            } else if Instant::now() >= self.deadline {
                Some(Failure::Deadline)
            } else {
                None
            }
        });
        RequestProgress {
            attempted: self.attempted.get(),
            max_requests: self.limits.max_requests,
            stopped,
        }
    }

    pub fn request_progress_json(&self) -> ProgressJson {
        let mut output = serde_json::json!(self.request_progress());
        output["rate_limit_hint"] = serde_json::json!(self.rate_hint.get());
        output
    }

    /// Opt-in, credential-bound conditional cache. Every reused page still
    /// requires a fresh provider 304. No local cache establishes completeness.
    pub fn cached_inventory_report(
        &mut self,
        path: &std::path::Path,
    ) -> Result<serde_json::Value, Failure> {
        use rusqlite::{params, OptionalExtension, TransactionBehavior};
        if !path.is_absolute() {
            return Err(Failure::InvalidPath);
        }
        let mut db = crate::db_guard::open(path, true, true).map_err(|_| Failure::Unavailable)?;
        db.busy_timeout(Duration::from_secs(3))
            .map_err(|_| Failure::Unavailable)?;
        const SCHEMA: &str = "CREATE TABLE cache (host TEXT NOT NULL, actor TEXT NOT NULL, selection TEXT NOT NULL, payload BLOB NOT NULL, tag BLOB NOT NULL, PRIMARY KEY(host,actor,selection)); PRAGMA application_id=1381253955; PRAGMA user_version=1;";
        const MAX: usize = 16 * 1024 * 1024;
        let canonical = rusqlite::Connection::open_in_memory().map_err(|_| Failure::Unavailable)?;
        canonical
            .execute_batch(SCHEMA)
            .map_err(|_| Failure::Unavailable)?;
        let tx = db
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|_| Failure::Unavailable)?;
        let version: i64 = tx
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .map_err(|_| Failure::Malformed)?;
        let app: i64 = tx
            .query_row("PRAGMA application_id", [], |r| r.get(0))
            .map_err(|_| Failure::Malformed)?;
        if version == 0
            && app == 0
            && crate::db_guard::schema_objects(&tx)
                .map_err(|_| Failure::Malformed)?
                .is_empty()
        {
            tx.execute_batch(SCHEMA).map_err(|_| Failure::Unavailable)?;
        }
        let version: i64 = tx
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .map_err(|_| Failure::Malformed)?;
        let app: i64 = tx
            .query_row("PRAGMA application_id", [], |r| r.get(0))
            .map_err(|_| Failure::Malformed)?;
        if version != 1
            || app != 1381253955
            || crate::db_guard::schema_objects(&tx).map_err(|_| Failure::Malformed)?
                != crate::db_guard::schema_objects(&canonical).map_err(|_| Failure::Malformed)?
        {
            return Err(Failure::Malformed);
        }
        let scope = self.scope();
        let actor = scope.actor.provider_id().to_string();
        let selection = scope.selection.to_string();
        let identity = params![scope.actor.host(), actor, selection];
        let prior: Option<(Vec<u8>, Vec<u8>)> = tx.query_row(
            "SELECT payload,tag FROM cache WHERE host=?1 AND actor=?2 AND selection=?3 AND length(payload)<=16777216 AND length(tag)=32",
            identity, |r| Ok((r.get(0)?,r.get(1)?)),
        ).optional().map_err(|_| Failure::Malformed)?;
        tx.commit().map_err(|_| Failure::Unavailable)?;
        let key = ring::hmac::Key::new(ring::hmac::HMAC_SHA256, self.authorization.as_bytes());
        self.pages.clear();
        self.conditional_reused = 0;
        if let Some((payload, tag)) = prior {
            if ring::hmac::verify(&key, &payload, &tag).is_ok() {
                if let Ok(wire) = serde_json::from_slice::<CacheWire>(&payload) {
                    if wire.scope == scope
                        && wire.origin == self.base.as_str()
                        && wire.api == API_VERSION
                        && wire.version == 1
                        && wire.pages.len() <= 128
                    {
                        let mut restored = BTreeMap::new();
                        for row in wire.pages {
                            let Ok(etag) = HeaderValue::from_str(&row.etag) else {
                                restored.clear();
                                break;
                            };
                            if !(1..=100).contains(&row.number)
                                || !valid_etag(&etag)
                                || row.repositories.len() > PAGE_SIZE
                                || !row.repositories.iter().all(|r| {
                                    r.id.host() == HOST && crate::inventory::valid_path(&r.path)
                                })
                                || row
                                    .repositories
                                    .iter()
                                    .map(|r| &r.id)
                                    .collect::<BTreeSet<_>>()
                                    .len()
                                    != row.repositories.len()
                                || !matches!(
                                    &row.continuation,
                                    Continuation::End | Continuation::Next(_)
                                )
                                || matches!(&row.continuation, Continuation::Next(next) if next != &(row.number + 1).to_string())
                                || restored.contains_key(&row.number)
                            {
                                restored.clear();
                                break;
                            }
                            restored.insert(
                                row.number,
                                CachedPage {
                                    etag,
                                    page: Page {
                                        repositories: row.repositories,
                                        continuation: row.continuation,
                                    },
                                },
                            );
                        }
                        self.pages = restored;
                    }
                }
            }
        }
        let loaded = self.pages.len();
        let inventory = crate::inventory::scan(self, scope.clone(), 100);
        let mut report = inventory.json();
        let mut recorded = false;
        if inventory.complete() {
            let wire = CacheWire {
                version: 1,
                scope: scope.clone(),
                origin: self.base.as_str().to_owned(),
                api: API_VERSION.to_owned(),
                pages: self
                    .pages
                    .iter()
                    .filter(|(number, _)| **number <= inventory.pages as u64)
                    .map(|(number, page)| CachePageWire {
                        number: *number,
                        etag: page.etag.to_str().expect("validated tag").to_owned(),
                        repositories: page.page.repositories.clone(),
                        continuation: page.page.continuation.clone(),
                    })
                    .collect(),
            };
            let payload = serde_json::to_vec(&wire).map_err(|_| Failure::Malformed)?;
            if payload.len() <= MAX {
                let tag = ring::hmac::sign(&key, &payload);
                db.execute("INSERT INTO cache VALUES (?1,?2,?3,?4,?5) ON CONFLICT(host,actor,selection) DO UPDATE SET payload=excluded.payload,tag=excluded.tag",
                    params![scope.actor.host(),actor,selection,payload,tag.as_ref()]).map_err(|_| Failure::Unavailable)?;
                recorded = true;
            }
        }
        report["request_progress"] = self.request_progress_json();
        report["conditional_cache"] = serde_json::json!({
            "loaded_pages":loaded,"provider_304_pages":self.conditional_reused,"recorded":recorded,
            "request_count_reduction_proven":false,"credential_bound":true,"encrypted_at_rest":false,
            "atomic_snapshot":false,"retention_authorized":false
        });
        Ok(report)
    }

    /// Bounded read-only observation of separate inbox and done filters.
    /// Sequential pages are not atomic; absence never proves completion.
    pub fn notification_report(&self) -> serde_json::Value {
        let mut rows = BTreeMap::<u64, serde_json::Value>::new();
        let mut observations = Vec::new();
        for (done, state) in [(false, "inbox"), (true, "done")] {
            let mut seen = BTreeMap::new();
            let mut pages = 0;
            let mut failure = None;
            for number in 1..=10 {
                let result = (|| -> Result<_, Failure> {
                    let url = self.notification_url(done, number)?;
                    let (data, headers): (Vec<serde_json::Value>, _) = self.get(url)?;
                    if data.len() > 100 {
                        return Err(Failure::Malformed);
                    }
                    let mut page = BTreeMap::new();
                    for row in data {
                        let id = row["id"].as_str().ok_or(Failure::Malformed)?;
                        let number = id.parse::<u64>().map_err(|_| Failure::Malformed)?;
                        if number == 0 || number.to_string() != id {
                            return Err(Failure::Malformed);
                        }
                        let unread = row["unread"].as_bool().ok_or(Failure::Malformed)?;
                        if seen.contains_key(&number) || page.insert(number, unread).is_some() {
                            return Err(Failure::DuplicateIdentity);
                        }
                    }
                    Ok((page, headers))
                })();
                let (page, headers) = match result {
                    Ok(value) => value,
                    Err(error) => {
                        failure = Some(error);
                        break;
                    }
                };
                let count = page.len();
                seen.extend(page);
                pages += 1;
                match self.notification_next(done, number, count, &headers) {
                    Ok(false) => break,
                    Ok(true) if number < 10 => {}
                    Ok(true) => {
                        failure = Some(Failure::PageBudget);
                        break;
                    }
                    Err(error) => {
                        failure = Some(error);
                        break;
                    }
                }
            }
            observations.push(serde_json::json!({
                "filter":state,"observed_count":seen.len(),"pages":pages,"failure":failure,
                "window_exhausted":failure.is_none()
            }));
            for (id, unread) in seen {
                if let Some(previous) = rows.get_mut(&id) {
                    previous["remote_state"] = "unknown_conflict".into();
                    previous["unread"] = serde_json::Value::Null;
                } else {
                    rows.insert(
                        id,
                        serde_json::json!({
                            "thread_id":id.to_string(),"remote_state":state,
                            "unread":unread,"local_dismissed":null
                        }),
                    );
                }
            }
        }
        serde_json::json!({
            "schema_version":1,"scope":self.scope(),"completeness":"partial",
            "coverage":"bounded_pages_per_filter","atomic_snapshot":false,
            "absence_proven":false,"local_dismissal_tracked":false,
            "remote_mutation":false,"observations":observations,
            "rows":rows.into_values().collect::<Vec<_>>()
        })
    }

    fn notification_url(&self, done: bool, page: usize) -> Result<Url, Failure> {
        let mut url = self.endpoint("notifications")?;
        url.query_pairs_mut()
            .append_pair("all", "true")
            .append_pair("is_done", if done { "true" } else { "false" })
            .append_pair("per_page", "100")
            .append_pair("page", &page.to_string());
        Ok(url)
    }

    // Validate continuation identity, then construct the next URL locally.
    fn notification_next(
        &self,
        done: bool,
        page: usize,
        count: usize,
        headers: &HeaderMap,
    ) -> Result<bool, Failure> {
        let expected = self.notification_url(done, page + 1)?;
        let expected_pairs: BTreeMap<_, _> = expected.query_pairs().collect();
        let mut next = false;
        for value in headers.get_all(LINK) {
            let raw = value.to_str().map_err(|_| Failure::Malformed)?;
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
                self.validate_origin(&url)?;
                let pairs: BTreeMap<_, _> = url.query_pairs().collect();
                if next
                    || url.path() != expected.path()
                    || url.query_pairs().count() != expected_pairs.len()
                    || pairs != expected_pairs
                {
                    return Err(Failure::MissingCursor);
                }
                next = true;
            }
        }
        if next && count == 0 {
            return Err(Failure::MissingCursor);
        }
        Ok(next || count == 100)
    }

    /// Bounded provider search suggestions, never proof of author absence.
    pub fn author_suggestions(
        &self,
        prefix: &str,
        page_budget: usize,
    ) -> Result<serde_json::Value, Failure> {
        if !valid_author_prefix(prefix) || !(1..=10).contains(&page_budget) {
            return Err(Failure::InvalidPath);
        }
        let query = format!("{prefix} in:login type:user");
        let normalized = prefix.to_ascii_lowercase();
        let mut ids = std::collections::BTreeSet::new();
        let mut names = std::collections::BTreeSet::new();
        let mut rows = Vec::new();
        let mut pages = 0;
        let mut total = None;
        let mut failure = None;
        for page in 1..=page_budget {
            let result = (|| -> Result<serde_json::Value, Failure> {
                let mut url = self.endpoint("search/users")?;
                url.query_pairs_mut()
                    .append_pair("q", &query)
                    .append_pair("per_page", "100")
                    .append_pair("page", &page.to_string());
                self.get(url).map(|(body, _)| body)
            })();
            let data = match result {
                Ok(data) => data,
                Err(error) => {
                    failure = Some(error);
                    break;
                }
            };
            let Some(count) = data["total_count"].as_u64() else {
                failure = Some(Failure::Malformed);
                break;
            };
            let Some(incomplete) = data["incomplete_results"].as_bool() else {
                failure = Some(Failure::Malformed);
                break;
            };
            let Some(items) = data["items"].as_array().filter(|items| items.len() <= 100) else {
                failure = Some(Failure::Malformed);
                break;
            };
            if total.is_some_and(|previous| previous != count) {
                failure = Some(Failure::EvidenceChanged);
                break;
            }
            total = Some(count);
            let mut batch = Vec::new();
            let mut page_ids = std::collections::BTreeSet::new();
            let mut page_names = std::collections::BTreeSet::new();
            let mut invalid = None;
            for item in items {
                if item["type"] != "User" {
                    invalid = Some(Failure::Malformed);
                    break;
                }
                let Some(id) = item["id"].as_u64().filter(|id| *id > 0) else {
                    invalid = Some(Failure::Malformed);
                    break;
                };
                let Some(login) = item["login"]
                    .as_str()
                    .filter(|login| valid_author_prefix(login) && !login.ends_with('-'))
                else {
                    invalid = Some(Failure::Malformed);
                    break;
                };
                let lower = login.to_ascii_lowercase();
                if ids.contains(&id)
                    || names.contains(&lower)
                    || !page_ids.insert(id)
                    || !page_names.insert(lower.clone())
                {
                    invalid = Some(Failure::DuplicateIdentity);
                    break;
                }
                if lower.starts_with(&normalized) {
                    batch.push(serde_json::json!({"id":id,"login":login}));
                }
            }
            if let Some(error) = invalid {
                failure = Some(error);
                break;
            }
            if ids.len() + page_ids.len() > 1000 || (ids.len() + page_ids.len()) as u64 > count {
                failure = Some(Failure::EvidenceChanged);
                break;
            }
            ids.extend(page_ids);
            names.extend(page_names);
            rows.extend(batch);
            pages += 1;
            if incomplete || count > 1000 {
                failure.get_or_insert(Failure::SearchIncomplete);
            }
            if items.len() < 100 || ids.len() as u64 == count {
                if ids.len() as u64 != count {
                    failure.get_or_insert(Failure::SearchIncomplete);
                }
                break;
            }
            if page == page_budget {
                failure.get_or_insert(Failure::PageBudget);
            }
        }
        Ok(serde_json::json!({
            "schema_version":1,"scope":self.scope(),
            "completeness":if failure.is_none() { "complete_search_window" } else { "partial" },
            "reported_total":total,"pages":pages,"observed_count":ids.len(),
            "failure":failure,"suggestions":rows,"absence_proven":false,
            "atomic_snapshot":false,"remote_mutation":false
        }))
    }

    pub fn scope(&self) -> Scope {
        self.scope.clone()
    }

    pub(crate) fn endpoint(&self, path: &str) -> Result<Url, Failure> {
        let url = self.base.join(path).map_err(|_| Failure::Malformed)?;
        self.validate_origin(&url)?;
        Ok(url)
    }

    fn validate_origin(&self, url: &Url) -> Result<(), Failure> {
        if url.origin() != self.base.origin()
            || !url.username().is_empty()
            || url.password().is_some()
            || url.fragment().is_some()
        {
            return Err(Failure::WrongHost);
        }
        Ok(())
    }

    fn page_url(&self, page: u64) -> Result<Url, Failure> {
        let mut url = self.endpoint("user/repos")?;
        url.query_pairs_mut()
            .append_pair("affiliation", "owner")
            .append_pair("per_page", "100")
            .append_pair("sort", "full_name")
            .append_pair("direction", "asc")
            .append_pair("page", &page.to_string());
        Ok(url)
    }

    pub(crate) fn get<T: DeserializeOwned>(&self, url: Url) -> Result<(T, HeaderMap), Failure> {
        let response = self.request(url, None)?;
        self.decode(response)
    }

    fn request(
        &self,
        url: Url,
        etag: Option<&HeaderValue>,
    ) -> Result<reqwest::blocking::Response, Failure> {
        self.request_with_query(url, etag, None)
    }

    fn request_with_query(
        &self,
        url: Url,
        etag: Option<&HeaderValue>,
        query: Option<&serde_json::Value>,
    ) -> Result<reqwest::blocking::Response, Failure> {
        self.request_with_accept(url, etag, query, "application/vnd.github+json")
    }

    fn request_with_accept(
        &self,
        url: Url,
        etag: Option<&HeaderValue>,
        query: Option<&serde_json::Value>,
        accept: &'static str,
    ) -> Result<reqwest::blocking::Response, Failure> {
        self.validate_origin(&url)?;
        if query.is_some_and(|body| !read_query_allowed(body))
            || (query.is_some() && url != self.endpoint("graphql")?)
        {
            return Err(Failure::Forbidden);
        }
        if let Some(reason) = self.request_progress().stopped {
            self.stopped.set(Some(reason));
            return Err(reason);
        }
        let remaining = self.deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            self.stopped.set(Some(Failure::Deadline));
            return Err(Failure::Deadline);
        }
        self.attempted.set(self.attempted.get() + 1);
        let builder = match query {
            Some(body) => self.client.post(url).json(body),
            None => self.client.get(url),
        };
        let mut request = builder
            .timeout(remaining.min(Duration::from_secs(15)))
            .header(AUTHORIZATION, self.authorization.clone())
            .header("Accept", accept)
            .header("X-GitHub-Api-Version", API_VERSION)
            .header("User-Agent", "RepoTidy/0.1");
        if let Some(etag) = etag {
            request = request.header(IF_NONE_MATCH, etag.clone());
        }
        let response = request.send().map_err(|_| {
            if Instant::now() >= self.deadline {
                self.stopped.set(Some(Failure::Deadline));
                Failure::Deadline
            } else {
                Failure::Unavailable
            }
        })?;
        // A successful response can consume the final available quota.
        // Keep that response as evidence but block every subsequent request.
        let status = response.status().as_u16();
        if status == 429
            || response
                .headers()
                .get("x-ratelimit-remaining")
                .is_some_and(|v| v == "0")
            || (status == 403 && response.headers().contains_key("retry-after"))
        {
            self.stopped.set(Some(Failure::RateLimited));
            self.rate_hint.set(Some(RateLimitHint {
                retry_after_seconds: numeric_header(response.headers(), "retry-after"),
                reset_unix: numeric_header(response.headers(), "x-ratelimit-reset"),
            }));
        }
        Ok(response)
    }

    /// Fixed release-asset endpoint; at most one allowlisted CDN redirect,
    /// without any session credential, cookies, referer or implicit proxy.
    pub(crate) fn download_release_asset(
        &self,
        path: &str,
        asset_id: u64,
        size: u64,
        writer: &mut impl std::io::Write,
    ) -> Result<(), Failure> {
        if !crate::inventory::valid_path(path)
            || asset_id == 0
            || size > crate::backup_stream::MAX_ARTIFACT
        {
            return Err(Failure::InvalidPath);
        }
        let url = self.endpoint(&format!("repos/{path}/releases/assets/{asset_id}"))?;
        let mut response = self.request_with_accept(url, None, None, "application/octet-stream")?;
        if response.status().as_u16() == 302 {
            let locations = response.headers().get_all(reqwest::header::LOCATION);
            let mut locations = locations.iter();
            let location = locations
                .next()
                .and_then(|value| value.to_str().ok())
                .ok_or(Failure::Malformed)?;
            if locations.next().is_some() {
                return Err(Failure::Malformed);
            }
            let target = release_redirect(location)?;
            if let Some(reason) = self.request_progress().stopped {
                return Err(reason);
            }
            let remaining = self.deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                return Err(Failure::Deadline);
            }
            self.attempted.set(self.attempted.get() + 1);
            response = self
                .client
                .get(target)
                .timeout(remaining.min(Duration::from_secs(15)))
                .header("Accept", "application/octet-stream")
                .header("User-Agent", "RepoTidy/0.1")
                .send()
                .map_err(|_| Failure::Unavailable)?;
        }
        match response.status().as_u16() {
            200 => {}
            401 => return Err(Failure::Unauthorized),
            403 => return Err(Failure::Forbidden),
            404 => return Err(Failure::NotFound),
            429 => return Err(Failure::RateLimited),
            300..=399 => return Err(Failure::WrongHost),
            _ => return Err(Failure::Unavailable),
        }
        if response
            .content_length()
            .is_some_and(|length| length != size)
        {
            return Err(Failure::EvidenceChanged);
        }
        copy_exact_asset(response, writer, size)?;
        if Instant::now() >= self.deadline {
            return Err(Failure::Deadline);
        }
        Ok(())
    }

    /// Only this compile-time read query can use GraphQL. No caller query text.
    // The Git transport is separately scoped to GitHub HTTPS only. Read
    // repository identity immediately before and after mirror acquisition.
    pub(crate) fn git_identity(
        &self,
        repo: &RepoId,
        path: &str,
    ) -> Result<(String, bool), Failure> {
        #[derive(Deserialize)]
        struct Identity {
            id: u64,
            full_name: String,
            has_wiki: bool,
        }
        if repo.host() != "github.com" || !crate::inventory::valid_path(path) {
            return Err(Failure::InvalidPath);
        }
        let (identity, _): (Identity, _) = self.get(self.endpoint(&format!("repos/{path}"))?)?;
        if identity.id != repo.provider_id() || !identity.full_name.eq_ignore_ascii_case(path) {
            return Err(Failure::EvidenceChanged);
        }
        Ok((identity.full_name, identity.has_wiki))
    }

    pub(crate) fn git_authorization(&self) -> Result<zeroize::Zeroizing<String>, Failure> {
        let token = self
            .authorization
            .to_str()
            .map_err(|_| Failure::Unauthorized)?
            .strip_prefix("Bearer ")
            .ok_or(Failure::Unauthorized)?;
        let bytes = zeroize::Zeroizing::new(format!("x-access-token:{token}"));
        Ok(git_basic_header(bytes.as_bytes()))
    }

    pub(crate) fn review_thread_page(
        &self,
        path: &str,
        number: u64,
        cursor: Option<&str>,
    ) -> Result<serde_json::Value, Failure> {
        if !crate::inventory::valid_path(path)
            || number == 0
            || number > i32::MAX as u64
            || cursor.is_some_and(|c| c.is_empty() || c.len() > 2048)
        {
            return Err(Failure::InvalidPath);
        }
        let (owner, name) = path.split_once('/').ok_or(Failure::InvalidPath)?;
        let body = serde_json::json!({
            "query":REVIEW_THREADS_QUERY,
            "variables":{"owner":owner,"name":name,"number":number,"cursor":cursor}
        });
        let response = self.request_with_query(self.endpoint("graphql")?, None, Some(&body))?;
        let (data, _) = self.decode(response)?;
        Ok(data)
    }

    pub(crate) fn review_thread_comments_page(
        &self,
        id: &str,
        cursor: Option<&str>,
    ) -> Result<serde_json::Value, Failure> {
        if id.is_empty()
            || id.len() > 512
            || id.chars().any(char::is_control)
            || cursor.is_some_and(|c| c.is_empty() || c.len() > 2048)
        {
            return Err(Failure::InvalidPath);
        }
        let body = serde_json::json!({
            "query":REVIEW_THREAD_COMMENTS_QUERY,
            "variables":{"id":id,"cursor":cursor}
        });
        let response = self.request_with_query(self.endpoint("graphql")?, None, Some(&body))?;
        let (data, _) = self.decode(response)?;
        Ok(data)
    }

    /// Explicit owner-only GraphQL traversal; organization scopes are separate
    /// observations and never inserted into a personal snapshot.
    pub fn graphql_inventory_report(
        &self,
        organization: Option<(&str, u64)>,
        page_budget: usize,
    ) -> serde_json::Value {
        let scope = self.scope();
        let mut pages = GraphqlInventory {
            provider: self,
            organization,
            total: None,
            observed: 0,
        };
        let result = crate::inventory::scan(&mut pages, scope, page_budget.min(100));
        let mut report = result.json();
        report["transport"] = serde_json::json!("graphql_static_query");
        report["coverage"] = serde_json::json!(if organization.is_some() {
            "explicit selected organization, credential-visible owned repositories only"
        } else {
            "credential-visible personal owned repositories only"
        });
        report["organization"] = organization.map_or(
            serde_json::Value::Null,
            |(login, id)| serde_json::json!({"login":login,"provider_id":id}),
        );
        report["provider_total"] = serde_json::json!(pages.total);
        report["request_progress"] = self.request_progress_json();
        report["atomic_snapshot"] = serde_json::json!(false);
        report["all_authorized_scopes_accounted"] = serde_json::json!(false);
        report["retention_authorized"] = serde_json::json!(false);
        report
    }

    /// Independently paginate the credential-visible organization connection,
    /// then each selected owner's repository connection using one request budget.
    pub fn graphql_organizations_report(&self) -> serde_json::Value {
        let mut organizations = Vec::new();
        let mut ids = BTreeSet::new();
        let mut names = BTreeSet::new();
        let mut cursors = BTreeSet::new();
        let mut cursor: Option<String> = None;
        let mut total = None;
        let mut failure = Some(Failure::PageBudget);
        for _ in 0..2 {
            let page = self.organization_page(cursor.as_deref());
            let (count, rows, next) = match page {
                Ok(page) => page,
                Err(error) => {
                    failure = Some(error);
                    break;
                }
            };
            if total.is_some_and(|previous| previous != count) {
                failure = Some(Failure::EvidenceChanged);
                break;
            }
            total = Some(count);
            let mut valid = true;
            for (id, login) in rows {
                if !ids.insert(id) || !names.insert(login.to_ascii_lowercase()) {
                    failure = Some(Failure::DuplicateIdentity);
                    valid = false;
                    break;
                }
                organizations.push((id, login));
            }
            if !valid {
                break;
            }
            if organizations.len() > count || (next.is_none() && organizations.len() != count) {
                failure = Some(Failure::EvidenceChanged);
                break;
            }
            match next {
                None => {
                    failure = None;
                    break;
                }
                Some(next) if organizations.len() < count && cursors.insert(next.clone()) => {
                    cursor = Some(next);
                }
                Some(_) => {
                    failure = Some(Failure::RepeatedCursor);
                    break;
                }
            }
        }
        let mut results = Vec::new();
        for (id, login) in &organizations {
            results.push(self.graphql_inventory_report(Some((login, *id)), 10));
        }
        let complete = failure.is_none()
            && results
                .iter()
                .all(|report| report["completeness"] == "complete");
        serde_json::json!({
            "schema_version":1,"scope":self.scope(),
            "coverage":"bounded credential-visible organization memberships and owned repositories",
            "completeness":if complete {"complete"} else {"partial"},
            "organization_discovery_failure":failure,"provider_organization_total":total,
            "observed_organizations":organizations.len(),"organizations":results,
            "request_progress":self.request_progress_json(),"atomic_snapshot":false,
            "all_authorized_scopes_accounted":false,"retention_authorized":false,"remote_mutation":false
        })
    }

    fn organization_page(&self, cursor: Option<&str>) -> Result<OrganizationPage, Failure> {
        let body =
            serde_json::json!({"query":ORGANIZATION_MEMBERSHIPS,"variables":{"cursor":cursor}});
        let response = self.request_with_query(self.endpoint("graphql")?, None, Some(&body))?;
        let (data, _): (serde_json::Value, _) = self.decode(response)?;
        if data
            .get("errors")
            .is_some_and(|errors| !errors.as_array().is_some_and(Vec::is_empty))
        {
            return Err(Failure::SearchIncomplete);
        }
        let viewer = &data["data"]["viewer"];
        if positive_id(&viewer["databaseId"]) != Some(self.scope.actor.provider_id())
            || !viewer["login"]
                .as_str()
                .zip(self.actor_login.as_deref())
                .is_some_and(|(actual, expected)| actual.eq_ignore_ascii_case(expected))
        {
            return Err(Failure::EvidenceChanged);
        }
        let connection = &viewer["organizations"];
        let total = connection["totalCount"]
            .as_u64()
            .and_then(|n| usize::try_from(n).ok())
            .filter(|n| *n <= 100_000)
            .ok_or(Failure::Malformed)?;
        let nodes = connection["nodes"].as_array().ok_or(Failure::Malformed)?;
        if nodes.len() > 10 {
            return Err(Failure::Malformed);
        }
        let mut rows = Vec::new();
        for node in nodes {
            let id = positive_id(&node["databaseId"]).ok_or(Failure::Malformed)?;
            let login = node["login"]
                .as_str()
                .filter(|login| crate::inventory::valid_path(&format!("{login}/repo")))
                .ok_or(Failure::InvalidPath)?;
            rows.push((id, login.to_owned()));
        }
        let next = match connection["pageInfo"]["hasNextPage"].as_bool() {
            Some(false) => None,
            Some(true) if !rows.is_empty() => Some(
                connection["pageInfo"]["endCursor"]
                    .as_str()
                    .filter(|s| {
                        !s.is_empty() && s.len() <= 2048 && !s.chars().any(char::is_control)
                    })
                    .ok_or(Failure::MissingCursor)?
                    .to_owned(),
            ),
            _ => return Err(Failure::MissingCursor),
        };
        Ok((total, rows, next))
    }

    fn decode<T: DeserializeOwned>(
        &self,
        response: reqwest::blocking::Response,
    ) -> Result<(T, HeaderMap), Failure> {
        let status = response.status().as_u16();
        let headers = response.headers().clone();
        match status {
            200 => {}
            401 => return Err(Failure::Unauthorized),
            403 if headers
                .get("x-ratelimit-remaining")
                .is_some_and(|v| v == "0")
                || headers.contains_key("retry-after") =>
            {
                return Err(Failure::RateLimited)
            }
            403 => return Err(Failure::Forbidden),
            404 => return Err(Failure::NotFound),
            429 => return Err(Failure::RateLimited),
            304 => return Err(Failure::CacheMiss),
            300..=399 => return Err(Failure::WrongHost),
            500..=599 => return Err(Failure::Unavailable),
            _ => return Err(Failure::Malformed),
        }
        if response.content_length().is_some_and(|size| size > LIMIT) {
            return Err(Failure::Oversized);
        }
        let mut body = Vec::new();
        response
            .take(LIMIT + 1)
            .read_to_end(&mut body)
            .map_err(|_| Failure::Unavailable)?;
        if body.len() as u64 > LIMIT {
            return Err(Failure::Oversized);
        }
        if Instant::now() >= self.deadline {
            self.stopped.set(Some(Failure::Deadline));
            return Err(Failure::Deadline);
        }
        let data = serde_json::from_slice(&body).map_err(|_| Failure::Malformed)?;
        Ok((data, headers))
    }

    fn continuation(
        &self,
        headers: &HeaderMap,
        current: u64,
        count: usize,
    ) -> Result<Continuation, Failure> {
        let mut next = None;
        let expected = current.checked_add(1).ok_or(Failure::PageBudget)?;
        for value in headers.get_all(LINK) {
            let raw = value.to_str().map_err(|_| Failure::Malformed)?;
            for item in raw.split(',') {
                let (target, params) = item.trim().split_once('>').ok_or(Failure::Malformed)?;
                let target = target.strip_prefix('<').ok_or(Failure::Malformed)?;
                let mut rel = None;
                for param in params.split(';').map(str::trim).filter(|s| !s.is_empty()) {
                    let (key, value) = param.split_once('=').ok_or(Failure::Malformed)?;
                    if key == "rel" && rel.replace(value.trim_matches('"')).is_some() {
                        return Err(Failure::Malformed);
                    }
                }
                let rel = rel.ok_or(Failure::Malformed)?;
                if !rel.split_ascii_whitespace().any(|part| part == "next") {
                    continue;
                }
                let url = Url::parse(target).map_err(|_| Failure::Malformed)?;
                let canonical = self.page_url(expected)?;
                if url.origin() != canonical.origin()
                    || url.path() != canonical.path()
                    || !url.username().is_empty()
                    || url.password().is_some()
                    || url.fragment().is_some()
                {
                    return Err(Failure::WrongHost);
                }
                let actual: BTreeMap<_, _> = url.query_pairs().collect();
                let wanted: BTreeMap<_, _> = canonical.query_pairs().collect();
                if actual != wanted || url.query_pairs().count() != wanted.len() || next.is_some() {
                    return Err(Failure::MissingCursor);
                }
                next = Some(expected.to_string());
            }
        }
        if let Some(next) = next {
            Ok(Continuation::Next(next))
        } else if count == PAGE_SIZE {
            // A full page without Link is ambiguous. Probe the next fixed page;
            // duplicates or budget exhaustion remain partial.
            Ok(Continuation::Next(expected.to_string()))
        } else {
            Ok(Continuation::End)
        }
    }
}

// RFC 4648 standard base64. The only output is a zeroizing header buffer.
fn git_basic_header(bytes: &[u8]) -> zeroize::Zeroizing<String> {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut result = zeroize::Zeroizing::new(String::from("Authorization: Basic "));
    for chunk in bytes.chunks(3) {
        let a = chunk[0];
        let b = chunk.get(1).copied().unwrap_or(0);
        let c = chunk.get(2).copied().unwrap_or(0);
        result.push(ALPHABET[usize::from(a >> 2)] as char);
        result.push(ALPHABET[usize::from(((a & 3) << 4) | (b >> 4))] as char);
        result.push(if chunk.len() > 1 {
            ALPHABET[usize::from(((b & 15) << 2) | (c >> 6))] as char
        } else {
            '='
        });
        result.push(if chunk.len() > 2 {
            ALPHABET[usize::from(c & 63)] as char
        } else {
            '='
        });
    }
    result
}

impl ReadPages for Github {
    fn page(&mut self, scope: &Scope, cursor: Option<&str>) -> Result<Page, Failure> {
        if scope != &self.scope {
            return Err(Failure::Forbidden);
        }
        let page = match cursor {
            None => 1,
            Some(value) => value.parse::<u64>().map_err(|_| Failure::MissingCursor)?,
        };
        if page == 0 {
            return Err(Failure::MissingCursor);
        }
        let previous = self.pages.get(&page).cloned();
        let response = match self.request(self.page_url(page)?, previous.as_ref().map(|p| &p.etag))
        {
            Ok(response) => response,
            Err(error) => {
                self.pages.clear();
                return Err(error);
            }
        };
        if response.status().as_u16() == 304 {
            if response.headers().contains_key(LINK) {
                self.pages.clear();
                return Err(Failure::Malformed);
            }
            let cached = previous.ok_or(Failure::CacheMiss)?;
            if response
                .headers()
                .get(ETAG)
                .is_some_and(|tag| tag != cached.etag)
            {
                self.pages.clear();
                return Err(Failure::EvidenceChanged);
            }
            self.conditional_reused += 1;
            return Ok(cached.page);
        }
        // Do not retain a stale cached page after any non-304 response.
        self.pages.remove(&page);
        let (rows, headers): (Vec<WireRepo>, _) = match self.decode(response) {
            Ok(value) => value,
            Err(error) => {
                self.pages.clear();
                return Err(error);
            }
        };
        if rows.len() > PAGE_SIZE {
            return Err(Failure::Malformed);
        }
        let continuation = self
            .continuation(&headers, page, rows.len())
            .unwrap_or_else(Continuation::Invalid);
        let repositories = rows
            .into_iter()
            .map(|row| {
                Ok(Repository {
                    id: RepoId::new(HOST, row.id).ok_or(Failure::Malformed)?,
                    path: row.full_name,
                    fork: row.fork,
                    archived: row.archived,
                })
            })
            .collect::<Result<Vec<_>, Failure>>()?;
        let result = Page {
            repositories,
            continuation,
        };
        let eligible = matches!(
            result.continuation,
            Continuation::End | Continuation::Next(_)
        ) && result
            .repositories
            .iter()
            .all(|r| crate::inventory::valid_path(&r.path))
            && result
                .repositories
                .iter()
                .map(|r| &r.id)
                .collect::<std::collections::BTreeSet<_>>()
                .len()
                == result.repositories.len();
        if let (true, Some(etag)) = (eligible, headers.get(ETAG).filter(|v| valid_etag(v))) {
            if self.pages.len() >= 128 {
                self.pages.clear();
            }
            self.pages.insert(
                page,
                CachedPage {
                    etag: etag.clone(),
                    page: result.clone(),
                },
            );
        }
        Ok(result)
    }
}

type OrganizationPage = (usize, Vec<(u64, String)>, Option<String>);
const ORGANIZATION_MEMBERSHIPS: &str = "query Memberships($cursor:String){viewer{databaseId login organizations(first:10,after:$cursor){totalCount nodes{databaseId login} pageInfo{hasNextPage endCursor}}}}";
const PERSONAL_INVENTORY: &str = "query OwnedInventory($cursor:String){viewer{databaseId login repositories(first:100,after:$cursor,ownerAffiliations:[OWNER],affiliations:[OWNER],orderBy:{field:NAME,direction:ASC}){totalCount nodes{fullDatabaseId nameWithOwner isFork isArchived} pageInfo{hasNextPage endCursor}}}}";
const ORGANIZATION_INVENTORY: &str = "query OrganizationInventory($login:String!,$cursor:String){viewer{databaseId login} organization(login:$login){databaseId login repositories(first:100,after:$cursor,ownerAffiliations:[OWNER],affiliations:[OWNER,COLLABORATOR,ORGANIZATION_MEMBER],orderBy:{field:NAME,direction:ASC}){totalCount nodes{fullDatabaseId nameWithOwner isFork isArchived} pageInfo{hasNextPage endCursor}}}}";

struct GraphqlInventory<'a> {
    provider: &'a Github,
    organization: Option<(&'a str, u64)>,
    total: Option<usize>,
    observed: usize,
}

pub(crate) fn positive_id(value: &serde_json::Value) -> Option<u64> {
    value
        .as_u64()
        .or_else(|| {
            let text = value.as_str()?;
            let id = text.parse::<u64>().ok()?;
            (id.to_string() == text).then_some(id)
        })
        .filter(|id| *id > 0)
}

impl ReadPages for GraphqlInventory<'_> {
    fn page(&mut self, scope: &Scope, cursor: Option<&str>) -> Result<Page, Failure> {
        if scope != &self.provider.scope {
            return Err(Failure::Forbidden);
        }
        if cursor.is_some_and(|value| {
            value.is_empty() || value.len() > 2048 || value.chars().any(char::is_control)
        }) {
            return Err(Failure::MissingCursor);
        }
        let expected_login = self
            .provider
            .actor_login
            .as_deref()
            .ok_or(Failure::Malformed)?;
        let body = match self.organization {
            Some((login, id)) => {
                if id == 0 || !crate::inventory::valid_path(&format!("{login}/repo")) {
                    return Err(Failure::InvalidPath);
                }
                serde_json::json!({"query":ORGANIZATION_INVENTORY,
                    "variables":{"login":login,"cursor":cursor}})
            }
            None => serde_json::json!({"query":PERSONAL_INVENTORY,"variables":{"cursor":cursor}}),
        };
        let response = self.provider.request_with_query(
            self.provider.endpoint("graphql")?,
            None,
            Some(&body),
        )?;
        let (data, _): (serde_json::Value, _) = self.provider.decode(response)?;
        if data
            .get("errors")
            .is_some_and(|errors| !errors.as_array().is_some_and(Vec::is_empty))
        {
            return Err(Failure::SearchIncomplete);
        }
        let viewer = &data["data"]["viewer"];
        if positive_id(&viewer["databaseId"]) != Some(scope.actor.provider_id())
            || !viewer["login"]
                .as_str()
                .is_some_and(|login| login.eq_ignore_ascii_case(expected_login))
        {
            return Err(Failure::EvidenceChanged);
        }
        let (owner, connection) = match self.organization {
            Some((login, id)) => {
                let org = &data["data"]["organization"];
                if positive_id(&org["databaseId"]) != Some(id)
                    || !org["login"]
                        .as_str()
                        .is_some_and(|value| value.eq_ignore_ascii_case(login))
                {
                    return Err(Failure::EvidenceChanged);
                }
                (login, &org["repositories"])
            }
            None => (expected_login, &viewer["repositories"]),
        };
        let total = connection["totalCount"]
            .as_u64()
            .and_then(|value| usize::try_from(value).ok())
            .filter(|value| *value <= 100_000)
            .ok_or(Failure::Malformed)?;
        if self.total.is_some_and(|previous| previous != total) {
            return Err(Failure::EvidenceChanged);
        }
        self.total = Some(total);
        let rows = connection["nodes"].as_array().ok_or(Failure::Malformed)?;
        if rows.len() > PAGE_SIZE {
            return Err(Failure::Malformed);
        }
        let mut repositories = Vec::new();
        for row in rows {
            let path = row["nameWithOwner"].as_str().ok_or(Failure::Malformed)?;
            if !crate::inventory::valid_path(path)
                || !path
                    .split_once('/')
                    .is_some_and(|(login, _)| login.eq_ignore_ascii_case(owner))
            {
                return Err(Failure::EvidenceChanged);
            }
            let id = positive_id(&row["fullDatabaseId"])
                .and_then(|id| RepoId::new(HOST, id))
                .ok_or(Failure::Malformed)?;
            repositories.push(Repository {
                id,
                path: path.to_owned(),
                fork: row["isFork"].as_bool().ok_or(Failure::Malformed)?,
                archived: row["isArchived"].as_bool().ok_or(Failure::Malformed)?,
            });
        }
        let count = self
            .observed
            .checked_add(repositories.len())
            .ok_or(Failure::Malformed)?;
        let info = &connection["pageInfo"];
        let has_next = info["hasNextPage"].as_bool().ok_or(Failure::Malformed)?;
        let next = info["endCursor"].as_str().filter(|value| {
            !value.is_empty() && value.len() <= 2048 && !value.chars().any(char::is_control)
        });
        let continuation = if count > total || (!has_next && count != total) {
            Continuation::Invalid(Failure::EvidenceChanged)
        } else if has_next {
            if repositories.is_empty() || count >= total {
                Continuation::Invalid(Failure::EvidenceChanged)
            } else if let Some(next) = next {
                Continuation::Next(next.to_owned())
            } else {
                Continuation::Invalid(Failure::MissingCursor)
            }
        } else {
            Continuation::End
        };
        self.observed = count;
        Ok(Page {
            repositories,
            continuation,
        })
    }
}

fn numeric_header(headers: &HeaderMap, name: &str) -> Option<u64> {
    let mut values = headers.get_all(name).iter();
    let value = values.next()?.to_str().ok()?;
    if values.next().is_some() || value.is_empty() || !value.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    value.parse().ok()
}

// Probe for excess data separately: never write beyond the declared size.
fn copy_exact_asset(
    mut reader: impl Read,
    writer: &mut impl std::io::Write,
    size: u64,
) -> Result<(), Failure> {
    let copied =
        std::io::copy(&mut reader.by_ref().take(size), writer).map_err(|_| Failure::Unavailable)?;
    if copied != size {
        return Err(Failure::EvidenceChanged);
    }
    let mut extra = [0u8; 1];
    if reader.read(&mut extra).map_err(|_| Failure::Unavailable)? != 0 {
        return Err(Failure::EvidenceChanged);
    }
    Ok(())
}

fn release_redirect(location: &str) -> Result<Url, Failure> {
    if location.len() > 16384 {
        return Err(Failure::Oversized);
    }
    let target = Url::parse(location).map_err(|_| Failure::WrongHost)?;
    if target.scheme() != "https"
        || !matches!(
            target.host_str(),
            Some("release-assets.githubusercontent.com" | "objects.githubusercontent.com")
        )
        || target.port_or_known_default() != Some(443)
        || !target.username().is_empty()
        || target.password().is_some()
        || target.fragment().is_some()
        || !target
            .path()
            .starts_with("/github-production-release-asset")
    {
        return Err(Failure::WrongHost);
    }
    Ok(target)
}

fn valid_etag(value: &HeaderValue) -> bool {
    let Ok(raw) = value.to_str() else {
        return false;
    };
    let tag = raw.strip_prefix("W/").unwrap_or(raw);
    tag.len() >= 2
        && tag.len() <= 512
        && tag.starts_with('"')
        && tag.ends_with('"')
        && tag[1..tag.len() - 1]
            .bytes()
            .all(|b| b == 0x21 || (0x23..=0x7e).contains(&b))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::inventory::scan;
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::thread;

    struct TraceHandle(thread::JoinHandle<Vec<String>>);

    impl TraceHandle {
        fn join(self) -> thread::Result<Vec<String>> {
            let traces = self.0.join()?;
            // Emit on the calling test thread so libtest captures this trace
            // with the test, never between another test's name and result.
            println!("sanitized HTTP trace: {traces:?}");
            Ok(traces)
        }
    }

    struct Mock {
        base: Url,
        handle: TraceHandle,
    }

    fn mock(responses: Vec<(u16, String, String)>) -> Mock {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let base = Url::parse(&format!("http://{address}/")).unwrap();
        let handle = thread::spawn(move || {
            let mut traces = Vec::new();
            listener.set_nonblocking(true).unwrap();
            for (status, headers, body) in responses {
                let deadline = std::time::Instant::now() + Duration::from_secs(10);
                let mut stream = loop {
                    match listener.accept() {
                        Ok((stream, _)) => break stream,
                        Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                            assert!(std::time::Instant::now() < deadline, "missing mock request");
                            thread::sleep(Duration::from_millis(5));
                        }
                        Err(e) => panic!("mock accept: {e}"),
                    }
                };
                stream.set_nonblocking(false).unwrap();
                stream
                    .set_read_timeout(Some(Duration::from_secs(5)))
                    .unwrap();
                let mut request = Vec::new();
                while !request.ends_with(b"\r\n\r\n") {
                    let mut byte = [0];
                    assert_eq!(stream.read(&mut byte).unwrap(), 1);
                    request.push(byte[0]);
                    assert!(request.len() <= 16384);
                }
                let text = String::from_utf8(request).unwrap();
                assert!(text
                    .to_ascii_lowercase()
                    .contains("authorization: bearer fixture-only"));
                // Record method/path only, never authorization headers.
                let request_line = text.lines().next().unwrap().to_owned();
                if request_line.starts_with("POST ") {
                    assert_eq!(request_line, "POST /graphql HTTP/1.1");
                    let length = text
                        .lines()
                        .find_map(|line| {
                            let (name, value) = line.split_once(':')?;
                            name.eq_ignore_ascii_case("content-length")
                                .then(|| value.trim().parse::<usize>().unwrap())
                        })
                        .unwrap();
                    assert!(length <= 8192);
                    let mut body = vec![0; length];
                    stream.read_exact(&mut body).unwrap();
                    let value: serde_json::Value = serde_json::from_slice(&body).unwrap();
                    let query = value["query"].as_str().unwrap();
                    assert!(!query.contains("mutation"));
                    match query {
                        PERSONAL_INVENTORY | ORGANIZATION_MEMBERSHIPS => {
                            assert!(value["variables"].as_object().unwrap().len() == 1);
                            assert!(value["variables"].get("cursor").is_some());
                        }
                        ORGANIZATION_INVENTORY => {
                            assert!(matches!(
                                value["variables"]["login"].as_str(),
                                Some("fixture-org" | "fixture-other")
                            ));
                            assert!(value["variables"].get("cursor").is_some());
                        }
                        _ => {
                            if query.starts_with("query ReviewThreadComments(") {
                                assert!(matches!(
                                    value["variables"]["id"].as_str(),
                                    Some("thread-1" | "thread-2")
                                ));
                            } else {
                                assert!(query.starts_with("query ReviewThreads("));
                                let vars = &value["variables"];
                                assert!(
                                    (vars["owner"] == "upstream"
                                        && vars["name"] == "project"
                                        && vars["number"] == 7)
                                        || (vars["owner"] == "fixture"
                                            && vars["name"] == "repo"
                                            && vars["number"] == 1)
                                );
                            }
                        }
                    }
                }
                if headers.contains("X-Fixture-Expect-Conditional: yes") {
                    assert!(text
                        .to_ascii_lowercase()
                        .contains("if-none-match: \"fixture-v1\""));
                } else {
                    assert!(!text.to_ascii_lowercase().contains("if-none-match:"));
                }
                traces.push(request_line);
                let headers = headers.replace("{origin}", &format!("http://{address}"));
                write!(stream, "HTTP/1.1 {status} Fixture\r\nContent-Length: {}\r\nConnection: close\r\n{headers}\r\n{body}", body.len()).unwrap();
            }
            traces
        });
        Mock {
            base,
            handle: TraceHandle(handle),
        }
    }

    fn graphql_fixture(
        owner: &str,
        from: u64,
        count: u64,
        total: u64,
        next: bool,
    ) -> serde_json::Value {
        let nodes: Vec<_> = (from..from + count)
            .map(|id| {
                serde_json::json!({
                    "fullDatabaseId":id.to_string(),"nameWithOwner":format!("{owner}/repo-{id}"),
                    "isFork":false,"isArchived":false
                })
            })
            .collect();
        serde_json::json!({"totalCount":total,"nodes":nodes,
            "pageInfo":{"hasNextPage":next,"endCursor":if next {Some("opaque-page-2")}else{None}}})
    }

    #[test]
    fn static_graphql_owner_and_org_scopes_preserve_identity_and_partial_errors() {
        let actor = || {
            (
                200,
                String::new(),
                r#"{"id":42,"login":"fixture"}"#.to_owned(),
            )
        };
        let viewer = |repos: serde_json::Value| {
            serde_json::json!({"data":{"viewer":{
            "databaseId":42,"login":"fixture","repositories":repos}}})
        };
        let response = |value: serde_json::Value| (200, String::new(), value.to_string());
        let m = mock(vec![
            actor(),
            response(viewer(graphql_fixture("fixture", 1, 100, 101, true))),
            response(viewer(graphql_fixture("fixture", 101, 1, 101, false))),
        ]);
        let provider = Github::connect_at("fixture-only", m.base.clone()).unwrap();
        let report = provider.graphql_inventory_report(None, 10);
        assert_eq!(report["completeness"], "complete");
        assert_eq!(report["repositories"].as_array().unwrap().len(), 101);
        assert_eq!(report["all_authorized_scopes_accounted"], false);
        assert_eq!(m.handle.join().unwrap().len(), 3);

        let m = mock(vec![
            actor(),
            response(viewer(graphql_fixture("fixture", 1, 100, 101, true))),
            response(serde_json::json!({"data":null,"errors":[{"message":"fixture"}]})),
        ]);
        let provider = Github::connect_at("fixture-only", m.base.clone()).unwrap();
        let report = provider.graphql_inventory_report(None, 10);
        assert_eq!(report["completeness"], "partial");
        assert_eq!(report["repositories"].as_array().unwrap().len(), 100);
        assert_eq!(m.handle.join().unwrap().len(), 3);

        let m = mock(vec![
            actor(),
            response(serde_json::json!({"data":{
                "viewer":{"databaseId":42,"login":"fixture"},
                "organization":{"databaseId":7,"login":"fixture-org",
                    "repositories":graphql_fixture("fixture-org",1,1,1,false)}
            }})),
        ]);
        let provider = Github::connect_at("fixture-only", m.base.clone()).unwrap();
        let report = provider.graphql_inventory_report(Some(("fixture-org", 7)), 10);
        assert_eq!(report["completeness"], "complete");
        assert_eq!(report["organization"]["provider_id"], 7);
        assert_eq!(report["retention_authorized"], false);
        assert_eq!(m.handle.join().unwrap().len(), 2);
    }

    #[test]
    fn organization_memberships_and_nested_repository_pages_preserve_partial_scope() {
        let membership = |id, login, next: bool| {
            serde_json::json!({"data":{"viewer":{
            "databaseId":42,"login":"fixture","organizations":{
                "totalCount":2,"nodes":[{"databaseId":id,"login":login}],
                "pageInfo":{"hasNextPage":next,"endCursor":if next {Some("org-next")}else{None}}
            }}}})
        };
        let org = |repos| {
            serde_json::json!({"data":{
                "viewer":{"databaseId":42,"login":"fixture"},
                "organization":{"databaseId":7,"login":"fixture-org","repositories":repos}
            }})
        };
        let response = |v: serde_json::Value| (200, String::new(), v.to_string());
        let m = mock(vec![
            (200, String::new(), r#"{"id":42,"login":"fixture"}"#.into()),
            response(membership(7, "fixture-org", true)),
            response(membership(8, "fixture-other", false)),
            response(org(graphql_fixture("fixture-org", 1, 100, 101, true))),
            response(org(graphql_fixture("fixture-org", 101, 1, 101, false))),
            response(serde_json::json!({"errors":[{"message":"permission"}]})),
        ]);
        let provider = Github::connect_at("fixture-only", m.base.clone()).unwrap();
        let report = provider.graphql_organizations_report();
        assert_eq!(report["observed_organizations"], 2);
        assert_eq!(
            report["organization_discovery_failure"],
            serde_json::Value::Null
        );
        assert_eq!(
            report["organizations"][0]["repositories"]
                .as_array()
                .unwrap()
                .len(),
            101
        );
        assert_eq!(report["organizations"][1]["completeness"], "partial");
        assert_eq!(report["completeness"], "partial");
        assert_eq!(report["all_authorized_scopes_accounted"], false);
        assert_eq!(m.handle.join().unwrap().len(), 6);
    }

    #[test]
    fn conditional_pages_are_session_local_and_304_requires_cache() {
        let m = mock(vec![
            actor(),
            (200, "ETag: \"fixture-v1\"\r\n".into(), rows(1, 1)),
            (
                304,
                "X-Fixture-Expect-Conditional: yes\r\n".into(),
                String::new(),
            ),
            (
                403,
                "X-Fixture-Expect-Conditional: yes\r\n".into(),
                String::new(),
            ),
            (304, String::new(), String::new()),
        ]);
        let mut client = Github::connect_at("fixture-only", m.base).unwrap();
        let scope = client.scope();
        let first = scan(&mut client, scope.clone(), 10);
        assert!(first.complete());
        let second = scan(&mut client, scope.clone(), 10);
        assert_eq!(first.repositories, second.repositories);
        assert!(second.complete());
        assert_eq!(
            scan(&mut client, scope.clone(), 10).failure,
            Some(Failure::Forbidden)
        );
        assert_eq!(
            scan(&mut client, scope, 10).failure,
            Some(Failure::CacheMiss)
        );
        assert_eq!(m.handle.join().unwrap().len(), 5);
    }

    #[test]
    fn persisted_conditional_cache_reopens_and_tampering_cannot_supply_rows() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("cache.db");
        let m = mock(vec![
            actor(),
            (200, "ETag: \"fixture-v1\"\r\n".into(), rows(1, 1)),
            actor(),
            (
                304,
                "X-Fixture-Expect-Conditional: yes\r\n".into(),
                String::new(),
            ),
            actor(),
            (200, "ETag: \"fixture-v1\"\r\n".into(), rows(2, 1)),
        ]);
        let mut cold = Github::connect_at("fixture-only", m.base.clone()).unwrap();
        let first = cold.cached_inventory_report(&path).unwrap();
        assert_eq!(first["conditional_cache"]["loaded_pages"], 0);
        assert_eq!(first["conditional_cache"]["recorded"], true);
        assert_eq!(first["request_progress"]["attempted"], 2);
        drop(cold);
        let mut warm = Github::connect_at("fixture-only", m.base.clone()).unwrap();
        let second = warm.cached_inventory_report(&path).unwrap();
        assert_eq!(second["conditional_cache"]["provider_304_pages"], 1);
        assert_eq!(second["request_progress"]["attempted"], 2);
        assert_eq!(first["repositories"], second["repositories"]);
        assert_eq!(
            second["conditional_cache"]["request_count_reduction_proven"],
            false
        );
        drop(warm);
        let db = rusqlite::Connection::open(&path).unwrap();
        db.execute("UPDATE cache SET tag=zeroblob(32)", []).unwrap();
        drop(db);
        let mut next = Github::connect_at("fixture-only", m.base.clone()).unwrap();
        let third = next.cached_inventory_report(&path).unwrap();
        assert_eq!(third["conditional_cache"]["loaded_pages"], 0);
        assert_eq!(third["request_progress"]["attempted"], 2);
        assert_eq!(third["repositories"][0]["id"]["provider_id"], 2);
        assert_eq!(m.handle.join().unwrap().len(), 6);
    }

    #[test]
    fn persisted_cache_scope_switch_and_interruption_do_not_reuse_other_rows() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("cache.db");
        let m = mock(vec![
            actor(),
            (200, "ETag: \"fixture-v1\"\r\n".into(), rows(1, 1)),
            actor(),
            (200, "ETag: \"fixture-v2\"\r\n".into(), rows(2, 1)),
            actor(),
            (
                503,
                "X-Fixture-Expect-Conditional: yes\r\n".into(),
                "fixture-only-secret-body".into(),
            ),
            actor(),
            (
                304,
                "X-Fixture-Expect-Conditional: yes\r\n".into(),
                String::new(),
            ),
        ]);
        let mut first = Github::connect_at("fixture-only", m.base.clone()).unwrap();
        let report = first.cached_inventory_report(&path).unwrap();
        assert_eq!(report["repositories"][0]["id"]["provider_id"], 1);
        let mut other = Github::connect_at("fixture-only", m.base.clone()).unwrap();
        other.scope.selection += 1;
        let report = other.cached_inventory_report(&path).unwrap();
        assert_eq!(report["conditional_cache"]["loaded_pages"], 0);
        assert_eq!(report["repositories"][0]["id"]["provider_id"], 2);
        let mut failed = Github::connect_at("fixture-only", m.base.clone()).unwrap();
        let report = failed.cached_inventory_report(&path).unwrap();
        assert_eq!(report["completeness"], "partial");
        assert_eq!(report["conditional_cache"]["recorded"], false);
        assert_eq!(report["repositories"], serde_json::json!([]));
        assert!(!report.to_string().contains("fixture-only"));
        let mut warm = Github::connect_at("fixture-only", m.base.clone()).unwrap();
        let report = warm.cached_inventory_report(&path).unwrap();
        assert_eq!(report["conditional_cache"]["provider_304_pages"], 1);
        assert_eq!(report["repositories"][0]["id"]["provider_id"], 1);
        assert_eq!(report["request_progress"]["attempted"], 2);
        let trace = m.handle.join().unwrap();
        assert_eq!(trace.len(), 8);
        assert!(trace.iter().all(|line| line.starts_with("GET ")));
    }

    #[test]
    fn etag_validation_rejects_non_single_tags() {
        for value in ["*", "unquoted", "\"a\", \"b\"", "W/\"a b\""] {
            assert!(!valid_etag(&HeaderValue::from_str(value).unwrap()));
        }
        for value in ["\"v1\"", "W/\"v1\""] {
            assert!(valid_etag(&HeaderValue::from_str(value).unwrap()));
        }
    }

    fn pr_actor() -> (u16, String, String) {
        (
            200,
            String::new(),
            r#"{"id":9,"login":"fixture-user"}"#.into(),
        )
    }
    fn search_page(
        total: u64,
        incomplete: bool,
        items: Vec<serde_json::Value>,
    ) -> (u16, String, String) {
        (
            200,
            String::new(),
            serde_json::json!({"total_count":total,"incomplete_results":incomplete,"items":items})
                .to_string(),
        )
    }
    fn search_item(number: u64) -> serde_json::Value {
        serde_json::json!({"number":number,"repository_url":"https://api.github.com/repos/upstream/project",
            "user":{"id":9},"pull_request":{}})
    }
    fn pr_detail(number: u64, author: u64) -> (u16, String, String) {
        (
            200,
            String::new(),
            serde_json::json!({"id":500+number,"number":number,"user":{"id":author},
            "state":"closed","merged":true,"draft":false,"mergeable":null,
            "base":{"repo":{"id":41,"full_name":"upstream/project"}},
            "head":{"sha":"a".repeat(40),"repo":null}})
            .to_string(),
        )
    }

    #[test]
    fn authored_external_pr_survives_deleted_head_repository() {
        let m = mock(vec![
            pr_actor(),
            search_page(1, false, vec![search_item(7)]),
            pr_detail(7, 9),
        ]);
        let client = Github::connect_at("fixture-only", m.base).unwrap();
        let result = client.authored_pulls(2, 100);
        assert!(result.complete());
        assert_eq!(result.pulls.len(), 1);
        let pr = &result.pulls[0];
        assert_eq!(pr.upstream.provider_id(), 41);
        assert_eq!(pr.number, 7);
        assert_eq!(pr.state, crate::pulls::PrState::Merged);
        assert!(pr.head_repository.is_none());
        assert_eq!(pr.mergeable, None);
        let trace = m.handle.join().unwrap();
        assert_eq!(trace.len(), 3);
        assert!(trace[1].contains("author%3Afixture-user"));
        assert_eq!(trace[2], "GET /repos/upstream/project/pulls/7 HTTP/1.1");
    }

    #[test]
    fn author_suggestions_paginate_and_preserve_partial_results() {
        let first: Vec<_> = (1..=100)
            .map(|id| serde_json::json!({"id":id,"login":format!("fixture-{id}"),"type":"User"}))
            .collect();
        let second = vec![serde_json::json!({"id":101,"login":"fixture-101","type":"User"})];
        for mode in [
            "complete",
            "forbidden",
            "duplicate",
            "budget",
            "cap",
            "wrong_type",
            "count_drift",
            "nonprefix",
            "case_duplicate",
            "incomplete",
        ] {
            let count = if mode == "cap" { 1001 } else { 101 };
            let mut responses = vec![actor(), search_page(count, false, first.clone())];
            match mode {
                "complete" => responses.push(search_page(count, false, second.clone())),
                "forbidden" => responses.push((403, String::new(), String::new())),
                "duplicate" => responses.push(search_page(count, false, vec![first[0].clone()])),
                "wrong_type" => responses.push(search_page(
                    count,
                    false,
                    vec![serde_json::json!({"id":101,"login":"fixture-org","type":"Organization"})],
                )),
                "count_drift" => responses.push(search_page(count + 1, false, second.clone())),
                "nonprefix" => responses.push(search_page(
                    count,
                    false,
                    vec![serde_json::json!({"id":101,"login":"other-fixture","type":"User"})],
                )),
                "case_duplicate" => responses.push(search_page(
                    count,
                    false,
                    vec![serde_json::json!({"id":101,"login":"FIXTURE-1","type":"User"})],
                )),
                "incomplete" => responses.push(search_page(count, true, second.clone())),
                _ => {}
            }
            let m = mock(responses);
            let provider = Github::connect_at("fixture-only", m.base).unwrap();
            let budget = if matches!(mode, "budget" | "cap") {
                1
            } else {
                2
            };
            let report = provider.author_suggestions("fixture", budget).unwrap();
            let expected = match mode {
                "complete" | "nonprefix" => serde_json::Value::Null,
                "forbidden" => serde_json::json!("forbidden"),
                "duplicate" | "case_duplicate" => serde_json::json!("duplicate_identity"),
                "budget" => serde_json::json!("page_budget"),
                "wrong_type" => serde_json::json!("malformed"),
                "count_drift" => serde_json::json!("evidence_changed"),
                _ => serde_json::json!("search_incomplete"),
            };
            assert_eq!(report["failure"], expected);
            let complete = matches!(mode, "complete" | "incomplete");
            assert_eq!(
                report["suggestions"].as_array().unwrap().len(),
                if complete { 101 } else { 100 }
            );
            assert_eq!(report["absence_proven"], false);
            assert_eq!(report["remote_mutation"], false);
            assert_eq!(
                provider.author_suggestions("x repo:private", 1),
                Err(Failure::InvalidPath)
            );
            let trace = m.handle.join().unwrap();
            assert_eq!(trace.len(), budget + 1);
            assert!(trace.iter().all(|line| line.starts_with("GET ")));
            assert!(trace[1].contains("q=fixture+in%3Alogin+type%3Auser"));
            if budget == 2 {
                assert!(trace[2].contains("page=2"));
            }
        }
    }

    #[test]
    fn saved_description_expansion_is_opt_in_scoped_and_head_bound() {
        for (expanded, drift) in [(false, false), (true, false), (true, true)] {
            let mut pull: serde_json::Value = serde_json::from_str(&pr_detail(7, 9).2).unwrap();
            pull["state"] = "open".into();
            pull["merged"] = false.into();
            pull["draft"] = true.into();
            let mut description = pull.clone();
            description["body"] = format!("fixture\u{1b}{}", "x".repeat(2048)).into();
            if drift {
                description["head"]["sha"] = "b".repeat(40).into();
            }
            let mut responses = vec![
                pr_actor(),
                search_page(1, false, vec![search_item(7)]),
                deep_json(pull),
            ];
            if expanded {
                responses.push(deep_json(description));
            }
            let m = mock(responses);
            let provider = Github::connect_at("fixture-only", m.base).unwrap();
            let saved = serde_json::json!({
                "schema_version":1,"scope":provider.scope(),"actors":[],"upstream_ids":[],
                "expand_descriptions":expanded
            })
            .to_string();
            let view = crate::pull_evidence::AttentionView::parse(saved.as_bytes()).unwrap();
            let mut report = provider.attention_queue(10);
            let original = report["rows"].clone();
            let mut forged = report.clone();
            forged["remote_mutation"] = true.into();
            assert_eq!(
                view.apply_with_descriptions(&provider, &mut forged),
                Err(Failure::Malformed)
            );
            view.apply_with_descriptions(&provider, &mut report)
                .unwrap();
            assert_eq!(report["rows"], original);
            assert_eq!(report["remote_mutation"], false);
            let value = &report["presentation"]["descriptions"][0]["description"];
            if !expanded {
                assert!(report["presentation"]["descriptions"].is_null());
            } else if drift {
                assert_eq!(value["failure"], "evidence_changed");
                assert!(value["text"].is_null());
            } else {
                assert_eq!(value["state"], "observed");
                assert!(value["observed_at_unix"].as_u64().unwrap() > 0);
                assert_eq!(value["truncated"], true);
                assert!(value["text"].as_str().unwrap().starts_with("fixture?"));
                let history = crate::pull_evidence::historical_attention(
                    &provider.scope(),
                    report.to_string().as_bytes(),
                )
                .unwrap();
                assert!(!history.to_string().contains("fixture?"));
            }
            let trace = m.handle.join().unwrap();
            assert_eq!(trace.len(), if expanded { 4 } else { 3 });
            assert!(trace.iter().all(|line| line.starts_with("GET ")));
        }
    }

    #[test]
    fn authored_pull_commit_count_is_observed_context_not_review_effort() {
        for (count, expected) in [
            (None, None),
            (Some(serde_json::json!(null)), None),
            (Some(serde_json::json!("12")), None),
            (Some(serde_json::json!(-1)), None),
            (Some(serde_json::json!(0)), Some(0)),
            (Some(serde_json::json!(12)), Some(12)),
        ] {
            let mut detail = pr_detail(7, 9);
            let mut body: serde_json::Value = serde_json::from_str(&detail.2).unwrap();
            if let Some(value) = count {
                body["commits"] = value;
            }
            detail.2 = body.to_string();
            let m = mock(vec![
                pr_actor(),
                search_page(1, false, vec![search_item(7)]),
                detail,
            ]);
            let client = Github::connect_at("fixture-only", m.base).unwrap();
            let report = client.authored_pulls(2, 100);
            assert!(report.complete());
            assert_eq!(report.pulls[0].observed_commit_count, expected);
            assert_eq!(report.pulls[0].head_sha, "a".repeat(40));
            let output = serde_json::to_value(&report.pulls[0]).unwrap();
            assert_eq!(output["observed_commit_count"].as_u64(), expected);
            assert!(output.get("review_effort").is_none());
            assert_eq!(m.handle.join().unwrap().len(), 3);
        }
    }

    #[test]
    fn search_incomplete_cap_and_identity_mismatch_are_partial() {
        let m = mock(vec![
            pr_actor(),
            search_page(1001, true, vec![search_item(7)]),
            pr_detail(7, 9),
        ]);
        let client = Github::connect_at("fixture-only", m.base).unwrap();
        let result = client.authored_pulls(1, 100);
        assert!(!result.complete());
        assert_eq!(result.pulls.len(), 1);
        assert_eq!(result.failure, Some(Failure::SearchIncomplete));
        assert_eq!(m.handle.join().unwrap().len(), 3);

        let m = mock(vec![
            pr_actor(),
            search_page(1, false, vec![search_item(7)]),
            pr_detail(7, 99),
        ]);
        let client = Github::connect_at("fixture-only", m.base).unwrap();
        let result = client.authored_pulls(2, 100);
        assert!(!result.complete());
        assert!(result.pulls.is_empty());
        assert_eq!(result.failure, Some(Failure::Forbidden));
        assert_eq!(m.handle.join().unwrap().len(), 3);
    }

    #[test]
    fn hostile_search_repository_url_is_never_requested() {
        let mut item = search_item(7);
        item["repository_url"] = "https://example.invalid/repos/upstream/project".into();
        let m = mock(vec![pr_actor(), search_page(1, false, vec![item])]);
        let client = Github::connect_at("fixture-only", m.base).unwrap();
        let result = client.authored_pulls(2, 100);
        assert_eq!(result.failure, Some(Failure::WrongHost));
        assert_eq!(m.handle.join().unwrap().len(), 2);
    }

    #[test]
    fn detail_budget_and_duplicate_search_hits_do_not_claim_completeness() {
        let m = mock(vec![
            pr_actor(),
            search_page(2, false, vec![search_item(7), search_item(8)]),
            pr_detail(7, 9),
        ]);
        let client = Github::connect_at("fixture-only", m.base).unwrap();
        let result = client.authored_pulls(2, 1);
        assert_eq!(result.failure, Some(Failure::PageBudget));
        assert_eq!(result.pulls.len(), 1);
        assert_eq!(m.handle.join().unwrap().len(), 3);

        let m = mock(vec![
            pr_actor(),
            search_page(2, false, vec![search_item(7), search_item(7)]),
            pr_detail(7, 9),
        ]);
        let client = Github::connect_at("fixture-only", m.base).unwrap();
        let result = client.authored_pulls(2, 100);
        assert_eq!(result.failure, Some(Failure::DuplicateIdentity));
        assert_eq!(result.pulls.len(), 1);
        assert_eq!(m.handle.join().unwrap().len(), 3);
    }

    #[test]
    fn authored_pull_identity_conflicts_preserve_prior_observation() {
        for kind in [
            "provider_id",
            "repository_id",
            "repository_path",
            "case_only",
        ] {
            let mut item = search_item(8);
            let mut second = pr_detail(8, 9);
            let mut detail: serde_json::Value = serde_json::from_str(&second.2).unwrap();
            match kind {
                "provider_id" => detail["id"] = 507.into(),
                "repository_id" => detail["base"]["repo"]["id"] = 42.into(),
                "repository_path" => {
                    item["repository_url"] = "https://api.github.com/repos/upstream/renamed".into();
                    detail["base"]["repo"]["full_name"] = "upstream/renamed".into();
                }
                "case_only" => detail["base"]["repo"]["full_name"] = "Upstream/Project".into(),
                _ => unreachable!(),
            }
            second.2 = detail.to_string();
            let m = mock(vec![
                pr_actor(),
                search_page(2, false, vec![search_item(7), item]),
                pr_detail(7, 9),
                second,
            ]);
            let client = Github::connect_at("fixture-only", m.base).unwrap();
            let result = client.authored_pulls(2, 100);
            assert_eq!(result.pulls[0].provider_pr_id, 507);
            if kind == "case_only" {
                assert!(result.complete());
                assert_eq!(result.pulls.len(), 2);
            } else {
                assert!(!result.complete());
                assert_eq!(result.failure, Some(Failure::DuplicateIdentity));
                assert_eq!(result.pulls.len(), 1);
            }
            let trace = m.handle.join().unwrap();
            assert_eq!(trace.len(), 4);
            assert!(trace.iter().all(|request| request.starts_with("GET ")));
        }
    }

    fn winget_ref() -> (u16, String, String) {
        (200,String::new(),serde_json::json!({"ref":"refs/heads/master","object":{"type":"commit","sha":"a".repeat(40)}}).to_string())
    }
    fn winget_entries(names: &[&str]) -> (u16, String, String) {
        (200,String::new(),serde_json::to_string(&names.iter().map(|name|serde_json::json!({
            "name":name,"path":format!("manifests/m/Microsoft/WindowsTerminal/1.2.3/{name}"),
            "type":"file","sha":"b".repeat(40)
        })).collect::<Vec<_>>()).unwrap())
    }

    #[test]
    fn winget_manifest_is_pinned_to_commit_and_not_publication() {
        let m = mock(vec![
            actor(),
            winget_ref(),
            winget_entries(&[
                "Microsoft.WindowsTerminal.yaml",
                "Microsoft.WindowsTerminal.installer.yaml",
                "Microsoft.WindowsTerminal.locale.en-US.yaml",
            ]),
        ]);
        let client = Github::connect_at("fixture-only", m.base).unwrap();
        let result = client
            .winget_manifest("Microsoft.WindowsTerminal", "1.2.3")
            .unwrap();
        assert!(result.has_version_file && result.has_installer_file);
        assert!(!result.publication_verified && !result.installation_verified);
        assert_eq!(result.files.len(), 3);
        let trace = m.handle.join().unwrap();
        assert_eq!(
            trace[1],
            "GET /repos/microsoft/winget-pkgs/git/ref/heads/master HTTP/1.1"
        );
        assert!(trace[2].contains(&format!("?ref={}", "a".repeat(40))));
    }

    #[test]
    fn winget_missing_version_and_duplicate_names_fail_closed() {
        let m = mock(vec![
            actor(),
            winget_ref(),
            (404, String::new(), String::new()),
        ]);
        let client = Github::connect_at("fixture-only", m.base).unwrap();
        assert_eq!(
            client.winget_manifest("Microsoft.WindowsTerminal", "1.2.3"),
            Err(Failure::NotFound)
        );
        assert_eq!(m.handle.join().unwrap().len(), 3);

        let m = mock(vec![
            actor(),
            winget_ref(),
            winget_entries(&[
                "Microsoft.WindowsTerminal.yaml",
                "microsoft.windowsterminal.yaml",
            ]),
        ]);
        let client = Github::connect_at("fixture-only", m.base).unwrap();
        assert_eq!(
            client.winget_manifest("Microsoft.WindowsTerminal", "1.2.3"),
            Err(Failure::DuplicateIdentity)
        );
        assert_eq!(m.handle.join().unwrap().len(), 3);
    }

    fn evidence_check(head: &str, conclusion: &str) -> (u16, String, String) {
        (200,String::new(),serde_json::json!({"total_count":1,"check_runs":[{"id":1,"head_sha":head,"status":"completed","conclusion":conclusion}]}).to_string())
    }
    fn evidence_status() -> (u16, String, String) {
        (
            200,
            String::new(),
            serde_json::json!({"sha":"a".repeat(40),"total_count":0,"statuses":[]}).to_string(),
        )
    }
    fn evidence_reviews(rows: Vec<serde_json::Value>) -> (u16, String, String) {
        (200, String::new(), serde_json::to_string(&rows).unwrap())
    }
    fn evidence_review(id: u64, state: &str, head: &str) -> serde_json::Value {
        serde_json::json!({"id":id,"user":{"id":99},"state":state,"commit_id":head,"author_association":"MEMBER"})
    }

    #[test]
    fn evidence_exact_head_failure_and_request_are_not_guessed_ownership() {
        use crate::attention::{Actor, Check, Review};
        let head = "a".repeat(40);
        let m = mock(vec![
            pr_actor(),
            search_page(1, false, vec![search_item(7)]),
            pr_detail(7, 9),
            evidence_check(&head, "failure"),
            evidence_status(),
            evidence_reviews(vec![evidence_review(1, "CHANGES_REQUESTED", &head)]),
            pr_detail(7, 9),
        ]);
        let client = Github::connect_at("fixture-only", m.base).unwrap();
        let p = client.authored_pulls(1, 10);
        let e = client.exact_head_evidence(&p.pulls[0]).unwrap();
        assert_eq!(e.check.value, Check::Failed(Actor::Unknown));
        assert_eq!(e.review.value, Review::ChangesRequested);
        assert!(e.head_revalidated);
        assert!(!e.required_checks_known && !e.resolved_threads_known);
        assert_eq!(m.handle.join().unwrap().len(), 7);
    }

    #[test]
    fn green_checks_and_dismissed_review_are_not_readiness_proof() {
        use crate::attention::{Check, Review};
        let head = "a".repeat(40);
        let m = mock(vec![
            pr_actor(),
            search_page(1, false, vec![search_item(7)]),
            pr_detail(7, 9),
            evidence_check(&head, "success"),
            evidence_status(),
            evidence_reviews(vec![
                evidence_review(1, "CHANGES_REQUESTED", &head),
                evidence_review(2, "DISMISSED", &head),
            ]),
            pr_detail(7, 9),
        ]);
        let client = Github::connect_at("fixture-only", m.base).unwrap();
        let p = client.authored_pulls(1, 10);
        let e = client.exact_head_evidence(&p.pulls[0]).unwrap();
        assert_eq!(e.check.value, Check::Unknown);
        assert_eq!(e.review.value, Review::Unknown);
        assert_eq!(m.handle.join().unwrap().len(), 7);
    }

    #[test]
    fn evidence_rejects_changed_head_and_truncated_checks() {
        let head = "a".repeat(40);
        let mut changed = pr_detail(7, 9);
        let mut body: serde_json::Value = serde_json::from_str(&changed.2).unwrap();
        body["head"]["sha"] = "b".repeat(40).into();
        changed.2 = body.to_string();
        let m = mock(vec![
            pr_actor(),
            search_page(1, false, vec![search_item(7)]),
            pr_detail(7, 9),
            evidence_check(&head, "success"),
            evidence_status(),
            evidence_reviews(vec![]),
            changed,
        ]);
        let client = Github::connect_at("fixture-only", m.base).unwrap();
        let p = client.authored_pulls(1, 10);
        assert!(matches!(
            client.exact_head_evidence(&p.pulls[0]),
            Err(Failure::EvidenceChanged)
        ));
        assert_eq!(m.handle.join().unwrap().len(), 7);
        let mut truncated = evidence_check(&head, "success");
        truncated.1 = "Link: <https://api.github.com/next>; rel=\"next\"\r\n".into();
        let m = mock(vec![
            pr_actor(),
            search_page(1, false, vec![search_item(7)]),
            pr_detail(7, 9),
            truncated,
            evidence_status(),
            evidence_reviews(vec![]),
        ]);
        let client = Github::connect_at("fixture-only", m.base).unwrap();
        let p = client.authored_pulls(1, 10);
        assert!(matches!(
            client.exact_head_evidence(&p.pulls[0]),
            Err(Failure::PageBudget)
        ));
        assert_eq!(m.handle.join().unwrap().len(), 6);
    }

    fn deep_repo_fixture(id: u64, path: &str, fork: bool) -> (u16, String, String) {
        let parent = if fork {
            serde_json::json!({"id":41,"full_name":"upstream/project"})
        } else {
            serde_json::Value::Null
        };
        (
            200,
            String::new(),
            serde_json::json!({"id":id,"full_name":path,"owner":{"id":9},"fork":fork,
            "has_pages":false,"default_branch":"main","parent":parent,"source":parent})
            .to_string(),
        )
    }
    fn deep_json(value: serde_json::Value) -> (u16, String, String) {
        (200, String::new(), value.to_string())
    }
    fn deep_empty() -> (u16, String, String) {
        deep_json(serde_json::json!([]))
    }
    fn deep_workflows() -> (u16, String, String) {
        deep_json(serde_json::json!({"total_count":1,"workflows":[{"id":88}]}))
    }

    #[test]
    fn deep_observation_preserves_other_author_pull_even_with_partial_coverage() {
        use crate::deep_scan::Family;
        let repo = deep_repo_fixture(7, "fixture/fork", true);
        let mut branches =
            deep_json(serde_json::json!([{"name":"main","commit":{"sha":"a".repeat(40)}}]));
        branches.1 = "Link: <https://api.github.com/next>; rel=\"next\"\r\n".into();
        let pulls = deep_json(
            serde_json::json!([{"number":9,"state":"open","head":{"sha":"b".repeat(40),"repo":{"id":7,"full_name":"fixture/fork"}},"user":{"id":999}}]),
        );
        let m = mock(vec![
            pr_actor(),
            repo.clone(),
            branches,
            deep_empty(),
            deep_empty(),
            deep_empty(),
            deep_empty(),
            deep_workflows(),
            deep_empty(),
            deep_repo_fixture(41, "upstream/project", false),
            pulls,
            repo,
        ]);
        let client = Github::connect_at("fixture-only", m.base).unwrap();
        let result =
            client.deep_observation(&RepoId::new("github.com", 7).unwrap(), "fixture/fork");
        assert_eq!(
            result.errors.get(&Family::Branches),
            Some(&Failure::WrongHost)
        );
        assert_eq!(result.branches.len(), 1);
        assert_eq!(result.open_pulls.len(), 1);
        assert_eq!(result.open_pulls.iter().next().unwrap().number, 9);
        assert_eq!(result.workflow_ids, vec![88]);
        assert!(result.identity_revalidated);
        assert!(!result.absence_proven);
        assert_eq!(result.requests, 11);
        let trace = m.handle.join().unwrap();
        assert_eq!(trace.len(), 12);
        assert!(trace
            .iter()
            .any(|x| x.contains("/repos/upstream/project/pulls?") && !x.contains("author")));
    }

    #[test]
    fn targeted_deep_scan_measures_actual_http_requests_at_three_scales() {
        use std::time::Instant;
        for count in [10usize, 100, 900] {
            let repo = deep_repo_fixture(7, "fixture/project", false);
            let mut responses = vec![pr_actor(), repo.clone()];
            let mut offset = 0;
            loop {
                let end = (offset + 100).min(count);
                responses.push(deep_json(serde_json::json!((offset..end)
                    .map(|i| serde_json::json!({
                        "name":format!("fixture-{i:04}"),
                        "commit":{"sha":"a".repeat(40)}
                    }))
                    .collect::<Vec<_>>())));
                if end - offset < 100 {
                    break;
                }
                offset = end;
            }
            responses.extend([
                deep_empty(),
                deep_empty(),
                deep_empty(),
                deep_empty(),
                deep_workflows(),
                deep_empty(),
                repo,
            ]);
            let expected = responses.len();
            let m = mock(responses);
            let client = Github::connect_at("fixture-only", m.base).unwrap();
            let started = Instant::now();
            let result =
                client.deep_observation(&RepoId::new("github.com", 7).unwrap(), "fixture/project");
            let micros = started.elapsed().as_micros();
            assert_eq!(result.branches.len(), count);
            assert!(result.errors.is_empty());
            assert!(result.identity_revalidated);
            assert!(!result.absence_proven);
            assert_eq!(result.requests + 1, expected);
            let trace = m.handle.join().unwrap();
            assert_eq!(trace.len(), expected);
            assert!(trace.iter().all(|line| line.starts_with("GET ")));
            println!(
                "RT_DEEP_SCALE {{\"branches\":{count},\"requests\":{},\"elapsed_us\":{micros},\"absence_proven\":false}}",
                result.requests
            );
        }
    }

    #[test]
    fn deep_observation_refuses_replaced_identity_before_fanout() {
        use crate::deep_scan::Family;
        let m = mock(vec![pr_actor(), deep_repo_fixture(8, "fixture/fork", true)]);
        let client = Github::connect_at("fixture-only", m.base).unwrap();
        let result =
            client.deep_observation(&RepoId::new("github.com", 7).unwrap(), "fixture/fork");
        assert_eq!(
            result.errors.get(&Family::Identity),
            Some(&Failure::Forbidden)
        );
        assert_eq!(result.requests, 1);
        assert!(!result.identity_revalidated);
        assert_eq!(m.handle.join().unwrap().len(), 2);
    }

    #[test]
    fn deep_observation_retains_positive_ids_on_later_failure() {
        use crate::deep_scan::Family;
        let repo = deep_repo_fixture(7, "fixture/project", false);
        let m = mock(vec![
            pr_actor(),
            repo,
            deep_empty(),
            deep_empty(),
            deep_json(serde_json::json!([{"id":55}])),
            (403, String::new(), String::new()),
            deep_empty(),
            deep_workflows(),
            deep_empty(),
            deep_repo_fixture(8, "fixture/project", false),
        ]);
        let client = Github::connect_at("fixture-only", m.base).unwrap();
        let result =
            client.deep_observation(&RepoId::new("github.com", 7).unwrap(), "fixture/project");
        assert_eq!(result.release_ids, vec![55]);
        assert_eq!(
            result.errors.get(&Family::ChildForks),
            Some(&Failure::Forbidden)
        );
        assert_eq!(
            result.errors.get(&Family::Revalidation),
            Some(&Failure::EvidenceChanged)
        );
        assert!(!result.identity_revalidated && !result.absence_proven);
        assert_eq!(m.handle.join().unwrap().len(), 10);
    }

    #[test]
    fn deep_pagination_follows_verified_numeric_alias_and_keeps_page_one_on_failure() {
        use crate::deep_scan::Family;
        let repo = deep_repo_fixture(7, "fixture/project", false);
        let mut first =
            deep_json(serde_json::json!([{"name":"main","commit":{"sha":"a".repeat(40)}}]));
        first.1 =
            "Link: <{origin}/repositories/7/branches?per_page=100&page=2>; rel=\"next\"\r\n".into();
        let m = mock(vec![
            pr_actor(),
            repo.clone(),
            first,
            (429, String::new(), String::new()),
        ]);
        let client = Github::connect_at("fixture-only", m.base).unwrap();
        let result =
            client.deep_observation(&RepoId::new("github.com", 7).unwrap(), "fixture/project");
        assert_eq!(result.branches.len(), 1);
        assert_eq!(
            result.errors.get(&Family::Branches),
            Some(&Failure::RateLimited)
        );
        assert_eq!(result.requests, 3);
        assert_eq!(
            client.request_progress().stopped,
            Some(Failure::RateLimited)
        );
        let trace = m.handle.join().unwrap();
        assert!(trace[3].contains("/repos/fixture/project/branches?per_page=100&page=2"));
        assert!(!trace
            .iter()
            .any(|line| line.contains("/repositories/7/branches")));
    }

    #[test]
    fn fork_triage_remote_detects_blockers_and_preserves_scope() {
        use crate::deep_scan::{fork_triage_json, ForkTriageStatus};
        use crate::inventory::Repository;
        use crate::snapshots::Snapshot;

        fn fork_repo_json(id: u64, path: &str, has_pages: bool) -> (u16, String, String) {
            deep_json(serde_json::json!({
                "id": id,
                "full_name": path,
                "owner": {"id": 9},
                "fork": true,
                "has_pages": has_pages,
                "default_branch": "main",
                "parent": {"id": 99, "full_name": "upstream/repo"},
                "source": {"id": 99, "full_name": "upstream/repo"}
            }))
        }

        let upstream = deep_repo_fixture(99, "upstream/repo", false);
        let clear_repo = fork_repo_json(20, "fixture/clear-fork", false);
        let blocked_repo = fork_repo_json(30, "fixture/blocked-fork", true);
        let one_branch =
            deep_json(serde_json::json!([{"name":"main","commit":{"sha":"a".repeat(40)}}]));
        let open_pull = deep_json(serde_json::json!([{
            "number": 5,
            "state": "open",
            "head": {"sha": "b".repeat(40), "repo": {"id": 30, "full_name": "fixture/blocked-fork"}}
        }]));
        let no_workflows = deep_json(serde_json::json!({"total_count": 0, "workflows": []}));
        let m = mock(vec![
            pr_actor(),
            // Clear fork (id 20)
            clear_repo.clone(),
            one_branch.clone(),
            deep_empty(),
            deep_empty(),
            deep_empty(),
            deep_empty(),
            no_workflows,
            deep_empty(),
            upstream.clone(),
            deep_empty(),
            clear_repo,
            // Blocked fork (id 30)
            blocked_repo.clone(),
            one_branch,
            deep_empty(),
            deep_json(serde_json::json!([{"id": 55}])),
            deep_empty(),
            deep_empty(),
            deep_workflows(),
            open_pull,
            upstream,
            deep_empty(),
            blocked_repo,
        ]);
        let client = Github::connect_at("fixture-only", m.base).unwrap();
        let actor = RepoId::new("github.com", 9).unwrap();
        let wrong_scope = Snapshot {
            scope: Scope {
                actor: RepoId::new("github.com", 2).unwrap(),
                selection: 1,
            },
            observed_at: 100,
            pages: 1,
            failure: None,
            repositories: vec![],
        };
        assert_eq!(
            client.remote_fork_triage(&wrong_scope, 0, 5),
            Err(Failure::Forbidden)
        );
        let snapshot = Snapshot {
            scope: Scope {
                actor,
                selection: 1,
            },
            observed_at: 100,
            pages: 1,
            failure: None,
            repositories: vec![
                Repository {
                    id: RepoId::new("github.com", 20).unwrap(),
                    path: "fixture/clear-fork".into(),
                    fork: true,
                    archived: false,
                },
                Repository {
                    id: RepoId::new("github.com", 30).unwrap(),
                    path: "fixture/blocked-fork".into(),
                    fork: true,
                    archived: false,
                },
            ],
        };
        let report = client.remote_fork_triage(&snapshot, 0, 5).unwrap();
        assert_eq!(report.forks.len(), 2);
        assert_eq!(
            report.forks[0].status,
            ForkTriageStatus::RemoteClearNeedsLocalAndBackup
        );
        assert!(report.forks[0].remote_blockers.is_empty());
        assert_eq!(report.forks[1].status, ForkTriageStatus::RemoteBlocked);
        assert!(report.forks[1]
            .remote_blockers
            .contains(&"has_pages".to_owned()));
        assert!(report.forks[1]
            .remote_blockers
            .contains(&"has_releases".to_owned()));
        assert!(report.forks[1]
            .remote_blockers
            .contains(&"open_pull_requests".to_owned()));
        let json = fork_triage_json(&report);
        assert_eq!(json["completeness"], "partial");
        assert_eq!(json["retention_authorized"], false);
        assert_eq!(json["absence_proven"], false);
        assert_eq!(json["remote_mutation"], false);
        let trace = m.handle.join().unwrap();
        assert!(trace.iter().all(|line| line.starts_with("GET ")));
    }

    #[test]
    fn deep_pagination_retains_later_refs_and_detects_duplicate_rows() {
        use crate::deep_scan::Family;
        let repo = deep_repo_fixture(7, "fixture/project", false);
        let mut first =
            deep_json(serde_json::json!([{"name":"main","commit":{"sha":"a".repeat(40)}}]));
        first.1 =
            "Link: <{origin}/repos/fixture/project/branches?page=2&per_page=100>; rel=\"next\"\r\n"
                .into();
        let second = deep_json(serde_json::json!([
            {"name":"main","commit":{"sha":"a".repeat(40)}},{"name":"later","commit":{"sha":"b".repeat(40)}}]));
        let m = mock(vec![
            pr_actor(),
            repo.clone(),
            first,
            second,
            deep_empty(),
            deep_empty(),
            deep_empty(),
            deep_empty(),
            deep_workflows(),
            deep_empty(),
            repo,
        ]);
        let client = Github::connect_at("fixture-only", m.base).unwrap();
        let result =
            client.deep_observation(&RepoId::new("github.com", 7).unwrap(), "fixture/project");
        assert_eq!(result.branches.len(), 2);
        assert_eq!(
            result.errors.get(&Family::Branches),
            Some(&Failure::Malformed)
        );
        assert!(!result.absence_proven);
        assert_eq!(m.handle.join().unwrap().len(), 11);
    }

    #[test]
    fn wider_network_detects_other_author_pull_into_sibling_fork() {
        let repo = deep_repo_fixture(7, "fixture/fork", true);
        let source = deep_repo_fixture(41, "upstream/project", false);
        let list = deep_json(
            serde_json::json!([{"id":7,"full_name":"fixture/fork"},{"id":51,"full_name":"sibling/project"}]),
        );
        let member = deep_repo_fixture(51, "sibling/project", true);
        let pulls = deep_json(
            serde_json::json!([{"number":22,"state":"open","head":{"sha":"c".repeat(40),"repo":{"id":7,"full_name":"fixture/fork"}},"user":{"id":555}}]),
        );
        let m = mock(vec![pr_actor(), repo, source, list, member, pulls]);
        let client = Github::connect_at("fixture-only", m.base).unwrap();
        let result =
            client.network_observation(&RepoId::new("github.com", 7).unwrap(), "fixture/fork", 5);
        assert_eq!(result.root.unwrap().provider_id(), 41);
        assert_eq!(result.members_checked, 1);
        assert_eq!(
            result
                .open_pulls
                .iter()
                .next()
                .unwrap()
                .upstream
                .provider_id(),
            51
        );
        assert!(!result.absence_proven);
        assert!(result.warnings.is_empty());
        assert_eq!(result.requests, 5);
        assert_eq!(m.handle.join().unwrap().len(), 6);
    }

    #[test]
    fn wider_network_rejects_replaced_sibling_identity_and_limits_fanout() {
        let repo = deep_repo_fixture(7, "fixture/fork", true);
        let source = deep_repo_fixture(41, "upstream/project", false);
        let list = deep_json(
            serde_json::json!([{"id":52,"full_name":"sibling/second"},{"id":51,"full_name":"sibling/first"}]),
        );
        let member = deep_repo_fixture(99, "sibling/first", true);
        let m = mock(vec![pr_actor(), repo, source, list, member]);
        let client = Github::connect_at("fixture-only", m.base).unwrap();
        let result =
            client.network_observation(&RepoId::new("github.com", 7).unwrap(), "fixture/fork", 1);
        assert_eq!(result.members_checked, 0);
        assert!(result.warnings.contains("member_budget"));
        assert!(result.warnings.contains("member_identity_unverified"));
        assert!(!result.absence_proven);
        assert_eq!(m.handle.join().unwrap().len(), 5);
    }

    #[test]
    fn git_header_is_scoped_and_identity_requires_exact_provider_id() {
        for (input, expected) in [
            ("f", "Zg=="),
            ("fo", "Zm8="),
            ("foo", "Zm9v"),
            (
                "x-access-token:fixture-only",
                "eC1hY2Nlc3MtdG9rZW46Zml4dHVyZS1vbmx5",
            ),
        ] {
            assert_eq!(
                git_basic_header(input.as_bytes()).as_str(),
                format!("Authorization: Basic {expected}")
            );
        }
        let identity = deep_json(serde_json::json!({
            "id":42,"full_name":"fixture/repo","has_wiki":true
        }));
        let m = mock(vec![actor(), identity.clone(), identity]);
        let provider = Github::connect_at("fixture-only", m.base).unwrap();
        let repo = RepoId::new("github.com", 42).unwrap();
        assert_eq!(
            provider.git_identity(&repo, "fixture/repo"),
            Ok(("fixture/repo".into(), true))
        );
        assert_eq!(
            provider.git_identity(&RepoId::new("github.com", 43).unwrap(), "fixture/repo"),
            Err(Failure::EvidenceChanged)
        );
        assert_eq!(
            provider.git_authorization().unwrap().as_str(),
            git_basic_header(b"x-access-token:fixture-only").as_str()
        );
        assert_eq!(m.handle.join().unwrap().len(), 3);
    }

    #[test]
    fn transport_refuses_cross_origin_before_sending_credentials() {
        let m = mock(vec![pr_actor()]);
        let client = Github::connect_at("fixture-only", m.base).unwrap();
        assert!(matches!(
            client.endpoint("https://example.invalid/"),
            Err(Failure::WrongHost)
        ));
        assert!(matches!(
            client.get::<serde_json::Value>(Url::parse("https://example.invalid/").unwrap()),
            Err(Failure::WrongHost)
        ));
        assert_eq!(m.handle.join().unwrap().len(), 1);
    }

    #[test]
    fn transport_accepts_only_fixed_read_queries_at_graphql_endpoint() {
        let m = mock(vec![pr_actor(), deep_empty(), deep_empty()]);
        let client = Github::connect_at("fixture-only", m.base).unwrap();
        let url = client.endpoint("graphql").unwrap();
        let valid = serde_json::json!({
            "query": PERSONAL_INVENTORY, "variables": {"cursor": null}
        });
        for query in [
            serde_json::json!({"query":"mutation { deleteRepository }","variables":{}}),
            serde_json::json!({"query":format!("{PERSONAL_INVENTORY} mutation X {{ deleteRepository }}"),"variables":{}}),
            serde_json::json!({"query":PERSONAL_INVENTORY,"variables":null}),
            serde_json::json!({"query":PERSONAL_INVENTORY,"variables":{},"operationName":"X"}),
        ] {
            assert!(matches!(
                client.request_with_query(url.clone(), None, Some(&query)),
                Err(Failure::Forbidden)
            ));
        }
        assert!(matches!(
            client.request_with_query(client.endpoint("user").unwrap(), None, Some(&valid)),
            Err(Failure::Forbidden)
        ));
        client
            .get::<serde_json::Value>(client.endpoint("user").unwrap())
            .unwrap();
        assert!(client.request_with_query(url, None, Some(&valid)).is_ok());
        let trace = m.handle.join().unwrap();
        assert_eq!(
            trace,
            [
                "GET /user HTTP/1.1",
                "GET /user HTTP/1.1",
                "POST /graphql HTTP/1.1"
            ]
        );
    }

    #[test]
    fn shared_request_budget_counts_auth_and_actual_network_attempts() {
        let m = mock(vec![
            pr_actor(),
            deep_repo_fixture(7, "fixture/project", false),
            deep_empty(),
        ]);
        let client = Github::connect_at_with_limits(
            "fixture-only",
            m.base,
            RequestLimits {
                max_requests: 3,
                max_duration: Duration::from_secs(30),
            },
        )
        .unwrap();
        let result =
            client.deep_observation(&RepoId::new("github.com", 7).unwrap(), "fixture/project");
        assert_eq!(result.requests, 2);
        assert_eq!(
            result.errors.get(&crate::deep_scan::Family::Tags),
            Some(&Failure::RequestBudget)
        );
        assert!(!result.identity_revalidated);
        assert_eq!(
            client.request_progress(),
            RequestProgress {
                attempted: 3,
                max_requests: 3,
                stopped: Some(Failure::RequestBudget)
            }
        );
        let second = client.network_observation(
            &RepoId::new("github.com", 7).unwrap(),
            "fixture/project",
            1,
        );
        assert_eq!(second.requests, 0);
        assert_eq!(m.handle.join().unwrap().len(), 3);
    }

    #[test]
    fn successful_last_quota_response_is_preserved_and_stops_further_requests() {
        let mut page = (200, String::new(), rows(1, 1));
        page.1 = "X-RateLimit-Remaining: 0\r\n".into();
        let m = mock(vec![actor(), page]);
        let mut client = Github::connect_at("fixture-only", m.base).unwrap();
        let scope = client.scope();
        let first = scan(&mut client, scope.clone(), 10);
        assert!(first.complete());
        assert_eq!(first.repositories.len(), 1);
        let next = scan(&mut client, scope, 10);
        assert_eq!(next.failure, Some(Failure::RateLimited));
        assert_eq!(client.request_progress().attempted, 2);
        assert_eq!(m.handle.join().unwrap().len(), 2);
    }

    #[test]
    fn exhausted_deadline_blocks_without_a_network_attempt() {
        let m = mock(vec![actor()]);
        let mut client = Github::connect_at("fixture-only", m.base).unwrap();
        client.deadline = Instant::now();
        let scope = client.scope();
        assert_eq!(
            scan(&mut client, scope, 10).failure,
            Some(Failure::Deadline)
        );
        assert_eq!(client.request_progress().attempted, 1);
        assert_eq!(m.handle.join().unwrap().len(), 1);
    }

    #[test]
    fn quota_stop_exposes_only_valid_numeric_cooldown_hints() {
        let m = mock(vec![
            actor(),
            (
                429,
                "Retry-After: 61\r\nX-RateLimit-Reset: 1900000000\r\n".into(),
                String::new(),
            ),
        ]);
        let mut client = Github::connect_at("fixture-only", m.base).unwrap();
        let scope = client.scope();
        assert_eq!(
            scan(&mut client, scope, 10).failure,
            Some(Failure::RateLimited)
        );
        let output = client.request_progress_json();
        assert_eq!(output["rate_limit_hint"]["retry_after_seconds"], 61);
        assert_eq!(output["rate_limit_hint"]["reset_unix"], 1900000000u64);
        assert_eq!(m.handle.join().unwrap().len(), 2);
        let mut headers = HeaderMap::new();
        headers.insert("retry-after", HeaderValue::from_static("untrusted-text"));
        assert_eq!(numeric_header(&headers, "retry-after"), None);
        headers.insert("retry-after", HeaderValue::from_static("60"));
        headers.append("retry-after", HeaderValue::from_static("61"));
        assert_eq!(numeric_header(&headers, "retry-after"), None);
    }

    #[test]
    fn credential_slot_binding_refuses_wrong_account_and_sets_explicit_selection() {
        let m = mock(vec![pr_actor()]);
        let mut client = Github::connect_at("fixture-only", m.base).unwrap();
        let wrong = CredentialSlot::new(RepoId::new("github.com", 8).unwrap(), 2).unwrap();
        assert_eq!(client.bind_slot(&wrong), Err(Failure::Forbidden));
        assert_eq!(client.scope().selection, 1);
        let right = CredentialSlot::new(RepoId::new("github.com", 9).unwrap(), 2).unwrap();
        client.bind_slot(&right).unwrap();
        assert_eq!(client.scope().selection, 2);
        assert_eq!(m.handle.join().unwrap().len(), 1);
    }

    #[test]
    fn credential_source_failure_never_falls_back_or_connects() {
        struct Locked;
        impl CredentialSource for Locked {
            fn load(
                &self,
                _: &CredentialSlot,
            ) -> Result<SessionToken, crate::credentials::CredentialError> {
                Err(crate::credentials::CredentialError::Locked)
            }
        }
        let slot = CredentialSlot::new(RepoId::new("github.com", 9).unwrap(), 1).unwrap();
        assert!(matches!(
            Github::connect_from(&Locked, &slot),
            Err(Failure::Unauthorized)
        ));
    }

    fn actor() -> (u16, String, String) {
        (200, String::new(), r#"{"id":9}"#.into())
    }

    fn rows(start: u64, count: u64) -> String {
        serde_json::to_string(&(start..start+count).map(|id| serde_json::json!({
            "id": id, "full_name": format!("fixture/r{id}"), "fork": false, "archived": false
        })).collect::<Vec<_>>()).unwrap()
    }

    #[test]
    fn exact_get_trace_and_101_rows() {
        let m = mock(vec![actor(), (200, "Link: <{origin}/user/repos?affiliation=owner&per_page=100&sort=full_name&direction=asc&page=2>; rel=\"next\"\r\n".into(), rows(1,100)), (200, String::new(), rows(101,1))]);
        let mut provider = Github::connect_at("fixture-only", m.base).unwrap();
        let scope = provider.scope();
        let inventory = scan(&mut provider, scope, 10);
        assert!(inventory.complete());
        assert_eq!(inventory.repositories.len(), 101);
        let trace = m.handle.join().unwrap();
        assert_eq!(trace.len(), 3);
        assert_eq!(trace[0], "GET /user HTTP/1.1");
        assert!(trace[1].contains("page=1"));
        assert!(trace[2].contains("page=2"));
        println!("sanitized HTTP trace: {trace:?}");
    }

    #[test]
    fn notification_pagination_preserves_valid_pages_and_refuses_cursor_rebinding() {
        for mode in [
            "complete",
            "duplicate",
            "wrong_filter",
            "hostile",
            "forbidden",
        ] {
            let mut first = deep_json(serde_json::json!([{"id":"1","unread":true}]));
            let link = match mode {
                "wrong_filter" => "{origin}/notifications?all=true&is_done=true&per_page=100&page=2",
                "hostile" => "https://example.invalid/notifications?all=true&is_done=false&per_page=100&page=2",
                _ => "{origin}/notifications?all=true&is_done=false&per_page=100&page=2",
            };
            first.1 = format!("Link: <{link}>; rel=\"next\"\r\n");
            let mut responses = vec![actor(), first];
            match mode {
                "complete" => {
                    responses.push(deep_json(serde_json::json!([{"id":"2","unread":false}])))
                }
                "duplicate" => {
                    responses.push(deep_json(serde_json::json!([{"id":"1","unread":false}])))
                }
                "forbidden" => responses.push((403, String::new(), String::new())),
                _ => {}
            }
            responses.push(deep_empty());
            let m = mock(responses);
            let provider = Github::connect_at("fixture-only", m.base).unwrap();
            let report = provider.notification_report();
            let expected = match mode {
                "complete" => serde_json::Value::Null,
                "duplicate" => serde_json::json!("duplicate_identity"),
                "wrong_filter" => serde_json::json!("missing_cursor"),
                "hostile" => serde_json::json!("wrong_host"),
                _ => serde_json::json!("forbidden"),
            };
            assert_eq!(report["observations"][0]["failure"], expected);
            assert_eq!(
                report["rows"].as_array().unwrap().len(),
                if mode == "complete" { 2 } else { 1 }
            );
            assert_eq!(report["rows"][0]["unread"], true);
            assert_eq!(report["absence_proven"], false);
            assert_eq!(report["remote_mutation"], false);
            let trace = m.handle.join().unwrap();
            let second = !matches!(mode, "wrong_filter" | "hostile");
            assert_eq!(trace.len(), if second { 4 } else { 3 });
            assert!(trace.iter().all(|line| line.starts_with("GET ")));
            if second {
                assert!(trace[2].contains("is_done=false&per_page=100&page=2"));
            }
        }
    }

    #[test]
    fn notification_done_filter_never_equates_read_absent_or_local_dismissal() {
        let inbox = serde_json::json!([
            {"id":"1","unread":false,"subject":{"title":"private title"}},
            {"id":"2","unread":true}
        ]);
        let done = serde_json::json!([{"id":"3","unread":false},{"id":"2","unread":false}]);
        let m = mock(vec![actor(), deep_json(inbox.clone()), deep_json(done)]);
        let provider = Github::connect_at("fixture-only", m.base).unwrap();
        let report = provider.notification_report();
        assert_eq!(report["rows"][0]["remote_state"], "inbox");
        assert_eq!(report["rows"][0]["unread"], false);
        assert_eq!(report["rows"][1]["remote_state"], "unknown_conflict");
        assert!(report["rows"][1]["unread"].is_null());
        assert_eq!(report["rows"][2]["remote_state"], "done");
        assert!(report["rows"][2]["local_dismissed"].is_null());
        assert_eq!(report["absence_proven"], false);
        assert_eq!(report["remote_mutation"], false);
        assert!(!report.to_string().contains("private title"));
        let trace = m.handle.join().unwrap();
        assert_eq!(trace.len(), 3);
        assert!(trace.iter().all(|line| line.starts_with("GET ")));
        assert!(trace[1].contains("all=true&is_done=false"));
        assert!(trace[2].contains("all=true&is_done=true"));

        let m = mock(vec![
            actor(),
            deep_json(inbox),
            (403, String::new(), String::new()),
        ]);
        let provider = Github::connect_at("fixture-only", m.base).unwrap();
        let report = provider.notification_report();
        assert_eq!(report["rows"].as_array().unwrap().len(), 2);
        assert_eq!(report["observations"][1]["failure"], "forbidden");
        assert_eq!(report["completeness"], "partial");
        assert_eq!(m.handle.join().unwrap().len(), 3);
    }

    #[test]
    fn status_mapping_preserves_first_page() {
        for (status, header, failure) in [
            (401, "", Failure::Unauthorized),
            (403, "", Failure::Forbidden),
            (403, "X-RateLimit-Remaining: 0\r\n", Failure::RateLimited),
            (404, "", Failure::NotFound),
            (429, "", Failure::RateLimited),
            (503, "", Failure::Unavailable),
            (304, "", Failure::CacheMiss),
        ] {
            let m = mock(vec![
                actor(),
                (200, String::new(), rows(1, 100)),
                (status, header.into(), String::new()),
            ]);
            let mut provider = Github::connect_at("fixture-only", m.base).unwrap();
            let scope = provider.scope();
            let inventory = scan(&mut provider, scope, 10);
            assert_eq!(inventory.repositories.len(), 100);
            assert_eq!(inventory.failure, Some(failure));
            assert_eq!(m.handle.join().unwrap().len(), 3);
        }
    }

    #[test]
    fn authenticated_first_page_failure_is_not_empty_success() {
        for (status, header, failure) in [
            (401, "", Failure::Unauthorized),
            (403, "", Failure::Forbidden),
            (403, "X-RateLimit-Remaining: 0\r\n", Failure::RateLimited),
            (404, "", Failure::NotFound),
            (429, "", Failure::RateLimited),
            (503, "", Failure::Unavailable),
        ] {
            let m = mock(vec![actor(), (status, header.into(), String::new())]);
            let mut provider = Github::connect_at("fixture-only", m.base).unwrap();
            let scope = provider.scope();
            let inventory = scan(&mut provider, scope.clone(), 10);
            assert_eq!(inventory.scope, scope);
            assert_eq!(inventory.failure, Some(failure));
            assert_eq!(inventory.pages, 0);
            assert!(inventory.repositories.is_empty());
            assert!(!inventory.complete());
            let report = inventory.json();
            assert_eq!(report["completeness"], "partial");
            assert_eq!(report["warnings"], serde_json::json!([failure]));
            assert_eq!(report["remote_mutation"], false);
            let trace = m.handle.join().unwrap();
            assert_eq!(trace.len(), 2);
            assert_eq!(trace[0], "GET /user HTTP/1.1");
            assert!(trace[1].starts_with("GET /user/repos?"));
            assert!(trace[1].contains("page=1"));
        }
    }

    #[test]
    fn hostile_links_and_redirects_are_not_followed() {
        for (status, headers, expected) in [
            (200, "Link: <https://example.invalid/user/repos?page=2>; rel=\"next\"\r\n", Failure::WrongHost),
            (200, "Link: <{origin}/user/repos?affiliation=owner&per_page=100&sort=full_name&direction=asc&page=9>; rel=\"next\"\r\n", Failure::MissingCursor),
            (302, "Location: https://example.invalid/steal\r\n", Failure::WrongHost)
        ] {
            let m = mock(vec![actor(), (status, headers.into(), rows(1,1))]);
            let mut provider = Github::connect_at("fixture-only", m.base).unwrap();
            let scope = provider.scope();
            let result = scan(&mut provider, scope, 10);
            assert_eq!(result.failure, Some(expected));
            assert_eq!(result.repositories.len(), usize::from(status == 200));
            assert_eq!(m.handle.join().unwrap().len(), 2);
        }
    }

    #[test]
    fn malformed_data_and_scope_mismatch() {
        let m = mock(vec![actor(), (200, String::new(), "{broken".into())]);
        let mut provider = Github::connect_at("fixture-only", m.base).unwrap();
        let scope = provider.scope();
        let mut wrong = scope.clone();
        wrong.selection = 99;
        assert_eq!(
            scan(&mut provider, wrong, 10).failure,
            Some(Failure::Forbidden)
        );
        assert_eq!(
            scan(&mut provider, scope, 10).failure,
            Some(Failure::Malformed)
        );
        assert_eq!(m.handle.join().unwrap().len(), 2);
    }

    #[test]
    fn omitted_or_invalid_archived_field_fails_closed() {
        for archived in [
            None,
            Some(serde_json::Value::Null),
            Some(serde_json::json!("false")),
        ] {
            let mut row = serde_json::json!({
                "id": 1, "full_name": "fixture/r1", "fork": false
            });
            if let Some(value) = archived {
                row["archived"] = value;
            }
            let m = mock(vec![
                actor(),
                (200, String::new(), serde_json::json!([row]).to_string()),
            ]);
            let mut provider = Github::connect_at("fixture-only", m.base).unwrap();
            let scope = provider.scope();
            let result = scan(&mut provider, scope, 10);
            assert_eq!(result.failure, Some(Failure::Malformed));
            assert!(result.repositories.is_empty());
            assert!(!result.complete());
            assert_eq!(m.handle.join().unwrap().len(), 2);
        }
    }

    #[test]
    fn real_http_inventory_sizes() {
        for count in [0, 1, 100, 1000] {
            let mut responses = vec![actor()];
            let mut start = 1;
            loop {
                let size = (count + 1 - start).min(100);
                responses.push((200, String::new(), rows(start, size)));
                start += size;
                if size < 100 {
                    break;
                }
            }
            let requests = responses.len();
            let m = mock(responses);
            let mut provider = Github::connect_at("fixture-only", m.base).unwrap();
            let scope = provider.scope();
            let result = scan(&mut provider, scope, 20);
            assert!(result.complete());
            assert_eq!(result.repositories.len(), count as usize);
            assert_eq!(m.handle.join().unwrap().len(), requests);
            assert_eq!(
                result.json()["repositories"].as_array().unwrap().len(),
                count as usize
            );
        }
    }

    #[test]
    fn duplicate_next_link_and_repeated_page_preserve_evidence() {
        let link = "Link: <{origin}/user/repos?affiliation=owner&per_page=100&sort=full_name&direction=asc&page=2>; rel=\"next\"\r\n";
        let m = mock(vec![actor(), (200, format!("{link}{link}"), rows(1, 1))]);
        let mut provider = Github::connect_at("fixture-only", m.base).unwrap();
        let scope = provider.scope();
        let result = scan(&mut provider, scope, 10);
        assert_eq!(result.failure, Some(Failure::MissingCursor));
        assert_eq!(result.repositories.len(), 1);
        assert_eq!(m.handle.join().unwrap().len(), 2);

        let m = mock(vec![
            actor(),
            (200, String::new(), rows(1, 100)),
            (200, String::new(), rows(1, 1)),
        ]);
        let mut provider = Github::connect_at("fixture-only", m.base).unwrap();
        let scope = provider.scope();
        let result = scan(&mut provider, scope, 10);
        assert_eq!(result.failure, Some(Failure::DuplicateIdentity));
        assert_eq!(result.repositories.len(), 100);
        assert_eq!(m.handle.join().unwrap().len(), 3);
    }

    #[test]
    fn renamed_identity_and_cancellation_have_bounded_http_traces() {
        let renamed = rows(1, 1).replace("fixture/r1", "fixture/renamed");
        let m = mock(vec![
            actor(),
            (200, String::new(), rows(1, 100)),
            (200, String::new(), renamed),
        ]);
        let mut provider = Github::connect_at("fixture-only", m.base).unwrap();
        let scope = provider.scope();
        let result = scan(&mut provider, scope, 10);
        assert_eq!(result.failure, Some(Failure::DuplicateIdentity));
        assert_eq!(result.repositories.len(), 100);
        assert_eq!(
            result.repositories[&RepoId::new("github.com", 1).unwrap()].path,
            "fixture/r1"
        );
        let trace = m.handle.join().unwrap();
        assert_eq!(trace.len(), 3);
        assert!(trace[1].contains("page=1"));
        assert!(trace[2].contains("page=2"));

        let m = mock(vec![actor(), (200, String::new(), rows(1, 100))]);
        let mut provider = Github::connect_at("fixture-only", m.base).unwrap();
        let scope = provider.scope();
        let mut session = crate::inventory::ScanSession::new(&mut provider, scope);
        assert_eq!(session.advance(1).repositories.len(), 100);
        session.cancel();
        assert!(!session.is_paused());
        assert_eq!(session.advance(10).failure, Some(Failure::Cancelled));
        let result = session.finish();
        assert_eq!(result.repositories.len(), 100);
        assert!(!result.complete());
        assert_eq!(provider.request_progress().attempted, 2);
        let trace = m.handle.join().unwrap();
        assert_eq!(trace.len(), 2);
        assert!(trace[1].contains("page=1"));
    }

    #[test]
    fn full_page_without_link_probes_terminal_page() {
        let m = mock(vec![
            actor(),
            (200, String::new(), rows(1, 100)),
            (200, String::new(), "[]".into()),
        ]);
        let mut provider = Github::connect_at("fixture-only", m.base).unwrap();
        let scope = provider.scope();
        let inventory = scan(&mut provider, scope, 10);
        assert!(inventory.complete());
        assert_eq!(inventory.repositories.len(), 100);
        assert_eq!(m.handle.join().unwrap().len(), 3);
    }

    #[test]
    fn forge_observation_get_only_and_asset_identity_revalidated() {
        let identity = (
            200,
            String::new(),
            r#"{"id":42,"full_name":"fixture/repo","has_wiki":true}"#.into(),
        );
        let releases = (200, String::new(), r#"[{"id":7,"tag_name":"v1","name":"Fixture","body":null,"draft":false,"prerelease":false,"assets":[]}]"#.into());
        let assets = (
            200,
            String::new(),
            r#"[{"id":9,"name":"fixture.zip","size":12,"digest":null,"state":"uploaded"}]"#.into(),
        );
        let issues = (
            200,
            String::new(),
            r#"[{"id":11,"number":1,"title":"Fixture","body":null,"state":"open"}]"#.into(),
        );
        let m = mock(vec![
            actor(),
            identity.clone(),
            releases.clone(),
            assets.clone(),
            issues.clone(),
            deep_empty(),
            releases,
            assets,
            issues,
            deep_empty(),
            identity,
        ]);
        let client = Github::connect_at("fixture-only", m.base).unwrap();
        let repo = RepoId::new("github.com", 42).unwrap();
        let result = client.forge_observation(&repo, "fixture/repo").unwrap();
        assert_eq!(result.releases[0].assets[0].id, 9);
        assert_eq!(result.issues_and_pulls[0].number, 1);
        assert!(result.has_wiki);
        assert!(!result.complete_backup);
        assert!(result.omitted.contains(&"release asset bytes"));
        let trace = m.handle.join().unwrap();
        assert_eq!(trace.len(), 11);
        assert!(trace.iter().all(|line| line.starts_with("GET ")));
        assert!(trace[3].starts_with("GET /repos/fixture/repo/releases/7/assets?"));
        assert_eq!(&trace[2..6], &trace[6..10]);
    }

    fn nested_forge_responses() -> Vec<(u16, String, String)> {
        let identity = deep_json(serde_json::json!({
            "id":42,"full_name":"fixture/repo","has_wiki":false
        }));
        let issue = deep_json(serde_json::json!([{
            "id":11,"number":1,"title":"Fixture","state":"open","pull_request":{}
        }]));
        let mut comments = deep_json(serde_json::json!([{
            "id":81,"issue_url":"https://api.github.com/repos/fixture/repo/issues/1",
            "body":"first"
        }]));
        comments.1 = "Link: <{origin}/repositories/42/issues/1/comments?per_page=100&page=2>; rel=\"next\"\r\n".into();
        let later = deep_json(serde_json::json!([{
            "id":82,"issue_url":"https://api.github.com/repos/fixture/repo/issues/1",
            "body":"later"
        }]));
        let reviews = deep_json(serde_json::json!([{
            "id":91,"pull_request_url":"https://api.github.com/repos/fixture/repo/pulls/1",
            "body":"review","state":"COMMENTED"
        }]));
        let inline = deep_json(serde_json::json!([{
            "id":92,"pull_request_url":"https://api.github.com/repos/fixture/repo/pulls/1",
            "body":"inline","pull_request_review_id":91
        },{
            "id":93,"pull_request_url":"https://api.github.com/repos/fixture/repo/pulls/1",
            "body":"reply","pull_request_review_id":91
        }]));
        let detail = deep_json(serde_json::json!({
            "id":101,"number":1,"state":"open","merged":false,"draft":false,
            "base":{"repo":{"id":42},"sha":"b".repeat(40),"ref":"main"},
            "head":{"sha":"a".repeat(40),"ref":"feature","repo":{"id":43}},
            "commits":1,"changed_files":1
        }));
        let commit_rows = deep_json(serde_json::json!([{
            "sha":"a".repeat(40),
            "commit":{"message":"fixture commit","tree":{"sha":"d".repeat(40)},
                "author":{"name":"fixture","email":"fixture@example.invalid","date":"2026-01-01T00:00:00Z"},
                "committer":{"name":"fixture","email":"fixture@example.invalid","date":"2026-01-01T00:00:00Z"}},
            "parents":[{"sha":"b".repeat(40)}]
        }]));
        let file_rows = deep_json(serde_json::json!([{
            "sha":"c".repeat(40),"filename":"fixture.txt","status":"added",
            "additions":1,"deletions":0,"changes":1,"patch":"@@ -0,0 +1 @@\n+fixture"
        }]));
        let thread = |next: bool, id: &str| {
            deep_json(serde_json::json!({"data":{"repository":{
                "fullDatabaseId":"42","nameWithOwner":"fixture/repo","pullRequest":{
                    "fullDatabaseId":"101","number":1,"headRefOid":"a".repeat(40),
                    "state":"OPEN","isDraft":false,"reviewThreads":{
                        "totalCount":2,"nodes":[{"id":id,"isResolved":!next,"isOutdated":false}],
                        "pageInfo":{"hasNextPage":next,"endCursor":"cursor-1"}
                    }
                }
            }}}))
        };
        let membership = |id: &str, next: bool, total: u64, ids: &[u64]| {
            let nodes: Vec<_> = ids
                .iter()
                .map(|id| {
                    serde_json::json!({
                        "fullDatabaseId":id.to_string(),"pullRequest":{"fullDatabaseId":"101"}
                    })
                })
                .collect();
            deep_json(serde_json::json!({"data":{"node":{
                "id":id,"isResolved":id=="thread-2","isOutdated":false,
                "repository":{"fullDatabaseId":"42"},
                "pullRequest":{"fullDatabaseId":"101","number":1,"headRefOid":"a".repeat(40),
                    "state":"OPEN","isDraft":false},
                "comments":{"totalCount":total,"nodes":nodes,
                    "pageInfo":{"hasNextPage":next,"endCursor":"comment-cursor"}}
            }}}))
        };
        let pass = vec![
            deep_empty(),
            issue,
            comments,
            later,
            reviews,
            inline,
            detail,
            commit_rows,
            file_rows,
            thread(true, "thread-1"),
            thread(false, "thread-2"),
            membership("thread-1", true, 2, &[92]),
            membership("thread-1", false, 2, &[93]),
            membership("thread-2", false, 0, &[]),
        ];
        let mut responses = vec![actor(), identity.clone()];
        responses.extend(pass.clone());
        responses.extend(pass);
        responses.push(identity);
        responses
    }

    #[test]
    fn nested_forge_request_budget_stops_at_each_acquisition_boundary() {
        let all = nested_forge_responses();
        assert_eq!(all.len(), 31);
        let repo = RepoId::new("github.com", 42).unwrap();
        for limit in [5, 10, 12, 14, 16, 20, 30] {
            let m = mock(all[..limit].to_vec());
            let client = Github::connect_at_with_limits(
                "fixture-only",
                m.base,
                RequestLimits {
                    max_requests: limit,
                    max_duration: Duration::from_secs(30),
                },
            )
            .unwrap();
            assert!(matches!(
                client.forge_observation(&repo, "fixture/repo"),
                Err(Failure::RequestBudget)
            ));
            assert_eq!(client.request_progress().attempted, limit);
            assert_eq!(
                client.request_progress().stopped,
                Some(Failure::RequestBudget)
            );
            assert!(matches!(
                client.forge_observation(&repo, "fixture/repo"),
                Err(Failure::RequestBudget)
            ));
            assert_eq!(client.request_progress().attempted, limit);
            let trace = m.handle.join().unwrap();
            assert_eq!(trace.len(), limit);
            assert!(trace
                .iter()
                .all(|line| { line.starts_with("GET ") || line == "POST /graphql HTTP/1.1" }));
        }
    }

    #[test]
    fn forge_discussions_paginate_and_bind_parent_without_following_links() {
        let m = mock(nested_forge_responses());
        let client = Github::connect_at("fixture-only", m.base).unwrap();
        let repo = RepoId::new("github.com", 42).unwrap();
        let result = client.forge_observation(&repo, "fixture/repo").unwrap();
        assert_eq!(result.discussions[0].comments.len(), 2);
        assert_eq!(result.discussions[0].reviews[0]["id"], 91);
        assert_eq!(result.discussions[0].review_comments[0]["id"], 92);
        let trace = m.handle.join().unwrap();
        let threads = result.discussions[0].thread_snapshot.as_ref().unwrap();
        assert_eq!(threads.threads.len(), 2);
        assert!(!threads.threads[0].resolved);
        assert!(threads.threads[1].resolved);
        assert_eq!(
            threads.threads[0].comment_ids.as_deref(),
            Some(&[92, 93][..])
        );
        assert_eq!(threads.threads[1].comment_ids.as_deref(), Some(&[][..]));
        let detail = threads.detail.as_ref().unwrap();
        assert_eq!(detail.commits, vec!["a".repeat(40)]);
        assert_eq!(detail.files[0].filename, "fixture.txt");
        assert_eq!(
            detail.files[0].patch.as_deref(),
            Some("@@ -0,0 +1 @@\n+fixture")
        );
        assert_eq!(
            detail.commit_metadata.as_ref().unwrap()[0].commit.message,
            "fixture commit"
        );
        assert_eq!(trace.len(), 31);
        assert_eq!(&trace[2..16], &trace[16..30]);
        assert!(trace[5].contains("/repos/fixture/repo/issues/1/comments?per_page=100&page=2"));
        assert_eq!(
            trace
                .iter()
                .filter(|line| line.starts_with("POST /graphql "))
                .count(),
            10
        );
    }

    #[test]
    fn changed_discussion_refuses_backup_before_staging_or_keys() {
        let repo = RepoId::new("github.com", 42).unwrap();
        let identity = deep_json(serde_json::json!({
            "id":42,"full_name":"fixture/repo","has_wiki":false
        }));
        let issue = deep_json(serde_json::json!([{
            "id":11,"number":1,"title":"Fixture","state":"open"
        }]));
        let comment = |body: &str| {
            deep_json(serde_json::json!([{
                "id":81,"issue_url":"https://api.github.com/repos/fixture/repo/issues/1",
                "body":body
            }]))
        };
        let m = mock(vec![
            actor(),
            identity,
            deep_empty(),
            issue.clone(),
            comment("original"),
            deep_empty(),
            issue,
            comment("edited"),
        ]);
        let provider = Github::connect_at("fixture-only", m.base).unwrap();
        let root = tempfile::tempdir().unwrap();
        let dest = root.path().join("capture");
        assert_eq!(
            crate::backup_transaction::capture_forge_report(
                [43; 32],
                (&dest, root.path(), root.path()),
                (&provider, &repo, "fixture/repo"),
                |_, _| panic!("changed discussion must not save keys"),
                |_| panic!("changed discussion must not load keys"),
            ),
            Err(crate::backup_stream::StreamError::Recovery)
        );
        assert!(!dest.exists());
        assert_eq!(std::fs::read_dir(root.path()).unwrap().count(), 0);
        let trace = m.handle.join().unwrap();
        assert_eq!(trace.len(), 8);
        assert_eq!(&trace[2..5], &trace[5..8]);
    }

    #[test]
    fn forge_discussions_reject_hostile_links_and_wrong_parent() {
        let repo = RepoId::new("github.com", 42).unwrap();
        for hostile in [false, true] {
            let identity = deep_json(serde_json::json!({
                "id":42,"full_name":"fixture/repo","has_wiki":false
            }));
            let issue = deep_json(serde_json::json!([{
                "id":11,"number":1,"title":"Fixture","state":"open"
            }]));
            let mut comments = deep_json(serde_json::json!([{
                "id":81,"issue_url":"https://api.github.com/repos/fixture/repo/issues/9",
                "body":"wrong parent"
            }]));
            if hostile {
                comments.1 = "Link: <https://example.invalid/next>; rel=\"next\"\r\n".into();
            }
            let m = mock(vec![actor(), identity, deep_empty(), issue, comments]);
            let client = Github::connect_at("fixture-only", m.base).unwrap();
            let expected = if hostile {
                Failure::WrongHost
            } else {
                Failure::Malformed
            };
            assert!(matches!(
                client.forge_observation(&repo, "fixture/repo"),
                Err(error) if error == expected
            ));
            assert_eq!(m.handle.join().unwrap().len(), 5);
        }
    }

    #[test]
    fn malformed_pull_discussion_parent_stops_before_nested_requests() {
        let repo = RepoId::new("github.com", 42).unwrap();
        let identity = deep_json(serde_json::json!({
            "id":42,"full_name":"fixture/repo","has_wiki":false
        }));
        let issue = deep_json(serde_json::json!([{
            "id":11,"number":1,"title":"Fixture","state":"open","pull_request":{}
        }]));
        let wrong_issue = deep_json(serde_json::json!([{
            "id":81,"issue_url":"https://api.github.com/repos/fixture/repo/issues/9",
            "body":"wrong parent"
        }]));
        let wrong_review = deep_json(serde_json::json!([{
            "id":82,"pull_request_url":"https://api.github.com/repos/fixture/repo/pulls/9",
            "body":"wrong parent"
        }]));
        for family in 0..3 {
            let mut responses = vec![actor(), identity.clone(), deep_empty(), issue.clone()];
            if family == 0 {
                responses.push(wrong_issue.clone());
            } else {
                responses.push(deep_empty());
                if family == 2 {
                    responses.push(deep_empty());
                }
                responses.push(wrong_review.clone());
            }
            let expected = responses.len();
            let m = mock(responses);
            let client = Github::connect_at("fixture-only", m.base).unwrap();
            assert!(matches!(
                client.forge_observation(&repo, "fixture/repo"),
                Err(Failure::Malformed)
            ));
            assert_eq!(client.request_progress().attempted, expected);
            let trace = m.handle.join().unwrap();
            assert_eq!(trace.len(), expected);
            assert!(trace.iter().all(|line| line.starts_with("GET ")));
        }
    }

    #[test]
    fn changed_forge_metadata_refuses_capture_before_key_persistence() {
        let repo = RepoId::new("github.com", 42).unwrap();
        let identity = deep_json(serde_json::json!({
            "id":42,"full_name":"fixture/repo","has_wiki":false
        }));
        let release = deep_json(serde_json::json!([{
            "id":7,"tag_name":"v1","name":"Fixture","body":"original",
            "draft":false,"prerelease":false,"assets":[]
        }]));
        let asset = deep_json(serde_json::json!([{
            "id":9,"name":"fixture.zip","size":12,"digest":null,"state":"uploaded"
        }]));
        let issue = deep_json(serde_json::json!([{
            "id":11,"number":1,"title":"Fixture","body":"original","state":"open"
        }]));
        for changed in 0..3 {
            let mut repeat = [release.clone(), asset.clone(), issue.clone()];
            let mut value: serde_json::Value = serde_json::from_str(&repeat[changed].2).unwrap();
            match changed {
                0 => value[0]["body"] = "edited".into(),
                1 => value[0]["size"] = 13.into(),
                _ => value[0]["state"] = "closed".into(),
            }
            repeat[changed].2 = value.to_string();
            let m = mock(vec![
                actor(),
                identity.clone(),
                release.clone(),
                asset.clone(),
                issue.clone(),
                deep_empty(),
                repeat[0].clone(),
                repeat[1].clone(),
                repeat[2].clone(),
                deep_empty(),
            ]);
            let provider = Github::connect_at("fixture-only", m.base).unwrap();
            let root = tempfile::tempdir().unwrap();
            let dest = root.path().join("capture");
            assert_eq!(
                crate::backup_transaction::capture_forge_report(
                    [37; 32],
                    (&dest, root.path(), root.path()),
                    (&provider, &repo, "fixture/repo"),
                    |_, _| panic!("changed metadata must not persist keys"),
                    |_| panic!("changed metadata must not load keys"),
                ),
                Err(crate::backup_stream::StreamError::Recovery)
            );
            assert!(!dest.exists());
            assert_eq!(std::fs::read_dir(root.path()).unwrap().count(), 0);
            let trace = m.handle.join().unwrap();
            assert_eq!(trace.len(), 10);
            assert_eq!(&trace[2..6], &trace[6..10]);
            assert!(trace.iter().all(|line| line.starts_with("GET ")));
        }
    }

    #[test]
    fn prior_capture_claim_refuses_both_provider_paths_before_network() {
        use crate::backup_stream::StreamError;
        let m = mock(vec![actor()]);
        let provider = Github::connect_at("fixture-only", m.base).unwrap();
        let repo = RepoId::new("github.com", 42).unwrap();
        let root = tempfile::tempdir().unwrap();
        let dest = root.path().join("capture");
        let snapshot = [32; 32];
        let claim = root
            .path()
            .join(format!("repotidy-capture-{}", "20".repeat(32)));
        std::fs::create_dir(&claim).unwrap();
        let paths = (dest.as_path(), root.path(), root.path());
        let save = |_: &[u8; 32], _: &[u8; 32]| panic!("must not persist keys");
        let load = |_: &[u8; 32]| panic!("must not load keys");
        assert_eq!(
            crate::backup_transaction::capture_forge_report(
                snapshot,
                paths,
                (&provider, &repo, "fixture/repo"),
                save,
                load,
            ),
            Err(StreamError::Exists)
        );
        assert_eq!(
            crate::backup_transaction::capture_release_report(
                snapshot,
                paths,
                (&provider, &repo, "fixture/repo", 7),
                save,
                load,
            ),
            Err(StreamError::Exists)
        );
        assert!(!dest.exists());
        assert_eq!(std::fs::read_dir(&claim).unwrap().count(), 0);
        assert_eq!(std::fs::read_dir(root.path()).unwrap().count(), 1);
        std::fs::remove_dir(&claim).unwrap();
        let acquisition = root
            .path()
            .join(format!("repotidy-acquire-{}", "20".repeat(32)));
        std::fs::create_dir(&acquisition).unwrap();
        assert_eq!(
            crate::backup_transaction::capture_forge_report(
                snapshot,
                paths,
                (&provider, &repo, "fixture/repo"),
                save,
                load,
            ),
            Err(StreamError::Exists)
        );
        assert_eq!(
            crate::backup_transaction::capture_release_report(
                snapshot,
                paths,
                (&provider, &repo, "fixture/repo", 7),
                save,
                load,
            ),
            Err(StreamError::Exists)
        );
        assert!(!dest.exists());
        assert_eq!(std::fs::read_dir(&acquisition).unwrap().count(), 0);
        assert_eq!(std::fs::read_dir(root.path()).unwrap().count(), 1);
        assert_eq!(m.handle.join().unwrap().len(), 1);
    }

    #[test]
    fn malformed_forge_provider_observation_never_stages_or_persists_keys() {
        let repo = RepoId::new("github.com", 42).unwrap();
        for issue in [
            serde_json::json!({"id":11,"number":1,"title":"fixture","state":"unknown"}),
            serde_json::json!({"id":11,"number":1,"title":"fixture","state":"open","pull_request":true}),
        ] {
            let m = mock(vec![
                actor(),
                (
                    200,
                    String::new(),
                    r#"{"id":42,"full_name":"fixture/repo","has_wiki":false}"#.into(),
                ),
                (200, String::new(), "[]".into()),
                (200, String::new(), serde_json::json!([issue]).to_string()),
            ]);
            let provider = Github::connect_at("fixture-only", m.base).unwrap();
            let root = tempfile::tempdir().unwrap();
            let dest = root.path().join("capture");
            let result = crate::backup_transaction::capture_forge_report(
                [31; 32],
                (&dest, root.path(), root.path()),
                (&provider, &repo, "fixture/repo"),
                |_, _| panic!("malformed observation must not persist keys"),
                |_| panic!("malformed observation must not load keys"),
            );
            assert!(result.is_err());
            assert!(!dest.exists());
            assert_eq!(std::fs::read_dir(root.path()).unwrap().count(), 0);
            let trace = m.handle.join().unwrap();
            assert_eq!(trace.len(), 4);
            assert!(trace.iter().all(|line| line.starts_with("GET ")));
        }
    }

    #[test]
    fn acquired_forge_metadata_is_encrypted_and_rehearsed_without_plaintext_output() {
        use crate::backup_stream::StreamError;
        let identity = (
            200,
            String::new(),
            r#"{"id":42,"full_name":"fixture/repo","has_wiki":true}"#.into(),
        );
        let releases = (200, String::new(), "[]".into());
        let issues = (
            200,
            String::new(),
            r#"[{"id":11,"number":1,"title":"fixture-private-title","body":null,"state":"open"}]"#
                .into(),
        );
        let m = mock(vec![
            actor(),
            identity.clone(),
            releases.clone(),
            issues.clone(),
            deep_json(serde_json::json!([{
                "id":81,"issue_url":"https://api.github.com/repos/fixture/repo/issues/1",
                "body":"fixture-private-comment"
            }])),
            releases,
            issues,
            deep_json(serde_json::json!([{
                "id":81,"issue_url":"https://api.github.com/repos/fixture/repo/issues/1",
                "body":"fixture-private-comment"
            }])),
            identity,
        ]);
        let provider = Github::connect_at("fixture-only", m.base.clone()).unwrap();
        let repo = RepoId::new("github.com", 42).unwrap();
        let root = tempfile::tempdir().unwrap();
        let dest = root.path().join("capture");
        let keys = std::cell::RefCell::new(BTreeMap::new());
        let save = |id: &[u8; 32], key: &[u8; 32]| {
            keys.borrow_mut().insert(*id, zeroize::Zeroizing::new(*key));
            Ok(())
        };
        let load = |id: &[u8; 32]| {
            keys.borrow()
                .get(id)
                .map(|key| zeroize::Zeroizing::new(**key))
                .ok_or(StreamError::Recovery)
        };
        let report = crate::backup_transaction::capture_forge_report(
            [23; 32],
            (&dest, root.path(), root.path()),
            (&provider, &repo, "fixture/repo"),
            save,
            load,
        )
        .unwrap();
        assert_eq!(report["provider_acquisition_observed_this_session"], true);
        assert_eq!(report["selected_forge_metadata_structure_verified"], true);
        assert_eq!(report["retention_authorized"], false);
        assert!(!report.to_string().contains("fixture-private-title"));
        assert!(!report.to_string().contains("fixture-private-comment"));
        for entry in std::fs::read_dir(&dest).unwrap() {
            let entry = entry.unwrap();
            let bytes = std::fs::read(entry.path()).unwrap();
            assert!(!bytes
                .windows(b"fixture-private-title".len())
                .any(|w| w == b"fixture-private-title"));
            assert!(!bytes
                .windows(b"fixture-private-comment".len())
                .any(|w| w == b"fixture-private-comment"));
        }
        assert_eq!(std::fs::read_dir(root.path()).unwrap().count(), 2);
        let trace = m.handle.join().unwrap();
        assert_eq!(trace.len(), 9);
        assert!(trace.iter().all(|line| line.starts_with("GET ")));
    }

    #[test]
    fn policy_get_only_preserves_app_binding_and_permission_failure() {
        let m = mock(vec![
            actor(),
            (200, String::new(), r#"{"required_status_checks":{"contexts":["native"],"checks":[{"context":"native","app_id":7}]}}"#.into()),
            (200, String::new(), r#"[{"type":"required_status_checks","parameters":{"required_status_checks":[{"context":"security","integration_id":8}]}}]"#.into()),
        ]);
        let client = Github::connect_at("fixture-only", m.base).unwrap();
        let policy = client
            .required_policy("fixture/repo", "release/main")
            .unwrap();
        assert_eq!(policy.requirements.len(), 2);
        assert_eq!(policy.requirements[0].app_id, Some(7));
        assert_eq!(policy.requirements[1].app_id, Some(8));
        let trace = m.handle.join().unwrap();
        assert_eq!(trace.len(), 3);
        assert!(trace[1].contains("release%2Fmain/protection"));
        assert!(trace[2].contains("release%2Fmain"));
        let m = mock(vec![actor(), (403, String::new(), String::new())]);
        let client = Github::connect_at("fixture-only", m.base).unwrap();
        assert!(matches!(
            client.required_policy("fixture/repo", "main"),
            Err(Failure::Forbidden)
        ));
        assert_eq!(m.handle.join().unwrap().len(), 2);
    }

    fn bound_policy_pr() -> (u16, String, String) {
        (200, String::new(), serde_json::json!({
            "id":501,"number":1,"user":{"id":9},"state":"open","merged":false,"draft":false,
            "mergeable":true,"base":{"ref":"main","sha":"b".repeat(40),"repo":{"id":42,"full_name":"fixture/repo"}},
            "head":{"sha":"a".repeat(40),"repo":null}
        }).to_string())
    }

    fn bound_policy_responses(app: u64, changed: bool) -> Vec<(u16, String, String)> {
        let policy = (200, String::new(), r#"{"required_status_checks":{"contexts":["native"],"checks":[{"context":"native","app_id":7}]}}"#.into());
        let rules = (200, String::new(), "[]".into());
        let final_policy = if changed {
            (200, String::new(), r#"{"required_status_checks":{"contexts":["native"],"checks":[{"context":"native","app_id":8}]}}"#.into())
        } else {
            policy.clone()
        };
        let check = (200, String::new(), serde_json::json!({"total_count":1,"check_runs":[
            {"id":1,"name":"native","app":{"id":app},"head_sha":"a".repeat(40),"status":"completed","conclusion":"success"}
        ]}).to_string());
        let mut responses = vec![
            pr_actor(),
            bound_policy_pr(),
            bound_policy_pr(),
            policy,
            rules.clone(),
            check,
            evidence_status(),
            final_policy,
            rules,
        ];
        if !changed {
            responses.push(bound_policy_pr());
        }
        responses
    }

    #[test]
    fn required_head_policy_rechecks_identity_app_and_policy() {
        use crate::Evidence;
        for (app, changed, expected) in [
            (7, false, Some(Evidence::Pass)),
            (8, false, Some(Evidence::Unknown)),
            (7, true, None),
        ] {
            let m = mock(bound_policy_responses(app, changed));
            let client = Github::connect_at("fixture-only", m.base).unwrap();
            let pr = client
                .pull_detail("fixture/repo", 1, &client.scope().actor)
                .unwrap();
            let evidence = client.required_head_evidence(&pr);
            if let Some(expected) = expected {
                let evidence = evidence.unwrap();
                assert_eq!(evidence.required_head_checks, expected);
                assert_eq!(evidence.base_sha, "b".repeat(40));
                assert!(!evidence.merge_authorized);
            } else {
                assert!(matches!(evidence, Err(Failure::EvidenceChanged)));
            }
            let trace = m.handle.join().unwrap();
            assert!(trace.iter().all(|line| line.starts_with("GET ")));
            assert_eq!(trace.len(), if changed { 9 } else { 10 });
        }
    }

    #[test]
    fn required_head_policy_refuses_drift_from_discovered_base() {
        let mut initial: serde_json::Value = serde_json::from_str(&bound_policy_pr().2).unwrap();
        initial["head"]["ref"] = "feature".into();
        initial["head"]["repo"] = serde_json::json!({"id":43});
        for (section, field, value) in [
            ("base", "ref", serde_json::json!("other")),
            ("base", "sha", serde_json::json!("c".repeat(40))),
            ("head", "ref", serde_json::json!("other")),
            ("head", "repo", serde_json::json!({"id":44})),
            ("head", "repo", serde_json::Value::Null),
        ] {
            let mut changed = initial.clone();
            changed[section][field] = value;
            let m = mock(vec![
                pr_actor(),
                deep_json(initial.clone()),
                deep_json(changed),
            ]);
            let client = Github::connect_at("fixture-only", m.base).unwrap();
            let pr = client
                .pull_detail("fixture/repo", 1, &client.scope().actor)
                .unwrap();
            assert!(pr.stack_binding.is_some());
            assert!(matches!(
                client.required_head_evidence(&pr),
                Err(Failure::EvidenceChanged)
            ));
            let trace = m.handle.join().unwrap();
            assert_eq!(trace.len(), 3);
            assert!(trace.iter().all(|line| line.starts_with("GET ")));
        }
    }

    #[test]
    fn required_head_report_is_partial_and_target_bound() {
        let m = mock(bound_policy_responses(7, false));
        let client = Github::connect_at("fixture-only", m.base).unwrap();
        let report = client.required_head_report("fixture/repo", 42, 1).unwrap();
        assert_eq!(report["required_head_checks"], "pass");
        assert_eq!(report["completeness"], "partial");
        assert_eq!(report["merge_authorized"], false);
        assert_eq!(report["resolved_threads_known"], false);
        assert_eq!(report["remote_mutation"], false);
        assert_eq!(report["url"], "https://github.com/fixture/repo/pull/1");
        assert_eq!(m.handle.join().unwrap().len(), 10);

        let m = mock(vec![pr_actor(), bound_policy_pr()]);
        let client = Github::connect_at("fixture-only", m.base).unwrap();
        assert!(matches!(
            client.required_head_report("fixture/repo", 43, 1),
            Err(Failure::EvidenceChanged)
        ));
        assert_eq!(m.handle.join().unwrap().len(), 2);
    }

    #[test]
    fn release_asset_acquisition_verifies_exact_bytes_and_refuses_hostile_redirect() {
        let root = tempfile::tempdir().unwrap();
        let digest = ring::digest::digest(&ring::digest::SHA256, b"fixture")
            .as_ref()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>();
        let identity = (
            200,
            String::new(),
            r#"{"id":42,"full_name":"fixture/repo","has_wiki":false}"#.into(),
        );
        let release = (200,String::new(),r#"{"id":7,"tag_name":"v1","draft":false,"prerelease":false,"published_at":"2026-12-01T00:00:00Z"}"#.into());
        let assets = (200,String::new(),serde_json::json!([{"id":9,"name":"fixture.zip","size":7,"digest":format!("sha256:{digest}"),"state":"uploaded"}]).to_string());
        let observations = vec![
            identity.clone(),
            release.clone(),
            assets.clone(),
            release,
            assets,
            identity,
        ];
        let mut trace = vec![actor()];
        trace.extend(observations.clone());
        trace.push((
            200,
            "Content-Type: application/octet-stream\r\n".into(),
            "fixture".into(),
        ));
        trace.extend(observations);
        let m = mock(trace);
        let client = Github::connect_at("fixture-only", m.base.clone()).unwrap();
        let repo = RepoId::new("github.com", 42).unwrap();
        client
            .acquire_release_set(&repo, "fixture/repo", 7, root.path())
            .unwrap();
        assert_eq!(
            std::fs::read(root.path().join("asset-9.bin")).unwrap(),
            b"fixture"
        );
        assert_eq!(m.handle.join().unwrap().len(), 14);
        let m = mock(vec![
            actor(),
            (
                302,
                "Location: http://127.0.0.1:1/secret\r\n".into(),
                String::new(),
            ),
        ]);
        let client = Github::connect_at("fixture-only", m.base.clone()).unwrap();
        let mut bytes = Vec::new();
        assert_eq!(
            client.download_release_asset("fixture/repo", 9, 7, &mut bytes),
            Err(Failure::WrongHost)
        );
        assert!(bytes.is_empty());
        assert_eq!(m.handle.join().unwrap().len(), 2);
        assert!(release_redirect("https://release-assets.githubusercontent.com/github-production-release-asset/1?a=secret").is_ok());
        assert!(release_redirect("https://release-assets.githubusercontent.com.evil.example/github-production-release-asset/1").is_err());
    }

    #[test]
    fn release_asset_stream_never_writes_past_declared_size() {
        for (input, size, expected, written) in [
            (b"abc".as_slice(), 3, Ok(()), b"abc".as_slice()),
            (b"abcd", 3, Err(Failure::EvidenceChanged), b"abc"),
            (b"ab", 3, Err(Failure::EvidenceChanged), b"ab"),
            (b"", 0, Ok(()), b""),
            (b"x", 0, Err(Failure::EvidenceChanged), b""),
        ] {
            let mut output = Vec::new();
            assert_eq!(copy_exact_asset(input, &mut output, size), expected);
            assert_eq!(output, written);
        }
        let m = mock(vec![
            actor(),
            (
                302,
                "Location: https://release-assets.githubusercontent.com/github-production-release-asset/1\r\nLocation: https://example.invalid/steal\r\n".into(),
                String::new(),
            ),
        ]);
        let client = Github::connect_at("fixture-only", m.base.clone()).unwrap();
        let mut output = Vec::new();
        assert_eq!(
            client.download_release_asset("fixture/repo", 9, 3, &mut output),
            Err(Failure::Malformed)
        );
        assert!(output.is_empty());
        assert_eq!(m.handle.join().unwrap().len(), 2);
    }

    #[test]
    fn invalid_release_labels_refuse_download_before_staging_bytes() {
        let repo = RepoId::new("github.com", 42).unwrap();
        let identity = (
            200,
            String::new(),
            r#"{"id":42,"full_name":"fixture/repo","has_wiki":false}"#.into(),
        );
        let release = (
            200,
            String::new(),
            r#"{"id":7,"tag_name":"v1","draft":false,"prerelease":false,"published_at":"2026-12-01T00:00:00Z"}"#.into(),
        );
        for name in ["bad\nname".to_owned(), "x".repeat(1025)] {
            let assets = serde_json::json!([{
                "id":9,"name":name,"size":12,
                "digest":format!("sha256:{}", "a".repeat(64)),"state":"uploaded"
            }]);
            let m = mock(vec![
                actor(),
                identity.clone(),
                release.clone(),
                (200, String::new(), assets.to_string()),
            ]);
            let client = Github::connect_at("fixture-only", m.base).unwrap();
            let root = tempfile::tempdir().unwrap();
            assert_eq!(
                client.acquire_release_set(&repo, "fixture/repo", 7, root.path()),
                Err(Failure::Malformed)
            );
            assert_eq!(std::fs::read_dir(root.path()).unwrap().count(), 0);
            let trace = m.handle.join().unwrap();
            assert_eq!(trace.len(), 4);
            assert!(trace.iter().all(|line| line.starts_with("GET ")));
        }
        let invalid = (
            200,
            String::new(),
            r#"{"id":7,"tag_name":"bad\nv1","draft":false,"prerelease":false,"published_at":"2026-12-01T00:00:00Z"}"#.into(),
        );
        let m = mock(vec![actor(), identity, invalid]);
        let client = Github::connect_at("fixture-only", m.base).unwrap();
        let root = tempfile::tempdir().unwrap();
        assert_eq!(
            client.acquire_release_set(&repo, "fixture/repo", 7, root.path()),
            Err(Failure::Malformed)
        );
        assert_eq!(std::fs::read_dir(root.path()).unwrap().count(), 0);
        assert_eq!(m.handle.join().unwrap().len(), 3);
    }

    #[test]
    fn five_channel_sync_acquires_and_persists_one_product_with_failure_isolation() {
        use crate::obligations::{ReleaseStore, ReleaseSyncRequest};
        let root = tempfile::tempdir().unwrap();
        let db = root.path().join("release.db");
        let product = serde_json::json!({"host":"github.com","provider_id":42});
        let expected = serde_json::json!({"arch":"x64","sha256":"a".repeat(64)});
        let config = serde_json::json!({
            "github":{"product":product,"path":"fixture/repo","release_id":7,
                "asset_id":9,"asset_name":"fixture.zip","tag":"v1.2.3","expected":expected},
            "scoop":{"product":product,"path":"fixture/repo","bucket":"main",
                "package":"fixture","version":"1.2.3","expected":expected},
            "winget":{"product":product,"path":"fixture/repo","package":"Microsoft.WindowsTerminal",
                "version":"1.2.3","expected":expected},
            "brew":{"product":product,"path":"fixture/repo",
                "tap":{"host":"github.com","provider_id":43},"tap_path":"fixture/homebrew-tap",
                "branch":"main","file":"Formula/fixture.rb","version":"1.2.3","expected":expected},
            "crates_io":{"product":product,"package":"fixture","version":"1.2.3",
                "expected_sha256":"a".repeat(64)}
        });
        let request = ReleaseSyncRequest::parse(&serde_json::to_vec(&config).unwrap()).unwrap();
        let identity = deep_json(serde_json::json!({
            "id":42,"full_name":"fixture/repo","has_wiki":false
        }));
        let release = deep_json(serde_json::json!({
            "id":7,"tag_name":"v1.2.3","draft":false,"prerelease":false,
            "published_at":"2026-12-01T00:00:00Z"
        }));
        let assets = deep_json(serde_json::json!([{
            "id":9,"name":"fixture.zip","size":12,"state":"uploaded",
            "digest":format!("sha256:{}", "a".repeat(64))
        }]));
        let scoop_bytes = b"{\"version\":\"1\"}";
        let mut hash = ring::digest::Context::new(&ring::digest::SHA1_FOR_LEGACY_USE_ONLY);
        hash.update(format!("blob {}\0", scoop_bytes.len()).as_bytes());
        hash.update(scoop_bytes);
        let scoop_sha: String = hash
            .finish()
            .as_ref()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        let scoop_entry = deep_json(serde_json::json!({
            "name":"fixture.json","path":"bucket/fixture.json","type":"file","sha":scoop_sha
        }));
        let scoop_blob = deep_json(serde_json::json!({
            "sha":scoop_sha,"size":scoop_bytes.len(),"encoding":"base64",
            "content":"eyJ2ZXJzaW9uIjoiMSJ9"
        }));
        let blob = "b6fc4c620b67d95f953a5c1c1230aaab5db5a1b0";
        let winget_entries = deep_json(serde_json::json!([{
            "name":"Microsoft.WindowsTerminal.installer.yaml",
            "path":"manifests/m/Microsoft/WindowsTerminal/1.2.3/Microsoft.WindowsTerminal.installer.yaml",
            "type":"file","sha":blob
        }]));
        let bytes = deep_json(serde_json::json!({
            "sha":blob,"size":5,"encoding":"base64","content":"aGVsbG8="
        }));
        let tap = deep_json(serde_json::json!({
            "id":43,"full_name":"fixture/homebrew-tap","has_wiki":false
        }));
        let commit = "a".repeat(40);
        let reference = deep_json(serde_json::json!({
            "ref":"refs/heads/main","object":{"type":"commit","sha":commit}
        }));
        let pulls = deep_json(serde_json::json!([{
            "id":71,"number":7,"state":"open",
            "head":{"sha":"b".repeat(40),"ref":"fixture-update"},
            "base":{"sha":commit,"ref":"main"}
        }]));
        let responses = vec![
            actor(),
            identity.clone(),
            release.clone(),
            assets.clone(),
            release,
            assets,
            identity.clone(),
            identity.clone(),
            winget_ref(),
            scoop_entry.clone(),
            scoop_blob.clone(),
            winget_ref(),
            scoop_entry,
            scoop_blob,
            identity.clone(),
            identity.clone(),
            winget_ref(),
            winget_entries.clone(),
            bytes.clone(),
            winget_ref(),
            winget_entries,
            bytes.clone(),
            identity.clone(),
            identity.clone(),
            tap.clone(),
            reference.clone(),
            deep_json(serde_json::json!({
                "path":"Formula/fixture.rb","sha":blob,"type":"file"
            })),
            bytes,
            pulls.clone(),
            deep_json(serde_json::json!([{
                "filename":"Formula/new.rb","previous_filename":"Formula/fixture.rb"
            }])),
            pulls,
            reference,
            tap,
            identity,
        ];
        let registry = serde_json::json!({
            "source":"crates.io_sparse_index","version_record_observed":true,
            "package":"fixture","version":"1.2.3","declared_archive_sha256":"a".repeat(64),
            "yanked":false
        });
        let mut prior_registry = None;
        let mut prior_trace = None;
        for fail_registry in [false, true] {
            let m = mock(responses.clone());
            let provider = Github::connect_at("fixture-only", m.base).unwrap();
            let mut reads = 0;
            let report = ReleaseStore::sync_all_with(&db, &provider, &request, |name, version| {
                assert_eq!((name, version), ("fixture", "1.2.3"));
                reads += 1;
                if fail_registry && reads == 2 {
                    Err(Failure::RateLimited)
                } else {
                    Ok(registry.clone())
                }
            })
            .unwrap();
            assert_eq!(reads, 2);
            assert_eq!(
                report["channels_observed"],
                if fail_registry { 4 } else { 5 }
            );
            assert_eq!(report["submission_authorized"], false);
            assert_eq!(report["remote_mutation"], false);
            if fail_registry {
                assert!(report["rows"][4]["observation"].is_null());
                assert_eq!(report["rows"][4]["failure"], "rate_limited");
            }
            let trace = m.handle.join().unwrap();
            assert_eq!(trace.len(), 34);
            assert_eq!(trace.len(), responses.len());
            assert!(trace.iter().all(|line| line.starts_with("GET ")));
            if let Some(previous) = &prior_trace {
                assert_eq!(&trace, previous);
            } else {
                prior_trace = Some(trace);
            }
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_secs();
            let store = ReleaseStore::open_read_only(&db).unwrap();
            let history = store.queue(&provider.scope(), now).unwrap();
            let rows = history["rows"].as_array().unwrap();
            assert_eq!(rows.len(), 5);
            for channel in [
                crate::obligations::Channel::GitHubReleases,
                crate::obligations::Channel::Scoop,
                crate::obligations::Channel::WinGet,
                crate::obligations::Channel::Homebrew,
                crate::obligations::Channel::CratesIo,
            ] {
                let channel = serde_json::to_value(channel).unwrap();
                let row = rows.iter().find(|row| row["channel"] == channel).unwrap();
                assert_eq!(row["product"], product);
                assert_eq!(row["live_authority"], false);
                assert_eq!(row["installation_verified"], false);
                assert_eq!(row["submission_authorized"], false);
                assert_eq!(row["remote_mutation"], false);
            }
            let registry_row = rows
                .iter()
                .find(|row| row["scope"] == "historical_crate_unverified_storage")
                .unwrap();
            if let Some(previous) = &prior_registry {
                assert_eq!(&registry_row["input_as_of"], previous);
            } else {
                prior_registry = Some(registry_row["input_as_of"].clone());
            }
            let mut other = provider.scope();
            other.selection += 1;
            assert!(store.queue(&other, now).unwrap()["rows"]
                .as_array()
                .unwrap()
                .is_empty());
        }
    }

    #[test]
    fn authenticated_release_observation_reconciles_and_persists_without_authority() {
        use crate::obligations::{Arch, Artifact, GithubReleaseRequest, ReleaseStore};
        let root = tempfile::tempdir().unwrap();
        let db = root.path().join("release.db");
        let identity = deep_json(serde_json::json!({
            "id":42,"full_name":"fixture/repo","has_wiki":false
        }));
        let release = deep_json(serde_json::json!({
            "id":7,"tag_name":"v1","draft":false,"prerelease":false,
            "published_at":"2026-12-01T00:00:00Z"
        }));
        let assets = deep_json(serde_json::json!([{
            "id":9,"name":"fixture.zip","size":12,"state":"uploaded",
            "digest":format!("sha256:{}", "a".repeat(64))
        }]));
        let m = mock(vec![
            actor(),
            identity.clone(),
            release.clone(),
            assets.clone(),
            release,
            assets,
            identity,
        ]);
        let provider = Github::connect_at("fixture-only", m.base).unwrap();
        let request = GithubReleaseRequest {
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
        };
        let live = ReleaseStore::acquire_github(&db, &provider, &request).unwrap();
        assert_eq!(live["decision"]["state"], "published_unverified");
        assert_eq!(live["installation_verified"], false);
        assert_eq!(live["scope"], "github_authenticated_release_metadata");
        assert_eq!(m.handle.join().unwrap().len(), 7);
        let at = live["input_as_of"].as_u64().unwrap();
        let store = ReleaseStore::open_read_only(&db).unwrap();
        let scope = provider.scope();
        let history = store.queue(&scope, at).unwrap();
        assert_eq!(history["rows"][0]["decision"], live["decision"]);
        assert_eq!(
            history["rows"][0]["scope"],
            "historical_github_unverified_storage"
        );
        assert_eq!(history["rows"][0]["live_authority"], false);
        assert_eq!(
            store.queue(&scope, at + 86401).unwrap()["rows"][0]["decision"]["state"],
            "unknown"
        );
        let mut other = scope.clone();
        other.selection += 1;
        assert!(store.queue(&other, at).unwrap()["rows"]
            .as_array()
            .unwrap()
            .is_empty());
        drop(store);
        let conn = rusqlite::Connection::open(&db).unwrap();
        conn.execute("UPDATE github_release_observation SET binding='{}'", [])
            .unwrap();
        drop(conn);
        assert!(ReleaseStore::open_read_only(&db)
            .unwrap()
            .queue(&scope, at)
            .is_err());
    }

    #[test]
    fn release_report_rechecks_asset_inventory() {
        let identity = (
            200,
            String::new(),
            r#"{"id":42,"full_name":"fixture/repo","has_wiki":false}"#.into(),
        );
        let release = (
            200,
            String::new(),
            r#"{"id":7,"tag_name":"v1","draft":false,"prerelease":false,"published_at":"2026-12-01T00:00:00Z"}"#.into(),
        );
        let assets = (
            200,
            String::new(),
            r#"[{"id":9,"name":"fixture.zip","size":12,"digest":null,"state":"uploaded"}]"#.into(),
        );
        let m = mock(vec![
            actor(),
            identity.clone(),
            release.clone(),
            assets.clone(),
            release.clone(),
            assets.clone(),
            identity.clone(),
        ]);
        let client = Github::connect_at("fixture-only", m.base).unwrap();
        let repo = RepoId::new("github.com", 42).unwrap();
        let report = client.release_report(&repo, "fixture/repo", 7).unwrap();
        assert_eq!(report["account_scope"], serde_json::json!(client.scope()));
        assert!(report["observed_at_unix"].as_u64().unwrap() > 0);
        assert_eq!(report["source"], "github_authenticated_release_metadata");
        assert_eq!(report["repository"], serde_json::json!(repo));
        assert_eq!(report["assets"][0]["id"], 9);
        assert_eq!(report["asset_bytes_verified"], false);
        assert_eq!(report["installation_verified"], false);
        assert!(m
            .handle
            .join()
            .unwrap()
            .iter()
            .all(|line| line.starts_with("GET ")));
        let m = mock(vec![
            actor(),
            identity,
            release.clone(),
            assets,
            release,
            (200, String::new(), "[]".into()),
        ]);
        let client = Github::connect_at("fixture-only", m.base).unwrap();
        assert!(matches!(
            client.release_report(&repo, "fixture/repo", 7),
            Err(Failure::EvidenceChanged)
        ));
        assert_eq!(m.handle.join().unwrap().len(), 6);
    }

    #[test]
    fn hostile_provider_title_and_ref_are_inert_in_attention_projection() {
        for (branch, valid) in [
            ("fixture-\u{1b}\u{202e}branch", false),
            ("fixture-$(never-execute)", true),
        ] {
            let mut open = pr_detail(7, 9);
            let mut body: serde_json::Value = serde_json::from_str(&open.2).unwrap();
            body["state"] = "open".into();
            body["merged"] = false.into();
            body["draft"] = true.into();
            body["title"] = "fixture-title-\u{1b}\u{202e}$(never-execute)".into();
            body["base"]["ref"] = "main".into();
            body["base"]["sha"] = "b".repeat(40).into();
            body["head"]["ref"] = branch.into();
            body["head"]["repo"] = serde_json::json!({"id":42});
            open.2 = body.to_string();
            let m = mock(vec![
                pr_actor(),
                search_page(1, false, vec![search_item(7)]),
                open,
            ]);
            let client = Github::connect_at("fixture-only", m.base).unwrap();
            let result = client.attention_queue(10);
            assert_eq!(result["rows"][0]["action"], "draft");
            assert_eq!(result["rows"][0]["merge_authorized"], false);
            assert_eq!(result["remote_mutation"], false);
            assert!(!result.to_string().contains("fixture-title"));
            let binding = &result["rows"][0]["pull"]["stack_binding"];
            if valid {
                assert_eq!(binding["head_ref"], branch);
            } else {
                assert!(binding.is_null());
            }
            let projection = crate::pull_evidence::historical_attention(
                &client.scope(),
                &serde_json::to_vec(&result).unwrap(),
            )
            .unwrap();
            assert_eq!(projection["rows"][0]["current_actor"], "unknown");
            assert_eq!(projection["live_authority"], false);
            assert!(!projection.to_string().contains("never-execute"));
            assert!(!projection.to_string().contains("fixture-title"));
            let trace = m.handle.join().unwrap();
            assert_eq!(trace.len(), 3);
            assert!(trace.iter().all(|line| line.starts_with("GET ")));
            assert_eq!(trace[2], "GET /repos/upstream/project/pulls/7 HTTP/1.1");
            assert!(!trace.iter().any(|line| line.contains("never-execute")));
        }
    }

    #[test]
    fn attention_queue_reopened_stack_preserves_deployment_and_action_provenance() {
        let mut parent: serde_json::Value = serde_json::from_str(&pr_detail(7, 9).2).unwrap();
        parent["state"] = "open".into();
        parent["merged"] = false.into();
        parent["draft"] = true.into();
        parent["base"]["ref"] = "main".into();
        parent["base"]["sha"] = "b".repeat(40).into();
        parent["head"]["ref"] = "parent".into();
        parent["head"]["repo"] = serde_json::json!({"id":41});
        let mut child: serde_json::Value = serde_json::from_str(&pr_detail(8, 9).2).unwrap();
        child["state"] = "open".into();
        child["merged"] = false.into();
        child["draft"] = false.into();
        child["base"]["ref"] = "parent".into();
        child["base"]["sha"] = "a".repeat(40).into();
        child["head"]["ref"] = "child".into();
        child["head"]["sha"] = "c".repeat(40).into();
        child["head"]["repo"] = serde_json::json!({"id":41});
        let waiting = deep_json(serde_json::json!({
            "total_count":1,"check_runs":[{"id":1,"head_sha":"c".repeat(40),
            "status":"waiting","conclusion":null}]
        }));
        for (reopened, renamed, incomplete, stale) in [
            (false, false, false, false),
            (true, false, false, false),
            (true, true, true, true),
        ] {
            let mut current = parent.clone();
            let mut current_child = child.clone();
            if renamed {
                current["head"]["ref"] = "parent-renamed".into();
                current_child["base"]["ref"] = "parent-renamed".into();
            }
            if !reopened {
                current["state"] = "closed".into();
                current["draft"] = false.into();
            }
            let mut responses = vec![
                pr_actor(),
                search_page(2, incomplete, vec![search_item(7), search_item(8)]),
                deep_json(current),
                deep_json(current_child.clone()),
                if stale {
                    evidence_check(&"a".repeat(40), "failure")
                } else {
                    waiting.clone()
                },
                deep_json(serde_json::json!({
                    "sha":"c".repeat(40),"total_count":0,"statuses":[]
                })),
                evidence_reviews(vec![]),
            ];
            if !stale {
                responses.extend([
                    deep_json(current_child),
                    (403, String::new(), String::new()),
                ]);
            }
            let m = mock(responses);
            let client = Github::connect_at("fixture-only", m.base).unwrap();
            let report = client.attention_queue(10);
            let row = &report["rows"][1];
            let expected = if stale {
                "insufficient_evidence"
            } else {
                "observed_head_deployment_waiting"
            };
            assert_eq!(row["action"], expected);
            assert_eq!(row["actor"], "unknown");
            assert_eq!(row["action_source"], if stale { "pull" } else { "check" });
            assert_eq!(
                report["search_failure"].is_string(),
                incomplete || !reopened
            );
            assert_eq!(report["absence_proven"], false);
            assert_eq!(report["remote_mutation"], false);
            assert_eq!(row["deployment_approver_known"], false);
            assert_eq!(row["merge_authorized"], false);
            let edge = report["stack_graph"]["rows"]
                .as_array()
                .unwrap()
                .iter()
                .find(|row| row["pull_id"] == 508)
                .unwrap();
            assert_eq!(
                edge["status"],
                if reopened {
                    "observed_exact_dependency"
                } else {
                    "parent_not_observed"
                }
            );
            assert_eq!(edge["merge_authorized"], false);
            let historical = crate::pull_evidence::historical_attention(
                &client.scope(),
                &serde_json::to_vec(&report).unwrap(),
            )
            .unwrap();
            assert_eq!(historical["rows"][1]["historical_action"], expected);
            assert_eq!(historical["rows"][1]["merge_authorized"], false);
            let trace = m.handle.join().unwrap();
            assert_eq!(trace.len(), if stale { 7 } else { 9 });
            assert!(trace.iter().all(|line| line.starts_with("GET ")));
        }
    }

    #[test]
    fn attention_queue_preserves_deployment_wait_without_approver_or_merge_authority() {
        let mut open = pr_detail(7, 9);
        let mut body: serde_json::Value = serde_json::from_str(&open.2).unwrap();
        body["state"] = "open".into();
        body["merged"] = false.into();
        open.2 = body.to_string();
        let waiting = deep_json(serde_json::json!({
            "total_count":1,"check_runs":[{"id":1,"head_sha":"a".repeat(40),
            "status":"waiting","conclusion":null}]
        }));
        let m = mock(vec![
            pr_actor(),
            search_page(1, false, vec![search_item(7)]),
            open.clone(),
            waiting,
            evidence_status(),
            evidence_reviews(vec![]),
            open,
            (403, String::new(), String::new()),
        ]);
        let client = Github::connect_at("fixture-only", m.base).unwrap();
        let result = client.attention_queue(10);
        let row = &result["rows"][0];
        assert_eq!(row["action"], "observed_head_deployment_waiting");
        assert_eq!(row["actor"], "unknown");
        assert_eq!(row["action_source"], "check");
        assert!(row["action_observed_at_unix"].as_u64().unwrap() > 0);
        assert_eq!(row["deployment_approver_known"], false);
        assert_eq!(row["required_head_checks"], "unknown");
        assert_eq!(row["merge_authorized"], false);
        assert_eq!(row["warnings"][0], "forbidden");
        let trace = m.handle.join().unwrap();
        assert_eq!(trace.len(), 8);
        assert!(trace.iter().all(|line| line.starts_with("GET ")));
    }

    #[test]
    fn attention_queue_invalidates_recommendations_on_late_thread_drift() {
        let head = "a".repeat(40);
        let mut item = search_item(1);
        item["repository_url"] = "https://api.github.com/repos/fixture/repo".into();
        let open = bound_policy_pr();
        let mut changed: serde_json::Value = serde_json::from_str(&open.2).unwrap();
        changed["head"]["sha"] = "c".repeat(40).into();
        let mut responses = vec![
            pr_actor(),
            search_page(1, false, vec![item]),
            open.clone(),
            evidence_check(&head, "success"),
            evidence_status(),
            evidence_reviews(vec![evidence_review(1, "CHANGES_REQUESTED", &head)]),
            open.clone(),
        ];
        responses.extend(bound_policy_responses(7, false).into_iter().skip(2));
        responses.extend([
            open.clone(),
            deep_json(serde_json::json!({"data":{"repository":{
                "fullDatabaseId":"42","nameWithOwner":"fixture/repo","pullRequest":{
                    "fullDatabaseId":"501","number":1,"headRefOid":head,
                    "state":"OPEN","isDraft":false,"reviewThreads":{
                        "totalCount":0,"nodes":[],
                        "pageInfo":{"hasNextPage":false,"endCursor":null}
                    }
                }
            }}})),
            deep_json(changed),
        ]);
        let m = mock(responses);
        let client = Github::connect_at("fixture-only", m.base).unwrap();
        let result = client.attention_queue(10);
        let row = &result["rows"][0];
        assert_eq!(row["action"], "insufficient_evidence");
        assert_eq!(row["actor"], "unknown");
        assert_eq!(row["action_source"], "pull");
        assert_eq!(row["required_head_checks"], "unknown");
        assert_eq!(row["resolved_threads_known"], false);
        assert_eq!(row["review_thread_evidence"], serde_json::Value::Null);
        assert_eq!(row["warnings"][0], "evidence_changed");
        assert_eq!(row["merge_authorized"], false);
        assert_eq!(result["stack_graph"]["warning"], "evidence_changed");
        assert_eq!(
            result["stack_graph"]["rows"][0]["status"],
            "evidence_changed"
        );
        assert_eq!(result["stack_graph"]["absence_proven"], false);
        let trace = m.handle.join().unwrap();
        assert_eq!(trace.len(), 18);
        let posts: Vec<_> = trace
            .iter()
            .filter(|line| !line.starts_with("GET "))
            .collect();
        assert_eq!(posts.len(), 1);
        assert_eq!(posts[0], "POST /graphql HTTP/1.1");
    }

    #[test]
    fn attention_queue_preserves_current_review_but_not_stale_or_external_review() {
        let mut body: serde_json::Value = serde_json::from_str(&pr_detail(7, 9).2).unwrap();
        body["state"] = "open".into();
        body["merged"] = false.into();
        let open = deep_json(body);
        let head = "a".repeat(40);
        for (review_head, reviewer, association, expected) in [
            (head.clone(), 99, "MEMBER", "review_requested"),
            ("b".repeat(40), 99, "MEMBER", "insufficient_evidence"),
            (head.clone(), 99, "NONE", "insufficient_evidence"),
            (head.clone(), 9, "MEMBER", "insufficient_evidence"),
        ] {
            let mut review = evidence_review(1, "CHANGES_REQUESTED", &review_head);
            review["user"]["id"] = reviewer.into();
            review["author_association"] = association.into();
            let m = mock(vec![
                pr_actor(),
                search_page(1, false, vec![search_item(7)]),
                open.clone(),
                evidence_check(&head, "success"),
                evidence_status(),
                evidence_reviews(vec![review]),
                open.clone(),
                (403, String::new(), String::new()),
            ]);
            let client = Github::connect_at("fixture-only", m.base).unwrap();
            let report = client.attention_queue(10);
            let row = &report["rows"][0];
            assert_eq!(row["action"], expected);
            let (actor, source) = if expected == "review_requested" {
                ("contributor", "review")
            } else {
                ("unknown", "pull")
            };
            assert_eq!(row["actor"], actor);
            assert_eq!(row["action_source"], source);
            assert_eq!(row["contributor_addressee_known"], false);
            assert_eq!(row["required_head_checks"], "unknown");
            assert_eq!(row["merge_authorized"], false);
            assert_eq!(row["warnings"][0], "forbidden");
            let projection = crate::pull_evidence::historical_attention(
                &client.scope(),
                &serde_json::to_vec(&report).unwrap(),
            )
            .unwrap();
            assert_eq!(projection["rows"][0]["historical_action"], expected);
            assert_eq!(projection["rows"][0]["historical_action_source"], source);
            assert_eq!(projection["rows"][0]["current_actor"], "unknown");
            let trace = m.handle.join().unwrap();
            assert_eq!(trace.len(), 8);
            assert!(trace.iter().all(|line| line.starts_with("GET ")));
        }
    }

    #[test]
    fn attention_queue_preserves_observed_failure_without_policy_authority() {
        let mut body: serde_json::Value = serde_json::from_str(&pr_detail(7, 9).2).unwrap();
        body["state"] = "open".into();
        body["merged"] = false.into();
        let open = deep_json(body);
        for (head, action, warning, count) in [
            ("a".repeat(40), "observed_head_check_failed", "forbidden", 8),
            ("b".repeat(40), "insufficient_evidence", "malformed", 6),
        ] {
            let mut responses = vec![
                pr_actor(),
                search_page(1, false, vec![search_item(7)]),
                open.clone(),
                evidence_check(&head, "failure"),
                evidence_status(),
                evidence_reviews(vec![]),
            ];
            if count == 8 {
                responses.extend([open.clone(), (403, String::new(), String::new())]);
            }
            let m = mock(responses);
            let client = Github::connect_at("fixture-only", m.base).unwrap();
            let report = client.attention_queue(10);
            let row = &report["rows"][0];
            assert_eq!(row["action"], action);
            assert_eq!(row["actor"], "unknown");
            assert_eq!(row["warnings"][0], warning);
            assert_eq!(row["required_head_checks"], "unknown");
            assert_eq!(row["merge_authorized"], false);
            let source = if count == 8 { "check" } else { "pull" };
            assert_eq!(row["action_source"], source);
            let projection = crate::pull_evidence::historical_attention(
                &client.scope(),
                &serde_json::to_vec(&report).unwrap(),
            )
            .unwrap();
            assert_eq!(projection["rows"][0]["historical_action"], action);
            assert_eq!(projection["rows"][0]["historical_action_source"], source);
            assert_eq!(projection["rows"][0]["current_actor"], "unknown");
            assert_eq!(projection["live_authority"], false);
            let trace = m.handle.join().unwrap();
            assert_eq!(trace.len(), count);
            assert!(trace.iter().all(|line| line.starts_with("GET ")));
            assert!(!report.to_string().contains("fixture-only"));
        }
    }

    #[test]
    fn attention_queue_integrates_observed_stack_and_lifecycle_drift() {
        for (state, merged, deleted, expected, search_failure) in [
            ("open", false, false, "observed_exact_dependency", false),
            ("closed", false, false, "parent_not_observed", true),
            ("closed", true, true, "parent_not_observed", true),
            ("open", false, true, "parent_not_observed", false),
        ] {
            let mut parent: serde_json::Value = serde_json::from_str(&pr_detail(7, 9).2).unwrap();
            parent["state"] = state.into();
            parent["merged"] = merged.into();
            parent["draft"] = (state == "open").into();
            parent["base"]["ref"] = "main".into();
            parent["base"]["sha"] = "b".repeat(40).into();
            parent["head"]["ref"] = "parent".into();
            if !deleted {
                parent["head"]["repo"] = serde_json::json!({"id":41});
            }
            let mut child: serde_json::Value = serde_json::from_str(&pr_detail(8, 9).2).unwrap();
            child["state"] = "open".into();
            child["merged"] = false.into();
            child["draft"] = true.into();
            child["base"]["ref"] = "parent".into();
            child["base"]["sha"] = "a".repeat(40).into();
            child["head"]["ref"] = "child".into();
            child["head"]["sha"] = "c".repeat(40).into();
            child["head"]["repo"] = serde_json::json!({"id":41});
            let m = mock(vec![
                pr_actor(),
                search_page(2, false, vec![search_item(7), search_item(8)]),
                deep_json(parent),
                deep_json(child),
            ]);
            let client = Github::connect_at("fixture-only", m.base).unwrap();
            let report = client.attention_queue(10);
            assert_eq!(report["rows"].as_array().unwrap().len(), 2);
            assert_eq!(
                report["rows"][0]["action"],
                if merged {
                    "merged"
                } else if state == "closed" {
                    "closed_unmerged"
                } else {
                    "draft"
                }
            );
            assert_eq!(report["rows"][1]["action"], "draft");
            assert_eq!(report["search_failure"].is_string(), search_failure);
            let edge = report["stack_graph"]["rows"]
                .as_array()
                .unwrap()
                .iter()
                .find(|row| row["pull_id"] == 508)
                .unwrap();
            assert_eq!(edge["status"], expected);
            assert_eq!(edge["absence_proven"], false);
            assert_eq!(edge["merge_authorized"], false);
            assert_eq!(report["absence_proven"], false);
            assert_eq!(report["remote_mutation"], false);
            let trace = m.handle.join().unwrap();
            assert_eq!(trace.len(), 4);
            assert!(trace.iter().all(|line| line.starts_with("GET ")));
        }
    }

    #[test]
    fn attention_queue_revalidates_mergeability_without_inferring_actor() {
        for (before, after, expected) in [
            (Some(false), Some(false), "automatic_merge_unavailable"),
            (Some(false), None, "insufficient_evidence"),
            (None, Some(false), "insufficient_evidence"),
            (Some(false), Some(true), "insufficient_evidence"),
        ] {
            let mut initial: serde_json::Value = serde_json::from_str(&pr_detail(7, 9).2).unwrap();
            initial["state"] = "open".into();
            initial["merged"] = false.into();
            initial["mergeable"] = serde_json::json!(before);
            let mut final_row = initial.clone();
            final_row["mergeable"] = serde_json::json!(after);
            let m = mock(vec![
                pr_actor(),
                search_page(1, false, vec![search_item(7)]),
                deep_json(initial),
                evidence_check(&"a".repeat(40), "success"),
                evidence_status(),
                evidence_reviews(vec![]),
                deep_json(final_row),
                (403, String::new(), String::new()),
            ]);
            let client = Github::connect_at("fixture-only", m.base).unwrap();
            let report = client.attention_queue(10);
            let row = &report["rows"][0];
            assert_eq!(row["action"], expected);
            assert_eq!(row["actor"], "unknown");
            assert_eq!(row["merge_authorized"], false);
            let source = if before == Some(false) && after == Some(false) {
                "mergeability"
            } else {
                "pull"
            };
            assert_eq!(row["action_source"], source);
            let projection = crate::pull_evidence::historical_attention(
                &client.scope(),
                &serde_json::to_vec(&report).unwrap(),
            )
            .unwrap();
            assert_eq!(projection["rows"][0]["historical_action"], expected);
            let trace = m.handle.join().unwrap();
            assert_eq!(trace.len(), 8);
            assert!(trace.iter().all(|line| line.starts_with("GET ")));
        }
    }

    #[test]
    fn attention_queue_preserves_unknown_when_policy_unavailable() {
        let head = "a".repeat(40);
        let mut open = pr_detail(7, 9);
        let mut body: serde_json::Value = serde_json::from_str(&open.2).unwrap();
        body["state"] = "open".into();
        body["merged"] = false.into();
        open.2 = body.to_string();
        let m = mock(vec![
            pr_actor(),
            search_page(1, false, vec![search_item(7)]),
            open.clone(),
            evidence_check(&head, "success"),
            evidence_status(),
            evidence_reviews(vec![]),
            open,
            (403, String::new(), String::new()),
        ]);
        let client = Github::connect_at("fixture-only", m.base).unwrap();
        let result = client.attention_queue(10);
        assert_eq!(result["rows"][0]["action"], "insufficient_evidence");
        assert_eq!(result["rows"][0]["required_head_checks"], "unknown");
        assert_eq!(result["rows"][0]["merge_authorized"], false);
        assert_eq!(result["rows"][0]["warnings"][0], "forbidden");
        assert_eq!(result["absence_proven"], false);
        assert_eq!(m.handle.join().unwrap().len(), 8);
    }

    #[test]
    fn review_threads_refuse_changed_stack_or_head_repository() {
        let mut initial: serde_json::Value = serde_json::from_str(&bound_policy_pr().2).unwrap();
        initial["head"]["ref"] = "feature".into();
        initial["head"]["repo"] = serde_json::json!({"id":43});
        let page = deep_json(serde_json::json!({"data":{"repository":{
            "fullDatabaseId":"42","nameWithOwner":"fixture/repo","pullRequest":{
                "fullDatabaseId":"501","number":1,"headRefOid":"a".repeat(40),
                "state":"OPEN","isDraft":false,"reviewThreads":{
                    "totalCount":0,"nodes":[],
                    "pageInfo":{"hasNextPage":false,"endCursor":null}
                }
            }
        }}}));
        for (section, field, value) in [
            ("base", "ref", serde_json::json!("other")),
            ("base", "sha", serde_json::json!("c".repeat(40))),
            ("head", "ref", serde_json::json!("other")),
            ("head", "repo", serde_json::json!({"id":44})),
            ("head", "repo", serde_json::Value::Null),
        ] {
            let mut changed = initial.clone();
            changed[section][field] = value;
            let m = mock(vec![
                pr_actor(),
                deep_json(initial.clone()),
                page.clone(),
                deep_json(changed),
            ]);
            let client = Github::connect_at("fixture-only", m.base).unwrap();
            assert!(matches!(
                client.review_threads_report("fixture/repo", 42, 1, 2),
                Err(Failure::EvidenceChanged)
            ));
            let trace = m.handle.join().unwrap();
            assert_eq!(trace.len(), 4);
            assert_eq!(trace[2], "POST /graphql HTTP/1.1");
            assert!(trace[0].starts_with("GET "));
            assert!(trace[1].starts_with("GET "));
            assert!(trace[3].starts_with("GET "));
        }
    }

    #[test]
    fn fixed_review_thread_query_preserves_partial_errors() {
        let mut open = pr_detail(7, 9);
        let mut body: serde_json::Value = serde_json::from_str(&open.2).unwrap();
        body["state"] = "open".into();
        body["merged"] = false.into();
        body["id"] = 4294967803u64.into();
        body["base"]["repo"]["id"] = 4294967337u64.into();
        open.2 = body.to_string();
        let page = |next: bool, cursor: &str, id: &str| {
            deep_json(serde_json::json!({"data":{"repository":{
                "fullDatabaseId":"4294967337","nameWithOwner":"upstream/project","pullRequest":{
                    "fullDatabaseId":"4294967803","number":7,"headRefOid":"a".repeat(40),
                    "state":"OPEN","isDraft":false,"reviewThreads":{
                        "totalCount":2,"nodes":[{"id":id,"isResolved":false,"isOutdated":false}],
                        "pageInfo":{"hasNextPage":next,"endCursor":cursor}
                    }
                }
            }}}))
        };
        let m = mock(vec![
            pr_actor(),
            open.clone(),
            page(true, "cursor-1", "thread-1"),
            page(false, "cursor-2", "thread-2"),
            open.clone(),
        ]);
        let client = Github::connect_at("fixture-only", m.base).unwrap();
        let report = client
            .review_threads_report("upstream/project", 4294967337, 7, 3)
            .unwrap();
        assert_eq!(report["coverage_complete"], true);
        assert_eq!(report["unresolved"], 2);
        assert_eq!(report["merge_authorized"], false);
        let trace = m.handle.join().unwrap();
        assert_eq!(trace[2], "POST /graphql HTTP/1.1");
        assert_eq!(trace[3], "POST /graphql HTTP/1.1");
        let m = mock(vec![
            pr_actor(),
            open.clone(),
            page(true, "cursor-1", "thread-1"),
            deep_json(serde_json::json!({"errors":[{"message":"private details"}],"data":null})),
            open,
        ]);
        let client = Github::connect_at("fixture-only", m.base).unwrap();
        let report = client
            .review_threads_report("upstream/project", 4294967337, 7, 3)
            .unwrap();
        assert_eq!(report["coverage_complete"], false);
        assert_eq!(report["observed_threads"], 1);
        assert_eq!(report["unresolved"], 1);
        assert!(!report.to_string().contains("private details"));
        assert_eq!(m.handle.join().unwrap().len(), 5);
    }

    #[test]
    fn authenticated_scoop_history_never_confuses_manifest_with_publication() {
        use crate::obligations::{Arch, Artifact, ReleaseStore, ScoopReleaseRequest};
        let root = tempfile::tempdir().unwrap();
        let db = root.path().join("release.db");
        let bytes = b"{\"version\":\"1\"}";
        let mut hash = ring::digest::Context::new(&ring::digest::SHA1_FOR_LEGACY_USE_ONLY);
        hash.update(format!("blob {}\0", bytes.len()).as_bytes());
        hash.update(bytes);
        let sha: String = hash
            .finish()
            .as_ref()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        let entry = deep_json(serde_json::json!({
            "name":"fixture.json","path":"bucket/fixture.json","type":"file","sha":sha
        }));
        let blob = deep_json(serde_json::json!({
            "sha":sha,"size":bytes.len(),"encoding":"base64","content":"eyJ2ZXJzaW9uIjoiMSJ9"
        }));
        let identity = deep_json(serde_json::json!({
            "id":42,"full_name":"fixture/repo","has_wiki":false
        }));
        let m = mock(vec![
            actor(),
            identity.clone(),
            winget_ref(),
            entry.clone(),
            blob.clone(),
            winget_ref(),
            entry,
            blob,
            identity,
        ]);
        let provider = Github::connect_at("fixture-only", m.base).unwrap();
        let request = ScoopReleaseRequest {
            product: RepoId::new("github.com", 42).unwrap(),
            path: "fixture/repo".into(),
            bucket: "main".into(),
            package: "fixture".into(),
            version: "2".into(),
            expected: Artifact {
                arch: Arch::X64,
                sha256: "a".repeat(64),
            },
        };
        let live = ReleaseStore::acquire_scoop(&db, &provider, &request).unwrap();
        assert_eq!(live["manifest_assessment"], "version_mismatch");
        assert_eq!(live["decision"]["reason"], "publication_unknown");
        assert_eq!(live["publication_verified"], false);
        assert_eq!(live["product_mapping_verified"], false);
        let trace = m.handle.join().unwrap();
        assert_eq!(trace.len(), 9);
        assert!(trace.iter().all(|line| line.starts_with("GET ")));
        let at = live["input_as_of"].as_u64().unwrap();
        let store = ReleaseStore::open_read_only(&db).unwrap();
        let scope = provider.scope();
        let history = store.queue(&scope, at).unwrap();
        assert_eq!(
            history["rows"][0]["manifest_assessment"],
            "version_mismatch"
        );
        assert_eq!(
            history["rows"][0]["scope"],
            "historical_scoop_unverified_storage"
        );
        assert_eq!(
            store.queue(&scope, at + 86401).unwrap()["rows"][0]["manifest_assessment"],
            "stale"
        );
    }

    #[test]
    fn scoop_pinned_blob_rejects_mismatched_bytes() {
        let bytes = b"{\"version\":\"1\"}";
        let mut hash = ring::digest::Context::new(&ring::digest::SHA1_FOR_LEGACY_USE_ONLY);
        hash.update(format!("blob {}\0", bytes.len()).as_bytes());
        hash.update(bytes);
        let sha: String = hash
            .finish()
            .as_ref()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        let entry = deep_json(serde_json::json!({
            "name":"fixture.json","path":"bucket/fixture.json","type":"file","sha":sha
        }));
        let blob = |content: &str| {
            deep_json(serde_json::json!({
                "sha":sha,"size":bytes.len(),"encoding":"base64","content":content
            }))
        };
        let m = mock(vec![
            actor(),
            winget_ref(),
            entry.clone(),
            blob("eyJ2ZXJzaW9uIjoiMSJ9"),
        ]);
        let client = Github::connect_at("fixture-only", m.base).unwrap();
        let report = client.scoop_report("main", "fixture").unwrap();
        assert_eq!(report["manifest"]["version"], "1");
        assert_eq!(report["blob_identity_verified"], true);
        assert_eq!(report["manifest"]["installation_verified"], false);
        let trace = m.handle.join().unwrap();
        assert!(trace[2].contains(&format!("?ref={}", "a".repeat(40))));
        assert_eq!(
            trace[3],
            format!("GET /repos/ScoopInstaller/Main/git/blobs/{sha} HTTP/1.1")
        );
        let m = mock(vec![
            actor(),
            winget_ref(),
            entry,
            blob("eyJ2ZXJzaW9uIjoiMiJ9"),
        ]);
        let client = Github::connect_at("fixture-only", m.base).unwrap();
        assert!(matches!(
            client.scoop_report("main", "fixture"),
            Err(Failure::EvidenceChanged)
        ));
        assert_eq!(m.handle.join().unwrap().len(), 4);
    }

    #[test]
    fn guideline_is_pinned_to_repo_commit_and_verified_blob() {
        let commit = "a".repeat(40);
        let blob = "b6fc4c620b67d95f953a5c1c1230aaab5db5a1b0";
        let identity = deep_json(serde_json::json!({
            "id":42,"full_name":"fixture/upstream","has_wiki":false
        }));
        let m = mock(vec![
            actor(),
            identity.clone(),
            deep_json(serde_json::json!({"sha":commit})),
            deep_json(serde_json::json!({
                "path":"CONTRIBUTING.md","sha":blob,"type":"file"
            })),
            deep_json(serde_json::json!({
                "sha":blob,"size":5,"encoding":"base64","content":"aGVsbG8="
            })),
            identity,
        ]);
        let client = Github::connect_at("fixture-only", m.base).unwrap();
        let repo = RepoId::new("github.com", 42).unwrap();
        let report = client
            .guideline_report(&repo, "fixture/upstream", &commit, "CONTRIBUTING.md")
            .unwrap();
        assert_eq!(
            report["document_sha256"],
            "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824"
        );
        assert_eq!(report["submission_authorized"], false);
        assert!(!report.to_string().contains("hello"));
        let trace = m.handle.join().unwrap();
        assert_eq!(trace.len(), 6);
        assert!(trace[3].contains(&format!("?ref={commit}")));
    }

    #[test]
    fn authenticated_brew_recipe_history_preserves_overlap_and_rejects_drift() {
        use crate::obligations::{Arch, Artifact, BrewReleaseRequest, ReleaseStore};
        let root = tempfile::tempdir().unwrap();
        let db = root.path().join("release.db");
        let commit = "a".repeat(40);
        let blob = "b6fc4c620b67d95f953a5c1c1230aaab5db5a1b0";
        let product = deep_json(serde_json::json!({
            "id":43,"full_name":"fixture/product","has_wiki":false
        }));
        let tap = deep_json(serde_json::json!({
            "id":42,"full_name":"fixture/homebrew-tap","has_wiki":false
        }));
        let reference = deep_json(serde_json::json!({
            "ref":"refs/heads/main","object":{"type":"commit","sha":commit}
        }));
        let pulls = deep_json(serde_json::json!([{
            "id":71,"number":7,"state":"open",
            "head":{"sha":"b".repeat(40),"ref":"fixture-update"},
            "base":{"sha":commit,"ref":"main"}
        }]));
        let request = BrewReleaseRequest {
            product: RepoId::new("github.com", 43).unwrap(),
            path: "fixture/product".into(),
            tap: RepoId::new("github.com", 42).unwrap(),
            tap_path: "fixture/homebrew-tap".into(),
            branch: "main".into(),
            file: "Formula/fixture.rb".into(),
            version: "1.0.0".into(),
            expected: Artifact {
                arch: Arch::Arm64,
                sha256: "a".repeat(64),
            },
        };
        for drift in [false, true] {
            let after = if drift {
                deep_json(serde_json::json!({
                    "id":44,"full_name":"fixture/product","has_wiki":false
                }))
            } else {
                product.clone()
            };
            let m = mock(vec![
                actor(),
                product.clone(),
                tap.clone(),
                reference.clone(),
                deep_json(serde_json::json!({
                    "path":"Formula/fixture.rb","sha":blob,"type":"file"
                })),
                deep_json(serde_json::json!({
                    "sha":blob,"size":5,"encoding":"base64","content":"aGVsbG8="
                })),
                pulls.clone(),
                deep_json(serde_json::json!([{
                    "filename":"Formula/new.rb","previous_filename":"Formula/fixture.rb"
                }])),
                pulls.clone(),
                reference.clone(),
                tap.clone(),
                after,
            ]);
            let provider = Github::connect_at("fixture-only", m.base).unwrap();
            let path = if drift {
                root.path().join("drift.db")
            } else {
                db.clone()
            };
            let result = ReleaseStore::acquire_brew(&path, &provider, &request);
            if drift {
                assert_eq!(result, Err(Failure::EvidenceChanged));
                assert!(!path.exists());
            } else {
                let report = result.unwrap();
                assert_eq!(report["recipe_assessment"], "overlap_review_required");
                assert_eq!(report["publication_verified"], false);
                let at = report["input_as_of"].as_u64().unwrap();
                let store = ReleaseStore::open_read_only(&path).unwrap();
                let rows = store.queue(&provider.scope(), at).unwrap();
                assert_eq!(rows["rows"][0]["decision"], report["decision"]);
                assert_eq!(rows["rows"][0]["live_authority"], false);
            }
            let trace = m.handle.join().unwrap();
            assert_eq!(trace.len(), 12);
            assert!(trace.iter().all(|line| line.starts_with("GET ")));
        }
    }

    #[test]
    fn authenticated_winget_history_rechecks_blobs_and_never_infers_publication() {
        use crate::obligations::{Arch, Artifact, ReleaseStore, WingetReleaseRequest};
        let root = tempfile::tempdir().unwrap();
        let db = root.path().join("release.db");
        let blob = "b6fc4c620b67d95f953a5c1c1230aaab5db5a1b0";
        let identity = deep_json(serde_json::json!({
            "id":42,"full_name":"fixture/product","has_wiki":false
        }));
        let entries = deep_json(serde_json::json!([{
            "name":"Microsoft.WindowsTerminal.installer.yaml",
            "path":"manifests/m/Microsoft/WindowsTerminal/1.2.3/Microsoft.WindowsTerminal.installer.yaml",
            "type":"file","sha":blob
        }]));
        let bytes = deep_json(serde_json::json!({
            "sha":blob,"size":5,"encoding":"base64","content":"aGVsbG8="
        }));
        let request = WingetReleaseRequest {
            product: RepoId::new("github.com", 42).unwrap(),
            path: "fixture/product".into(),
            package: "Microsoft.WindowsTerminal".into(),
            version: "1.2.3".into(),
            expected: Artifact {
                arch: Arch::X64,
                sha256: "a".repeat(64),
            },
        };
        let m = mock(vec![
            actor(),
            identity.clone(),
            winget_ref(),
            entries.clone(),
            bytes.clone(),
            winget_ref(),
            entries,
            bytes,
            identity,
        ]);
        let provider = Github::connect_at("fixture-only", m.base).unwrap();
        let report = ReleaseStore::acquire_winget(&db, &provider, &request).unwrap();
        assert_eq!(report["manifest_assessment"], "pinned_files_observed");
        assert_eq!(report["manifest_schema_verified"], false);
        assert_eq!(report["publication_verified"], false);
        assert_eq!(report["declared_checksum_verified"], false);
        let store = ReleaseStore::open_read_only(&db).unwrap();
        let at = report["input_as_of"].as_u64().unwrap();
        let history = store.queue(&provider.scope(), at).unwrap();
        assert_eq!(history["rows"][0]["decision"], report["decision"]);
        assert_eq!(history["rows"][0]["live_authority"], false);
        let trace = m.handle.join().unwrap();
        assert_eq!(trace.len(), 9);
        assert!(trace.iter().all(|line| line.starts_with("GET ")));
    }

    #[test]
    fn package_target_preserves_overlapping_rename_and_pinned_base() {
        let commit = "a".repeat(40);
        let blob = "b6fc4c620b67d95f953a5c1c1230aaab5db5a1b0";
        let identity = deep_json(serde_json::json!({
            "id":42,"full_name":"fixture/homebrew-tap","has_wiki":false
        }));
        let reference = deep_json(serde_json::json!({
            "ref":"refs/heads/main","object":{"type":"commit","sha":commit}
        }));
        let pull = serde_json::json!({
            "id":71,"number":7,"state":"open",
            "head":{"sha":"b".repeat(40),"ref":"fixture-update"},
            "base":{"sha":commit,"ref":"main"}
        });
        let pulls = deep_json(serde_json::json!([pull.clone()]));
        let m = mock(vec![
            actor(),
            identity.clone(),
            reference.clone(),
            deep_json(serde_json::json!({
                "path":"Formula/fixture.rb","sha":blob,"type":"file"
            })),
            deep_json(serde_json::json!({
                "sha":blob,"size":5,"encoding":"base64","content":"aGVsbG8="
            })),
            pulls.clone(),
            deep_json(serde_json::json!([{
                "filename":"Formula/new.rb","previous_filename":"Formula/fixture.rb"
            }])),
            pulls,
            reference,
            identity,
        ]);
        let client = Github::connect_at("fixture-only", m.base).unwrap();
        let repo = RepoId::new("github.com", 42).unwrap();
        let report = client
            .package_target_report(&repo, "fixture/homebrew-tap", "main", "Formula/fixture.rb")
            .unwrap();
        assert_eq!(
            report["overlapping_open_pull_numbers"],
            serde_json::json!([7])
        );
        assert_eq!(report["duplicate_absence_proven"], false);
        assert_eq!(report["submission_authorized"], false);
        let trace = m.handle.join().unwrap();
        assert_eq!(trace.len(), 10);
        assert!(trace[3].contains(&format!("?ref={commit}")));
        assert_eq!(report["open_pull_bindings_rechecked"], true);
        let mut changed = pull.clone();
        changed["head"]["sha"] = "c".repeat(40).into();
        let identity = deep_json(serde_json::json!({
            "id":42,"full_name":"fixture/homebrew-tap","has_wiki":false
        }));
        let m = mock(vec![
            actor(),
            identity,
            deep_json(serde_json::json!({
                "ref":"refs/heads/main","object":{"type":"commit","sha":commit}
            })),
            deep_json(serde_json::json!({
                "path":"Formula/fixture.rb","sha":blob,"type":"file"
            })),
            deep_json(serde_json::json!({
                "sha":blob,"size":5,"encoding":"base64","content":"aGVsbG8="
            })),
            deep_json(serde_json::json!([pull])),
            deep_json(serde_json::json!([])),
            deep_json(serde_json::json!([changed])),
        ]);
        let client = Github::connect_at("fixture-only", m.base).unwrap();
        assert_eq!(
            client.package_target_report(
                &repo,
                "fixture/homebrew-tap",
                "main",
                "Formula/fixture.rb"
            ),
            Err(Failure::EvidenceChanged)
        );
        assert_eq!(m.handle.join().unwrap().len(), 8);
    }

    #[test]
    fn release_asset_verifies_local_bytes_and_checksum_list_against_provider() {
        let root = tempfile::tempdir().unwrap();
        let artifact = root.path().join("fixture.zip");
        let sums = root.path().join("SHA256SUMS.txt");
        std::fs::write(&artifact, b"fixture").unwrap();
        let hash = crate::backup::hash_artifact(&artifact, 1024).unwrap();
        std::fs::write(&sums, format!("{}  fixture.zip\n", hash.sha256)).unwrap();
        let sum_hash = crate::backup::hash_artifact(&sums, 1024).unwrap();
        let identity = deep_json(serde_json::json!({
            "id":42,"full_name":"fixture/repo","has_wiki":false
        }));
        let release = deep_json(serde_json::json!({
            "id":7,"tag_name":"v1.0.0","draft":false,"prerelease":false,
            "published_at":"2026-12-01T00:00:00Z"
        }));
        let assets = deep_json(serde_json::json!([
            {"id":9,"name":"fixture.zip","size":hash.bytes,
             "digest":format!("sha256:{}",hash.sha256),"state":"uploaded"},
            {"id":10,"name":"SHA256SUMS.txt","size":sum_hash.bytes,
             "digest":format!("sha256:{}",sum_hash.sha256),"state":"uploaded"}
        ]));
        let rows = vec![
            identity.clone(),
            release.clone(),
            assets.clone(),
            release,
            assets,
            identity,
        ];
        let mut responses = vec![actor()];
        responses.extend(rows.clone());
        responses.extend(rows.clone());
        let m = mock(responses);
        let client = Github::connect_at("fixture-only", m.base).unwrap();
        let repo = RepoId::new("github.com", 42).unwrap();
        let report = client
            .release_asset_report(
                &repo,
                "fixture/repo",
                7,
                9,
                "fixture.zip",
                (&artifact, &sums),
            )
            .unwrap();
        assert_eq!(report["asset_bytes_verified"], true);
        assert_eq!(report["checksum_list_verified"], true);
        assert_eq!(report["installation_verified"], false);
        assert_eq!(m.handle.join().unwrap().len(), 13);
        std::fs::write(&sums, b"tampered").unwrap();
        let mut responses = vec![actor()];
        responses.extend(rows);
        let m = mock(responses);
        let client = Github::connect_at("fixture-only", m.base).unwrap();
        assert!(client
            .release_asset_report(
                &repo,
                "fixture/repo",
                7,
                9,
                "fixture.zip",
                (&artifact, &sums),
            )
            .is_err());
        assert_eq!(m.handle.join().unwrap().len(), 7);
    }

    #[test]
    fn package_presence_distinguishes_missing_path_collision_and_truncation() {
        let commit = "a".repeat(40);
        let tree = "b".repeat(40);
        let identity = deep_json(serde_json::json!({
            "id":42,"full_name":"fixture/tap","has_wiki":false
        }));
        let reference = deep_json(serde_json::json!({
            "ref":"refs/heads/main","object":{"type":"commit","sha":commit}
        }));
        let binding = deep_json(serde_json::json!({
            "sha":commit,"tree":{"sha":tree}
        }));
        let repo = RepoId::new("github.com", 42).unwrap();
        for (entries, truncated, state) in [
            (serde_json::json!([]), false, "path_absent_at_pinned_base"),
            (
                serde_json::json!([{
                    "path":"Formula/FIXTURE.rb","mode":"100644","type":"blob",
                    "sha":"c".repeat(40)
                }]),
                false,
                "path_collision_review_required",
            ),
            (
                serde_json::json!([{
                    "path":"Formula","mode":"120000","type":"blob",
                    "sha":"c".repeat(40)
                }]),
                false,
                "path_collision_review_required",
            ),
            (serde_json::json!([]), true, ""),
        ] {
            let mut responses = vec![
                actor(),
                identity.clone(),
                reference.clone(),
                binding.clone(),
                deep_json(serde_json::json!({
                    "sha":tree,"truncated":truncated,"tree":entries
                })),
            ];
            if !truncated {
                responses.extend([reference.clone(), identity.clone()]);
            }
            let m = mock(responses);
            let client = Github::connect_at("fixture-only", m.base).unwrap();
            let result =
                client.package_presence_report(&repo, "fixture/tap", "main", "Formula/fixture.rb");
            if truncated {
                assert_eq!(result, Err(Failure::PageBudget));
            } else {
                let report = result.unwrap();
                assert_eq!(report["state"], state);
                assert_eq!(report["duplicate_absence_proven"], false);
                assert_eq!(report["submission_authorized"], false);
            }
            assert_eq!(
                m.handle.join().unwrap().len(),
                if truncated { 5 } else { 7 }
            );
        }
    }

    #[test]
    fn package_history_preserves_closed_rename_hits_and_partial_lists() {
        let identity = deep_json(serde_json::json!({
            "id":42,"full_name":"fixture/tap","has_wiki":false
        }));
        let mut pulls = deep_json(serde_json::json!([{
            "id":71,"number":7,"state":"closed",
            "head":{"sha":"a".repeat(40),"ref":"old-update"},
            "base":{"sha":"b".repeat(40),"ref":"main"}
        }]));
        pulls.1 = "Link: <https://example.invalid/next>; rel=\"next\"\r\n".into();
        let mut changes = deep_json(serde_json::json!([{
            "filename":"Formula/new.rb","previous_filename":"Formula/fixture.rb"
        }]));
        changes.1 = pulls.1.clone();
        let m = mock(vec![
            actor(),
            identity.clone(),
            pulls.clone(),
            changes,
            pulls,
            identity,
        ]);
        let client = Github::connect_at("fixture-only", m.base).unwrap();
        let repo = RepoId::new("github.com", 42).unwrap();
        let report = client
            .package_history_report(&repo, "fixture/tap", "main", "Formula/fixture.rb")
            .unwrap();
        assert_eq!(report["matching_pulls"][0]["number"], 7);
        assert_eq!(report["matching_pulls"][0]["state"], "closed");
        assert_eq!(report["history_page_may_have_more"], true);
        assert_eq!(report["incomplete_file_lists"], serde_json::json!([7]));
        assert_eq!(report["duplicate_absence_proven"], false);
        assert_eq!(report["merge_state_verified"], false);
        assert_eq!(m.handle.join().unwrap().len(), 6);
    }

    #[test]
    fn winget_presence_walks_only_pinned_subtrees_and_rejects_truncation() {
        let commit = "a".repeat(40);
        let root = "b".repeat(40);
        let child = "c".repeat(40);
        let identity = deep_json(serde_json::json!({
            "id":197275551,"full_name":"microsoft/winget-pkgs","has_wiki":false
        }));
        let reference = deep_json(serde_json::json!({
            "ref":"refs/heads/master","object":{"type":"commit","sha":commit}
        }));
        let binding = deep_json(serde_json::json!({
            "sha":commit,"tree":{"sha":root}
        }));
        let root_tree = deep_json(serde_json::json!({
            "sha":root,"truncated":false,"tree":[{
                "path":"manifests","mode":"040000","type":"tree","sha":child
            }]
        }));
        for truncated in [false, true] {
            let mut responses = vec![
                actor(),
                identity.clone(),
                reference.clone(),
                binding.clone(),
                root_tree.clone(),
                deep_json(serde_json::json!({
                    "sha":child,"truncated":truncated,"tree":[]
                })),
            ];
            if !truncated {
                responses.extend([reference.clone(), identity.clone()]);
            }
            let m = mock(responses);
            let client = Github::connect_at("fixture-only", m.base).unwrap();
            let result = client.winget_presence_report("Fixture.Product", "1.0.0");
            if truncated {
                assert_eq!(result, Err(Failure::PageBudget));
            } else {
                let report = result.unwrap();
                assert_eq!(report["state"], "version_path_absent_at_pinned_base");
                assert_eq!(report["stopped_at"], "manifests/f");
                assert_eq!(report["duplicate_absence_proven"], false);
            }
            let trace = m.handle.join().unwrap();
            assert!(trace.iter().all(|line| !line.contains("recursive")));
            assert_eq!(trace.len(), if truncated { 6 } else { 8 });
        }
    }

    #[test]
    fn winget_overlap_preserves_verified_rename_and_incomplete_search() {
        let page = search_page(
            12,
            true,
            vec![serde_json::json!({
                "number":7,"repository_url":"https://api.github.com/repos/microsoft/winget-pkgs",
                "pull_request":{}
            })],
        );
        let detail = deep_json(serde_json::json!({
            "id":71,"number":7,"state":"closed","merged":true,
            "head":{"sha":"a".repeat(40),"ref":"update"},
            "base":{"sha":"b".repeat(40),"ref":"master",
                "repo":{"id":197275551,"full_name":"microsoft/winget-pkgs"}}
        }));
        let m = mock(vec![
            actor(),
            page.clone(),
            detail.clone(),
            deep_json(serde_json::json!([{
                "filename":"removed.yaml",
                "previous_filename":"manifests/f/Fixture/Product/1.0.0/Fixture.Product.yaml"
            }])),
            detail,
            page,
        ]);
        let client = Github::connect_at("fixture-only", m.base).unwrap();
        let report = client
            .winget_overlap_report("Fixture.Product", "1.0.0")
            .unwrap();
        assert_eq!(report["matching_pulls"][0]["number"], 7);
        assert_eq!(report["matching_pulls"][0]["merged"], true);
        assert_eq!(report["search_incomplete"], true);
        assert_eq!(report["duplicate_absence_proven"], false);
        assert_eq!(m.handle.join().unwrap().len(), 6);
    }

    #[test]
    fn journaled_async_reconciliation_binds_attempt_and_survives_reopen() {
        use crate::mutation_rehearsal::{ExternalAttempt, ReconciliationJournal};
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("external.db");
        let missing = (404, String::new(), String::new());
        let m = mock(vec![actor(), missing.clone(), missing]);
        let client = Github::connect_at("fixture-only", m.base).unwrap();
        let mut attempt = ExternalAttempt {
            scope: client.scope(),
            source: RepoId::new("github.com", 42).unwrap(),
            destination: "target/source".into(),
            fork: true,
            nonce: "1".repeat(64),
            attempted_at: 1,
        };
        let mut journal = ReconciliationJournal::open(&path).unwrap();
        let report = journal.observe(&client, &attempt).unwrap();
        assert_eq!(report["state"], "unknown_pending_or_not_visible");
        assert_eq!(report["journal"]["generation"], 1);
        assert_eq!(report["retry_authorized"], false);
        assert_eq!(m.handle.join().unwrap().len(), 3);
        drop(journal);

        let result = deep_json(serde_json::json!({
            "id":43,"full_name":"target/source","fork":true,"parent":{"id":42}
        }));
        let m = mock(vec![actor(), result.clone(), result]);
        let client = Github::connect_at("fixture-only", m.base).unwrap();
        let mut journal = ReconciliationJournal::open(&path).unwrap();
        let report = journal.observe(&client, &attempt).unwrap();
        assert_eq!(report["state"], "expected_fork_identity_observed");
        assert_eq!(report["journal"]["generation"], 2);
        assert_eq!(report["operation_success_proven"], false);
        assert_eq!(report["journal"]["external_attempt_verified"], false);
        assert_eq!(report["retry_authorized"], false);
        let trace = m.handle.join().unwrap();
        assert_eq!(trace.len(), 3);
        assert!(trace.iter().all(|line| line.starts_with("GET ")));

        let m = mock(vec![actor()]);
        let client = Github::connect_at("fixture-only", m.base).unwrap();
        attempt.fork = false;
        assert_eq!(
            journal.observe(&client, &attempt),
            Err(Failure::EvidenceChanged)
        );
        attempt.fork = true;
        attempt.nonce = "2".repeat(64);
        attempt.destination = "TARGET/SOURCE".into();
        assert_eq!(
            journal.observe(&client, &attempt),
            Err(Failure::EvidenceChanged)
        );
        attempt.scope.selection += 1;
        assert_eq!(
            journal.observe(&client, &attempt),
            Err(Failure::InvalidPath)
        );
        assert_eq!(m.handle.join().unwrap().len(), 1);
    }

    #[test]
    fn journaled_async_interrupted_refresh_remains_pending_and_rejects_tampering() {
        use crate::mutation_rehearsal::{ExternalAttempt, ReconciliationJournal};
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("external.db");
        let visible = deep_json(serde_json::json!({
            "id":42,"full_name":"target/source","fork":false
        }));
        let missing = (404, String::new(), String::new());
        let m = mock(vec![actor(), visible.clone(), missing]);
        let client = Github::connect_at("fixture-only", m.base).unwrap();
        let attempt = ExternalAttempt {
            scope: client.scope(),
            source: RepoId::new("github.com", 42).unwrap(),
            destination: "target/source".into(),
            fork: false,
            nonce: "3".repeat(64),
            attempted_at: 1,
        };
        let mut journal = ReconciliationJournal::open(&path).unwrap();
        assert_eq!(
            journal.observe(&client, &attempt),
            Err(Failure::EvidenceChanged)
        );
        assert_eq!(m.handle.join().unwrap().len(), 3);
        drop(journal);
        let db = rusqlite::Connection::open(&path).unwrap();
        let pending: (i64, bool) = db
            .query_row(
                "SELECT generation,observation IS NULL FROM external_attempt",
                [],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .unwrap();
        assert_eq!(pending, (1, true));
        drop(db);

        let m = mock(vec![actor(), visible.clone(), visible]);
        let client = Github::connect_at("fixture-only", m.base).unwrap();
        let mut journal = ReconciliationJournal::open(&path).unwrap();
        let report = journal.observe(&client, &attempt).unwrap();
        assert_eq!(report["journal"]["generation"], 2);
        assert_eq!(report["state"], "expected_transfer_identity_observed");
        assert_eq!(report["operation_success_proven"], false);
        assert_eq!(report["retry_authorized"], false);
        assert_eq!(m.handle.join().unwrap().len(), 3);
        drop(journal);

        let db = rusqlite::Connection::open(&path).unwrap();
        db.execute(
            "UPDATE external_attempt SET binding=hex(zeroblob(1048576))",
            [],
        )
        .unwrap();
        drop(db);
        let m = mock(vec![actor()]);
        let client = Github::connect_at("fixture-only", m.base).unwrap();
        let mut journal = ReconciliationJournal::open(&path).unwrap();
        assert_eq!(
            journal.observe(&client, &attempt),
            Err(Failure::EvidenceChanged)
        );
        assert_eq!(m.handle.join().unwrap().len(), 1);
    }

    #[test]
    fn async_repository_reconciliation_never_authorizes_retry() {
        let source = RepoId::new("github.com", 42).unwrap();
        let row = |id, path: &str, fork, parent| {
            deep_json(serde_json::json!({
                "id":id,"full_name":path,"fork":fork,"parent":{"id":parent}
            }))
        };
        let missing = (404, String::new(), String::new());
        for (fork, observed, state) in [
            (false, missing.clone(), "unknown_pending_or_not_visible"),
            (true, missing.clone(), "unknown_pending_or_not_visible"),
            (
                false,
                row(42, "target/source", false, 1),
                "expected_transfer_identity_observed",
            ),
            (
                true,
                row(43, "target/source", true, 42),
                "expected_fork_identity_observed",
            ),
            (
                true,
                row(43, "target/source", true, 12),
                "destination_identity_mismatch",
            ),
            (
                false,
                row(42, "fixture/source", false, 1),
                "canonical_path_mismatch",
            ),
        ] {
            let m = mock(vec![actor(), observed.clone(), observed]);
            let client = Github::connect_at("fixture-only", m.base).unwrap();
            let report = client
                .reconcile_repository_operation(&source, "target/source", fork)
                .unwrap();
            assert_eq!(report["state"], state);
            assert_eq!(report["operation_success_proven"], false);
            assert_eq!(report["retry_authorized"], false);
            assert_eq!(report["remote_mutation"], false);
            let trace = m.handle.join().unwrap();
            assert_eq!(trace.len(), 3);
            assert!(trace.iter().all(|line| line.starts_with("GET ")));
        }
        let m = mock(vec![actor(), missing, row(43, "target/source", true, 42)]);
        let client = Github::connect_at("fixture-only", m.base).unwrap();
        assert_eq!(
            client.reconcile_repository_operation(&source, "target/source", true),
            Err(Failure::EvidenceChanged)
        );
        assert_eq!(m.handle.join().unwrap().len(), 3);
    }

    #[test]
    fn transfer_preflight_blocks_forks_and_preserves_redirect_collision() {
        let source = deep_json(serde_json::json!({
            "id":42,"full_name":"fixture/source","fork":true,"archived":false,
            "permissions":{"admin":true}
        }));
        let owner = deep_json(serde_json::json!({
            "id":51,"login":"target","type":"Organization"
        }));
        let collision = deep_json(serde_json::json!({
            "id":60,"full_name":"target/renamed","has_wiki":false
        }));
        let m = mock(vec![
            actor(),
            source.clone(),
            owner.clone(),
            collision.clone(),
            collision,
            source,
            owner,
        ]);
        let client = Github::connect_at("fixture-only", m.base).unwrap();
        let repo = RepoId::new("github.com", 42).unwrap();
        let report = client
            .transfer_preflight(&repo, "fixture/source", "target", "source")
            .unwrap();
        assert_eq!(report["state"], "fork_transfer_blocked");
        assert_eq!(report["collision_repository_id"], 60);
        assert_eq!(report["destination_available_proven"], false);
        assert_eq!(report["transfer_authorized"], false);
        assert!(m
            .handle
            .join()
            .unwrap()
            .iter()
            .all(|line| line.starts_with("GET ")));
    }

    #[test]
    fn transfer_preflight_permission_archive_and_destination_matrix() {
        let repo = RepoId::new("github.com", 42).unwrap();
        let owner = deep_json(serde_json::json!({
            "id":51,"login":"target","type":"Organization"
        }));
        let missing = (404, String::new(), String::new());
        let occupied = deep_json(serde_json::json!({
            "id":60,"full_name":"target/source","has_wiki":false
        }));
        let redirected = deep_json(serde_json::json!({
            "id":60,"full_name":"other/renamed","has_wiki":false
        }));
        let alias = deep_json(serde_json::json!({
            "id":42,"full_name":"fixture/source","has_wiki":false
        }));
        for (archived, admin, destination, state, observation) in [
            (
                false,
                Some(true),
                missing.clone(),
                "destination_and_dependency_review_required",
                "not_found_or_not_visible",
            ),
            (
                false,
                Some(false),
                missing.clone(),
                "source_admin_permission_unknown_or_missing",
                "not_found_or_not_visible",
            ),
            (
                false,
                None,
                missing.clone(),
                "source_admin_permission_unknown_or_missing",
                "not_found_or_not_visible",
            ),
            (
                true,
                Some(true),
                missing.clone(),
                "archived_source_review_required",
                "not_found_or_not_visible",
            ),
            (
                false,
                Some(true),
                occupied,
                "destination_collision_or_redirect",
                "occupied",
            ),
            (
                false,
                Some(true),
                redirected,
                "destination_collision_or_redirect",
                "different_canonical_path",
            ),
            (
                false,
                Some(true),
                alias,
                "destination_collision_or_redirect",
                "source_identity_at_destination",
            ),
        ] {
            let source = deep_json(serde_json::json!({
                "id":42,"full_name":"fixture/source","fork":false,"archived":archived,
                "permissions":admin.map(|value| serde_json::json!({"admin":value}))
            }));
            let m = mock(vec![
                actor(),
                source.clone(),
                owner.clone(),
                destination.clone(),
                destination,
                source,
                owner.clone(),
            ]);
            let client = Github::connect_at("fixture-only", m.base).unwrap();
            let report = client
                .transfer_preflight(&repo, "fixture/source", "target", "source")
                .unwrap();
            assert_eq!(report["state"], state);
            assert_eq!(report["destination_observation"], observation);
            assert_eq!(report["source_admin_observed"], serde_json::json!(admin));
            for field in [
                "destination_available_proven",
                "destination_permission_verified",
                "dependency_coverage_complete",
                "transfer_authorized",
                "remote_mutation",
            ] {
                assert_eq!(report[field], false);
            }
            let trace = m.handle.join().unwrap();
            assert_eq!(trace.len(), 7);
            assert!(trace.iter().all(|line| line.starts_with("GET ")));
        }
    }

    #[test]
    fn transfer_preflight_refuses_malformed_destination_and_changed_evidence() {
        let repo = RepoId::new("github.com", 42).unwrap();
        let source = deep_json(serde_json::json!({
            "id":42,"full_name":"fixture/source","fork":false,"archived":false,
            "permissions":{"admin":true}
        }));
        let owner = deep_json(serde_json::json!({
            "id":51,"login":"target","type":"Organization"
        }));
        let missing = (404, String::new(), String::new());
        let malformed = deep_json(serde_json::json!({
            "id":60,"full_name":"../unsafe","has_wiki":false
        }));
        let occupied = deep_json(serde_json::json!({
            "id":60,"full_name":"target/source","has_wiki":false
        }));
        let revoked = deep_json(serde_json::json!({
            "id":42,"full_name":"fixture/source","fork":false,"archived":false,
            "permissions":{"admin":false}
        }));
        let changed_owner = deep_json(serde_json::json!({
            "id":52,"login":"target","type":"Organization"
        }));
        for (responses, expected) in [
            (
                vec![actor(), source.clone(), owner.clone(), malformed],
                Failure::Malformed,
            ),
            (
                vec![
                    actor(),
                    source.clone(),
                    owner.clone(),
                    (403, String::new(), String::new()),
                ],
                Failure::Forbidden,
            ),
            (
                vec![
                    actor(),
                    source.clone(),
                    owner.clone(),
                    missing.clone(),
                    occupied,
                    source.clone(),
                    owner.clone(),
                ],
                Failure::EvidenceChanged,
            ),
            (
                vec![
                    actor(),
                    source.clone(),
                    owner.clone(),
                    missing.clone(),
                    missing.clone(),
                    revoked,
                ],
                Failure::EvidenceChanged,
            ),
            (
                vec![
                    actor(),
                    source.clone(),
                    owner.clone(),
                    missing.clone(),
                    missing,
                    source.clone(),
                    changed_owner,
                ],
                Failure::EvidenceChanged,
            ),
        ] {
            let count = responses.len();
            let m = mock(responses);
            let client = Github::connect_at("fixture-only", m.base).unwrap();
            assert_eq!(
                client
                    .transfer_preflight(&repo, "fixture/source", "target", "source")
                    .unwrap_err(),
                expected
            );
            let trace = m.handle.join().unwrap();
            assert_eq!(trace.len(), count);
            assert!(trace.iter().all(|line| line.starts_with("GET ")));
        }
    }
}
