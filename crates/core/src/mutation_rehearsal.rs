//! Fixture-only restricted-operation journal. No network transport or live approval.
use crate::db_guard;
use crate::inventory::RepoId;
use crate::retention::{still_matches, Decision, Input, POLICY_VERSION};
use ring::digest::{digest, SHA256};
use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};
use serde::Serialize;
use std::path::Path;

const SCHEMA: &str = "CREATE TABLE rehearsal (
    nonce TEXT PRIMARY KEY NOT NULL,
    plan TEXT UNIQUE NOT NULL,
    target TEXT NOT NULL,
    state TEXT NOT NULL CHECK(state IN ('pending','uncertain','succeeded','failed'))
);
PRAGMA application_id=1381255754;
PRAGMA user_version=1;";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum JournalError {
    Invalid,
    Blocked,
    Replay,
    Database,
}

impl From<rusqlite::Error> for JournalError {
    fn from(_: rusqlite::Error) -> Self {
        Self::Database
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Action {
    Archive,
    Delete,
}

#[derive(Debug, Eq, PartialEq, Serialize)]
pub struct Plan {
    target: RepoId,
    action: Action,
    policy: u32,
    retention_digest: String,
    nonce: String,
    issued_at: u64,
    expires_at: u64,
}

fn target_key(plan: &Plan) -> String {
    format!("{}:{}", plan.target.host(), plan.target.provider_id())
}

fn hex(s: &str, length: usize) -> bool {
    s.len() == length
        && s.bytes()
            .all(|b| b.is_ascii_digit() || matches!(b, b'a'..=b'f'))
}

impl Plan {
    pub fn prepare(
        decision: &Decision,
        action: Action,
        nonce: &str,
        now: u64,
        expires_at: u64,
    ) -> Result<Self, JournalError> {
        let hash = decision
            .plan_sha256
            .as_ref()
            .filter(|hash| hex(hash, 64))
            .ok_or(JournalError::Blocked)?;
        if now == 0
            || !crate::retention::decision_is_intact(decision, now)
            || decision.target.host() != "github.com"
            || !hex(nonce, 64)
            || nonce.bytes().all(|b| b == b'0')
            || expires_at <= now
            || expires_at - now > 900
            || decision.expires_at.is_none_or(|at| at < expires_at)
            || decision.policy_version != POLICY_VERSION
            || decision.classification != crate::retention::Classification::PreliminaryCandidate
        {
            return Err(JournalError::Blocked);
        }
        Ok(Self {
            target: decision.target.clone(),
            action,
            policy: POLICY_VERSION,
            retention_digest: hash.clone(),
            nonce: nonce.to_owned(),
            issued_at: now,
            expires_at,
        })
    }

    pub fn digest(&self) -> String {
        let bytes = serde_json::to_vec(&("repotidy/fixture-only/v1", self)).expect("plan");
        digest(&SHA256, &bytes)
            .as_ref()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect()
    }

    pub fn confirmation(&self) -> String {
        format!(
            "REHEARSE {:?} {}:{} {}",
            self.action,
            self.target.host(),
            self.target.provider_id(),
            self.digest()
        )
    }
}

pub struct Journal {
    conn: Connection,
}

impl Journal {
    /// Private explicit database. Never opens a different existing schema.
    pub fn open(path: &Path) -> Result<Self, JournalError> {
        if !path.is_absolute() {
            return Err(JournalError::Invalid);
        }
        let mut conn = db_guard::open(path, true, true).map_err(|_| JournalError::Database)?;
        conn.busy_timeout(std::time::Duration::from_secs(3))?;
        // Durable local fixture claims: use EXTRA rather than relying on the
        // SQLite build's default, including rollback-journal directory sync.
        conn.pragma_update(None, "synchronous", "EXTRA")?;
        let sync: i64 = conn.pragma_query_value(None, "synchronous", |row| row.get(0))?;
        if sync != 3 {
            return Err(JournalError::Database);
        }
        let expected = Connection::open_in_memory()?;
        expected.execute_batch(SCHEMA)?;
        // Inspect and initialize under a single write reservation. A second
        // opener must see either the entire schema or the untouched database.
        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let objects = db_guard::schema_objects(&tx)?;
        let version: u32 = tx.query_row("PRAGMA user_version", [], |row| row.get(0))?;
        let app: u32 = tx.query_row("PRAGMA application_id", [], |row| row.get(0))?;
        if objects.is_empty() && version == 0 && app == 0 {
            tx.execute_batch(SCHEMA)?;
        }
        let version: u32 = tx.query_row("PRAGMA user_version", [], |row| row.get(0))?;
        let app: u32 = tx.query_row("PRAGMA application_id", [], |row| row.get(0))?;
        if version != 1
            || app != 1381255754
            || db_guard::schema_objects(&tx)? != db_guard::schema_objects(&expected)?
        {
            return Err(JournalError::Invalid);
        }
        tx.commit()?;
        Ok(Self { conn })
    }

    /// Record a synthetic intent only after exact confirmation and fresh preflight.
    pub fn begin(
        &mut self,
        plan: &Plan,
        decision: &Decision,
        current: &Input,
        confirmation: &str,
        now: u64,
    ) -> Result<(), JournalError> {
        if now < plan.issued_at
            || now >= plan.expires_at
            || confirmation != plan.confirmation()
            || decision.target != plan.target
            || decision.plan_sha256.as_deref() != Some(plan.retention_digest.as_str())
            || !still_matches(decision, current, now)
        {
            return Err(JournalError::Blocked);
        }
        let target = target_key(plan);
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let existing: bool = tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM rehearsal WHERE nonce=?1 OR plan=?2 OR (target=?3 AND state IN ('pending','uncertain')))",
            params![plan.nonce, plan.digest(), target],
            |row| row.get(0),
        )?;
        if existing {
            return Err(JournalError::Replay);
        }
        tx.execute(
            "INSERT INTO rehearsal VALUES (?1,?2,?3,'pending')",
            params![plan.nonce, plan.digest(), target],
        )?;
        tx.commit()?;
        Ok(())
    }

