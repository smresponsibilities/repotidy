//! Persistent upstream knowledge independent of fork lifetime. No credential fields.

use crate::db_guard;
use crate::inventory::RepoId;
use rusqlite::backup::{Backup, StepResult};
use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};
use serde::{Deserialize, Serialize};
use std::fs::OpenOptions;
use std::path::Path;
use std::time::Duration;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LedgerError {
    Database,
    UnsafePath,
    FutureSchema,
    UnknownSchema,
    MigrationRequired,
    BackupExists,
    BackupFailed,
    Integrity,
    Conflict,
    Invalid,
}

impl From<rusqlite::Error> for LedgerError {
    fn from(_: rusqlite::Error) -> Self {
        Self::Database
    }
}

impl From<db_guard::PathError> for LedgerError {
    fn from(_: db_guard::PathError) -> Self {
        Self::UnsafePath
    }
}
type Result<T> = std::result::Result<T, LedgerError>;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EventKind {
    Opened,
    Drafted,
    Merged,
    Closed,
    Reopened,
    ReviewRequested,
    ChangesRequested,
}
impl EventKind {
    fn key(self) -> &'static str {
        match self {
            Self::Opened => "opened",
            Self::Drafted => "drafted",
            Self::Merged => "merged",
            Self::Closed => "closed",
            Self::Reopened => "reopened",
            Self::ReviewRequested => "review_requested",
            Self::ChangesRequested => "changes_requested",
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ContributionEvent {
    pub event_id: String,
    pub kind: EventKind,
    pub head: Option<String>,
    pub observed_at: u64,
}

const LEGACY_SCHEMA: &str = "                    CREATE TABLE upstream(host TEXT NOT NULL, id TEXT NOT NULL, path TEXT NOT NULL, PRIMARY KEY(host,id));
                    CREATE TABLE alias(host TEXT NOT NULL, upstream_id TEXT NOT NULL, path TEXT NOT NULL,
                        PRIMARY KEY(host,upstream_id,path), FOREIGN KEY(host,upstream_id) REFERENCES upstream(host,id));
                    CREATE TABLE workspace(host TEXT NOT NULL, id TEXT NOT NULL, upstream_host TEXT NOT NULL,
                        upstream_id TEXT NOT NULL, retired INTEGER NOT NULL DEFAULT 0 CHECK(retired IN (0,1)),
                        PRIMARY KEY(host,id), FOREIGN KEY(upstream_host,upstream_id) REFERENCES upstream(host,id));
                    CREATE TABLE recipe(host TEXT NOT NULL, upstream_id TEXT NOT NULL, name TEXT NOT NULL,
                        revision INTEGER NOT NULL CHECK(revision>0), body TEXT NOT NULL,
                        PRIMARY KEY(host,upstream_id,name,revision), FOREIGN KEY(host,upstream_id) REFERENCES upstream(host,id));
";
const UPGRADE_SCHEMA: &str = "                    CREATE TABLE contribution(host TEXT NOT NULL, upstream_id TEXT NOT NULL, pr TEXT NOT NULL,
                        project TEXT NOT NULL, workspace_host TEXT, workspace_id TEXT,
                        PRIMARY KEY(host,upstream_id,pr),
                        FOREIGN KEY(host,upstream_id) REFERENCES upstream(host,id),
                        FOREIGN KEY(workspace_host,workspace_id) REFERENCES workspace(host,id),
                        CHECK((workspace_host IS NULL) = (workspace_id IS NULL)));
                    CREATE TABLE contribution_event(host TEXT NOT NULL, upstream_id TEXT NOT NULL, pr TEXT NOT NULL,
                        event_id TEXT NOT NULL, kind TEXT NOT NULL, head TEXT, observed_at INTEGER NOT NULL,
                        PRIMARY KEY(host,upstream_id,pr,event_id),
                        FOREIGN KEY(host,upstream_id,pr) REFERENCES contribution(host,upstream_id,pr));
                    PRAGMA application_id=1381256276;
                    PRAGMA user_version=2;
";

fn integrity(conn: &Connection) -> Result<()> {
    let result: String = conn.query_row("PRAGMA integrity_check", [], |row| row.get(0))?;
    let mut stmt = conn.prepare("PRAGMA foreign_key_check")?;
    if result != "ok" || stmt.query([])?.next()?.is_some() {
        return Err(LedgerError::Integrity);
    }
    Ok(())
}

fn schema(conn: &Connection) -> Result<(i64, i64)> {
    Ok((
        conn.query_row("PRAGMA user_version", [], |r| r.get(0))?,
        conn.query_row("PRAGMA application_id", [], |r| r.get(0))?,
    ))
}

// Compare the exact known legacy schema to a canonical fresh database;
// unknown tables, triggers, indexes or modified column constraints are refused.
fn validate_legacy(conn: &Connection) -> Result<()> {
    if schema(conn)? != (1, 0) {
        return Err(LedgerError::UnknownSchema);
    }
    let canonical = Connection::open_in_memory()?;
    canonical.execute_batch(LEGACY_SCHEMA)?;
    if db_guard::schema_objects(conn)? != db_guard::schema_objects(&canonical)? {
        return Err(LedgerError::UnknownSchema);
    }
    integrity(conn)
}

fn open_existing(path: &Path) -> Result<Connection> {
    let conn = db_guard::open(path, true, false)?;
    conn.busy_timeout(Duration::from_secs(3))?;
    conn.pragma_update(None, "foreign_keys", true)?;
    Ok(conn)
}

fn backup_to(source: &Connection, path: &Path) -> Result<()> {
    backup_to_with_progress(source, path, || Ok(()))
}

// Internal deterministic test seam, called between SQLite backup steps only.
fn backup_to_with_progress(
    source: &Connection,
    path: &Path,
    mut between_steps: impl FnMut() -> Result<()>,
) -> Result<()> {
    // Exclusively reserve a new file: no overwrite, including symlink targets.
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let file = options.open(path).map_err(|err| {
        if err.kind() == std::io::ErrorKind::AlreadyExists {
            LedgerError::BackupExists
        } else {
            LedgerError::BackupFailed
        }
    })?;
    drop(file);
    // Destination must be an explicitly chosen path in a caller-controlled private directory.
    let mut destination = open_existing(path)?;
    {
        let backup = Backup::new(source, &mut destination)?;
        let deadline = std::time::Instant::now() + Duration::from_secs(10);
        loop {
            if std::time::Instant::now() >= deadline {
                return Err(LedgerError::BackupFailed);
            }
            match backup.step(128)? {
                StepResult::Done => break,
                StepResult::More => between_steps()?,
                StepResult::Busy | StepResult::Locked => {
                    std::thread::sleep(Duration::from_millis(10))
                }
                _ => return Err(LedgerError::BackupFailed),
            }
        }
    }
    destination.pragma_update(None, "journal_mode", "DELETE")?;
    destination.pragma_update(None, "synchronous", "FULL")?;
    integrity(&destination)?;
    if schema(source)? != schema(&destination)?
        || db_guard::schema_objects(source)? != db_guard::schema_objects(&destination)?
    {
        return Err(LedgerError::Integrity);
    }
    drop(destination);
    let reopened = db_guard::open(path, false, false)?;
    integrity(&reopened)?;
    if schema(source)? != schema(&reopened)? {
        return Err(LedgerError::Integrity);
    }
    Ok(())
}

/// Explicit single-recipe exchange. No claim of complete ledger export.
#[derive(Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct PortableRecipe {
    schema_version: u32,
    upstream: RepoId,
    name: String,
    revision: u32,
    body: String,
}

impl PortableRecipe {
    pub fn parse(bytes: &[u8]) -> Result<Self> {
        if bytes.len() > 512 * 1024 {
            return Err(LedgerError::Invalid);
        }
        let recipe: Self = serde_json::from_slice(bytes).map_err(|_| LedgerError::Invalid)?;
        if recipe.schema_version != 1
            || recipe.name.is_empty()
            || recipe.name.len() > 128
            || recipe.revision == 0
            || recipe.body.len() > 65536
        {
            return Err(LedgerError::Invalid);
        }
        Ok(recipe)
    }

    pub fn json(&self) -> Result<String> {
        serde_json::to_string(self).map_err(|_| LedgerError::Invalid)
    }
}

pub const MAX_PORTABLE_LEDGER: usize = 16 * 1024 * 1024;

// Stable IDs are decimal strings so JSON consumers cannot round u64 values.
type UpstreamRow = (String, String, String);
type WorkspaceRow = (String, String, String, String, u8);
type RecipeRow = (String, String, String, u32, String);
type ContributionRow = (
    String,
    String,
    String,
    String,
    Option<String>,
    Option<String>,
);
type EventRow = (String, String, String, String, String, Option<String>, u64);

/// Explicit private logical exchange; never used by the MCP index.
#[derive(Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct PortableLedger {
    schema_version: u32,
    upstreams: Vec<UpstreamRow>,
    aliases: Vec<UpstreamRow>,
    workspaces: Vec<WorkspaceRow>,
    recipes: Vec<RecipeRow>,
    contributions: Vec<ContributionRow>,
    events: Vec<EventRow>,
}

fn portable_id(host: &str, id: &str) -> Result<RepoId> {
    let value = id.parse::<u64>().map_err(|_| LedgerError::Invalid)?;
    let identity = RepoId::new(host, value).ok_or(LedgerError::Invalid)?;
    if identity.host() != host || value.to_string() != id {
        return Err(LedgerError::Invalid);
    }
    Ok(identity)
}

