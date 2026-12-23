//! Historical inventory snapshots, separate from live credential authorization.
//! Never infer deletion from missing rows or use persisted scope as live authority.

use crate::db_guard;
use crate::inventory::{valid_path, Failure, Inventory, RepoId, Repository, Scope};
use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::time::Duration;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StoreError {
    Database,
    UnsafePath,
    Invalid,
    UnknownSchema,
    FutureSchema,
    Conflict,
}
impl From<rusqlite::Error> for StoreError {
    fn from(_: rusqlite::Error) -> Self {
        Self::Database
    }
}
impl From<db_guard::PathError> for StoreError {
    fn from(_: db_guard::PathError) -> Self {
        Self::UnsafePath
    }
}
type Result<T> = std::result::Result<T, StoreError>;

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct Snapshot {
    pub scope: Scope,
    pub observed_at: u64,
    pub pages: usize,
    pub failure: Option<Failure>,
    pub repositories: Vec<Repository>,
}

impl Snapshot {
    pub fn from_inventory(inventory: &Inventory, observed_at: u64) -> Self {
        Self {
            scope: inventory.scope.clone(),
            observed_at,
            pages: inventory.pages,
            failure: inventory.failure,
            repositories: inventory.repositories.values().cloned().collect(),
        }
    }

    /// Historical observation, explicitly not a current inventory or authorization.
    pub fn historical_json(&self) -> String {
        serde_json::json!({
            "schema_version": 1,
            "completeness": "historical",
            "observed_at_unix": self.observed_at,
            "scope": self.scope,
            "source_complete": self.failure.is_none(),
            "pages": self.pages,
            "repositories": self.repositories,
            "warnings": self.failure.into_iter().collect::<Vec<_>>(),
            "live_authority": false,
            "remote_mutation": false
        })
        .to_string()
    }

    /// Virtual owner groups are labels only, never transfer or permission plans.
    pub fn group_summary(&self) -> serde_json::Value {
        let mut groups = std::collections::BTreeMap::<String, [usize; 3]>::new();
        for repo in &self.repositories {
            let owner = repo
                .path
                .split('/')
                .next()
                .unwrap_or("")
                .to_ascii_lowercase();
            let counts = groups.entry(owner).or_default();
            counts[0] += 1;
            if repo.fork {
                counts[1] += 1;
            }
            if repo.archived {
                counts[2] += 1;
            }
        }
        let group_count = groups.len();
        let groups: Vec<_> = groups
            .into_iter()
            .take(1000)
            .map(|(owner, counts)| {
                serde_json::json!({
                    "owner_label":owner,
                    "repositories":counts[0],
                    "forks":counts[1],
                    "archived":counts[2]
                })
            })
            .collect();
        serde_json::json!({
            "schema_version":1,
            "scope":self.scope,
            "completeness":"historical",
            "source_complete":self.failure.is_none(),
            "observed_at_unix":self.observed_at,
            "groups":groups,
            "group_count":group_count,
            "groups_truncated":group_count>1000,
            "live_authority":false,
            "transfer_authorized":false,
            "remote_mutation":false
        })
    }

    /// Stable-ID ordered pages of the explicitly selected historical snapshot.
    pub fn inventory_page(&self, offset: usize, limit: usize) -> Result<serde_json::Value> {
        if !self.validate() || limit == 0 || limit > 100 || offset > self.repositories.len() {
            return Err(StoreError::Invalid);
        }
        let mut rows: Vec<_> = self.repositories.iter().collect();
        rows.sort_by(|a, b| a.id.cmp(&b.id));
        let end = (offset + limit).min(rows.len());
        Ok(serde_json::json!({
            "schema_version":1,
            "scope":self.scope,
            "completeness":"historical",
            "source_complete":self.failure.is_none(),
            "observed_at_unix":self.observed_at,
            "warnings":self.failure.into_iter().collect::<Vec<_>>(),
            "repositories":&rows[offset..end],
            "total_count":rows.len(),
            "next_offset":(end < rows.len()).then_some(end),
            "live_authority":false,
            "retention_authorized":false,
            "remote_mutation":false
        }))
    }