    pub fn state(&self, plan: &Plan) -> Result<Option<String>, JournalError> {
        Ok(self
            .conn
            .query_row(
                "SELECT CASE WHEN typeof(state)='text' AND state IN
                    ('pending','uncertain','succeeded','failed') THEN state ELSE NULL END
                 FROM rehearsal WHERE nonce=?1 AND plan=?2 AND target=?3",
                params![plan.nonce, plan.digest(), target_key(plan)],
                |row| row.get(0),
            )
            .optional()?)
    }

    /// Synthetic interrupted response: ambiguous stays uncertain.
    pub fn mark_uncertain(&mut self, plan: &Plan) -> Result<(), JournalError> {
        self.transition(plan, "pending", "uncertain")
    }

    /// Only explicit simulated postcondition evidence can resolve an attempt.
    /// No live reconciliation or production success is implied.
    pub fn reconcile_fixture(
        &mut self,
        plan: &Plan,
        target: &RepoId,
        postcondition: Option<bool>,
    ) -> Result<(), JournalError> {
        if target != &plan.target {
            return Err(JournalError::Blocked);
        }
        let Some(passed) = postcondition else {
            return Err(JournalError::Blocked);
        };
        self.transition(
            plan,
            "uncertain",
            if passed { "succeeded" } else { "failed" },
        )
    }

    fn transition(&mut self, plan: &Plan, before: &str, after: &str) -> Result<(), JournalError> {
        let changed = self.conn.execute(
            "UPDATE rehearsal SET state=?1 WHERE nonce=?2 AND plan=?3 AND state=?4 AND target=?5",
            params![after, plan.nonce, plan.digest(), before, target_key(plan)],
        )?;
        if changed != 1 {
            return Err(JournalError::Blocked);
        }
        Ok(())
    }
}

/// A local correlation record for an externally attempted operation. It is
/// neither an approval nor evidence that the external attempt really happened.
#[derive(Debug, Serialize)]
pub struct ExternalAttempt {
    pub scope: crate::inventory::Scope,
    pub source: RepoId,
    pub destination: String,
    pub fork: bool,
    pub nonce: String,
    pub attempted_at: u64,
}

impl ExternalAttempt {
    pub fn valid_arguments(destination: &str, nonce: &str, attempted_at: u64) -> bool {
        crate::inventory::valid_path(destination)
            && hex(nonce, 64)
            && nonce.bytes().any(|b| b != b'0')
            && attempted_at > 0
            && attempted_at <= i64::MAX as u64
    }
}