fn portable_rows<T: serde::de::DeserializeOwned>(
    conn: &Connection,
    query: &str,
    budget: &mut usize,
) -> Result<Vec<T>> {
    let mut stmt = conn.prepare(query)?;
    let mut rows = stmt.query([])?;
    let mut result = Vec::new();
    while let Some(row) = rows.next()? {
        let raw: String = row.get(0)?;
        *budget = budget
            .checked_sub(raw.len() + 1)
            .ok_or(LedgerError::Invalid)?;
        if result.len() >= 100_000 || raw.len() > 512 * 1024 {
            return Err(LedgerError::Invalid);
        }
        result.push(serde_json::from_str(&raw).map_err(|_| LedgerError::Integrity)?);
    }
    Ok(result)
}

// The caller controls this private local directory; no protection against
// a hostile concurrent directory replacement or physical power loss.
fn portable_destination(path: &Path) -> Result<&Path> {
    if !path.is_absolute() || path.file_name().is_none() {
        return Err(LedgerError::UnsafePath);
    }
    let parent = path.parent().ok_or(LedgerError::UnsafePath)?;
    let meta = std::fs::symlink_metadata(parent).map_err(|_| LedgerError::UnsafePath)?;
    if !meta.is_dir()
        || meta.file_type().is_symlink()
        || !crate::private_root::backup_root_allowed(parent)
    {
        return Err(LedgerError::UnsafePath);
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if meta.permissions().mode() & 0o077 != 0 {
            return Err(LedgerError::UnsafePath);
        }
    }
    for suffix in ["", "-wal", "-shm", "-journal"] {
        let mut candidate = path.as_os_str().to_os_string();
        candidate.push(suffix);
        match std::fs::symlink_metadata(candidate) {
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            _ => return Err(LedgerError::BackupExists),
        }
    }
    Ok(parent)
}

impl PortableLedger {
    fn read(conn: &Connection) -> Result<Self> {
        let mut budget = MAX_PORTABLE_LEDGER - 1024;
        Ok(Self {
            schema_version: 1,
            upstreams: portable_rows(conn, "SELECT json_array(host,id,path) FROM upstream ORDER BY host,id", &mut budget)?,
            aliases: portable_rows(conn, "SELECT json_array(host,upstream_id,path) FROM alias ORDER BY host,upstream_id,path", &mut budget)?,
            workspaces: portable_rows(conn, "SELECT json_array(host,id,upstream_host,upstream_id,retired) FROM workspace ORDER BY host,id", &mut budget)?,
            recipes: portable_rows(conn, "SELECT json_array(host,upstream_id,name,revision,body) FROM recipe ORDER BY host,upstream_id,name,revision", &mut budget)?,
            contributions: portable_rows(conn, "SELECT json_array(host,upstream_id,pr,project,workspace_host,workspace_id) FROM contribution ORDER BY host,upstream_id,pr", &mut budget)?,
            events: portable_rows(conn, "SELECT json_array(host,upstream_id,pr,event_id,kind,head,observed_at) FROM contribution_event ORDER BY host,upstream_id,pr,event_id", &mut budget)?,
        })
    }

    pub fn parse(bytes: &[u8]) -> Result<Self> {
        if bytes.len() > MAX_PORTABLE_LEDGER {
            return Err(LedgerError::Invalid);
        }
        let value: Self = serde_json::from_slice(bytes).map_err(|_| LedgerError::Invalid)?;
        value.rebuild()?;
        Ok(value)
    }

    pub fn json(&self) -> Result<Vec<u8>> {
        let bytes = serde_json::to_vec(self).map_err(|_| LedgerError::Invalid)?;
        if bytes.len() > MAX_PORTABLE_LEDGER {
            return Err(LedgerError::Invalid);
        }
        Ok(bytes)
    }

    /// Explicit private plaintext file, staged and published without overwrite.
    pub fn write_private(&self, destination: &Path) -> Result<()> {
        use std::io::Write;
        let parent = portable_destination(destination)?;
        let bytes = self.json()?;
        let mut staged =
            tempfile::NamedTempFile::new_in(parent).map_err(|_| LedgerError::BackupFailed)?;
        staged
            .write_all(&bytes)
            .map_err(|_| LedgerError::BackupFailed)?;
        staged
            .as_file()
            .sync_all()
            .map_err(|_| LedgerError::BackupFailed)?;
        staged
            .persist_noclobber(destination)
            .map_err(|_| LedgerError::BackupFailed)?;
        Ok(())
    }

    /// Rebuild a new standalone database; never import into or replace an existing ledger.
    pub fn restore_new(&self, destination: &Path) -> Result<()> {
        let parent = portable_destination(destination)?;
        let db = self.rebuild()?;
        let scratch = tempfile::tempdir_in(parent).map_err(|_| LedgerError::BackupFailed)?;
        let staged = scratch.path().join("restored.db");
        let digest = db.backup_with_digest(&staged, 128 * 1024 * 1024)?;
        let reopened = Ledger::open_read_only(&staged)?;
        if reopened.export_portable()? != *self {
            return Err(LedgerError::Integrity);
        }
        drop(reopened);
        Ledger::verify_backup(&staged, &digest, 128 * 1024 * 1024)?;
        portable_destination(destination)?;
        std::fs::hard_link(&staged, destination).map_err(|_| LedgerError::BackupFailed)?;
        scratch.close().map_err(|_| LedgerError::BackupFailed)?;
        Ledger::verify_backup(destination, &digest, 128 * 1024 * 1024)
    }

    /// Independently reconstruct the known schema through normal domain rules.
    /// Canonical equality rejects duplicate, omitted, reordered or changed rows.
    pub fn rebuild(&self) -> Result<Ledger> {
        if self.schema_version != 1 {
            return Err(LedgerError::Invalid);
        }
        let mut db = Ledger::in_memory()?;
        for (host, id, path) in &self.upstreams {
            db.observe_upstream(&portable_id(host, id)?, path)?;
        }
        for (host, id, path) in &self.aliases {
            portable_id(host, id)?;
            if !crate::inventory::valid_path(path) {
                return Err(LedgerError::Invalid);
            }
            db.conn.execute(
                "INSERT OR IGNORE INTO alias VALUES (?1,?2,?3)",
                params![host, id, path],
            )?;
        }
        for (host, id, parent_host, parent_id, retired) in &self.workspaces {
            let workspace = portable_id(host, id)?;
            db.attach_workspace(&workspace, &portable_id(parent_host, parent_id)?)?;
            if !matches!(retired, 0 | 1) {
                return Err(LedgerError::Invalid);
            }
        }
        for (host, id, name, revision, body) in &self.recipes {
            db.record_recipe(&portable_id(host, id)?, name, *revision, body)?;
        }
        for (host, id, pr, project, workspace_host, workspace_id) in &self.contributions {
            let workspace = match (workspace_host, workspace_id) {
                (Some(host), Some(id)) => Some(portable_id(host, id)?),
                (None, None) => None,
                _ => return Err(LedgerError::Invalid),
            };
            db.record_contribution(
                &portable_id(host, id)?,
                portable_id(host, pr)?.provider_id(),
                &portable_id(host, project)?,
                workspace.as_ref(),
            )?;
        }
        for (host, id, pr, event_id, kind, head, observed_at) in &self.events {
            let kind = match kind.as_str() {
                "opened" => EventKind::Opened,
                "drafted" => EventKind::Drafted,
                "merged" => EventKind::Merged,
                "closed" => EventKind::Closed,
                "reopened" => EventKind::Reopened,
                "review_requested" => EventKind::ReviewRequested,
                "changes_requested" => EventKind::ChangesRequested,
                _ => return Err(LedgerError::Invalid),
            };
            db.record_event(
                &portable_id(host, id)?,
                portable_id(host, pr)?.provider_id(),
                &ContributionEvent {
                    event_id: event_id.clone(),
                    kind,
                    head: head.clone(),
                    observed_at: *observed_at,
                },
            )?;
        }
        // Reconstruct historical contribution links before replaying the
        // final workspace tombstones. This is offline reconstruction only.
        for (host, id, _, _, retired) in &self.workspaces {
            if *retired == 1 {
                db.retire_workspace(&portable_id(host, id)?)?;
            }
        }
        integrity(&db.conn)?;
        if Self::read(&db.conn)? != *self {
            return Err(LedgerError::Integrity);
        }
        Ok(db)
    }
}

pub struct Ledger {
    conn: Connection,
}

impl Ledger {
    /// Open an explicitly selected local database; callers own filesystem privacy.
    /// No default path or automatic import/overwrite.
    pub fn open(path: &Path) -> Result<Self> {
        Self::initialize(db_guard::open(path, true, true)?)
    }

    /// Existing v2 database only; no initialization or migration.
    pub fn open_read_only(path: &Path) -> Result<Self> {
        let conn = db_guard::open(path, false, false)?;
        conn.busy_timeout(Duration::from_secs(3))?;
        if schema(&conn)? != (2, 1381256276) {
            return Err(LedgerError::UnknownSchema);
        }
        let canonical = Connection::open_in_memory()?;
        canonical.execute_batch(LEGACY_SCHEMA)?;
        canonical.execute_batch(UPGRADE_SCHEMA)?;
        if db_guard::schema_objects(&conn)? != db_guard::schema_objects(&canonical)? {
            return Err(LedgerError::UnknownSchema);
        }
        integrity(&conn)?;
        Ok(Self { conn })
    }

    /// A single SQLite read transaction pins all six tables.
    pub fn export_portable(&self) -> Result<PortableLedger> {
        let tx = self.conn.unchecked_transaction()?;
        let value = PortableLedger::read(&tx)?;
        tx.commit()?;
        value.rebuild()?;
        value.json()?;
        Ok(value)
    }

