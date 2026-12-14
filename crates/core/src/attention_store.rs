//! Explicit private SQLite storage of bounded historical attention projections.
//! Neither imported nor persisted rows have live or authenticated authority.
use crate::inventory::Scope;
use crate::pull_evidence::{historical_attention, HistoricalAttentionReport};
use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};
use std::path::Path;
use std::time::Duration;

const SCHEMA: &str = "
CREATE TABLE attention_revision(
    host TEXT NOT NULL, actor TEXT NOT NULL, selection TEXT NOT NULL,
    revision INTEGER NOT NULL, payload TEXT NOT NULL,
    PRIMARY KEY(host,actor,selection,revision)
);
PRAGMA application_id=1381256280;
PRAGMA user_version=1;";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StoreError {
    Invalid,
    Conflict,
    Database,
}
impl From<rusqlite::Error> for StoreError {
    fn from(_: rusqlite::Error) -> Self {
        Self::Database
    }
}

pub struct AttentionStore {
    conn: Connection,
}

fn validate(conn: &Connection) -> Result<(), StoreError> {
    let canonical = Connection::open_in_memory()?;
    canonical.execute_batch(SCHEMA)?;
    let version: i64 = conn.query_row("PRAGMA user_version", [], |row| row.get(0))?;
    let app: i64 = conn.query_row("PRAGMA application_id", [], |row| row.get(0))?;
    if version != 1
        || app != 1381256280
        || crate::db_guard::schema_objects(conn)? != crate::db_guard::schema_objects(&canonical)?
    {
        return Err(StoreError::Invalid);
    }
    Ok(())
}

/// Rebuild a minimal source-shaped value, re-project and require byte-independent
/// semantic equality; never trust stored authority flags or extra fields.
fn validate_projection(scope: &Scope, value: &HistoricalAttentionReport) -> Result<(), StoreError> {
    let rows = value["rows"].as_array().ok_or(StoreError::Invalid)?;
    if rows.len() > 20 {
        return Err(StoreError::Invalid);
    }
    let source_rows: Vec<_> = rows
        .iter()
        .map(|row| {
            let mut source = serde_json::json!({
                "pull":{"upstream_path":row["path"],"upstream":row["upstream"],
                        "author":scope.actor,"number":row["number"],"provider_pr_id":row["provider_pr_id"],
                        "head_sha":row["head"],"observed_at":row["observed_at_unix"]},
                "actor":row["historical_actor"],"action":row["historical_action"],"merge_authorized":false
            });
            if let Some(value) = row.get("historical_action_source") {
                source["action_source"] = value.clone();
            }
            if let Some(value) = row.get("historical_action_observed_at_unix") {
                source["action_observed_at_unix"] = value.clone();
            }
            source
        })
        .collect();
    let source = serde_json::json!({
        "schema_version":1,"scope":scope,"completeness":"partial","search_filter":"open_authored",
        "remote_mutation":false,"absence_proven":false,"rows":source_rows
    });
    let expected = historical_attention(scope, source.to_string().as_bytes())
        .map_err(|_| StoreError::Invalid)?;
    if &expected != value {
        return Err(StoreError::Invalid);
    }
    Ok(())
}

impl AttentionStore {
    pub fn open(path: &Path) -> Result<Self, StoreError> {
        let mut conn = crate::db_guard::open(path, true, true).map_err(|_| StoreError::Database)?;
        conn.busy_timeout(Duration::from_secs(3))?;
        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let version: i64 = tx.query_row("PRAGMA user_version", [], |row| row.get(0))?;
        let app: i64 = tx.query_row("PRAGMA application_id", [], |row| row.get(0))?;
        if version == 0 && app == 0 && crate::db_guard::schema_objects(&tx)?.is_empty() {
            tx.execute_batch(SCHEMA)?;
        }
        validate(&tx)?;
        tx.commit()?;
        Ok(Self { conn })
    }

    pub fn open_read_only(path: &Path) -> Result<Self, StoreError> {
        let conn = crate::db_guard::open(path, false, false).map_err(|_| StoreError::Database)?;
        conn.busy_timeout(Duration::from_secs(3))?;
        validate(&conn)?;
        Ok(Self { conn })
    }