    /// Compare observations, never infer deletion, creation, or current access.
    pub fn changes_since(&self, previous: &Self) -> Result<serde_json::Value> {
        if !self.validate()
            || !previous.validate()
            || self.scope != previous.scope
            || self.observed_at <= previous.observed_at
        {
            return Err(StoreError::Invalid);
        }
        let old: std::collections::BTreeMap<_, _> = previous
            .repositories
            .iter()
            .map(|repo| (&repo.id, repo))
            .collect();
        let new: std::collections::BTreeMap<_, _> = self
            .repositories
            .iter()
            .map(|repo| (&repo.id, repo))
            .collect();
        let mut changed = Vec::new();
        let mut newly_observed = Vec::new();
        let mut not_observed = Vec::new();
        let mut counts = [0usize; 4];
        for (id, repo) in &new {
            match old.get(id) {
                Some(before) if before == repo => counts[0] += 1,
                Some(before) => {
                    counts[1] += 1;
                    if changed.len() < 1000 {
                        changed.push(serde_json::json!({"before":before,"after":repo}));
                    }
                }
                None => {
                    counts[2] += 1;
                    if newly_observed.len() < 1000 {
                        newly_observed.push(*repo);
                    }
                }
            }
        }
        for (id, repo) in &old {
            if !new.contains_key(id) {
                counts[3] += 1;
                if not_observed.len() < 1000 {
                    not_observed.push(*repo);
                }
            }
        }
        Ok(serde_json::json!({
            "schema_version":1,
            "scope":self.scope,
            "completeness":"historical",
            "previous_observed_at_unix":previous.observed_at,
            "observed_at_unix":self.observed_at,
            "previous_source_complete":previous.failure.is_none(),
            "source_complete":self.failure.is_none(),
            "previous_warnings":previous.failure.into_iter().collect::<Vec<_>>(),
            "warnings":self.failure.into_iter().collect::<Vec<_>>(),
            "unchanged_count":counts[0],
            "changed_count":counts[1],
            "newly_observed_count":counts[2],
            "not_observed_count":counts[3],
            "changed":changed,
            "newly_observed":newly_observed,
            "not_observed":not_observed,
            "truncated":counts[1..].iter().any(|&count| count > 1000),
            "absence_proven":false,
            "live_authority":false,
            "retention_authorized":false,
            "remote_mutation":false
        }))
    }

    pub(crate) fn validate(&self) -> bool {
        let valid_id = |id: &RepoId| RepoId::new(id.host(), id.provider_id()).as_ref() == Some(id);
        self.observed_at > 0
            && self.scope.selection > 0
            && valid_id(&self.scope.actor)
            && self.pages <= 10000
            && (self.failure.is_some() || self.pages > 0)
            && self.repositories.len() <= 100000
            && self.repositories.iter().all(|r| {
                valid_id(&r.id) && r.id.host() == self.scope.actor.host() && valid_path(&r.path)
            })
            && self
                .repositories
                .iter()
                .map(|r| &r.id)
                .collect::<std::collections::BTreeSet<_>>()
                .len()
                == self.repositories.len()
    }
}

const SCHEMA: &str = "
                    CREATE TABLE snapshot (
                        host TEXT NOT NULL, actor TEXT NOT NULL, selection TEXT NOT NULL,
                        observed_at INTEGER NOT NULL, payload TEXT NOT NULL,
                        PRIMARY KEY(host, actor, selection, observed_at)
                    );
                    PRAGMA application_id=1381255507;
                    PRAGMA user_version=1;
                ";
fn validate_schema(conn: &Connection) -> Result<()> {
    let canonical = Connection::open_in_memory()?;
    canonical.execute_batch(SCHEMA)?;
    if db_guard::schema_objects(conn)? != db_guard::schema_objects(&canonical)? {
        return Err(StoreError::UnknownSchema);
    }
    let check: String = conn.query_row("PRAGMA quick_check", [], |r| r.get(0))?;
    if check != "ok" {
        return Err(StoreError::Invalid);
    }
    Ok(())
}

pub struct SnapshotStore {
    conn: Connection,
}

impl SnapshotStore {
    /// Explicit local file only. The caller is responsible for private storage.
    pub fn open(path: &Path) -> Result<Self> {
        Self::initialize(db_guard::open(path, true, true)?)
    }