    /// Bounded upstream index; recipe bodies and contribution text are omitted.
    pub fn knowledge_index(&self) -> Result<serde_json::Value> {
        let mut stmt = self
            .conn
            .prepare("SELECT host,id,path FROM upstream ORDER BY host,id LIMIT 1001")?;
        let mut rows = stmt.query([])?;
        let mut entries = Vec::new();
        let mut truncated = false;
        while let Some(row) = rows.next()? {
            if entries.len() == 1000 {
                truncated = true;
                break;
            }
            let host: String = row.get(0)?;
            let id: String = row.get(1)?;
            let path: String = row.get(2)?;
            let id = id
                .parse::<u64>()
                .ok()
                .and_then(|id| RepoId::new(&host, id))
                .ok_or(LedgerError::Integrity)?;
            if id.host() != host || !crate::inventory::valid_path(&path) {
                return Err(LedgerError::Integrity);
            }
            entries.push(serde_json::json!({"id": id, "path": path}));
        }
        Ok(serde_json::json!({
            "schema_version": 1,
            "scope": "selected_local_ledger",
            "completeness": "historical",
            "truncated": truncated,
            "upstreams": entries,
            "live_authority": false,
            "remote_mutation": false
        }))
    }

    /// Retrieve an explicitly named immutable recipe revision as inert text.
    pub fn knowledge_recipe(
        &self,
        upstream: &RepoId,
        name: &str,
        revision: u32,
    ) -> Result<serde_json::Value> {
        if name.is_empty() || name.len() > 128 || revision == 0 {
            return Err(LedgerError::Invalid);
        }
        let body = self.recipe(upstream, name, revision)?;
        if body.as_ref().is_some_and(|value| value.len() > 65536) {
            return Err(LedgerError::Integrity);
        }
        Ok(serde_json::json!({
            "schema_version": 1,
            "scope": "selected_local_ledger",
            "completeness": "historical",
            "upstream": upstream,
            "name": name,
            "revision": revision,
            "body": body,
            "live_authority": false,
            "remote_mutation": false
        }))
    }

    /// Export one selected recipe, including its potentially private body.
    pub fn export_recipe(
        &self,
        upstream: &RepoId,
        name: &str,
        revision: u32,
    ) -> Result<PortableRecipe> {
        let body = self
            .recipe(upstream, name, revision)?
            .ok_or(LedgerError::Invalid)?;
        let recipe = PortableRecipe {
            schema_version: 1,
            upstream: upstream.clone(),
            name: name.to_owned(),
            revision,
            body,
        };
        PortableRecipe::parse(recipe.json()?.as_bytes())
    }

    /// Import into an existing ledger and known stable upstream only.
    /// Immutable revisions cannot be silently replaced; no workspace is created.
    pub fn import_recipe(path: &Path, recipe: &PortableRecipe) -> Result<()> {
        let conn = open_existing(path)?;
        if schema(&conn)? != (2, 1381256276) {
            return Err(LedgerError::UnknownSchema);
        }
        let mut ledger = Self::initialize(conn)?;
        ledger.record_recipe(
            &recipe.upstream,
            &recipe.name,
            recipe.revision,
            &recipe.body,
        )
    }

    /// Explicit v1 migration. Hold a writer reservation while a second connection
    /// backs up the last committed source, so no write can slip between backup
    /// and migration. Never overwrite a backup. Failure leaves source rolled back.
    pub fn migrate_v1(path: &Path, backup: &Path) -> Result<Self> {
        Self::migrate_v1_with(path, backup, || Ok(()))
    }

    // Deterministic interruption seam after transactional DDL, before commit.
    fn migrate_v1_with(
        path: &Path,
        backup: &Path,
        after_ddl: impl FnOnce() -> Result<()>,
    ) -> Result<Self> {
        let mut conn = open_existing(path)?;
        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        validate_legacy(&tx)?;
        let reader = db_guard::open(path, false, false)?;
        reader.busy_timeout(Duration::from_secs(3))?;
        validate_legacy(&reader)?;
        backup_to(&reader, backup)?;
        drop(reader);
        tx.execute_batch(UPGRADE_SCHEMA)?;
        integrity(&tx)?;
        after_ddl()?;
        tx.commit()?;
        Self::initialize(conn)
    }

    /// Verified online copy of the current ledger, including committed WAL data.
    /// A failed copy is not a valid backup and may leave a partial destination.
    pub fn backup(&self, destination: &Path) -> Result<()> {
        integrity(&self.conn)?;
        backup_to(&self.conn, destination)
    }

    /// Create a verified, standalone plaintext ledger snapshot in a private
    /// caller-controlled directory. The byte limit applies to verification,
    /// not the SQLite online backup's peak disk consumption.
    pub fn backup_with_digest(
        &self,
        destination: &Path,
        max_bytes: u64,
    ) -> Result<crate::backup::ArtifactDigest> {
        if max_bytes == 0 {
            return Err(LedgerError::Invalid);
        }
        self.backup(destination)?;
        let digest = crate::backup::hash_artifact(destination, max_bytes)
            .map_err(|_| LedgerError::BackupFailed)?;
        Self::verify_backup(destination, &digest, max_bytes)?;
        Ok(digest)
    }

    /// Independently verify a closed, standalone current-schema ledger file.
    /// Never migrate, initialize, or replace the live database. The expected
    /// digest must come from trusted evidence; it is not authentication.
    /// The caller must prevent concurrent path replacement and writers.
    pub fn verify_backup(
        path: &Path,
        expected: &crate::backup::ArtifactDigest,
        max_bytes: u64,
    ) -> Result<()> {
        let reject_sidecars = || -> Result<()> {
            for suffix in ["-wal", "-shm", "-journal"] {
                let mut name = path.as_os_str().to_os_string();
                name.push(suffix);
                match std::fs::symlink_metadata(name) {
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                    _ => return Err(LedgerError::UnsafePath),
                }
            }
            Ok(())
        };
        reject_sidecars()?;
        crate::backup::verify_artifact(path, expected, max_bytes)
            .map_err(|_| LedgerError::Integrity)?;
        let conn = db_guard::open(path, false, false)?;
        if schema(&conn)? != (2, 1381256276) {
            return Err(LedgerError::UnknownSchema);
        }
        let canonical = Connection::open_in_memory()?;
        canonical.execute_batch(LEGACY_SCHEMA)?;
        canonical.execute_batch(UPGRADE_SCHEMA)?;
        if db_guard::schema_objects(&conn)? != db_guard::schema_objects(&canonical)? {
            return Err(LedgerError::UnknownSchema);
        }
        integrity(&conn)?;
        drop(conn);
        reject_sidecars()?;
        crate::backup::verify_artifact(path, expected, max_bytes)
            .map_err(|_| LedgerError::Integrity)
    }

    pub fn in_memory() -> Result<Self> {
        Self::initialize(Connection::open_in_memory()?)
    }