const ASYNC_SCHEMA: &str = "CREATE TABLE external_attempt (
    nonce TEXT PRIMARY KEY NOT NULL,
    binding TEXT NOT NULL,
    target TEXT UNIQUE NOT NULL,
    generation INTEGER NOT NULL CHECK(generation>0),
    observation TEXT
);
PRAGMA application_id=1381255755;
PRAGMA user_version=1;";

/// Dedicated local journal; no remote mutation capability. Every refresh is
/// reserved durably before acquisition and may only commit its own generation.
pub struct ReconciliationJournal {
    conn: Connection,
}

struct RefreshClaim {
    binding: String,
    target: String,
    generation: i64,
}

impl ReconciliationJournal {
    pub fn open(path: &Path) -> Result<Self, JournalError> {
        if !path.is_absolute() {
            return Err(JournalError::Invalid);
        }
        let mut conn = db_guard::open(path, true, true).map_err(|_| JournalError::Database)?;
        conn.busy_timeout(std::time::Duration::from_secs(3))?;
        conn.pragma_update(None, "synchronous", "EXTRA")?;
        let sync: i64 = conn.pragma_query_value(None, "synchronous", |row| row.get(0))?;
        if sync != 3 {
            return Err(JournalError::Database);
        }
        let expected = Connection::open_in_memory()?;
        expected.execute_batch(ASYNC_SCHEMA)?;
        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let version: u32 = tx.query_row("PRAGMA user_version", [], |row| row.get(0))?;
        let app: u32 = tx.query_row("PRAGMA application_id", [], |row| row.get(0))?;
        if version == 0 && app == 0 && db_guard::schema_objects(&tx)?.is_empty() {
            tx.execute_batch(ASYNC_SCHEMA)?;
        }
        let version: u32 = tx.query_row("PRAGMA user_version", [], |row| row.get(0))?;
        let app: u32 = tx.query_row("PRAGMA application_id", [], |row| row.get(0))?;
        if version != 1
            || app != 1381255755
            || db_guard::schema_objects(&tx)? != db_guard::schema_objects(&expected)?
        {
            return Err(JournalError::Invalid);
        }
        tx.commit()?;
        Ok(Self { conn })
    }

    /// A GET-only refresh, never a retry of the alleged operation. An
    /// interrupted acquisition leaves a pending generation, not success.
    pub fn observe(
        &mut self,
        provider: &crate::github::Github,
        attempt: &ExternalAttempt,
    ) -> Result<serde_json::Value, crate::inventory::Failure> {
        use crate::inventory::Failure;
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(|_| Failure::Unavailable)?
            .as_secs();
        if attempt.scope != provider.scope()
            || attempt.scope.selection == 0
            || attempt.source.host() != "github.com"
            || !ExternalAttempt::valid_arguments(
                &attempt.destination,
                &attempt.nonce,
                attempt.attempted_at,
            )
            || attempt.attempted_at > now
        {
            return Err(Failure::InvalidPath);
        }
        let claim = self.reserve(attempt)?;
        let report = provider.reconcile_repository_operation(
            &attempt.source,
            &attempt.destination,
            attempt.fork,
        )?;
        if report["observed_at_unix"]
            .as_u64()
            .is_none_or(|at| at < now)
        {
            return Err(Failure::EvidenceChanged);
        }
        self.complete(attempt, &claim, report)
    }