    /// Existing database only. No migration, initialization or write permission.
    pub fn open_read_only(path: &Path) -> Result<Self> {
        let conn = db_guard::open(path, false, false)?;
        conn.busy_timeout(Duration::from_secs(3))?;
        let version: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        let app: i64 = conn.query_row("PRAGMA application_id", [], |r| r.get(0))?;
        match (version, app) {
            (1, 1381255507) => {
                validate_schema(&conn)?;
                Ok(Self { conn })
            }
            (2.., 1381255507) => Err(StoreError::FutureSchema),
            _ => Err(StoreError::UnknownSchema),
        }
    }

    pub fn in_memory() -> Result<Self> {
        Self::initialize(Connection::open_in_memory()?)
    }

    fn initialize(mut conn: Connection) -> Result<Self> {
        conn.busy_timeout(Duration::from_secs(3))?;
        db_guard::configure(&conn)?;
        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let version: i64 = tx.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        let app: i64 = tx.query_row("PRAGMA application_id", [], |r| r.get(0))?;
        match (version, app) {
            (0, 0) => {
                let objects: i64 = tx.query_row(
                    "SELECT count(*) FROM sqlite_master WHERE name NOT LIKE 'sqlite_%'",
                    [],
                    |r| r.get(0),
                )?;
                if objects != 0 {
                    return Err(StoreError::UnknownSchema);
                }
                tx.execute_batch(SCHEMA)?;
            }
            (1, 1381255507) => {
                validate_schema(&tx)?;
            }
            (2.., 1381255507) => return Err(StoreError::FutureSchema),
            _ => return Err(StoreError::UnknownSchema),
        }
        tx.commit()?;
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.pragma_update(None, "synchronous", "FULL")?;
        Ok(Self { conn })
    }