    fn initialize(mut conn: Connection) -> Result<Self> {
        conn.busy_timeout(Duration::from_secs(3))?;
        db_guard::configure(&conn)?;
        let fk: i64 = conn.query_row("PRAGMA foreign_keys", [], |r| r.get(0))?;
        if fk != 1 {
            return Err(LedgerError::Database);
        }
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
                    return Err(LedgerError::UnknownSchema);
                }
                tx.execute_batch(LEGACY_SCHEMA)?;
                tx.execute_batch(UPGRADE_SCHEMA)?;
            }
            (1, 0) => return Err(LedgerError::MigrationRequired),
            (2, 1381256276) => {
                let canonical = Connection::open_in_memory()?;
                canonical.execute_batch(LEGACY_SCHEMA)?;
                canonical.execute_batch(UPGRADE_SCHEMA)?;
                if db_guard::schema_objects(&tx)? != db_guard::schema_objects(&canonical)? {
                    return Err(LedgerError::UnknownSchema);
                }
            }
            (3.., 1381256276) | (3.., 0) => return Err(LedgerError::FutureSchema),
            _ => return Err(LedgerError::UnknownSchema),
        }
        integrity(&tx)?;
        tx.commit()?;
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.pragma_update(None, "synchronous", "FULL")?;
        Ok(Self { conn })
    }

    pub fn observe_upstream(&mut self, id: &RepoId, path: &str) -> Result<()> {
        if !crate::inventory::valid_path(path) {
            return Err(LedgerError::Invalid);
        }
        let key = id.provider_id().to_string();
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        tx.execute("INSERT INTO upstream VALUES (?1,?2,?3) ON CONFLICT(host,id) DO UPDATE SET path=excluded.path",
            params![id.host(),key,path])?;
        tx.execute(
            "INSERT OR IGNORE INTO alias VALUES (?1,?2,?3)",
            params![id.host(), key, path],
        )?;
        tx.commit()?;
        Ok(())
    }

    pub fn attach_workspace(&mut self, workspace: &RepoId, upstream: &RepoId) -> Result<()> {
        if workspace.host() != upstream.host() || workspace == upstream {
            return Err(LedgerError::Invalid);
        }
        let key = workspace.provider_id().to_string();
        let parent = upstream.provider_id().to_string();
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let prior: Option<(String, String, i64)> = tx
            .query_row(
                "SELECT upstream_host,upstream_id,retired FROM workspace WHERE host=?1 AND id=?2",
                params![workspace.host(), key],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()?;
        match prior {
            Some((host, id, 0)) if host == upstream.host() && id == parent => {}
            Some(_) => return Err(LedgerError::Conflict),
            None => {
                tx.execute(
                    "INSERT INTO workspace(host,id,upstream_host,upstream_id) VALUES (?1,?2,?3,?4)",
                    params![workspace.host(), key, upstream.host(), parent],
                )?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    pub fn retire_workspace(&mut self, workspace: &RepoId) -> Result<()> {
        let changed = self.conn.execute(
            "UPDATE workspace SET retired=1 WHERE host=?1 AND id=?2",
            params![workspace.host(), workspace.provider_id().to_string()],
        )?;
        if changed != 1 {
            return Err(LedgerError::Conflict);
        }
        Ok(())
    }

    pub fn record_recipe(
        &mut self,
        upstream: &RepoId,
        name: &str,
        revision: u32,
        body: &str,
    ) -> Result<()> {
        if name.is_empty() || name.len() > 128 || revision == 0 || body.len() > 65536 {
            return Err(LedgerError::Invalid);
        }
        let key = upstream.provider_id().to_string();
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let prior: Option<String> = tx.query_row("SELECT body FROM recipe WHERE host=?1 AND upstream_id=?2 AND name=?3 AND revision=?4",
            params![upstream.host(),key,name,revision], |r| r.get(0)).optional()?;
        match prior {
            Some(value) if value == body => {}
            Some(_) => return Err(LedgerError::Conflict),
            None => {
                tx.execute(
                    "INSERT INTO recipe VALUES (?1,?2,?3,?4,?5)",
                    params![upstream.host(), key, name, revision, body],
                )?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    pub fn recipe(&self, upstream: &RepoId, name: &str, revision: u32) -> Result<Option<String>> {
        Ok(self.conn.query_row("SELECT body FROM recipe WHERE host=?1 AND upstream_id=?2 AND name=?3 AND revision=?4",
            params![upstream.host(),upstream.provider_id().to_string(),name,revision], |r| r.get(0)).optional()?)
    }
    /// Link a stable upstream PR to a product and optional workspace. Immutable identity;
    /// historical workspace links survive retirement. No remote actions.
    pub fn record_contribution(
        &mut self,
        upstream: &RepoId,
        pr: u64,
        project: &RepoId,
        workspace: Option<&RepoId>,
    ) -> Result<()> {
        if pr == 0 || project.host() != upstream.host() {
            return Err(LedgerError::Invalid);
        }
        let key = upstream.provider_id().to_string();
        let number = pr.to_string();
        let project_key = project.provider_id().to_string();
        let workspace_host = workspace.map(RepoId::host);
        let workspace_key = workspace.map(|id| id.provider_id().to_string());
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let mut retired = false;
        if let Some(workspace) = workspace {
            let linked: Option<(String, String, i64)> = tx
                .query_row(
                    "SELECT upstream_host,upstream_id,retired FROM workspace WHERE host=?1 AND id=?2",
                    params![workspace.host(), workspace.provider_id().to_string()],
                    |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
                )
                .optional()?;
            match linked {
                Some((host, parent, state)) if host == upstream.host() && parent == key => {
                    retired = state != 0;
                }
                _ => return Err(LedgerError::Conflict),
            }
        }
        let prior: Option<(String,Option<String>,Option<String>)> = tx.query_row(
            "SELECT project,workspace_host,workspace_id FROM contribution WHERE host=?1 AND upstream_id=?2 AND pr=?3",
            params![upstream.host(),key,number], |r| Ok((r.get(0)?,r.get(1)?,r.get(2)?))
        ).optional()?;
        match prior {
            Some(value)
                if value
                    == (
                        project_key.clone(),
                        workspace_host.map(str::to_owned),
                        workspace_key.clone(),
                    ) => {}
            Some(_) => return Err(LedgerError::Conflict),
            None if retired => return Err(LedgerError::Conflict),
            None => {
                tx.execute(
                    "INSERT INTO contribution VALUES (?1,?2,?3,?4,?5,?6)",
                    params![
                        upstream.host(),
                        key,
                        number,
                        project_key,
                        workspace_host,
                        workspace_key
                    ],
                )?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    /// Append typed observations, never overwrite prior event evidence.
    pub fn record_event(
        &mut self,
        upstream: &RepoId,
        pr: u64,
        event: &ContributionEvent,
    ) -> Result<()> {
        if pr == 0
            || event.observed_at == 0
            || event.event_id.is_empty()
            || event.event_id.len() > 128
            || !event
                .event_id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b':'))
            || event.head.as_ref().is_some_and(|sha| {
                !(sha.len() == 40 || sha.len() == 64) || !sha.bytes().all(|b| b.is_ascii_hexdigit())
            })
        {
            return Err(LedgerError::Invalid);
        }
        let key = upstream.provider_id().to_string();
        let number = pr.to_string();
        let at = i64::try_from(event.observed_at).map_err(|_| LedgerError::Invalid)?;
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let prior: Option<(String,Option<String>,i64)> = tx.query_row(
            "SELECT kind,head,observed_at FROM contribution_event WHERE host=?1 AND upstream_id=?2 AND pr=?3 AND event_id=?4",
            params![upstream.host(),key,number,event.event_id], |r| Ok((r.get(0)?,r.get(1)?,r.get(2)?))
        ).optional()?;
        match prior {
            Some(value) if value == (event.kind.key().to_owned(), event.head.clone(), at) => {}
            Some(_) => return Err(LedgerError::Conflict),
            None => {
                tx.execute(
                    "INSERT INTO contribution_event VALUES (?1,?2,?3,?4,?5,?6,?7)",
                    params![
                        upstream.host(),
                        key,
                        number,
                        event.event_id,
                        event.kind.key(),
                        event.head,
                        at
                    ],
                )?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    pub fn contribution_event_count(&self, upstream: &RepoId, pr: u64) -> Result<u64> {
        let count: i64 = self.conn.query_row(
            "SELECT count(*) FROM contribution_event WHERE host=?1 AND upstream_id=?2 AND pr=?3",
            params![
                upstream.host(),
                upstream.provider_id().to_string(),
                pr.to_string()
            ],
            |r| r.get(0),
        )?;
        u64::try_from(count).map_err(|_| LedgerError::Invalid)
    }
}

/// Structured predicates are explicitly selected by a human; no upstream
/// Markdown, URL, command or expression is interpreted as executable logic.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "snake_case")]
enum Predicate {
    LicenseCompatible,
    ProjectCategoryAllowed,
    VersionEligible,
    ArtifactAvailable,
    MaintainerPermission,
    NoDuplicateSubmission,
    RequiredTestsPassed,
    ContributionFormatAccepted,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
enum FactValue {
    Pass,
    Fail,
    Unknown,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Rule {
    schema_version: u32,
    upstream: RepoId,
    commit_sha: String,
    document_sha256: String,
    human_confirmed: bool,
    requirements: std::collections::BTreeSet<Predicate>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Fact {
    value: FactValue,
    observed_at: u64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Rejection {
    product: RepoId,
    package: String,
    basis_sha256: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Recheck {
    schema_version: u32,
    product: RepoId,
    package: String,
    observed_commit_sha: String,
    observed_document_sha256: String,
    facts: std::collections::BTreeMap<Predicate, Fact>,
    previous_rejection: Option<Rejection>,
}

fn lower_hex(value: &str, len: usize) -> bool {
    value.len() == len
        && value
            .bytes()
            .all(|b| b.is_ascii_digit() || matches!(b, b'a'..=b'f'))
}

impl Ledger {
    /// Read an immutable recipe revision and compare only its relevant predicates.
    /// All rule and fact observations are manual claims, not provider evidence.
    pub fn eligibility_recheck(
        &self,
        upstream: &RepoId,
        name: &str,
        revision: u32,
        bytes: &[u8],
        now: u64,
    ) -> Result<serde_json::Value> {
        if name.is_empty() || name.len() > 128 || revision == 0 || now == 0 {
            return Err(LedgerError::Invalid);
        }
        if bytes.len() > 64 * 1024 {
            return Err(LedgerError::Invalid);
        }
        let body = self
            .recipe(upstream, name, revision)?
            .ok_or(LedgerError::Invalid)?;
        if body.len() > 65536 {
            return Err(LedgerError::Integrity);
        }
        let rule: Rule = serde_json::from_str(&body).map_err(|_| LedgerError::Invalid)?;
        let input: Recheck = serde_json::from_slice(bytes).map_err(|_| LedgerError::Invalid)?;
        if rule.schema_version != 1
            || input.schema_version != 1
            || &rule.upstream != upstream
            || input.product.host() != upstream.host()
            || input.package.trim().is_empty()
            || input.package.len() > 128
            || input.package.chars().any(char::is_control)
            || !lower_hex(&rule.commit_sha, 40)
            || !lower_hex(&rule.document_sha256, 64)
            || !lower_hex(&input.observed_commit_sha, 40)
            || !lower_hex(&input.observed_document_sha256, 64)
            || rule.requirements.is_empty()
            || input.previous_rejection.as_ref().is_some_and(|prior| {
                prior.product != input.product
                    || prior.package != input.package
                    || !lower_hex(&prior.basis_sha256, 64)
            })
        {
            return Err(LedgerError::Invalid);
        }
        let same_document = rule.document_sha256 == input.observed_document_sha256;
        let same_commit = rule.commit_sha == input.observed_commit_sha;
        let mut relevant = std::collections::BTreeMap::new();
        for predicate in &rule.requirements {
            let value = input
                .facts
                .get(predicate)
                .filter(|fact| {
                    fact.observed_at > 0
                        && fact.observed_at <= now
                        && now - fact.observed_at <= 604800
                })
                .map_or(FactValue::Unknown, |fact| fact.value);
            relevant.insert(*predicate, value);
        }
        let bytes = serde_json::to_vec(&(
            "repotidy/manual-eligibility/v1",
            upstream,
            name,
            revision,
            &rule.document_sha256,
            &rule.requirements,
            &input.product,
            &input.package,
            &relevant,
        ))
        .map_err(|_| LedgerError::Invalid)?;
        let basis: String = ring::digest::digest(&ring::digest::SHA256, &bytes)
            .as_ref()
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
        let unchanged = input
            .previous_rejection
            .as_ref()
            .is_some_and(|prior| prior.basis_sha256 == basis);
        let state = if !same_document || !same_commit {
            "recipe_revalidation_required"
        } else if !rule.human_confirmed {
            "unknown_rule"
        } else if unchanged {
            "prior_rejection_unchanged"
        } else if relevant.values().any(|value| *value == FactValue::Fail) {
            "predicate_failed"
        } else if relevant.values().any(|value| *value == FactValue::Unknown) {
            "predicate_unknown"
        } else {
            "manual_review_required"
        };
        Ok(serde_json::json!({
            "schema_version":1,
            "completeness":"partial",
            "provenance":"manual_unverified_rule_and_facts",
            "upstream":upstream,
            "product":input.product,
            "package":input.package,
            "recipe_revision":revision,
            "same_commit":same_commit,
            "same_document":same_document,
            "relevant_facts":relevant,
            "basis_sha256":basis,
            "state":state,
            "prior_rejection_unchanged":unchanged,
            "live_authority":false,
            "submission_authorized":false,
            "remote_mutation":false
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(value: u64) -> RepoId {
        RepoId::new("github.com", value).unwrap()
    }

    #[test]
    fn competing_immutable_writers_serialize_and_conflict_without_overwriting() {
        use std::sync::{Arc, Barrier};
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("ledger.db");
        let mut first = Ledger::open(&path).unwrap();
        first.observe_upstream(&id(1), "fixture/upstream").unwrap();
        let second = Ledger::open(&path).unwrap();
        let gate = Arc::new(Barrier::new(2));
        let other_gate = Arc::clone(&gate);
        let other = std::thread::spawn(move || {
            let mut db = second;
            other_gate.wait();
            db.record_recipe(&id(1), "manifest", 1, "second")
        });
        gate.wait();
        let left = first.record_recipe(&id(1), "manifest", 1, "first");
        let right = other.join().unwrap();
        let expected = match (left, right) {
            (Ok(()), Err(LedgerError::Conflict)) => "first",
            (Err(LedgerError::Conflict), Ok(())) => "second",
            pair => panic!("unexpected writer outcomes: {pair:?}"),
        };
        let reopened = Ledger::open_read_only(&path).unwrap();
        assert_eq!(
            reopened.recipe(&id(1), "manifest", 1).unwrap().as_deref(),
            Some(expected)
        );
        assert_eq!(reopened.export_portable().unwrap().recipes.len(), 1);
        first
            .record_recipe(&id(1), "manifest", 1, expected)
            .unwrap();
        assert_eq!(
            first.record_recipe(&id(1), "manifest", 1, "third"),
            Err(LedgerError::Conflict)
        );
    }

    #[test]
    fn portable_read_transaction_pins_all_tables_across_concurrent_commit() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("ledger.db");
        let mut writer = Ledger::open(&path).unwrap();
        writer.observe_upstream(&id(1), "fixture/old").unwrap();
        let reader = Ledger::open_read_only(&path).unwrap();
        let before = reader.export_portable().unwrap();
        let pinned = reader.conn.unchecked_transaction().unwrap();
        let initial: String = pinned
            .query_row("SELECT path FROM upstream", [], |row| row.get(0))
            .unwrap();
        assert_eq!(initial, "fixture/old");
        let tx = writer
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .unwrap();
        tx.execute("UPDATE upstream SET path='fixture/new'", [])
            .unwrap();
        tx.execute(
            "INSERT INTO alias VALUES ('github.com','1','fixture/new')",
            [],
        )
        .unwrap();
        tx.execute(
            "INSERT INTO recipe VALUES ('github.com','1','manifest',1,'new')",
            [],
        )
        .unwrap();
        tx.commit().unwrap();
        assert_eq!(PortableLedger::read(&pinned).unwrap(), before);
        pinned.commit().unwrap();
        let after = reader.export_portable().unwrap();
        assert_eq!(after.upstreams[0].2, "fixture/new");
        assert_eq!(after.aliases.len(), 2);
        assert_eq!(after.recipes.len(), 1);
        assert_eq!(after.rebuild().unwrap().export_portable().unwrap(), after);
    }

    #[test]
    fn full_portable_ledger_preserves_all_six_tables_and_rejects_tampering() {
        let mut db = Ledger::in_memory().unwrap();
        let upstream = id(u64::MAX);
        let old = id(2);
        db.observe_upstream(&upstream, "fixture/old").unwrap();
        db.observe_upstream(&upstream, "fixture/new").unwrap();
        db.attach_workspace(&old, &upstream).unwrap();
        db.attach_workspace(&id(3), &upstream).unwrap();
        db.record_recipe(&upstream, "manifest", 1, "private fixture")
            .unwrap();
        db.record_contribution(&upstream, 7, &id(4), Some(&old))
            .unwrap();
        db.record_event(
            &upstream,
            7,
            &ContributionEvent {
                event_id: "fixture:1".into(),
                kind: EventKind::Merged,
                head: Some("a".repeat(40)),
                observed_at: 123,
            },
        )
        .unwrap();
        db.retire_workspace(&old).unwrap();
        let exported = db.export_portable().unwrap();
        let bytes = exported.json().unwrap();
        let imported = PortableLedger::parse(&bytes).unwrap();
        let restored = imported.rebuild().unwrap();
        assert_eq!(restored.export_portable().unwrap(), exported);
        let root = tempfile::tempdir().unwrap();
        crate::private_root::private_fixture(root.path());
        let destination = root.path().join("restored.db");
        let private = root.path().join("ledger.json");
        exported.write_private(&private).unwrap();
        assert_eq!(std::fs::read(&private).unwrap(), bytes);
        assert!(exported.write_private(&private).is_err());
        imported.restore_new(&destination).unwrap();
        assert_eq!(
            Ledger::open_read_only(&destination)
                .unwrap()
                .export_portable()
                .unwrap(),
            exported
        );
        assert!(imported.restore_new(&destination).is_err());
        let blocked = root.path().join("blocked.db");
        std::fs::write(root.path().join("blocked.db-wal"), b"do not touch").unwrap();
        assert!(imported.restore_new(&blocked).is_err());
        assert!(!blocked.exists());
        let mut wire: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        let duplicate = wire["recipes"][0].clone();
        wire["recipes"].as_array_mut().unwrap().push(duplicate);
        assert!(PortableLedger::parse(&serde_json::to_vec(&wire).unwrap()).is_err());
        let mut wire: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        wire["aliases"] = serde_json::json!([]);
        assert!(PortableLedger::parse(&serde_json::to_vec(&wire).unwrap()).is_err());
        let mut wire: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        wire["events"][0][4] = "unknown".into();
        assert!(PortableLedger::parse(&serde_json::to_vec(&wire).unwrap()).is_err());
    }

    #[test]
    fn retirement_recreation_and_reopen_preserve_recipe() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("ledger.db");
        {
            let mut db = Ledger::open(&path).unwrap();
            db.observe_upstream(&id(1), "org/old").unwrap();
            db.attach_workspace(&id(2), &id(1)).unwrap();
            db.record_recipe(&id(1), "manifest", 1, "fixture").unwrap();
            db.retire_workspace(&id(2)).unwrap();
            assert_eq!(
                db.attach_workspace(&id(2), &id(1)),
                Err(LedgerError::Conflict)
            );
            db.attach_workspace(&id(3), &id(1)).unwrap();
            db.observe_upstream(&id(1), "org/new").unwrap();
        }
        let db = Ledger::open(&path).unwrap();
        assert_eq!(
            db.recipe(&id(1), "manifest", 1).unwrap().as_deref(),
            Some("fixture")
        );
        let count: i64 = db
            .conn
            .query_row("SELECT count(*) FROM workspace", [], |r| r.get(0))
            .unwrap();
        assert_eq!(count, 2);
        let aliases: i64 = db
            .conn
            .query_row("SELECT count(*) FROM alias", [], |r| r.get(0))
            .unwrap();
        assert_eq!(aliases, 2);
        assert!(db.conn.execute("DELETE FROM upstream", []).is_err());
    }

    #[test]
    fn identity_and_immutable_revision_are_enforced() {
        let mut db = Ledger::in_memory().unwrap();
        db.observe_upstream(&id(1), "org/repo").unwrap();
        db.observe_upstream(&id(2), "org/repo").unwrap();
        db.record_recipe(&id(1), "x", 1, "first").unwrap();
        db.record_recipe(&id(1), "x", 1, "first").unwrap();
        assert_eq!(
            db.record_recipe(&id(1), "x", 1, "different"),
            Err(LedgerError::Conflict)
        );
        assert_eq!(db.recipe(&id(2), "x", 1).unwrap(), None);
        assert!(db.attach_workspace(&id(3), &id(99)).is_err());
        db.attach_workspace(&id(3), &id(1)).unwrap();
        assert_eq!(
            db.attach_workspace(&id(3), &id(2)),
            Err(LedgerError::Conflict)
        );
    }

    #[test]
    fn two_products_reuse_upstream_without_losing_events_on_retirement() {
        let mut db = Ledger::in_memory().unwrap();
        let upstream = id(1);
        db.observe_upstream(&upstream, "fixture/upstream").unwrap();
        db.attach_workspace(&id(2), &upstream).unwrap();
        db.record_contribution(&upstream, 1, &id(100), Some(&id(2)))
            .unwrap();
        let event = ContributionEvent {
            event_id: "fixture-1".into(),
            kind: EventKind::Merged,
            head: Some("a".repeat(40)),
            observed_at: 10,
        };
        db.record_event(&upstream, 1, &event).unwrap();
        db.record_event(&upstream, 1, &event).unwrap();
        db.record_recipe(&upstream, "recipe", 1, "fixture").unwrap();
        db.retire_workspace(&id(2)).unwrap();
        db.attach_workspace(&id(3), &upstream).unwrap();
        db.record_contribution(&upstream, 2, &id(101), Some(&id(3)))
            .unwrap();
        db.record_event(
            &upstream,
            2,
            &ContributionEvent {
                event_id: "fixture-2".into(),
                kind: EventKind::Opened,
                head: None,
                observed_at: 20,
            },
        )
        .unwrap();
        assert_eq!(db.contribution_event_count(&upstream, 1).unwrap(), 1);
        assert_eq!(db.contribution_event_count(&upstream, 2).unwrap(), 1);
        assert_eq!(
            db.recipe(&upstream, "recipe", 1).unwrap().as_deref(),
            Some("fixture")
        );
        assert_eq!(
            db.record_contribution(&upstream, 1, &id(101), Some(&id(3))),
            Err(LedgerError::Conflict)
        );
        let mut conflicting = event;
        conflicting.kind = EventKind::Reopened;
        assert_eq!(
            db.record_event(&upstream, 1, &conflicting),
            Err(LedgerError::Conflict)
        );
    }

    fn legacy(path: &Path) -> Connection {
        let conn = Connection::open(path).unwrap();
        conn.execute_batch(LEGACY_SCHEMA).unwrap();
        conn.execute_batch(
            "PRAGMA user_version=1; PRAGMA journal_mode=WAL; PRAGMA wal_autocheckpoint=0;
            INSERT INTO upstream VALUES ('github.com','1','fixture/old');
            INSERT INTO alias VALUES ('github.com','1','fixture/old');
            INSERT INTO workspace VALUES ('github.com','2','github.com','1',1);
            INSERT INTO recipe VALUES ('github.com','1','manifest',1,'wal-evidence');",
        )
        .unwrap();
        conn
    }

    #[test]
    fn migration_preserves_committed_wal_and_old_schema_backup() {
        let root = tempfile::tempdir().unwrap();
        let source = root.path().join("legacy.db");
        let backup = root.path().join("backup.db");
        let writer = legacy(&source);
        let mut db = Ledger::migrate_v1(&source, &backup).unwrap();
        assert_eq!(schema(&db.conn).unwrap(), (2, 1381256276));
        assert_eq!(
            db.recipe(&id(1), "manifest", 1).unwrap().as_deref(),
            Some("wal-evidence")
        );
        assert_eq!(
            db.attach_workspace(&id(2), &id(1)),
            Err(LedgerError::Conflict)
        );
        assert_eq!(
            db.record_contribution(&id(1), 1, &id(100), Some(&id(2))),
            Err(LedgerError::Conflict)
        );
        db.attach_workspace(&id(3), &id(1)).unwrap();
        db.record_contribution(&id(1), 1, &id(100), Some(&id(3)))
            .unwrap();
        let old = Connection::open_with_flags(&backup, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)
            .unwrap();
        validate_legacy(&old).unwrap();
        let body: String = old
            .query_row("SELECT body FROM recipe", [], |r| r.get(0))
            .unwrap();
        assert_eq!(body, "wal-evidence");
        drop(writer);
    }

    #[test]
    fn migration_interrupt_after_ddl_rolls_back_exact_legacy_schema() {
        let root = tempfile::tempdir().unwrap();
        let source = root.path().join("legacy.db");
        let backup = root.path().join("backup.db");
        let writer = legacy(&source);
        let mut reached = false;
        assert!(matches!(
            Ledger::migrate_v1_with(&source, &backup, || {
                reached = true;
                Err(LedgerError::BackupFailed)
            }),
            Err(LedgerError::BackupFailed)
        ));
        assert!(reached);
        drop(writer);
        for path in [&source, &backup] {
            let reopened =
                Connection::open_with_flags(path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)
                    .unwrap();
            validate_legacy(&reopened).unwrap();
            assert_eq!(schema(&reopened).unwrap(), (1, 0));
            let body: String = reopened
                .query_row("SELECT body FROM recipe", [], |r| r.get(0))
                .unwrap();
            assert_eq!(body, "wal-evidence");
        }
        let retry_backup = root.path().join("retry.db");
        let migrated = Ledger::migrate_v1(&source, &retry_backup).unwrap();
        assert_eq!(schema(&migrated.conn).unwrap(), (2, 1381256276));
    }

    #[test]
    fn failed_backup_or_foreign_schema_cannot_migrate() {
        let root = tempfile::tempdir().unwrap();
        let source = root.path().join("legacy.db");
        let backup = root.path().join("existing.db");
        let conn = legacy(&source);
        std::fs::write(&backup, b"do not overwrite").unwrap();
        assert!(matches!(
            Ledger::migrate_v1(&source, &backup),
            Err(LedgerError::BackupExists)
        ));
        assert_eq!(std::fs::read(&backup).unwrap(), b"do not overwrite");
        assert_eq!(schema(&conn).unwrap(), (1, 0));
        conn.execute_batch("CREATE TABLE unexpected(id INT)")
            .unwrap();
        let new = root.path().join("new.db");
        assert!(matches!(
            Ledger::migrate_v1(&source, &new),
            Err(LedgerError::UnknownSchema)
        ));
        assert!(!new.exists());
        assert_eq!(schema(&conn).unwrap(), (1, 0));
    }

    #[test]
    fn current_backup_reopens_and_preserves_contribution_history() {
        let root = tempfile::tempdir().unwrap();
        let source = root.path().join("ledger.db");
        let backup = root.path().join("backup.db");
        let mut db = Ledger::open(&source).unwrap();
        db.observe_upstream(&id(1), "fixture/repo").unwrap();
        db.record_contribution(&id(1), 1, &id(9), None).unwrap();
        db.record_event(
            &id(1),
            1,
            &ContributionEvent {
                event_id: "e1".into(),
                kind: EventKind::Merged,
                head: None,
                observed_at: 1,
            },
        )
        .unwrap();
        db.backup(&backup).unwrap();
        let copy = Ledger::open(&backup).unwrap();
        assert_eq!(copy.contribution_event_count(&id(1), 1).unwrap(), 1);
        assert_eq!(db.backup(&backup), Err(LedgerError::BackupExists));
    }

    #[test]
    fn every_ledger_connection_enforces_foreign_keys_and_rejects_orphans() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("ledger.db");
        let copy = root.path().join("copy.db");
        let memory = Ledger::in_memory().unwrap();
        let first = Ledger::open(&path).unwrap();
        let second = Ledger::open(&path).unwrap();
        let reader = Ledger::open_read_only(&path).unwrap();
        let fk = |conn: &Connection| -> i64 {
            conn.query_row("PRAGMA foreign_keys", [], |row| row.get(0))
                .unwrap()
        };
        for conn in [&memory.conn, &first.conn, &second.conn, &reader.conn] {
            assert_eq!(fk(conn), 1);
        }
        let orphan = "INSERT INTO recipe VALUES ('github.com','999','fixture',1,'orphan')";
        for conn in [&memory.conn, &first.conn, &second.conn] {
            let err = conn.execute(orphan, []).unwrap_err();
            match err {
                rusqlite::Error::SqliteFailure(error, _) => {
                    assert_eq!(error.extended_code, 787);
                }
                other => panic!("expected SQLite foreign key violation: {other:?}"),
            }
        }
        first.backup(&copy).unwrap();
        drop(reader);
        drop(second);
        drop(first);
        let restored = Ledger::open_read_only(&copy).unwrap();
        assert_eq!(fk(&restored.conn), 1);
        assert!(restored.recipe(&id(999), "fixture", 1).unwrap().is_none());
        drop(restored);

        // Simulate a foreign writer that deliberately bypassed FK enforcement.
        // The schema is still canonical, but the content must not be accepted.
        let foreign = Connection::open(&copy).unwrap();
        foreign.pragma_update(None, "foreign_keys", false).unwrap();
        foreign.execute(orphan, []).unwrap();
        drop(foreign);
        assert!(matches!(
            Ledger::open_read_only(&copy),
            Err(LedgerError::Integrity)
        ));
        assert!(matches!(Ledger::open(&copy), Err(LedgerError::Integrity)));
    }

    #[test]
    fn online_backup_isolates_uncommitted_writes_and_restarts_after_commit() {
        let root = tempfile::tempdir().unwrap();
        let source = root.path().join("live.db");
        let before = root.path().join("before.db");
        let after = root.path().join("after.db");
        let mut reader = Ledger::open(&source).unwrap();
        reader.observe_upstream(&id(1), "fixture/repo").unwrap();
        let body = "x".repeat(65536);
        for revision in 1..=40 {
            reader
                .record_recipe(&id(1), "manifest", revision, &body)
                .unwrap();
        }
        let pages: i64 = reader
            .conn
            .query_row("PRAGMA page_count", [], |row| row.get(0))
            .unwrap();
        assert!(pages > 128);
        let mut writer = Ledger::open(&source).unwrap();
        let fk: i64 = writer
            .conn
            .query_row("PRAGMA foreign_keys", [], |row| row.get(0))
            .unwrap();
        assert_eq!(fk, 1);
        let tx = writer.conn.transaction().unwrap();
        tx.execute(
            "INSERT INTO recipe VALUES ('github.com','1','manifest',41,'first')",
            [],
        )
        .unwrap();
        tx.execute(
            "INSERT INTO recipe VALUES ('github.com','1','manifest',42,'second')",
            [],
        )
        .unwrap();
        let limit = 8 * 1024 * 1024;
        let digest = reader.backup_with_digest(&before, limit).unwrap();
        let copy = Ledger::open_read_only(&before).unwrap();
        assert_eq!(copy.recipe(&id(1), "manifest", 40).unwrap(), Some(body));
        assert_eq!(copy.recipe(&id(1), "manifest", 41).unwrap(), None);
        assert_eq!(copy.recipe(&id(1), "manifest", 42).unwrap(), None);
        drop(copy);

        // Commit through the second connection while the backup is between
        // steps, forcing SQLite to account for the committed WAL changes.
        let mut pending = Some(tx);
        backup_to_with_progress(&reader.conn, &after, || {
            if let Some(tx) = pending.take() {
                tx.commit()?;
            }
            Ok(())
        })
        .unwrap();
        assert!(pending.is_none());
        let copy = Ledger::open_read_only(&after).unwrap();
        assert_eq!(
            copy.recipe(&id(1), "manifest", 41).unwrap().as_deref(),
            Some("first")
        );
        assert_eq!(
            copy.recipe(&id(1), "manifest", 42).unwrap().as_deref(),
            Some("second")
        );
        drop(copy);
        Ledger::verify_backup(&before, &digest, limit).unwrap();
        assert_eq!(
            reader.recipe(&id(1), "manifest", 42).unwrap().as_deref(),
            Some("second")
        );
    }

    #[test]
    fn standalone_backup_verifies_without_source_and_rejects_corruption() {
        let root = tempfile::tempdir().unwrap();
        let source = root.path().join("source.db");
        let backup = root.path().join("backup.db");
        let limit = 4 * 1024 * 1024;
        let mut db = Ledger::open(&source).unwrap();
        db.observe_upstream(&id(1), "fixture/repo").unwrap();
        let digest = db.backup_with_digest(&backup, limit).unwrap();
        assert_eq!(
            db.backup_with_digest(&backup, limit),
            Err(LedgerError::BackupExists)
        );
        drop(db);
        std::fs::rename(&source, root.path().join("offline.db")).unwrap();
        Ledger::verify_backup(&backup, &digest, limit).unwrap();
        let bytes = std::fs::read(&backup).unwrap();
        assert_eq!(
            Ledger::verify_backup(&backup, &digest, 1),
            Err(LedgerError::Integrity)
        );
        let sidecar = root.path().join("backup.db-wal");
        std::fs::write(&sidecar, b"unexpected").unwrap();
        assert_eq!(
            Ledger::verify_backup(&backup, &digest, limit),
            Err(LedgerError::UnsafePath)
        );
        std::fs::remove_file(sidecar).unwrap();
        let mut corrupt = bytes.clone();
        corrupt[0] ^= 1;
        std::fs::write(&backup, corrupt).unwrap();
        assert_eq!(
            Ledger::verify_backup(&backup, &digest, limit),
            Err(LedgerError::Integrity)
        );
        std::fs::write(&backup, &bytes).unwrap();
        Ledger::verify_backup(&backup, &digest, limit).unwrap();
        assert_eq!(std::fs::read(&backup).unwrap(), bytes);
    }

    #[test]
    fn standalone_backup_refuses_unknown_schema_even_with_matching_hash() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("foreign.db");
        let conn = Connection::open(&path).unwrap();
        conn.execute_batch(LEGACY_SCHEMA).unwrap();
        conn.execute_batch(UPGRADE_SCHEMA).unwrap();
        conn.execute_batch("CREATE TABLE unexpected(id INT)")
            .unwrap();
        drop(conn);
        let limit = 4 * 1024 * 1024;
        let digest = crate::backup::hash_artifact(&path, limit).unwrap();
        assert_eq!(
            Ledger::verify_backup(&path, &digest, limit),
            Err(LedgerError::UnknownSchema)
        );
    }

    #[test]
    fn v2_matching_app_id_does_not_admit_unknown_trigger_or_schema() {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(LEGACY_SCHEMA).unwrap();
        conn.execute_batch(UPGRADE_SCHEMA).unwrap();
        conn.execute_batch(
            "CREATE TRIGGER unexpected AFTER INSERT ON upstream BEGIN DELETE FROM recipe; END",
        )
        .unwrap();
        assert!(matches!(
            Ledger::initialize(conn),
            Err(LedgerError::UnknownSchema)
        ));
    }

    #[test]
    fn legacy_schema_refuses_unbacked_automatic_upgrade() {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch("CREATE TABLE upstream(id INT); PRAGMA user_version=1;")
            .unwrap();
        assert!(matches!(
            Ledger::initialize(conn),
            Err(LedgerError::MigrationRequired)
        ));
    }

    #[test]
    fn future_and_foreign_schema_are_refused() {
        let conn = Connection::open_in_memory().unwrap();
        conn.pragma_update(None, "user_version", 99).unwrap();
        assert!(matches!(
            Ledger::initialize(conn),
            Err(LedgerError::FutureSchema)
        ));
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch("CREATE TABLE unrelated(id INT)")
            .unwrap();
        assert!(matches!(
            Ledger::initialize(conn),
            Err(LedgerError::UnknownSchema)
        ));
    }

    #[test]
    fn knowledge_read_only_index_and_recipe_preserve_history() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("ledger.db");
        assert!(Ledger::open_read_only(&path).is_err());
        assert!(!path.exists());
        let mut ledger = Ledger::open(&path).unwrap();
        let upstream = id(42);
        ledger
            .observe_upstream(&upstream, "fixture/upstream")
            .unwrap();
        ledger
            .record_recipe(&upstream, "package", 1, "inert text")
            .unwrap();
        ledger.attach_workspace(&id(43), &upstream).unwrap();
        ledger.retire_workspace(&id(43)).unwrap();
        drop(ledger);
        let read = Ledger::open_read_only(&path).unwrap();
        let index = read.knowledge_index().unwrap();
        assert_eq!(index["upstreams"][0]["path"], "fixture/upstream");
        assert_eq!(index["live_authority"], false);
        assert!(!index.to_string().contains("inert text"));
        let recipe = read.knowledge_recipe(&upstream, "package", 1).unwrap();
        assert_eq!(recipe["body"], "inert text");
        assert_eq!(recipe["remote_mutation"], false);
        assert!(read.knowledge_recipe(&upstream, "package", 2).unwrap()["body"].is_null());
    }

    #[test]
    fn portable_recipe_roundtrip_conflict_and_missing_target() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("target.db");
        let upstream = id(42);
        let mut source = Ledger::in_memory().unwrap();
        source.observe_upstream(&upstream, "fixture/repo").unwrap();
        source
            .record_recipe(&upstream, "package", 1, "example")
            .unwrap();
        let exported = source.export_recipe(&upstream, "package", 1).unwrap();
        let recipe = PortableRecipe::parse(exported.json().unwrap().as_bytes()).unwrap();
        assert_eq!(recipe, exported);
        assert!(Ledger::import_recipe(&path, &recipe).is_err());
        assert!(!path.exists());
        let empty = root.path().join("empty.db");
        std::fs::write(&empty, b"").unwrap();
        assert_eq!(
            Ledger::import_recipe(&empty, &recipe),
            Err(LedgerError::UnknownSchema)
        );
        assert_eq!(std::fs::metadata(&empty).unwrap().len(), 0);
        let mut target = Ledger::open(&path).unwrap();
        target.observe_upstream(&upstream, "fixture/repo").unwrap();
        drop(target);
        Ledger::import_recipe(&path, &recipe).unwrap();
        Ledger::import_recipe(&path, &recipe).unwrap();
        let mut conflict = recipe;
        conflict.body = "changed".into();
        assert_eq!(
            Ledger::import_recipe(&path, &conflict),
            Err(LedgerError::Conflict)
        );
        let target = Ledger::open_read_only(&path).unwrap();
        assert_eq!(
            target.recipe(&upstream, "package", 1).unwrap().as_deref(),
            Some("example")
        );
        assert!(PortableRecipe::parse(b"{}").is_err());
        assert!(PortableRecipe::parse(&vec![0; 512 * 1024 + 1]).is_err());
    }

    #[test]
    fn integrated_two_product_repeat_release_and_attention_fixture() {
        use crate::attention as at;
        use crate::inventory::Scope;
        use crate::obligations as ob;
        let root = tempfile::tempdir().unwrap();
        let ledger_path = root.path().join("ledger.db");
        let releases_path = root.path().join("releases.db");
        let upstream = id(10);
        let mut ledger = Ledger::open(&ledger_path).unwrap();
        ledger
            .observe_upstream(&upstream, "fixture/upstream")
            .unwrap();
        let rule = serde_json::json!({
            "schema_version":1,"upstream":upstream,"commit_sha":"a".repeat(40),
            "document_sha256":"b".repeat(64),"human_confirmed":true,
            "requirements":["license_compatible"]
        });
        ledger
            .record_recipe(&upstream, "eligibility", 1, &rule.to_string())
            .unwrap();
        let scope = Scope {
            actor: id(99),
            selection: 1,
        };
        let mut releases = ob::ReleaseStore::open(&releases_path).unwrap();
        for (product_id, workspace_id, number) in [(20, 30, 1), (21, 31, 2)] {
            let product = id(product_id);
            let workspace = id(workspace_id);
            ledger.attach_workspace(&workspace, &upstream).unwrap();
            ledger
                .record_contribution(&upstream, number, &product, Some(&workspace))
                .unwrap();
            let event = ContributionEvent {
                event_id: format!("merged-{number}"),
                kind: EventKind::Merged,
                head: Some("a".repeat(40)),
                observed_at: 95,
            };
            ledger.record_event(&upstream, number, &event).unwrap();
            ledger.record_event(&upstream, number, &event).unwrap();
            ledger.retire_workspace(&workspace).unwrap();
            ledger
                .attach_workspace(&id(workspace_id + 100), &upstream)
                .unwrap();
            assert_eq!(
                ledger.contribution_event_count(&upstream, number).unwrap(),
                1
            );
            assert!(ledger.attach_workspace(&workspace, &upstream).is_err());
            let package = format!("Fixture.Product{product_id}");
            let input = serde_json::json!({
                "schema_version":1,"product":product,"package":package,
                "observed_commit_sha":"a".repeat(40),"observed_document_sha256":"c".repeat(64),
                "facts":{"license_compatible":{"value":"pass","observed_at":95}},
                "previous_rejection":null
            });
            let eligibility = ledger
                .eligibility_recheck(
                    &upstream,
                    "eligibility",
                    1,
                    input.to_string().as_bytes(),
                    100,
                )
                .unwrap();
            assert_eq!(eligibility["state"], "recipe_revalidation_required");
            assert_eq!(eligibility["submission_authorized"], false);
            let first = ob::Artifact {
                arch: ob::Arch::X64,
                sha256: "a".repeat(64),
            };
            let second = ob::Artifact {
                arch: ob::Arch::X64,
                sha256: "b".repeat(64),
            };
            for channel in [ob::Channel::WinGet, ob::Channel::Scoop, ob::Channel::Manual] {
                let mapping = ob::Mapping {
                    product: product.clone(),
                    channel,
                    package: package.clone(),
                    arch: ob::Arch::X64,
                    stable_only: true,
                    automatic: channel == ob::Channel::Scoop,
                };
                for version in ["1.0.0", "1.1.0"] {
                    let initial = version == "1.0.0";
                    let release = ob::Release {
                        product: product.clone(),
                        version: version.into(),
                        prerelease: false,
                        artifact: if initial {
                            first.clone()
                        } else {
                            second.clone()
                        },
                    };
                    let submission = if !initial && channel == ob::Channel::WinGet {
                        ob::Submission::Present {
                            version: version.into(),
                            artifact: second.clone(),
                            state: ob::SubmissionState::Open,
                        }
                    } else {
                        ob::Submission::NoneConfirmed
                    };
                    let observation = ob::Observation {
                        channel,
                        package: package.clone(),
                        observed_at: 95,
                        publication: ob::Publication::Published {
                            version: "1.0.0".into(),
                            artifact: Some(first.clone()),
                        },
                        submission,
                        install: Some(ob::Installation {
                            version: "1.0.0".into(),
                            artifact: first.clone(),
                            observed_at: 96,
                            succeeded: true,
                        }),
                        auto_wait_until: Some(120),
                        manual_exception: false,
                    };
                    let decision = ob::evaluate(&mapping, &release, &observation, 100, 20);
                    let expected = if initial {
                        ob::State::Verified
                    } else {
                        match channel {
                            ob::Channel::WinGet => ob::State::AwaitingMaintainer,
                            ob::Channel::Scoop => ob::State::AwaitingAutomation,
                            _ => ob::State::Drift,
                        }
                    };
                    assert_eq!(decision.state, expected);
                    let wire = serde_json::json!({
                        "schema_version":1,"observed_now":100,"max_age":20,
                        "mapping":mapping,"release":release,"observation":observation
                    });
                    let bytes = wire.to_string();
                    releases.record(&scope, bytes.as_bytes()).unwrap();
                    releases.record(&scope, bytes.as_bytes()).unwrap();
                }
            }
        }
        drop(ledger);
        drop(releases);
        let ledger = Ledger::open_read_only(&ledger_path).unwrap();
        assert_eq!(
            ledger.recipe(&upstream, "eligibility", 1).unwrap(),
            Some(rule.to_string())
        );
        let store = ob::ReleaseStore::open_read_only(&releases_path).unwrap();
        let queue = store.queue(&scope, 100).unwrap();
        let rows = queue["rows"].as_array().unwrap();
        assert_eq!(rows.len(), 12);
        assert_eq!(queue["submission_authorized"], false);
        for row in rows {
            assert_eq!(row["live_authority"], false);
            assert_eq!(row["submission_authorized"], false);
            assert_eq!(row["remote_mutation"], false);
            let state = if row["version"] == "1.0.0" {
                "verified"
            } else {
                match row["channel"].as_str().unwrap() {
                    "win_get" => "awaiting_maintainer",
                    "scoop" => "awaiting_automation",
                    "manual" => "drift",
                    other => panic!("unexpected channel {other}"),
                }
            };
            assert_eq!(row["decision"]["state"], state);
        }
        let mut pull = at::Pull {
            state: at::State::Open,
            observed_at: 95,
            head: Some("b".repeat(40)),
            draft: false,
            wants_ready: false,
            conflict: Some(false),
            stack: at::Stack::Clear,
            review: Some(at::Observation {
                value: at::Review::Waiting,
                head: "b".repeat(40),
                observed_at: 96,
            }),
            check: Some(at::Observation {
                value: at::Check::Passed,
                head: "b".repeat(40),
                observed_at: 97,
            }),
            unresolved_contributor_request: Some(at::Observation {
                value: false,
                head: "b".repeat(40),
                observed_at: 98,
            }),
        };
        let action = at::recommend(&pull, 100, 20);
        assert_eq!(
            (
                action.actor,
                action.reason,
                action.source,
                action.observed_at
            ),
            (
                at::Actor::Maintainer,
                at::Reason::AwaitingReview,
                at::Source::Review,
                96
            )
        );
        pull.unresolved_contributor_request.as_mut().unwrap().value = true;
        let action = at::recommend(&pull, 100, 20);
        assert_eq!(
            (
                action.actor,
                action.reason,
                action.source,
                action.observed_at
            ),
            (
                at::Actor::Contributor,
                at::Reason::ThreadRequested,
                at::Source::Thread,
                98
            )
        );
        pull.head = Some("c".repeat(40));
        let action = at::recommend(&pull, 100, 20);
        assert_eq!(action.actor, at::Actor::Unknown);
        assert_eq!(action.reason, at::Reason::IncompleteEvidence);
    }

    #[test]
    fn retired_workspace_preserves_idempotent_history_but_refuses_new_links() {
        let mut ledger = Ledger::in_memory().unwrap();
        let upstream = id(10);
        let old = id(30);
        let new = id(31);
        ledger
            .observe_upstream(&upstream, "fixture/upstream")
            .unwrap();
        assert!(ledger.attach_workspace(&upstream, &upstream).is_err());
        ledger.attach_workspace(&old, &upstream).unwrap();
        ledger
            .record_contribution(&upstream, 1, &id(20), Some(&old))
            .unwrap();
        ledger.retire_workspace(&old).unwrap();
        ledger
            .record_contribution(&upstream, 1, &id(20), Some(&old))
            .unwrap();
        assert!(ledger
            .record_contribution(&upstream, 2, &id(21), Some(&old))
            .is_err());
        ledger.attach_workspace(&new, &upstream).unwrap();
        ledger
            .record_contribution(&upstream, 2, &id(21), Some(&new))
            .unwrap();
        assert!(ledger
            .record_contribution(&upstream, 1, &id(20), Some(&new))
            .is_err());
        assert!(ledger.attach_workspace(&old, &upstream).is_err());
    }

    #[test]
    fn rule_recheck_tracks_relevant_changes_and_never_authorizes_submission() {
        let upstream = RepoId::new("github.com", 10).unwrap();
        let product = RepoId::new("github.com", 20).unwrap();
        let mut ledger = Ledger::in_memory().unwrap();
        ledger
            .observe_upstream(&upstream, "fixture/upstream")
            .unwrap();
        let rule = serde_json::json!({
            "schema_version":1,"upstream":upstream,"commit_sha":"a".repeat(40),
            "document_sha256":"b".repeat(64),"human_confirmed":true,
            "requirements":["license_compatible"]
        });
        ledger
            .record_recipe(&upstream, "eligibility", 1, &rule.to_string())
            .unwrap();
        let mut input = serde_json::json!({
            "schema_version":1,"product":product,"package":"fixture",
            "observed_commit_sha":"a".repeat(40),"observed_document_sha256":"b".repeat(64),
            "facts":{"license_compatible":{"value":"fail","observed_at":10}},
            "previous_rejection":null
        });
        let run = |input: &serde_json::Value, now| {
            ledger
                .eligibility_recheck(
                    &upstream,
                    "eligibility",
                    1,
                    input.to_string().as_bytes(),
                    now,
                )
                .unwrap()
        };
        let first = run(&input, 20);
        assert_eq!(first["state"], "predicate_failed");
        input["previous_rejection"] = serde_json::json!({
            "product":product,"package":"fixture","basis_sha256":first["basis_sha256"]
        });
        input["facts"]["artifact_available"] = serde_json::json!({"value":"pass","observed_at":20});
        assert_eq!(run(&input, 21)["state"], "prior_rejection_unchanged");
        input["facts"]["license_compatible"]["value"] = "pass".into();
        assert_eq!(run(&input, 21)["state"], "manual_review_required");
        assert_eq!(run(&input, 700000)["state"], "predicate_unknown");
        input["observed_document_sha256"] = "c".repeat(64).into();
        let changed = run(&input, 21);
        assert_eq!(changed["state"], "recipe_revalidation_required");
        assert_eq!(changed["submission_authorized"], false);
        input["previous_rejection"]["product"]["provider_id"] = 21.into();
        assert!(ledger
            .eligibility_recheck(
                &upstream,
                "eligibility",
                1,
                input.to_string().as_bytes(),
                21
            )
            .is_err());
    }
}