    fn reserve(
        &mut self,
        attempt: &ExternalAttempt,
    ) -> Result<RefreshClaim, crate::inventory::Failure> {
        use crate::inventory::Failure;
        let binding = serde_json::to_string(attempt).map_err(|_| Failure::Malformed)?;
        // GitHub names are case insensitive. A competing nonce cannot reuse
        // the same scope/source/operation/destination correlation slot.
        let target = serde_json::to_string(&(
            &attempt.scope,
            &attempt.source,
            attempt.fork,
            attempt.destination.to_ascii_lowercase(),
        ))
        .map_err(|_| Failure::Malformed)?;
        let db_error = |_| Failure::Unavailable;
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(db_error)?;
        // Compare stored bindings in SQLite instead of allocating hostile
        // database text in Rust. Only an exact byte match may resume.
        let existing: Option<(bool, i64)> = tx
            .query_row(
                "SELECT typeof(binding)='text' AND typeof(target)='text'
                 AND CAST(binding AS BLOB)=CAST(?2 AS BLOB)
                 AND CAST(target AS BLOB)=CAST(?3 AS BLOB),generation
                 FROM external_attempt WHERE nonce=?1",
                params![attempt.nonce, binding, target],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()
            .map_err(db_error)?;
        let generation = match existing {
            Some((true, generation)) => {
                let next = generation.checked_add(1).ok_or(Failure::Malformed)?;
                if generation < 1 {
                    return Err(Failure::Malformed);
                }
                tx.execute(
                    "UPDATE external_attempt SET generation=?1,observation=NULL WHERE nonce=?2",
                    params![next, attempt.nonce],
                )
                .map_err(db_error)?;
                next
            }
            Some(_) => return Err(Failure::EvidenceChanged),
            None => {
                let occupied: bool = tx
                    .query_row(
                        "SELECT EXISTS(SELECT 1 FROM external_attempt WHERE target=?1)",
                        [&target],
                        |row| row.get(0),
                    )
                    .map_err(db_error)?;
                if occupied {
                    return Err(Failure::EvidenceChanged);
                }
                tx.execute(
                    "INSERT INTO external_attempt VALUES (?1,?2,?3,1,NULL)",
                    params![attempt.nonce, binding, target],
                )
                .map_err(db_error)?;
                1
            }
        };
        tx.commit().map_err(db_error)?;
        Ok(RefreshClaim {
            binding,
            target,
            generation,
        })
    }

    fn complete(
        &mut self,
        attempt: &ExternalAttempt,
        claim: &RefreshClaim,
        mut report: serde_json::Value,
    ) -> Result<serde_json::Value, crate::inventory::Failure> {
        use crate::inventory::Failure;
        let observation = serde_json::to_string(&report).map_err(|_| Failure::Malformed)?;
        let changed = self
            .conn
            .execute(
                "UPDATE external_attempt SET observation=?1 WHERE nonce=?2 AND binding=?3 AND target=?4 AND generation=?5 AND observation IS NULL",
                params![observation, attempt.nonce, claim.binding, claim.target, claim.generation],
            )
            .map_err(|_| Failure::Unavailable)?;
        if changed != 1 {
            return Err(Failure::EvidenceChanged);
        }
        report["journal"] = serde_json::json!({
            "nonce":attempt.nonce,
            "generation":claim.generation,
            "external_attempt_at":attempt.attempted_at,
            "external_attempt_verified":false,
            "persisted_observation":true,
            "historical_authority":false,
            "retry_authorized":false
        });
        Ok(report)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::retention::{evaluate, Evidence, Verdict, GATES};

    #[test]
    fn competing_external_refreshes_only_commit_the_latest_generation() {
        use crate::inventory::{Failure, Scope};
        let root = tempfile::tempdir().unwrap();
        let db = root.path().join("external.db");
        let attempt = ExternalAttempt {
            scope: Scope {
                actor: RepoId::new("github.com", 9).unwrap(),
                selection: 1,
            },
            source: RepoId::new("github.com", 42).unwrap(),
            destination: "target/source".into(),
            fork: false,
            nonce: "a".repeat(64),
            attempted_at: 1,
        };
        let mut first = ReconciliationJournal::open(&db).unwrap();
        let mut second = ReconciliationJournal::open(&db).unwrap();
        let old = first.reserve(&attempt).unwrap();
        let new = second.reserve(&attempt).unwrap();
        assert_eq!((old.generation, new.generation), (1, 2));
        let stale = serde_json::json!({"state":"old"});
        let fresh = serde_json::json!({"state":"new"});
        assert_eq!(
            first.complete(&attempt, &old, stale.clone()),
            Err(Failure::EvidenceChanged)
        );
        assert_eq!(
            second.complete(&attempt, &new, fresh.clone()).unwrap()["journal"]["generation"],
            2
        );
        assert_eq!(
            first.complete(&attempt, &old, stale),
            Err(Failure::EvidenceChanged)
        );
        assert_eq!(
            second.complete(&attempt, &new, fresh.clone()),
            Err(Failure::EvidenceChanged)
        );
        let persisted: String = first
            .conn
            .query_row("SELECT observation FROM external_attempt", [], |row| {
                row.get(0)
            })
            .unwrap();
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&persisted).unwrap(),
            fresh
        );
        let mut collision = ExternalAttempt {
            destination: "TARGET/SOURCE".into(),
            nonce: "b".repeat(64),
            ..attempt
        };
        assert!(matches!(
            first.reserve(&collision),
            Err(Failure::EvidenceChanged)
        ));
        collision.destination = "target/other".into();
        assert_eq!(first.reserve(&collision).unwrap().generation, 1);
    }
    use std::collections::BTreeSet;