    /// Immutable observation history; repeated identical writes are idempotent.
    /// Conflicting writes at the same timestamp must be reconciled, not replaced.
    pub fn record(&mut self, snapshot: &Snapshot) -> Result<()> {
        if !snapshot.validate() {
            return Err(StoreError::Invalid);
        }
        let at = i64::try_from(snapshot.observed_at).map_err(|_| StoreError::Invalid)?;
        let actor = snapshot.scope.actor.provider_id().to_string();
        let selection = snapshot.scope.selection.to_string();
        let payload = serde_json::to_string(snapshot).map_err(|_| StoreError::Invalid)?;
        if payload.len() > 32 * 1024 * 1024 {
            return Err(StoreError::Invalid);
        }
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let prior: Option<String> = tx.query_row(
            "SELECT payload FROM snapshot WHERE host=?1 AND actor=?2 AND selection=?3 AND observed_at=?4",
            params![snapshot.scope.actor.host(),actor,selection,at], |r| r.get(0)
        ).optional()?;
        match prior {
            Some(value) if value == payload => {}
            Some(_) => return Err(StoreError::Conflict),
            None => {
                tx.execute(
                    "INSERT INTO snapshot VALUES (?1,?2,?3,?4,?5)",
                    params![snapshot.scope.actor.host(), actor, selection, at, payload],
                )?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    /// Both rows are read by one SQLite statement, not two moving latest queries.
    pub fn latest_changes(&self, scope: &Scope) -> Result<Option<serde_json::Value>> {
        let observations = self.latest_pair(scope)?;
        match observations.as_slice() {
            [latest, previous] => latest.changes_since(previous).map(Some),
            _ => Ok(None),
        }
    }

    /// Pin the latest and previous observations in one read transaction/statement.
    pub fn latest_pair(&self, scope: &Scope) -> Result<Vec<Snapshot>> {
        let mut stmt = self.conn.prepare(
            "SELECT observed_at,payload FROM snapshot WHERE host=?1 AND actor=?2 AND selection=?3 ORDER BY observed_at DESC LIMIT 2",
        )?;
        let mut rows = stmt.query(params![
            scope.actor.host(),
            scope.actor.provider_id().to_string(),
            scope.selection.to_string()
        ])?;
        let mut observations = Vec::new();
        while let Some(row) = rows.next()? {
            let at: i64 = row.get(0)?;
            let raw: String = row.get(1)?;
            observations.push(Self::decode(scope, at, &raw)?);
        }
        Ok(observations)
    }

    /// Historical only: never represents revalidated access or authorization.
    pub fn latest(&self, scope: &Scope) -> Result<Option<Snapshot>> {
        let raw: Option<(i64, String)> = self.conn.query_row(
            "SELECT observed_at,payload FROM snapshot WHERE host=?1 AND actor=?2 AND selection=?3 ORDER BY observed_at DESC LIMIT 1",
            params![scope.actor.host(),scope.actor.provider_id().to_string(),scope.selection.to_string()],
            |r| Ok((r.get(0)?,r.get(1)?))
        ).optional()?;
        let Some((at, raw)) = raw else {
            return Ok(None);
        };
        Self::decode(scope, at, &raw).map(Some)
    }

    fn decode(scope: &Scope, at: i64, raw: &str) -> Result<Snapshot> {
        if raw.len() > 32 * 1024 * 1024 {
            return Err(StoreError::Invalid);
        }
        let data: Snapshot = serde_json::from_str(raw).map_err(|_| StoreError::Invalid)?;
        if !data.validate()
            || &data.scope != scope
            || i64::try_from(data.observed_at).ok() != Some(at)
        {
            return Err(StoreError::Invalid);
        }
        Ok(data)
    }
}

/// User labels are bound to stable IDs, not mutable repository paths.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
struct Preference {
    repository: RepoId,
    alias: Option<String>,
    group: Option<String>,
    excluded: bool,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Preferences {
    schema_version: u32,
    scope: Scope,
    revision: u32,
    entries: Vec<Preference>,
}

impl Preferences {
    fn validate(&self, scope: &Scope) -> bool {
        let label = |value: &str| {
            !value.trim().is_empty() && value.len() <= 128 && !value.chars().any(char::is_control)
        };
        self.schema_version == 1
            && &self.scope == scope
            && scope.selection > 0
            && scope.actor.host() == "github.com"
            && self.revision > 0
            && self.entries.len() <= 1000
            && self.entries.iter().all(|entry| {
                entry.repository.host() == scope.actor.host()
                    && entry.alias.as_deref().is_none_or(label)
                    && entry.group.as_deref().is_none_or(label)
            })
            && self
                .entries
                .iter()
                .map(|entry| &entry.repository)
                .collect::<std::collections::BTreeSet<_>>()
                .len()
                == self.entries.len()
    }

    pub fn parse(scope: &Scope, bytes: &[u8]) -> Result<Self> {
        if bytes.len() > 512 * 1024 {
            return Err(StoreError::Invalid);
        }
        let mut value: Self = serde_json::from_slice(bytes).map_err(|_| StoreError::Invalid)?;
        if !value.validate(scope) {
            return Err(StoreError::Invalid);
        }
        value
            .entries
            .sort_by(|a, b| a.repository.cmp(&b.repository));
        Ok(value)
    }

    /// Presentational filtering only: retain excluded identities and unknown labels.
    pub fn view(&self, snapshot: &Snapshot) -> Result<serde_json::Value> {
        if !snapshot.validate() || !self.validate(&snapshot.scope) {
            return Err(StoreError::Invalid);
        }
        let labels: std::collections::BTreeMap<_, _> = self
            .entries
            .iter()
            .map(|entry| (&entry.repository, entry))
            .collect();
        let observed: std::collections::BTreeSet<_> =
            snapshot.repositories.iter().map(|repo| &repo.id).collect();
        let mut visible = Vec::new();
        let mut excluded = Vec::new();
        let mut visible_count = 0;
        let mut excluded_count = 0;
        for repo in &snapshot.repositories {
            let preference = labels.get(&repo.id);
            let is_excluded = preference.is_some_and(|entry| entry.excluded);
            let (rows, count) = if is_excluded {
                (&mut excluded, &mut excluded_count)
            } else {
                (&mut visible, &mut visible_count)
            };
            *count += 1;
            if rows.len() >= 1000 {
                continue;
            }
            let row = serde_json::json!({
                "repository":repo,
                "alias":preference.and_then(|entry| entry.alias.as_deref()),
                "group":preference.and_then(|entry| entry.group.as_deref()),
                "excluded":preference.is_some_and(|entry| entry.excluded)
            });
            rows.push(row);
        }
        let unmatched = self
            .entries
            .iter()
            .filter(|entry| !observed.contains(&entry.repository))
            .count();
        Ok(serde_json::json!({
            "schema_version":1,
            "scope":snapshot.scope,
            "completeness":"historical",
            "source_complete":snapshot.failure.is_none(),
            "observed_at_unix":snapshot.observed_at,
            "preference_revision":self.revision,
            "visible_count":visible_count,
            "excluded_count":excluded_count,
            "unmatched_preference_count":unmatched,
            "truncated":visible_count>1000 || excluded_count>1000,
            "visible":visible,
            "excluded":excluded,
            "live_authority":false,
            "retention_authorized":false,
            "remote_mutation":false
        }))
    }
}

const PREF_SCHEMA: &str = "
CREATE TABLE preference_revision(
    host TEXT NOT NULL, actor TEXT NOT NULL, selection TEXT NOT NULL,
    revision INTEGER NOT NULL, payload TEXT NOT NULL,
    PRIMARY KEY(host,actor,selection,revision)
);
PRAGMA application_id=1381256278;
PRAGMA user_version=1;";

pub struct PreferenceStore {
    conn: Connection,
}

fn validate_pref_schema(conn: &Connection) -> Result<()> {
    let canonical = Connection::open_in_memory()?;
    canonical.execute_batch(PREF_SCHEMA)?;
    let version: i64 = conn.query_row("PRAGMA user_version", [], |row| row.get(0))?;
    let app: i64 = conn.query_row("PRAGMA application_id", [], |row| row.get(0))?;
    if version != 1
        || app != 1381256278
        || db_guard::schema_objects(conn)? != db_guard::schema_objects(&canonical)?
    {
        return Err(StoreError::UnknownSchema);
    }
    Ok(())
}

impl PreferenceStore {
    pub fn open(path: &Path) -> Result<Self> {
        let mut conn = db_guard::open(path, true, true)?;
        conn.busy_timeout(Duration::from_secs(3))?;
        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let version: i64 = tx.query_row("PRAGMA user_version", [], |row| row.get(0))?;
        let app: i64 = tx.query_row("PRAGMA application_id", [], |row| row.get(0))?;
        if version == 0 && app == 0 && db_guard::schema_objects(&tx)?.is_empty() {
            tx.execute_batch(PREF_SCHEMA)?;
        }
        validate_pref_schema(&tx)?;
        tx.commit()?;
        Ok(Self { conn })
    }

    pub fn open_read_only(path: &Path) -> Result<Self> {
        let conn = db_guard::open(path, false, false)?;
        conn.busy_timeout(Duration::from_secs(3))?;
        validate_pref_schema(&conn)?;
        Ok(Self { conn })
    }

    /// Exact revision sequence: identical retries succeed; stale writers fail.
    pub fn record(&mut self, scope: &Scope, bytes: &[u8]) -> Result<u32> {
        let value = Preferences::parse(scope, bytes)?;
        let payload = serde_json::to_string(&value).map_err(|_| StoreError::Invalid)?;
        let actor = scope.actor.provider_id().to_string();
        let selection = scope.selection.to_string();
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let prior: Option<(u32, String)> = tx.query_row(
            "SELECT revision,payload FROM preference_revision WHERE host=?1 AND actor=?2 AND selection=?3 ORDER BY revision DESC LIMIT 1",
            params![scope.actor.host(),actor,selection],
            |row| Ok((row.get(0)?,row.get(1)?)),
        ).optional()?;
        match prior {
            Some((revision, old)) if revision == value.revision && old == payload => {}
            Some((revision, _)) if revision.checked_add(1) != Some(value.revision) => {
                return Err(StoreError::Conflict);
            }
            None if value.revision != 1 => return Err(StoreError::Conflict),
            _ => {
                tx.execute(
                    "INSERT INTO preference_revision VALUES (?1,?2,?3,?4,?5)",
                    params![
                        scope.actor.host(),
                        actor,
                        selection,
                        value.revision,
                        payload
                    ],
                )?;
            }
        }
        tx.commit()?;
        Ok(value.revision)
    }

    pub fn latest(&self, scope: &Scope) -> Result<Option<Preferences>> {
        let prior: Option<(u32, String)> = self.conn.query_row(
            "SELECT revision,payload FROM preference_revision WHERE host=?1 AND actor=?2 AND selection=?3 ORDER BY revision DESC LIMIT 1",
            params![scope.actor.host(),scope.actor.provider_id().to_string(),scope.selection.to_string()],
            |row| Ok((row.get(0)?,row.get(1)?)),
        ).optional()?;
        let Some((revision, payload)) = prior else {
            return Ok(None);
        };
        let value = Preferences::parse(scope, payload.as_bytes())?;
        if value.revision != revision {
            return Err(StoreError::Invalid);
        }
        Ok(Some(value))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scope(actor: u64, selection: u64) -> Scope {
        Scope {
            actor: RepoId::new("github.com", actor).unwrap(),
            selection,
        }
    }
    fn fixture(scope: Scope, at: u64) -> Snapshot {
        Snapshot {
            scope,
            observed_at: at,
            pages: 1,
            failure: None,
            repositories: vec![Repository {
                id: RepoId::new("github.com", 42).unwrap(),
                path: "fixture/repo".into(),
                fork: true,
                archived: false,
            }],
        }
    }

    #[test]
    fn historical_inventory_and_rename_json_golden() {
        let first = fixture(scope(1, 1), 10);
        let mut next = fixture(scope(1, 1), 20);
        next.repositories[0].path = "fixture/renamed".into();
        next.failure = Some(Failure::Cancelled);
        let scope = serde_json::json!({
            "actor":{"host":"github.com","provider_id":1},"selection":1
        });
        let before = serde_json::json!({
            "id":{"host":"github.com","provider_id":42},
            "path":"fixture/repo","fork":true,"archived":false
        });
        let after = serde_json::json!({
            "id":{"host":"github.com","provider_id":42},
            "path":"fixture/renamed","fork":true,"archived":false
        });
        assert_eq!(
            next.inventory_page(0, 100).unwrap(),
            serde_json::json!({
                "schema_version":1,"scope":scope,"completeness":"historical",
                "source_complete":false,"observed_at_unix":20,"warnings":["cancelled"],
                "repositories":[after],"total_count":1,"next_offset":null,
                "live_authority":false,"retention_authorized":false,"remote_mutation":false
            })
        );
        assert_eq!(
            next.changes_since(&first).unwrap(),
            serde_json::json!({
                "schema_version":1,"scope":scope,"completeness":"historical",
                "previous_observed_at_unix":10,"observed_at_unix":20,
                "previous_source_complete":true,"source_complete":false,
                "previous_warnings":[],"warnings":["cancelled"],
                "unchanged_count":0,"changed_count":1,"newly_observed_count":0,
                "not_observed_count":0,"changed":[{"before":before,"after":after}],
                "newly_observed":[],"not_observed":[],"truncated":false,
                "absence_proven":false,"live_authority":false,
                "retention_authorized":false,"remote_mutation":false
            })
        );
    }

    #[test]
    fn history_survives_reopen_without_scope_leakage() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("inventory.db");
        let a = scope(1, 1);
        let b = scope(1, 2);
        let c = scope(2, 1);
        {
            let mut store = SnapshotStore::open(&path).unwrap();
            let first = fixture(a.clone(), 10);
            store.record(&first).unwrap();
            store.record(&first).unwrap();
            store.record(&fixture(b.clone(), 20)).unwrap();
            let mut partial = fixture(a.clone(), 30);
            partial.failure = Some(Failure::Forbidden);
            partial.repositories.clear();
            store.record(&partial).unwrap();
        }
        let store = SnapshotStore::open(&path).unwrap();
        assert_eq!(
            store.latest(&a).unwrap().unwrap().failure,
            Some(Failure::Forbidden)
        );
        assert_eq!(store.latest(&b).unwrap().unwrap().observed_at, 20);
        assert_eq!(store.latest(&c).unwrap(), None);
        let count: i64 = store
            .conn
            .query_row("SELECT count(*) FROM snapshot", [], |r| r.get(0))
            .unwrap();
        assert_eq!(count, 3);
    }

    #[test]
    fn historical_changes_preserve_partial_missing_and_stable_identity() {
        let selected = scope(1, 1);
        let mut db = SnapshotStore::in_memory().unwrap();
        let first = fixture(selected.clone(), 10);
        db.record(&first).unwrap();
        assert!(db.latest_changes(&selected).unwrap().is_none());
        let mut next = fixture(selected.clone(), 20);
        next.repositories[0].path = "fixture/renamed".into();
        next.repositories.push(Repository {
            id: RepoId::new("github.com", 43).unwrap(),
            path: "fixture/new".into(),
            fork: false,
            archived: false,
        });
        db.record(&next).unwrap();
        db.record(&fixture(scope(2, 1), 25)).unwrap();
        let changed = db.latest_changes(&selected).unwrap().unwrap();
        assert_eq!(changed["changed_count"], 1);
        assert_eq!(changed["newly_observed_count"], 1);
        assert_eq!(changed["changed"][0]["before"]["path"], "fixture/repo");
        assert_eq!(changed["changed"][0]["after"]["path"], "fixture/renamed");
        let mut partial = fixture(selected.clone(), 30);
        partial.failure = Some(Failure::RateLimited);
        partial.repositories.clear();
        db.record(&partial).unwrap();
        let missing = db.latest_changes(&selected).unwrap().unwrap();
        assert_eq!(missing["not_observed_count"], 2);
        assert_eq!(missing["source_complete"], false);
        assert_eq!(missing["absence_proven"], false);
        assert_eq!(missing["retention_authorized"], false);
        assert!(first.changes_since(&next).is_err());
        assert!(next.changes_since(&fixture(scope(1, 2), 10)).is_err());
        assert!(db.latest_changes(&scope(1, 2)).unwrap().is_none());
    }

    #[test]
    fn historical_pages_and_changes_bound_output() {
        let selected = scope(1, 1);
        let first = fixture(selected.clone(), 10);
        let mut next = fixture(selected, 20);
        next.repositories = (100..1200)
            .rev()
            .map(|id| Repository {
                id: RepoId::new("github.com", id).unwrap(),
                path: format!("fixture/repo-{id}"),
                fork: false,
                archived: false,
            })
            .collect();
        let page = next.inventory_page(0, 100).unwrap();
        assert_eq!(page["repositories"][0]["id"]["provider_id"], 100);
        assert_eq!(page["next_offset"], 100);
        let tail = next.inventory_page(1099, 100).unwrap();
        assert_eq!(tail["repositories"].as_array().unwrap().len(), 1);
        assert!(tail["next_offset"].is_null());
        assert!(next.inventory_page(1101, 1).is_err());
        assert!(next.inventory_page(0, 101).is_err());
        assert!(next.inventory_page(0, 0).is_err());
        let changes = next.changes_since(&first).unwrap();
        assert_eq!(changes["newly_observed_count"], 1100);
        assert_eq!(changes["newly_observed"].as_array().unwrap().len(), 1000);
        assert_eq!(changes["truncated"], true);
    }

    #[test]
    fn historical_reader_does_not_create_or_modify_database() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("history.db");
        assert!(SnapshotStore::open_read_only(&path).is_err());
        assert!(!path.exists());
        let observation = fixture(scope(1, 1), 10);
        {
            let mut store = SnapshotStore::open(&path).unwrap();
            store.record(&observation).unwrap();
        }
        let mut reader = SnapshotStore::open_read_only(&path).unwrap();
        let stored = reader.latest(&observation.scope).unwrap().unwrap();
        assert_eq!(stored, observation);
        let json: serde_json::Value = serde_json::from_str(&stored.historical_json()).unwrap();
        assert_eq!(json["live_authority"], false);
        assert_eq!(json["completeness"], "historical");
        assert!(reader.record(&fixture(scope(1, 1), 20)).is_err());
    }

    #[test]
    fn conflicting_or_invalid_snapshots_fail_closed() {
        let mut store = SnapshotStore::in_memory().unwrap();
        let mut snapshot = fixture(scope(1, 1), 10);
        store.record(&snapshot).unwrap();
        snapshot.repositories[0].path = "fixture/renamed".into();
        assert_eq!(store.record(&snapshot), Err(StoreError::Conflict));
        snapshot.observed_at = 20;
        snapshot.repositories[0].path = "../bad".into();
        assert_eq!(store.record(&snapshot), Err(StoreError::Invalid));
        assert_eq!(
            store.latest(&snapshot.scope).unwrap().unwrap().observed_at,
            10
        );
    }

    #[test]
    fn matching_snapshot_version_with_modified_schema_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("state.db");
        let db = SnapshotStore::open(&path).unwrap();
        db.conn
            .execute_batch("CREATE TABLE unexpected(x INT)")
            .unwrap();
        drop(db);
        assert!(matches!(
            SnapshotStore::open(&path),
            Err(StoreError::UnknownSchema)
        ));
        assert!(matches!(
            SnapshotStore::open_read_only(&path),
            Err(StoreError::UnknownSchema)
        ));
    }

    #[test]
    fn foreign_database_and_corrupted_payload_are_refused() {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch("CREATE TABLE unrelated(id INT); PRAGMA user_version=1;")
            .unwrap();
        assert!(matches!(
            SnapshotStore::initialize(conn),
            Err(StoreError::UnknownSchema)
        ));
        let mut store = SnapshotStore::in_memory().unwrap();
        let snapshot = fixture(scope(1, 1), 10);
        store.record(&snapshot).unwrap();
        store
            .conn
            .execute("UPDATE snapshot SET payload='{}'", [])
            .unwrap();
        assert_eq!(store.latest(&snapshot.scope), Err(StoreError::Invalid));
    }

    #[test]
    fn preferences_survive_rename_and_reject_scope_conflict() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("preferences.db");
        let selected = scope(1, 2);
        let other = scope(1, 3);
        let mut snapshot = fixture(selected.clone(), 10);
        let mut value = Preferences {
            schema_version: 1,
            scope: selected.clone(),
            revision: 1,
            entries: vec![Preference {
                repository: snapshot.repositories[0].id.clone(),
                alias: Some("maintained project".into()),
                group: Some("tools".into()),
                excluded: true,
            }],
        };
        let mut store = PreferenceStore::open(&path).unwrap();
        let bytes = serde_json::to_vec(&value).unwrap();
        assert_eq!(store.record(&selected, &bytes), Ok(1));
        assert_eq!(store.record(&selected, &bytes), Ok(1));
        assert_eq!(store.record(&other, &bytes), Err(StoreError::Invalid));
        value.entries[0].excluded = false;
        let bytes = serde_json::to_vec(&value).unwrap();
        assert_eq!(store.record(&selected, &bytes), Err(StoreError::Conflict));
        drop(store);
        let store = PreferenceStore::open_read_only(&path).unwrap();
        let saved = store.latest(&selected).unwrap().unwrap();
        assert!(store.latest(&other).unwrap().is_none());
        snapshot.repositories[0].path = "renamed/new-name".into();
        let report = saved.view(&snapshot).unwrap();
        assert_eq!(report["excluded_count"], 1);
        assert_eq!(report["excluded"][0]["alias"], "maintained project");
        assert_eq!(report["retention_authorized"], false);
        snapshot.repositories[0].id = RepoId::new("github.com", 43).unwrap();
        let report = saved.view(&snapshot).unwrap();
        assert_eq!(report["visible_count"], 1);
        assert_eq!(report["unmatched_preference_count"], 1);
        snapshot.scope = other;
        assert!(saved.view(&snapshot).is_err());
    }

    #[test]
    fn historical_views_bound_output_without_losing_counts() {
        let selected = scope(1, 1);
        let mut snapshot = fixture(selected.clone(), 10);
        snapshot.repositories = (1..=1100)
            .map(|id| Repository {
                id: RepoId::new("github.com", id).unwrap(),
                path: format!("owner{id}/repo"),
                fork: false,
                archived: false,
            })
            .collect();
        let summary = snapshot.group_summary();
        assert_eq!(summary["group_count"], 1100);
        assert_eq!(summary["groups"].as_array().unwrap().len(), 1000);
        assert_eq!(summary["groups_truncated"], true);
        let bytes = serde_json::to_vec(&serde_json::json!({
            "schema_version":1,"scope":selected,"revision":1,"entries":[]
        }))
        .unwrap();
        let preferences = Preferences::parse(&selected, &bytes).unwrap();
        let view = preferences.view(&snapshot).unwrap();
        assert_eq!(view["visible_count"], 1100);
        assert_eq!(view["visible"].as_array().unwrap().len(), 1000);
        assert_eq!(view["truncated"], true);
        assert_eq!(view["retention_authorized"], false);
    }
}
