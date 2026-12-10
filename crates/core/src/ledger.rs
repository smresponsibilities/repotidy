//! Persistent upstream knowledge independent of fork lifetime. No credential fields.

use crate::inventory::RepoId;
use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};
use std::path::Path;
use std::time::Duration;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LedgerError {
    Database,
    FutureSchema,
    UnknownSchema,
    MigrationRequired,
    Conflict,
    Invalid,
}

impl From<rusqlite::Error> for LedgerError {
    fn from(_: rusqlite::Error) -> Self {
        Self::Database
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

pub struct Ledger {
    conn: Connection,
}

impl Ledger {
    /// Open an explicitly selected local database; callers own filesystem privacy.
    /// No default path or automatic import/overwrite.
    pub fn open(path: &Path) -> Result<Self> {
        Self::initialize(Connection::open(path)?)
    }

    pub fn in_memory() -> Result<Self> {
        Self::initialize(Connection::open_in_memory()?)
    }

    fn initialize(mut conn: Connection) -> Result<Self> {
        conn.busy_timeout(Duration::from_secs(3))?;
        conn.pragma_update(None, "foreign_keys", true)?;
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
                tx.execute_batch("
                    CREATE TABLE upstream(host TEXT NOT NULL, id TEXT NOT NULL, path TEXT NOT NULL, PRIMARY KEY(host,id));
                    CREATE TABLE alias(host TEXT NOT NULL, upstream_id TEXT NOT NULL, path TEXT NOT NULL,
                        PRIMARY KEY(host,upstream_id,path), FOREIGN KEY(host,upstream_id) REFERENCES upstream(host,id));
                    CREATE TABLE workspace(host TEXT NOT NULL, id TEXT NOT NULL, upstream_host TEXT NOT NULL,
                        upstream_id TEXT NOT NULL, retired INTEGER NOT NULL DEFAULT 0 CHECK(retired IN (0,1)),
                        PRIMARY KEY(host,id), FOREIGN KEY(upstream_host,upstream_id) REFERENCES upstream(host,id));
                    CREATE TABLE recipe(host TEXT NOT NULL, upstream_id TEXT NOT NULL, name TEXT NOT NULL,
                        revision INTEGER NOT NULL CHECK(revision>0), body TEXT NOT NULL,
                        PRIMARY KEY(host,upstream_id,name,revision), FOREIGN KEY(host,upstream_id) REFERENCES upstream(host,id));
                    CREATE TABLE contribution(host TEXT NOT NULL, upstream_id TEXT NOT NULL, pr TEXT NOT NULL,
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
                ")?;
            }
            (1, 0) => return Err(LedgerError::MigrationRequired),
            (2, 1381256276) => {}
            (3.., 1381256276) | (3.., 0) => return Err(LedgerError::FutureSchema),
            _ => return Err(LedgerError::UnknownSchema),
        }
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
        let tx = self.conn.transaction()?;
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
        let key = workspace.provider_id().to_string();
        let parent = upstream.provider_id().to_string();
        let tx = self.conn.transaction()?;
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
        let tx = self.conn.transaction()?;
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
        if let Some(workspace) = workspace {
            let linked: Option<(String, String)> = tx
                .query_row(
                    "SELECT upstream_host,upstream_id FROM workspace WHERE host=?1 AND id=?2",
                    params![workspace.host(), workspace.provider_id().to_string()],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .optional()?;
            if linked != Some((upstream.host().to_owned(), key.clone())) {
                return Err(LedgerError::Conflict);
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

#[cfg(test)]
mod tests {
    use super::*;

    fn id(value: u64) -> RepoId {
        RepoId::new("github.com", value).unwrap()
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
}