    fn fixture() -> Input {
        let target = RepoId::new("github.com", 7).unwrap();
        Input {
            target: target.clone(),
            scope: "fixture".into(),
            head: "a".repeat(40),
            revision: "v1".into(),
            protections: BTreeSet::new(),
            evidence: GATES
                .iter()
                .map(|&gate| Evidence {
                    gate,
                    target: target.clone(),
                    head: "a".repeat(40),
                    revision: "v1".into(),
                    verdict: Verdict::Pass,
                    id: format!("{gate:?}"),
                    scope: "fixture".into(),
                    observed_at: 10,
                    expires_at: 100,
                    justification: None,
                })
                .collect(),
        }
    }

    #[test]
    fn concurrent_rehearsal_initialization_and_target_claim_are_serialized() {
        use std::sync::{Arc, Barrier};
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("journal.db");
        // Existing empty private file: no unrelated race in file creation.
        drop(db_guard::open(&path, true, true).unwrap());
        let barrier = Arc::new(Barrier::new(2));
        let handles: Vec<_> = [Action::Archive, Action::Delete]
            .into_iter()
            .enumerate()
            .map(|(index, action)| {
                let path = path.clone();
                let barrier = Arc::clone(&barrier);
                std::thread::spawn(move || {
                    let input = fixture();
                    let decision = evaluate(&input, 20);
                    let nonce = format!("{:064x}", index + 1);
                    let plan = Plan::prepare(&decision, action, &nonce, 20, 90).unwrap();
                    barrier.wait();
                    let mut journal = Journal::open(&path).unwrap();
                    let result = journal.begin(&plan, &decision, &input, &plan.confirmation(), 21);
                    (plan, result)
                })
            })
            .collect();
        let results: Vec<_> = handles.into_iter().map(|h| h.join().unwrap()).collect();
        assert_eq!(results.iter().filter(|(_, r)| r.is_ok()).count(), 1);
        assert_eq!(
            results
                .iter()
                .filter(|(_, r)| *r == Err(JournalError::Replay))
                .count(),
            1
        );
        let mut journal = Journal::open(&path).unwrap();
        let winner = &results.iter().find(|(_, r)| r.is_ok()).unwrap().0;
        let loser = &results.iter().find(|(_, r)| r.is_err()).unwrap().0;
        assert_eq!(journal.state(winner).unwrap().as_deref(), Some("pending"));
        assert_eq!(journal.state(loser).unwrap(), None);
        journal.mark_uncertain(winner).unwrap();
        drop(journal);
        let mut journal = Journal::open(&path).unwrap();
        let input = fixture();
        let decision = evaluate(&input, 20);
        assert_eq!(
            journal.begin(loser, &decision, &input, &loser.confirmation(), 22),
            Err(JournalError::Replay)
        );
        assert_eq!(journal.state(winner).unwrap().as_deref(), Some("uncertain"));
    }

