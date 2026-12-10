# Threat model

Assets: repository work, contribution intelligence, tokens, approvals, backup keys, user privacy. Trust boundaries: local user/OS credential store; untrusted repository contents/comments, Git config, third-party adapters, API responses; separately privileged mutation transport; optional MCP clients.

| Threat | Control / failure behavior |
|---|---|
| Prompt injection in upstream text | typed data, no executable interpretation; optional AI advisory only, no policy or tool authority |
| Malicious shell/config/path | allowlisted argv, no shell, isolated cwd/env, bounded output; reject unsafe protocol, traversal and symlink escape |
| Credential leak | OS store/gh, redaction, no plaintext token/argv/logs, no broad scopes by default |
| Partial/stale API | coverage ledger, unknown gates, fresh direct reads, no negative proof from search |
| Race / reopened PR / force push | approval binds ID+digest+expiry; revalidate immediately, abort on change; reconcile uncertain response |
| Backup tampering/corruption | authenticated encryption, hashes, restore rehearsal, protected paths |
| Private data exposure | sensitivity labels, sanitized public fixtures, explicit export scope; never publish DB |
| Malicious MCP client | read-only tools first; no arbitrary shell/SQL/HTTP; no mutation capability via model |
| Account loss/revocation | offline read with stale marker, portable encrypted backup; no mutations |
| Self-deletion | hard protection for control repo, DB, config, backup and infrastructure IDs/paths |
| Supply chain | pinned lockfile, cargo audit/deny review, signed release checks, no untrusted install on live machine |

Residual risks: API cannot atomically assert all conditions with delete, undiscovered external references and offline clones, GitHub may not restore metadata, compromised OS defeats local secrets. Fail closed, report unknown, no claim of absolute safety. Destructive operations require user consent independent of AI.

Fixture-only mutation rehearsal uses a separate SQLite journal, no network transport. Plan digest binds stable target, action, current retention evidence, policy, nonce and expiry. Exact confirmation is a test gate, not authenticated human approval. Uncertain attempts block another plan for the same target until explicit simulated reconciliation. Journal file is trusted local state, not tamper-proof. Production mutation remains disabled; remote postconditions and authority require separate review and implementation.