    pub fn record(
        &mut self,
        scope: &Scope,
        revision: u32,
        bytes: &[u8],
    ) -> Result<HistoricalAttentionReport, StoreError> {
        if scope.actor.host() != "github.com" || scope.selection == 0 || revision == 0 {
            return Err(StoreError::Invalid);
        }
        let value = historical_attention(scope, bytes).map_err(|_| StoreError::Invalid)?;
        let payload = value.to_string();
        if payload.len() > 1024 * 1024 {
            return Err(StoreError::Invalid);
        }
        let actor = scope.actor.provider_id().to_string();
        let selection = scope.selection.to_string();
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let prior: Option<(u32,Option<String>)> = tx.query_row(
            "SELECT revision,CASE WHEN typeof(payload)='text' AND length(CAST(payload AS BLOB))<=1048576 THEN payload ELSE NULL END FROM attention_revision WHERE host=?1 AND actor=?2 AND selection=?3 ORDER BY revision DESC LIMIT 1",
            params![scope.actor.host(),actor,selection], |row| Ok((row.get(0)?,row.get(1)?)),
        ).optional()?;
        let prior = prior
            .map(|(old_revision, old)| {
                let old = old.ok_or(StoreError::Invalid)?;
                if old_revision == 0 || old.len() > 1024 * 1024 {
                    return Err(StoreError::Invalid);
                }
                let previous = serde_json::from_str(&old).map_err(|_| StoreError::Invalid)?;
                validate_projection(scope, &previous)?;
                Ok((old_revision, old))
            })
            .transpose()?;
        match prior {
            Some((old_revision, old)) if old_revision == revision && old == payload => {}
            Some((old_revision, _)) if old_revision.checked_add(1) != Some(revision) => {
                return Err(StoreError::Conflict)
            }
            None if revision != 1 => return Err(StoreError::Conflict),
            _ => {
                tx.execute(
                    "INSERT INTO attention_revision VALUES (?1,?2,?3,?4,?5)",
                    params![scope.actor.host(), actor, selection, revision, payload],
                )?;
            }
        }
        tx.commit()?;
        Ok(value)
    }

    pub fn latest(&self, scope: &Scope) -> Result<Option<HistoricalAttentionReport>, StoreError> {
        if scope.actor.host() != "github.com" || scope.selection == 0 {
            return Err(StoreError::Invalid);
        }
        let prior: Option<(u32,Option<String>)> = self.conn.query_row(
            "SELECT revision,CASE WHEN typeof(payload)='text' AND length(CAST(payload AS BLOB))<=1048576 THEN payload ELSE NULL END FROM attention_revision WHERE host=?1 AND actor=?2 AND selection=?3 ORDER BY revision DESC LIMIT 1",
            params![scope.actor.host(),scope.actor.provider_id().to_string(),scope.selection.to_string()],
            |row| Ok((row.get(0)?,row.get(1)?)),
        ).optional()?;
        let Some((revision, payload)) = prior else {
            return Ok(None);
        };
        let payload = payload.ok_or(StoreError::Invalid)?;
        if revision == 0 || payload.len() > 1024 * 1024 {
            return Err(StoreError::Invalid);
        }
        let value = serde_json::from_str(&payload).map_err(|_| StoreError::Invalid)?;
        validate_projection(scope, &value)?;
        Ok(Some(value))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn immutable_attention_store_reopens_isolates_and_refuses_tampering() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("attention.db");
        let scope = crate::report::demo().scope;
        let mut other = scope.clone();
        other.selection += 1;
        let mut source = serde_json::json!({"schema_version":1,"scope":scope,
            "completeness":"partial","search_filter":"open_authored","remote_mutation":false,
            "absence_proven":false,"rows":[],"private":"not persisted"});
        assert!(AttentionStore::open_read_only(&path).is_err());
        assert!(!path.exists());
        let mut db = AttentionStore::open(&path).unwrap();
        let first = db.record(&scope, 1, source.to_string().as_bytes()).unwrap();
        assert_eq!(
            db.record(&scope, 1, source.to_string().as_bytes()).unwrap(),
            first
        );
        assert!(!first.to_string().contains("not persisted"));
        assert_eq!(db.latest(&other).unwrap(), None);
        assert_eq!(
            db.record(&scope, 3, source.to_string().as_bytes()),
            Err(StoreError::Conflict)
        );
        source["scope"]["selection"] = other.selection.into();
        assert_eq!(
            db.record(&scope, 2, source.to_string().as_bytes()),
            Err(StoreError::Invalid)
        );
        drop(db);
        let db = AttentionStore::open_read_only(&path).unwrap();
        assert_eq!(db.latest(&scope).unwrap(), Some(first));
        drop(db);
        let mut db = AttentionStore::open(&path).unwrap();
        source["scope"]["selection"] = scope.selection.into();
        let source = source.to_string();
        db.conn
            .execute("UPDATE attention_revision SET payload='{}'", [])
            .unwrap();
        assert_eq!(db.latest(&scope), Err(StoreError::Invalid));
        assert_eq!(
            db.record(&scope, 2, source.as_bytes()),
            Err(StoreError::Invalid)
        );
        for oversized in ["x".repeat(1024 * 1024 + 1), "é".repeat(524_289)] {
            db.conn
                .execute("UPDATE attention_revision SET payload=?1", [oversized])
                .unwrap();
            assert_eq!(db.latest(&scope), Err(StoreError::Invalid));
            assert_eq!(
                db.record(&scope, 2, source.as_bytes()),
                Err(StoreError::Invalid)
            );
        }
        db.conn
            .execute("UPDATE attention_revision SET payload=x'7b7d'", [])
            .unwrap();
        assert_eq!(db.latest(&scope), Err(StoreError::Invalid));
        assert_eq!(
            db.record(&scope, 1, source.as_bytes()),
            Err(StoreError::Invalid)
        );
        assert_eq!(
            db.record(&scope, 2, source.as_bytes()),
            Err(StoreError::Invalid)
        );
        let count: u32 = db
            .conn
            .query_row("SELECT count(*) FROM attention_revision", [], |row| {
                row.get(0)
            })
            .unwrap();
        assert_eq!(count, 1);
    }
}
