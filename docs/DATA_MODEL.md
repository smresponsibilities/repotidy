# Data model

SQLite schema design (not implemented); foreign_keys=ON, WAL on local filesystem, transactional migration, busy timeout and single writer. Stable internal UUIDs; provider IDs as text qualified by host, unique constraints. No cascading deletion from workspace into upstream knowledge.

| Table | Key / fields and invariants |
|---|---|
| account | id, host, provider_actor_id, login, scope_hash, credential_ref (never token) |
| upstream | id, host, provider_repo_id unique, node_id, default_branch, access_state, last_verified |
| alias | upstream_id, path, valid_from/to, evidence_id; never merge on name alone |
| workspace | id, upstream_id nullable, provider_repo_id, owner_id, path, fork_state, tombstoned_at, last_seen; new ID on recreation |
| project | id, name, product_repo_id nullable, user tags, visibility |
| contribution | id, upstream_id, project_id, base_repo_id, PR number, node_id, head_workspace_id nullable, head_ref/SHA, outcome, merge_sha, timestamps; unique(host,base_repo_id,PR number) |
| contribution_event | id, contribution_id, provider_event_id, actor, kind, observed_at, payload_ref |
| rule_revision | id, upstream_id, source_path, commit_sha, content_hash, extracted structured predicates, verified_at, supersedes |
| recipe | id, upstream_id, project_kind, paths, formatting, template refs, validation argv proposal, required checks, successful/failed approach refs |
| opportunity | id, upstream_id, project_id, eligibility_state, reason, rule_revision_id, next_trigger, evidence_id |
| obligation | id, project_id, upstream_id optional, channel, package_id, cadence/event, status, due_at, version, protection_mode |
| release_asset | project_id, release_id, version, asset_id, URL, sha256, OS/arch, signing evidence |
| local_clone | id, workspace_id nullable, normalized path, git_common_dir, machine_id, last_scan, coverage_state |
| ref_snapshot | workspace/clone ID, refname, oid, peeled_oid, snapshot_id |
| evidence | id, source URI, source_kind, fetched_at, version/etag/hash, sensitivity, completeness, confidence, expiration, payload_ref |
| classification | subject_id, label, rule_id/version, evidence_id, manual_override, created_at |
| protection | subject_id, reason_code, evidence_id, hard/soft, expires_at |
| scan | id, account_id, endpoint, query_hash, cursor, started/finished_at, terminal_seen, coverage, error |
| plan | id, policy_version, target_id, evidence_digest, action, created/expires_at, status |
| backup | id, plan_id, encrypted_path, manifest_hash, coverage, verified_at, restore_test_at |
| operation | id, plan_id, nonce, status, pre/post observations, approval_hash, error |
| audit_event | id, action, actor, time, subject, redacted details |

Separate upstream rule history and contribution data from workspace tombstones; explicitly allow selective forgetting with preview of dependent records, tombstone suppression against automatic reimport and backup expiry policy. Export JSON with schema version, stable IDs, checksums, provenance; TOML for preferences only. Private data never synced by default. Event merge for optional multi-machine: immutable event IDs dedupe, divergent overrides require user resolution, tombstone wins over stale import until explicit restore. Use migrations in transaction; refuse unknown future schema; backup before migration.

## Executed primitive evidence

The [offline probe](../research/offline_probe.py) verified recipe persistence across workspace tombstone/recreation, distinct workspace IDs, restrictive parent FK, online backup with a committed WAL row, integrity plus foreign-key checks, and transactional schema rollback. This is Python SQLite 3.46.1 evidence, not compiled rusqlite integration. Enable and assert foreign_keys per connection, not inside a transaction; use online backup, not raw live DB copy; WAL live storage stays on one local host. See [research](DEPENDENCY_AND_OFFLINE_RESEARCH.md).
