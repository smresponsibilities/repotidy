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
    Conflict,
    Invalid,
}

impl From<rusqlite::Error> for LedgerError {
    fn from(_: rusqlite::Error) -> Self {
        Self::Database
    }
}

type Result<T> = std::result::Result<T, LedgerError>;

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
        match version {
            0 => {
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
                    PRAGMA user_version=1;
                ")?;
            }
            1 => {}
            2.. => return Err(LedgerError::FutureSchema),
            _ => return Err(LedgerError::UnknownSchema),
        }
        tx.commit()?;
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.pragma_update(None, "synchronous", "FULL")?;
        Ok(Self { conn })
    }

    pub fn observe_upstream(&mut self, id: &RepoId, path: &str) -> Result<()> {
        if path.is_empty()
            || path.len() > 201
            || !path
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'/'))
        {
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
