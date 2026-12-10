# Backup and recovery

Separate Git data, metadata and knowledge backups. For remote fork capture mirror refs and objects, bundle where appropriate, LFS objects separately, tags/releases assets with checksums, PR/issues/comments/config metadata only within scope; Git bundle is not a GitHub settings or release backup. Record missing data, permission-limited secrets (values cannot be exported), Actions artifacts, Pages, integrations and non-restorable PR identity. Never claim full restoration of GitHub object IDs, stars, history or secrets. No deletion candidate if required coverage missing.

Use SQLite online backup API to consistent temp file, integrity_check and foreign_key_check, schema/version manifest, SHA-256 for each artifact, encrypted authenticated archive (evaluate age or platform key); keys separate in native store, recovery key user-managed. Restrictive permissions; atomic rename same filesystem, fsync file and parent where supported, crash-safe journal, no overwrite verified backup. Restore rehearsal to new temp location: authenticate/decrypt, verify manifest and hashes, SQLite checks, Git bundle verify/fsck and refs compare, LFS and asset hash check. Restore never overwrites current DB automatically; conflict preview and explicit swap. On interrupted backup quarantine partial artifacts; on interrupted mutation reconcile remote state without retry. Test reinstall, wrong key, corruption, disk full, power loss, concurrent writer and backup rotation. GitHub's conditional 90-day restore is not the backup plan. Selective forgetting includes derived records, exports and documented backup retention; cannot promise erase of immutable external history.

## Competitor-derived requirements

Bundle verification alone is insufficient. Stage unique ID directories, reject collisions, preserve prior verified backups when a retry fails, verify restored ref set and objects independently, track LFS and release assets separately. A recreated private repository is not the former fork or forge identity. See RT-C08–C10 in [deep audit](COMPETITOR_DEEP_DIVE.md).

## Persisted bundle rehearsal implementation

The explicit trusted-source API now supports independent later rehearsal from capture.json and repository.bundle, without the original repository. Copies the bundle into a fresh caller-private temporary location with a byte budget; verifies digest before/after clone, runs bundle verify and fsck, and compares every restored ref and HEAD. No existing repository is overwritten. Unsigned manifest integrity is not authenticity; no complete backup claim. Expanded disk usage and descendant process containment remain open. Native certification pending.

## Standalone ledger verification candidate

Online SQLite backup now has a digest-returning API and an independent read-only verification API. Requires a trusted expected digest, bounded hash, exact current schema, integrity_check and foreign_key_check; rejects unexpected WAL/SHM/journal sidecars and verifies bytes again after closing. Disposable tests cover original source moved away, no-clobber, corruption, size bound, unexpected sidecar and unknown schema with matching digest. No encryption, key recovery, persisted aggregate manifest, peak disk quota, or working-tree capture yet. Plaintext only in an explicitly caller-private directory; do not expose through CLI or claim authenticated complete backup. CI results pending.

## Authenticated envelope spike

Added bounded in-memory AES-256-GCM using existing pinned ring 0.17.14 and zeroize. One fresh OS-random key and nonce per envelope, authenticated version/purpose/snapshot context, no caller-specified sealing key or nonce, no plaintext fallback. Recovery key returned separately (no Debug/Serialize/Clone on wrapper). Limit 16 MiB; not a streaming format. Tests exercise roundtrip, wrong key/context/type, every single-byte mutation and every truncation of a small fixture, appended bytes and oversize. References: https://docs.rs/ring/0.17.14/ring/aead/ and https://csrc.nist.gov/pubs/sp/800/38/d/final. No key persistence/recovery orchestration, aggregate manifest, secure deletion, zeroization of cryptographic implementation internals, or authenticated end-to-end repository backup is claimed. Provisional format only, no CLI exposure. CI pending.

## Aggregate backup coverage declaration candidate

Eight mandatory components in canonical order: Git objects, working tree, Git local state, LFS, ledger, release assets, forge metadata and wiki. Each is explicitly declared with artifact size/digest or missing with typed reason. Reject omissions, duplicates, reorderings, malformed digest, unknown fields/versions and snapshot mismatch. Bounded parser expects already authenticated bytes; no restore authorization or full-backup boolean. Caller still must measure actual artifacts, authenticate the manifest and independently rehearse restoration. No persisted aggregate transaction or working-tree capture yet. CI pending.