    #[test]
    fn uncertain_rehearsal_refuses_persisted_target_drift() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("journal.db");
        let input = fixture();
        let decision = evaluate(&input, 20);
        let plan = Plan::prepare(&decision, Action::Archive, &"1".repeat(64), 20, 90).unwrap();
        let mut journal = Journal::open(&path).unwrap();
        journal
            .begin(&plan, &decision, &input, &plan.confirmation(), 21)
            .unwrap();
        journal.mark_uncertain(&plan).unwrap();
        journal
            .conn
            .execute("UPDATE rehearsal SET target='github.com:8'", [])
            .unwrap();
        assert_eq!(journal.state(&plan).unwrap(), None);
        assert_eq!(
            journal.reconcile_fixture(&plan, &input.target, Some(true)),
            Err(JournalError::Blocked)
        );
        journal
            .conn
            .execute("UPDATE rehearsal SET target='github.com:7'", [])
            .unwrap();
        assert_eq!(journal.state(&plan).unwrap().as_deref(), Some("uncertain"));
        journal
            .reconcile_fixture(&plan, &input.target, Some(true))
            .unwrap();
    }

    #[test]
    fn rehearsal_confirmation_cannot_cross_scope_or_recovery_binding() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("journal.db");
        let input = fixture();
        let decision = evaluate(&input, 20);
        let plan = Plan::prepare(&decision, Action::Archive, &"1".repeat(64), 20, 90).unwrap();
        let mut journal = Journal::open(&path).unwrap();
        for gate in [
            crate::retention::Gate::BackupManifest,
            crate::retention::Gate::RestoreVerified,
        ] {
            let mut replacement = input.clone();
            replacement
                .evidence
                .iter_mut()
                .find(|row| row.gate == gate)
                .unwrap()
                .id = "replacement-recovery-receipt".into();
            let updated = evaluate(&replacement, 20);
            let updated_plan =
                Plan::prepare(&updated, Action::Archive, &"2".repeat(64), 20, 90).unwrap();
            assert_ne!(updated_plan.digest(), plan.digest());
            assert_eq!(
                journal.begin(&plan, &decision, &replacement, &plan.confirmation(), 21),
                Err(JournalError::Blocked)
            );
            assert_eq!(
                journal.begin(
                    &updated_plan,
                    &updated,
                    &replacement,
                    &plan.confirmation(),
                    21
                ),
                Err(JournalError::Blocked)
            );
            assert_eq!(journal.state(&updated_plan).unwrap(), None);
        }
        let mut moved = input.clone();
        moved.scope = "other-account-selection".into();
        for row in &mut moved.evidence {
            row.scope = moved.scope.clone();
        }
        let changed = evaluate(&moved, 20);
        let changed_plan =
            Plan::prepare(&changed, Action::Archive, &"3".repeat(64), 20, 90).unwrap();
        assert_ne!(changed_plan.digest(), plan.digest());
        assert_eq!(
            journal.begin(&changed_plan, &changed, &moved, &plan.confirmation(), 21),
            Err(JournalError::Blocked)
        );
        assert_eq!(journal.state(&plan).unwrap(), None);
        assert_eq!(journal.state(&changed_plan).unwrap(), None);
    }

    #[test]
    fn rehearsal_refuses_mutated_public_decision_fields() {
        let root = tempfile::tempdir().unwrap();
        let mut journal = Journal::open(&root.path().join("journal.db")).unwrap();
        let input = fixture();
        let decision = evaluate(&input, 20);
        let nonce = "1".repeat(64);
        let plan = Plan::prepare(&decision, Action::Archive, &nonce, 20, 90).unwrap();
        for variant in 0..5 {
            let mut forged = decision.clone();
            match variant {
                0 => forged.target = RepoId::new("github.com", 8).unwrap(),
                1 => forged.expires_at = Some(1000),
                2 => forged.plan_sha256 = Some("b".repeat(64)),
                3 => forged.evidence_ids.clear(),
                _ => {
                    forged
                        .reasons
                        .insert(crate::retention::Reason::InvalidIdentity);
                }
            }
            assert_eq!(
                Plan::prepare(&forged, Action::Archive, &nonce, 20, 90),
                Err(JournalError::Blocked)
            );
            assert_eq!(
                journal.begin(&plan, &forged, &input, &plan.confirmation(), 21),
                Err(JournalError::Blocked)
            );
            assert_eq!(journal.state(&plan).unwrap(), None);
        }
        journal
            .begin(&plan, &decision, &input, &plan.confirmation(), 21)
            .unwrap();
        assert_eq!(journal.state(&plan).unwrap().as_deref(), Some("pending"));
    }

    #[test]
    fn rehearsal_journal_rejects_replay_drift_and_uncertain_retry() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("journal.db");
        let input = fixture();
        let decision = evaluate(&input, 20);
        let plan = Plan::prepare(&decision, Action::Archive, &"1".repeat(64), 20, 90).unwrap();
        let other = Plan::prepare(&decision, Action::Delete, &"2".repeat(64), 20, 90).unwrap();
        let mut journal = Journal::open(&path).unwrap();
        let sync: i64 = journal
            .conn
            .pragma_query_value(None, "synchronous", |row| row.get(0))
            .unwrap();
        assert_eq!(sync, 3);
        assert_ne!(plan.digest(), other.digest());
        assert!(journal
            .begin(&other, &decision, &input, &plan.confirmation(), 21)
            .is_err());
        let mut drift = input.clone();
        drift.head = "b".repeat(40);
        assert!(journal
            .begin(&plan, &decision, &drift, &plan.confirmation(), 21)
            .is_err());
        assert!(journal
            .begin(&plan, &decision, &input, &plan.confirmation(), 90)
            .is_err());
        // Revocation, reopened PRs and lost backup evidence must block the
        // same previously confirmed plan without creating a journal row.
        for gate in [
            crate::retention::Gate::PermissionCoverage,
            crate::retention::Gate::AllHeadPulls,
            crate::retention::Gate::BackupManifest,
            crate::retention::Gate::RestoreVerified,
        ] {
            for verdict in [Verdict::Unknown, Verdict::Fail] {
                let mut changed = input.clone();
                changed
                    .evidence
                    .iter_mut()
                    .find(|row| row.gate == gate)
                    .unwrap()
                    .verdict = verdict;
                assert_eq!(
                    journal.begin(&plan, &decision, &changed, &plan.confirmation(), 21),
                    Err(JournalError::Blocked)
                );
                assert_eq!(journal.state(&plan).unwrap(), None);
            }
        }
        let mut reopened = input.clone();
        reopened
            .protections
            .insert(crate::retention::Protection::ActivePull);
        assert_eq!(
            journal.begin(&plan, &decision, &reopened, &plan.confirmation(), 21),
            Err(JournalError::Blocked)
        );
        let mut wrong_target = input.clone();
        wrong_target.target = RepoId::new("github.com", 8).unwrap();
        for evidence in &mut wrong_target.evidence {
            evidence.target = wrong_target.target.clone();
        }
        let wrong_decision = evaluate(&wrong_target, 20);
        let wrong_plan =
            Plan::prepare(&wrong_decision, Action::Archive, &"3".repeat(64), 20, 90).unwrap();
        assert_eq!(
            journal.begin(
                &wrong_plan,
                &wrong_decision,
                &wrong_target,
                &plan.confirmation(),
                21
            ),
            Err(JournalError::Blocked)
        );
        assert_eq!(journal.state(&wrong_plan).unwrap(), None);
        assert_eq!(journal.state(&plan).unwrap(), None);
        journal
            .begin(&plan, &decision, &input, &plan.confirmation(), 21)
            .unwrap();
        // A crash before marking the response uncertain still reserves the
        // target. Reopening the database must not allow a second attempt.
        drop(journal);
        let mut journal = Journal::open(&path).unwrap();
        assert_eq!(journal.state(&plan).unwrap().as_deref(), Some("pending"));
        assert_eq!(
            journal.begin(&other, &decision, &input, &other.confirmation(), 22),
            Err(JournalError::Replay)
        );
        assert_eq!(
            journal.reconcile_fixture(&plan, &input.target, Some(true)),
            Err(JournalError::Blocked)
        );
        journal.mark_uncertain(&plan).unwrap();
        drop(journal);
        let mut journal = Journal::open(&path).unwrap();
        assert_eq!(journal.state(&plan).unwrap().as_deref(), Some("uncertain"));
        assert_eq!(
            journal.begin(&other, &decision, &input, &other.confirmation(), 22),
            Err(JournalError::Replay)
        );
        assert!(journal
            .reconcile_fixture(&plan, &input.target, None)
            .is_err());
        let wrong = RepoId::new("github.com", 8).unwrap();
        assert!(journal
            .reconcile_fixture(&plan, &wrong, Some(true))
            .is_err());
        journal
            .reconcile_fixture(&plan, &input.target, Some(true))
            .unwrap();
        assert_eq!(journal.state(&plan).unwrap().as_deref(), Some("succeeded"));
        assert_eq!(
            journal.reconcile_fixture(&plan, &input.target, Some(false)),
            Err(JournalError::Blocked)
        );
        assert_eq!(journal.mark_uncertain(&plan), Err(JournalError::Blocked));
        assert_eq!(journal.state(&plan).unwrap().as_deref(), Some("succeeded"));
        assert_eq!(
            journal.begin(&plan, &decision, &input, &plan.confirmation(), 22),
            Err(JournalError::Replay)
        );
    }
}
