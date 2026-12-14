# Production closure register — 2026-12-14

Baseline 58 criteria: 29 PASS, 23 PARTIAL, 6 BLOCKED. This register tracks the 29 non-PASS rows without rewriting their requirements. Historical source/evidence SHA refers to the scorecard, not the new commit or current certification. No owner action is assumed completed. [Canonical scorecard](PRODUCTION_ACCEPTANCE_SCORECARD.md).

## Canonical bookkeeping checkpoint

At `4a6037225d26`, the canonical 58-row scorecard has 34 PASS, 18 PARTIAL, 6 BLOCKED, 0 FAIL and 0 NOT RUN. The baseline and individual entries below are historical, not current certification. New mandatory candidate validation checks canonical IDs, status counts, scoped closure flags and malformed rows; it does not authenticate evidence or authorize closure. Local Python fixture checks passed; exact CI execution remains pending.

## Current execution

[CI #480](https://github.com/smresponsibilities/repotidy/actions/runs/49270840547): observed 19 successful jobs, ARM application credential job in progress at recheck; aggregate not yet certified. Linux candidate explicitly passed strict formatting/lint/locked tests, ext4 fault recovery, installed CLI, refusal audit, TUI lifecycle, offline Cargo install and MCP SDK. New competitor harnesses pending actual CI; local Go primitive is not GoReleaser execution. No production release, merge, real credentials in fixtures, or remote mutation.

## 2.4 — PASS (synthetic scope; original entry below is historical)

- Requirement: No access to real account tokens; HTTP trace proves no remote writes. Publish limitations and evidence grade.
- Implementation: `crates/cli/tests/cli.rs`; `crates/core/src/github.rs`
- Existing executable evidence: `live_scan_is_blocked_in_ci_without_reading_credentials`; `github::tests::exact_get_trace_and_101_rows`; `github::tests::transport_refuses_cross_origin_before_sending_credentials`
- Historical evidence: [candidate](https://github.com/smresponsibilities/repotidy/actions/runs/48942941070/job/150531991090); revision: 8257c0b109c6
- Remaining limitation: Synthetic-only account guards and read-only HTTP traces pass; full independent secret/egress review not complete.
- Owner/external dependency: Independent reviewer for full security review; synthetic tests need no owner.
- Batch result: No new implementation or certification for this criterion in this batch.

## 2.5 — PARTIAL

- Requirement: Complete separate P0 evidence checklist before claiming P0 closed; no unsafe test merely to unblock.
- Implementation: `crates/core/src/lib.rs`
- Existing executable evidence: `tests::every_unknown_or_failure_blocks`
- Historical evidence: [candidate](https://github.com/smresponsibilities/repotidy/actions/runs/48942941070/job/150531991090); revision: 8257c0b109c6
- Remaining limitation: P0 competitor coverage and independent human/demand evidence remain open.
- Owner/external dependency: Consented pilot only where P0 explicitly requires human evidence; machine checklist first.
- Batch result: No new implementation or certification for this criterion in this batch.

## 3.2 — PASS (synthetic scope; original entry below is historical)

- Requirement: Successful page followed by error remains partial; positive protection retained; no auth secret leakage, no mutation operations available in read binary.
- Implementation: `crates/core/tests/inventory.rs`; `crates/core/src/retention.rs`; `crates/cli/tests/cli.rs`
- Existing executable evidence: `interruption_preserves_observed_rows`; `retention::tests::hard_and_positive_protection_win_over_partial_evidence`; `live_scan_is_blocked_in_ci_without_reading_credentials`
- Historical evidence: [candidate](https://github.com/smresponsibilities/repotidy/actions/runs/48942941070/job/150531991090); revision: 8257c0b109c6
- Remaining limitation: Positive evidence survives partial scans; complete cross-command secret/write audit not yet independently certified.
- Owner/external dependency: No owner needed for synthetic error/secret coverage.
- Batch result: No new implementation or certification for this criterion in this batch.

## 3.3 — PASS (bounded tested scope; original entry below is historical)

- Requirement: Explain classification and coverage per scope; stable JSON golden, account switching isolation, cold/warm request counts.
- Implementation: `crates/core/tests/inventory.rs`; `crates/core/src/github.rs`
- Existing executable evidence: `scope_switch_and_wrong_host_do_not_mix_observations`; `github::tests::persisted_conditional_cache_reopens_and_tampering_cannot_supply_rows`; `snapshots::tests::historical_inventory_and_rename_json_golden`
- Historical evidence: [candidate](https://github.com/smresponsibilities/repotidy/actions/runs/48942941070/job/150531991090); revision: 8257c0b109c6
- Remaining limitation: Exact historical JSON golden, scope isolation and cold/warm request counts pass; broader live classification/account coverage remains.
- Owner/external dependency: Owner consent for real scoped account/org comparison only; synthetic coverage first.
- Batch result: No new implementation or certification for this criterion in this batch.

## 5.1 — PARTIAL

- Requirement: Fixtures: open/merged/closed/reopened, missing head, other-author PR, stale check for old SHA, unresolved review thread, pending deployment/approval, stacked PR dependency and ambiguous actor.
- Implementation: `crates/core/src/attention.rs`; `crates/core/src/github.rs`; `crates/core/src/pulls.rs`
- Existing executable evidence: `attention::tests::closed_reopened_draft_and_workflow_approval`; `attention::tests::stale_and_old_head_never_assign_wrong_actor`; `github::tests::authored_external_pr_survives_deleted_head_repository`; `pulls::stack_tests::observed_stack_reports_exact_edges_drift_ambiguity_and_cycles`; `attention::tests::review_threads_and_waiting`
- Historical evidence: [candidate](https://github.com/smresponsibilities/repotidy/actions/runs/48942941070/job/150531991090); [#372 candidate](https://github.com/smresponsibilities/repotidy/actions/runs/49095631078/job/151021880019); [#412 full certification](https://github.com/smresponsibilities/repotidy/actions/runs/49104045483); revision: 8257c0b109c6; 4ad33d27ede3; e276c66054cd
- Remaining limitation: Exact-head deployment waiting and seven PR identity drift fixtures passed in certified #412. Full integrated stack/deployment enumeration remains incomplete.
- Owner/external dependency: No owner needed for fixture integration.
- Batch result: No new implementation or certification for this criterion in this batch.

## 5.3 — PARTIAL

- Requirement: Exact action and source for all known synthetic cases; unknown shown for ambiguous intent. JSON schema and no write trace.
- Implementation: `crates/core/src/github.rs`
- Existing executable evidence: `github::tests::attention_queue_preserves_unknown_when_policy_unavailable`; `github::tests::evidence_exact_head_failure_and_request_are_not_guessed_ownership`; `github::tests::attention_queue_invalidates_recommendations_on_late_thread_drift`
- Historical evidence: [candidate](https://github.com/smresponsibilities/repotidy/actions/runs/48942941070/job/150531991090); [#372 candidate](https://github.com/smresponsibilities/repotidy/actions/runs/49095631078/job/151021880019); [#386 candidate](https://github.com/smresponsibilities/repotidy/actions/runs/49099491338/job/151034103426); [#412 full certification](https://github.com/smresponsibilities/repotidy/actions/runs/49104045483); revision: 8257c0b109c6; 4ad33d27ede3; a3c033c74051; e276c66054cd
- Remaining limitation: Eight historical action/source/actor mappings, late-thread invalidation, missing-provenance refusal and seven identity drift cases passed in certified #412. Full integrated live action matrix remains incomplete.
- Owner/external dependency: No owner needed for fixture integration.
- Batch result: No new implementation or certification for this criterion in this batch.

## 5.4 — PARTIAL

- Requirement: Compare task against native GitHub dashboard and gh-dash, record observed time/error separately; no superiority claim before data.
- Implementation: `ci/competitor-dashboard.py`
- Existing executable evidence: `python ci/competitor-dashboard.py` / pinned upstream `TestFullOutput`
- Historical evidence: [gh-dash](https://github.com/smresponsibilities/repotidy/actions/runs/48942941070/job/150533387479); revision: 8257c0b109c6
- Remaining limitation: Actual gh-dash upstream fixture passed. No equivalent open queue from its five merged rows; human native GitHub comparison not run.
- Owner/external dependency: Consented human comparator task, after machine parity.
- Batch result: New `ci/competitor-dashboard.py` commit [24c2654](https://github.com/smresponsibilities/repotidy/commit/24c2654734ea3b937c39165d5bf70b4907c57d86): four synthetic open PRs (conflict, changes, CI failure, review wait), actual pinned gh-dash test instrumentation, mock search counts, runtime, title assertion. CI execution pending; no same-fixture RepoTidy/GitHub dashboard comparison or action correctness yet.

## 6.4 — PARTIAL

- Requirement: No write requests or token scope escalation; no real package submission. Native WinGet validation on disposable runner later E09/E12.
- Implementation: `crates/core/src/github.rs`; `crates/cli/tests/cli.rs`
- Existing executable evidence: `github::tests::policy_get_only_preserves_app_binding_and_permission_failure`; `new_live_commands_are_blocked_in_ci`; `python ci/native.py` / `installed_cli`
- Historical evidence: [candidate](https://github.com/smresponsibilities/repotidy/actions/runs/48962723970/job/150595412000); [Windows](https://github.com/smresponsibilities/repotidy/actions/runs/48962723970/job/150596919542); revision: 27dbc3a6428c
- Remaining limitation: Read-only mock guards and native WinGet local manifest validation, actual install, launch and uninstall passed. No real submission; independent full provider egress/scope review remains.
- Owner/external dependency: No owner needed for read-only public provider checks or synthetic traces.
- Batch result: No new implementation or certification for this criterion in this batch.

## 7.2 — BLOCKED

- Requirement: Real anonymized consented pilot results or explicit blocked/not run; no invented users.
- Implementation: External/documentation gate
- Existing executable evidence: No executable acceptance evidence
- Historical evidence: None; revision: —
- Remaining limitation: No consented participants or real-account pilot. Do not invent results.
- Owner/external dependency: Recruit consenting participants; obtain permission for anonymized metrics and defined account scope; publish no private data.
- Batch result: No new implementation or certification for this criterion in this batch.

## 7.3 — PARTIAL

- Requirement: D1/D2/D3 differentiation acceptance from FEATURE_FEASIBILITY_MATRIX; second release and fork tombstone workflow.
- Implementation: `crates/core/src/ledger.rs`; `crates/core/src/obligations.rs`
- Existing executable evidence: `ledger::tests::two_products_reuse_upstream_without_losing_events_on_retirement`; `obligations::tests::manual_report_and_repeat_release_never_authorize`; `ledger::tests::integrated_two_product_repeat_release_and_attention_fixture`
- Historical evidence: [candidate](https://github.com/smresponsibilities/repotidy/actions/runs/48942941070/job/150531991090); revision: 8257c0b109c6
- Remaining limitation: Integrated D1/D2 and attention cases pass; independent user D3 task completion not measured.
- Owner/external dependency: Consented D3 human task after machine workflows.
- Batch result: No new implementation or certification for this criterion in this batch.

## 7.4 — BLOCKED

- Requirement: Review go/no-go against thresholds, report unknown and limitations; product owner decides public alpha.
- Implementation: `crates/cli/tests/cli.rs`
- Existing executable evidence: `partial_demo_never_authorizes`
- Historical evidence: [candidate](https://github.com/smresponsibilities/repotidy/actions/runs/48942941070/job/150531991090); revision: 8257c0b109c6
- Remaining limitation: Owner decision required; no release authorization.
- Owner/external dependency: Owner explicitly records read-only alpha go/no-go against thresholds after reviewing limits, evidence and unresolved security gates.
- Batch result: No new implementation or certification for this criterion in this batch.

## 7.5 — PASS (documentation scope; previously PARTIAL)

- Requirement: Release notes accurately separate tested features and roadmap.
- Implementation: External/documentation gate
- Existing executable evidence: Draft notes review (not executable)
- Historical evidence: [Draft notes](CANDIDATE_RELEASE_NOTES.md); revision: f4b97ac231e9; 50ad6529a064
- Remaining limitation: Unpublished draft notes refreshed with certified #425 exact branch and native counts, compact warnings, and scoped limitations; independent #335 artifact audit remains separate. Owner review pending.
- Owner/external dependency: No owner needed to document verified vs planned; approval of distribution separate.
- Batch result: No new implementation or certification for this criterion in this batch.

## 8.2 — PARTIAL

- Requirement: RT-C01–07, C11–15 and RT-U14–21 mapped to fixtures; other-author PR, missing cursor, unique tag/branch, locked worktree, signed log, malicious config, partial clone and unavailable registered machine.
- Implementation: `crates/core/src/github.rs`; `crates/core/tests/git_fixture.rs`; `crates/core/src/backup.rs`
- Existing executable evidence: `github::tests::deep_observation_preserves_other_author_pull_even_with_partial_coverage`; `locked_worktree_and_untracked_bundle_exclusion`; `backup::tests::changed_unique_tag_and_failed_restore_are_blocked`; `signed_commit_bundle_preserves_signature_and_exact_ref`; `unique_branch_and_tag_survive_capture_but_single_branch_is_local_only`; `real_partial_clone_and_promisor_config_refuse_complete_capture`; `discovery::tests::unavailable_registered_protection_root_never_claims_coverage`
- Historical evidence: [candidate](https://github.com/smresponsibilities/repotidy/actions/runs/48942941070/job/150531991090); [#372 candidate](https://github.com/smresponsibilities/repotidy/actions/runs/49095631078/job/151021880019); revision: 8257c0b109c6; 4ad33d27ede3
- Remaining limitation: Ten local config refusal scenarios and clean positive control passed in #372; full registered-machine enumeration and hostile-repository isolation remain incomplete.
- Owner/external dependency: Owner authorizes specific registered machine access where applicable; disposable fixtures first.
- Batch result: No new implementation or certification for this criterion in this batch.

## 8.4 — PARTIAL

- Requirement: Read-only process and HTTP trace; no remote/local mutation, no hidden pruning or fetch.
- Implementation: `crates/core/src/discovery.rs`; `crates/core/src/git_evidence.rs`; `crates/core/src/github.rs`
- Existing executable evidence: `discovery::tests::opt_in_marker_discovery_never_reads_git_file`; `git_evidence::tests::imported_porcelain_reports_never_authorize_retention`; `github::tests::exact_get_trace_and_101_rows`
- Historical evidence: [candidate](https://github.com/smresponsibilities/repotidy/actions/runs/48942941070/job/150531991090); revision: 8257c0b109c6
- Remaining limitation: Read-only marker scan and fixed GET/GraphQL tests pass; full independent process/egress trace incomplete.
- Owner/external dependency: Independent reviewer; no real token for synthetic traces.
- Batch result: No new implementation or certification for this criterion in this batch.

## 9.1 — PARTIAL

- Requirement: RT-C08–10, C19–20: same-day collision, missing LFS/assets, bad key, stale backup, privacy and credential absence.
- Implementation: `crates/core/src/backup_stream.rs`; `crates/core/src/backup_manifest.rs`; `crates/core/src/recovery_export.rs`
- Existing executable evidence: `backup_stream::tests::large_artifact_roundtrip_no_clobber_and_recovery_failure`; `backup_manifest::tests::partial_capture_keeps_every_missing_component_visible`; `recovery_export::tests::portable_rehearsal_reports_missing_and_refuses_bad_keys`
- Historical evidence: [candidate](https://github.com/smresponsibilities/repotidy/actions/runs/48942941070/job/150531991090); [#372 candidate](https://github.com/smresponsibilities/repotidy/actions/runs/49095631078/job/151021880019); revision: 8257c0b109c6; 4ad33d27ede3
- Remaining limitation: Portable eight-component key recovery and stale backup/restore gate binding passed in #372. Authentic freshness and legacy credential handling remain incomplete.
- Owner/external dependency: No owner needed for synthetic loss, freshness and migration tests.
- Batch result: No new implementation or certification for this criterion in this batch.

## 10.1 — PARTIAL

- Requirement: D1/D2: two products and two releases, same upstream recipe; changed upstream rule and duplicate existing PR stop proposal.
- Implementation: `crates/core/src/ledger.rs`; `crates/core/src/obligations.rs`
- Existing executable evidence: `ledger::tests::two_products_reuse_upstream_without_losing_events_on_retirement`; `ledger::tests::rule_recheck_tracks_relevant_changes_and_never_authorizes_submission`; `obligations::tests::duplicate_ambiguity_and_rejection_block_new_submission`; `ledger::tests::integrated_two_product_repeat_release_and_attention_fixture`
- Historical evidence: [candidate](https://github.com/smresponsibilities/repotidy/actions/runs/48942941070/job/150531991090); revision: 8257c0b109c6
- Remaining limitation: D1/D2 synthetic integrated flow and rule invalidation passed; real upstream duplicate absence and human workflow not certified.
- Owner/external dependency: No owner needed for public read-only comparisons; consent for human task.
- Batch result: No new implementation or certification for this criterion in this batch.

## 10.2 — PASS (metadata behavior; original entry below is historical)

- Requirement: Scoop autoupdate lag and false-current manifest, Homebrew tap vs core/cask and revision, crates yank, partial channel query and mismatched installer hash.
- Implementation: `crates/core/src/registry.rs`; `crates/core/src/github.rs`; `crates/core/src/winget.rs`
- Existing executable evidence: `registry::tests::registry_exact_identity_yank_revision_and_checksum_metadata`; `github::tests::scoop_pinned_blob_rejects_mismatched_bytes`; `winget::tests::multi_release_binding_rejects_cross_release_and_checksum_drift`; `registry::tests::registry_refuses_malformed_metadata_instead_of_reporting_missing_fields`; `registry::tests::crate_index_refuses_ambiguous_build_metadata_and_unknown_schema`
- Historical evidence: [candidate](https://github.com/smresponsibilities/repotidy/actions/runs/48942941070/job/150531991090); [#372 candidate](https://github.com/smresponsibilities/repotidy/actions/runs/49095631078/job/151021880019); [#392 candidate](https://github.com/smresponsibilities/repotidy/actions/runs/49100319997/job/151036705399); [#443 candidate](https://github.com/smresponsibilities/repotidy/actions/runs/49246634252/job/151506099206); revision: 8257c0b109c6; 4ad33d27ede3; 10e93ae09e3e; 47cad856889a
- Remaining limitation: Four-channel false-current, digest mismatch and updater wait regression passed in #372; 14 malformed Homebrew inputs and two unknown-metadata controls passed in fully certified #392. Live provider comparisons remain incomplete. Sparse index identity/schema regression passed in #443 candidate.
- Owner/external dependency: No owner needed for public GET metadata.
- Batch result: No new implementation or certification for this criterion in this batch.

## 10.3 — PARTIAL

- Requirement: Per-channel state distinguishes submitted, merged, published, install-tested, unknown; exact actor and reason; repeated sync idempotent.
- Implementation: `crates/core/src/obligations.rs`
- Existing executable evidence: `obligations::tests::release_history_is_scope_bound_idempotent_and_rechecks_freshness`; `obligations::tests::version_drift_is_distinct_from_submission_and_publication`; `obligations::tests::exact_release_followup_source_action_and_time_remain_non_authoritative`; `obligations::tests::historical_release_evidence_cannot_mature_after_its_recorded_time`; `obligations::tests::automatic_deadline_and_exception_precedence_is_channel_independent`; `obligations::tests::publication_and_submission_followups_preserve_exact_decisions_across_channels`; `obligations::tests::historical_release_queue_refuses_payload_binding_tampering`
- Historical evidence: [candidate](https://github.com/smresponsibilities/repotidy/actions/runs/48942941070/job/150531991090); [#402 candidate](https://github.com/smresponsibilities/repotidy/actions/runs/49103055381/job/151045341083); [#432 candidate](https://github.com/smresponsibilities/repotidy/actions/runs/49123867532); [#435 full native certification](https://github.com/smresponsibilities/repotidy/actions/runs/49216128446); [#443 candidate](https://github.com/smresponsibilities/repotidy/actions/runs/49246634252/job/151506099206); revision: 8257c0b109c6; fb90e4f3dd80; 5912de2db241; a0ace94db1f9; 47cad856889a
- Remaining limitation: 112 exact decisions and historical chronology/idempotent retry passed in fully certified #435. #432 artifact retry succeeded. Authenticated all-channel provider observation ingestion remains incomplete. Historical payload binding regression passed in #443 candidate.
- Owner/external dependency: No owner needed for synthetic authentication transport; scoped real credential use requires separate consent.
- Batch result: No new implementation or certification for this criterion in this batch.

## 10.4 — PARTIAL

- Requirement: Native tool output and artifact provenance where runnable; unknown for unsupported platform; no production package write.
- Implementation: `crates/core/src/github.rs`
- Existing executable evidence: `github::tests::release_asset_verifies_local_bytes_and_checksum_list_against_provider`; `python ci/native.py` / `installed_cli`
- Historical evidence: [candidate](https://github.com/smresponsibilities/repotidy/actions/runs/48962723970/job/150595412000); [Windows](https://github.com/smresponsibilities/repotidy/actions/runs/48962723970/job/150596919542); [Intel](https://github.com/smresponsibilities/repotidy/actions/runs/48962723970/job/150596919535); [ARM](https://github.com/smresponsibilities/repotidy/actions/runs/48962723970/job/150596919621); revision: 27dbc3a6428c
- Remaining limitation: Actual local Scoop/WinGet on Windows, Homebrew on Intel and ARM macOS, offline Cargo-source install and native packages passed. Unsigned local fixtures only; published registry/channel installation and unsupported targets not certified.
- Owner/external dependency: Owner approval only for publishing; existing public read-only installs and disposable local lifecycle testing independent.
- Batch result: No new implementation or certification for this criterion in this batch.

## 10.5 — PARTIAL

- Requirement: Compare task against actual GoReleaser + manual workflow; report measured repeat-task rework.
- Implementation: `ci/competitor-release.py`
- Existing executable evidence: `python ci/competitor-release.py`; `repeat_release_workflow`
- Historical evidence: [GoReleaser](https://github.com/smresponsibilities/repotidy/actions/runs/48942941070/job/150533387519); [candidate](https://github.com/smresponsibilities/repotidy/actions/runs/48942941070/job/150531991090); revision: 8257c0b109c6
- Remaining limitation: Pinned actual GoReleaser passes both releases, local repeat workflow measured; human repeated release rework not measured.
- Owner/external dependency: Consented participant rework/time after machine failure recovery.
- Batch result: New `ci/competitor-release.py` commit [62f273f](https://github.com/smresponsibilities/repotidy/commit/62f273f66999bedb3984a49e7ab819967ee721dd): identical committed compile failure for both methods, refusal/no archive, retained prior checksum, correct retry and config reuse, measured failed and retry runtimes. Independent local Go primitive smoke: undefined symbol reproduced, old binary SHA verified, corrected binary reports 1.0.1. Actual expanded GoReleaser CI pending.

## 11.2 — PARTIAL

- Requirement: TUI/CLI/MCP output semantic parity, unknown preserved, author filter presentation only, no permission bypass or arbitrary GraphQL.
- Implementation: `crates/core/src/tui.rs`; `crates/core/src/mcp.rs`; `crates/core/src/pull_evidence.rs`
- Existing executable evidence: `tui::tests::terminal_buffer_navigation_search_and_unknowns`; `mcp::tests::fixed_tools_reject_mutation_and_scope_override`; `pull_evidence::thread_binding_tests::saved_attention_view_never_discards_unknown_or_changes_coverage`; `mcp::tests::historical_changes_matches_snapshot_and_preserves_unknown`; `mcp::tests::supplemental_tools_refuse_unselected_and_cross_scope_evidence`; `mcp::tests::knowledge_tool_pins_index_without_disclosing_recipe_bodies`; `mcp::tests::journal_tool_pins_untrusted_markers_without_scope_or_restore_authority`; candidate official MCP SDK stdio step
- Historical evidence: [candidate](https://github.com/smresponsibilities/repotidy/actions/runs/48942941070/job/150531991090); [#372 candidate](https://github.com/smresponsibilities/repotidy/actions/runs/49095631078/job/151021880019); [#412 full certification](https://github.com/smresponsibilities/repotidy/actions/runs/49104045483); revision: 8257c0b109c6; 4ad33d27ede3; e276c66054cd
- Remaining limitation: Installed CLI/TUI/MCP parity, historical hostile/missing provenance refusal and late-drift regression passed in certified #412. Broader adversarial cross-interface live matrix remains incomplete.
- Owner/external dependency: No owner needed for hostile historical/interface fixtures.
- Batch result: No new implementation or certification for this criterion in this batch.

## 12.1 — PARTIAL

- Requirement: Changed ref/reopened PR/permission revoked/expired digest blocks; approval cannot be reused across target/action.
- Implementation: `crates/core/src/mutation_rehearsal.rs`; `crates/core/src/retention.rs`
- Existing executable evidence: `mutation_rehearsal::tests::rehearsal_journal_rejects_replay_drift_and_uncertain_retry`; `retention::tests::wrong_target_head_or_revision_evidence_cannot_be_reused`
- Historical evidence: [candidate](https://github.com/smresponsibilities/repotidy/actions/runs/48942941070/job/150531991090); revision: 8257c0b109c6
- Remaining limitation: Synthetic exact-target/action/digest/replay guards pass; authenticated owner approval and remote permission race not implemented.
- Owner/external dependency: Owner approval architecture and synthetic transport independent; real operation consent separate.
- Batch result: No new implementation or certification for this criterion in this batch.

## 12.2 — PARTIAL

- Requirement: Interrupted response and async fork/transfer reconcile; no blind duplicate.
- Implementation: `crates/core/src/mutation_rehearsal.rs`
- Existing executable evidence: `mutation_rehearsal::tests::rehearsal_journal_rejects_replay_drift_and_uncertain_retry`; `mutation_rehearsal::tests::concurrent_rehearsal_initialization_and_target_claim_are_serialized`
- Historical evidence: [candidate](https://github.com/smresponsibilities/repotidy/actions/runs/48942941070/job/150531991090); revision: 8257c0b109c6
- Remaining limitation: Concurrent claims and uncertain journal retry blocked; actual asynchronous remote reconciliation absent.
- Owner/external dependency: Synthetic asynchronous and restart fixtures independent; real remote operations require separate authorization.
- Batch result: No new implementation or certification for this criterion in this batch.

## 12.3 — PARTIAL

- Requirement: Independent backup/restore proof exact scope before destructive action; known unrecoverable metadata disclosed, unknown blocks.
- Implementation: `crates/core/src/retention.rs`; `crates/core/src/backup_transaction.rs`
- Existing executable evidence: `retention::tests::each_gate_independently_blocks_for_unknown_fail_missing_or_stale`; `backup_transaction::tests::independent_rehearsal_checks_ledger_and_missing_coverage`
- Historical evidence: [candidate](https://github.com/smresponsibilities/repotidy/actions/runs/48942941070/job/150531991090); revision: 8257c0b109c6
- Remaining limitation: Independent selected recovery evidence and fail-closed retention tests pass; no authenticated production destructive action path.
- Owner/external dependency: Synthetic exact-scope independent recovery proofs first; production action approval separate.
- Batch result: No new implementation or certification for this criterion in this batch.

## 12.4 — BLOCKED

- Requirement: Authorized disposable remote tests demonstrate intended operation and postcondition or mark blocked; no fake green from dry-run.
- Implementation: External/documentation gate
- Existing executable evidence: No executable acceptance evidence
- Historical evidence: None; revision: —
- Remaining limitation: Disposable remote mutation requires separate authorization and infrastructure.
- Owner/external dependency: Explicit authorization naming disposable remote repo/account, exact operations and scope, backup/restore proof, short-lived least-privilege permission, revocation and cleanup plan. Never use production repos.
- Batch result: No new implementation or certification for this criterion in this batch.

## 12.5 — BLOCKED

- Requirement: Security review and owner decision required before shipping mutation; read-only alpha/release remains independent.
- Implementation: External/documentation gate
- Existing executable evidence: No executable acceptance evidence
- Historical evidence: None; revision: —
- Remaining limitation: Independent security review and owner mutation go/no-go absent.
- Owner/external dependency: Independent security review with findings resolved or explicitly accepted; separate owner go/no-go for mutations; read-only alpha unaffected.
- Batch result: No new implementation or certification for this criterion in this batch.

## 13.2 — BLOCKED

- Requirement: Signed/checksummed artifacts and provenance appropriate to release; scan failures explicit.
- Implementation: CI artifact/SBOM workflows
- Existing executable evidence: No executable acceptance evidence
- Historical evidence: [security](https://github.com/smresponsibilities/repotidy/actions/runs/48942941070/job/150533387744); [candidate](https://github.com/smresponsibilities/repotidy/actions/runs/48942941070/job/150531991090); revision: 8257c0b109c6
- Remaining limitation: Dependency audit/SBOM/checksums pass; production signing/notarization and independent security review blocked.
- Owner/external dependency: Owner-approved signing identities/secure signing infrastructure and release policy; Apple Developer ID/notarization and stapling where applicable, Windows trusted signing with timestamp, signed provenance/checksums; verify signatures independently. No signing secrets in CI logs.
- Batch result: No new implementation or certification for this criterion in this batch.

## 13.3 — PARTIAL

- Requirement: All advertised features have tests, RT-C/RT-U mapping and pass/fail/unknown scorecard. No false safe deletion; zero unintended writes.
- Implementation: `crates/core/src/lib.rs`; `crates/core/src/retention.rs`
- Existing executable evidence: `tests::every_unknown_or_failure_blocks`; `retention::tests::manual_preview_never_issues_plan_even_for_all_passes`
- Historical evidence: [candidate](https://github.com/smresponsibilities/repotidy/actions/runs/48942941070/job/150531991090); revision: 8257c0b109c6
- Remaining limitation: All modules mapped and 54 RT cases mapped; not all advertised/roadmap cases directly executed. No safe-delete claim.
- Owner/external dependency: No owner needed for direct feature/RT regression mapping; independent unintended-write review remains.
- Batch result: No new implementation or certification for this criterion in this batch.

## 13.5 — BLOCKED

- Requirement: Owner authorizes publishing or external distribution PR separately.
- Implementation: External/documentation gate
- Existing executable evidence: No executable acceptance evidence
- Historical evidence: None; revision: —
- Remaining limitation: Owner publication/external distribution approval absent.
- Owner/external dependency: Explicit approval of exact release tag/tree/artifact digests, package targets and external distribution PRs; no implied approval.
- Batch result: No new implementation or certification for this criterion in this batch.


## Successor CI reconciliation

[Run 49296683431](https://github.com/smresponsibilities/repotidy/actions/runs/49296683431) and [run 49296866179](https://github.com/smresponsibilities/repotidy/actions/runs/49296866179) stopped before compilation at strict formatting. Exact logged diff in `crates/core/src/attention_store.rs:249` corrected by [a8cb309](https://github.com/smresponsibilities/repotidy/commit/a8cb309bbd80a5289cfae069c3e83d08bd94cb5a). No gate weakened. Comparator jobs skipped, not passed or failed on their own assertions. Successor validation required. No criterion promotion.

## Current closure checkpoint — 30 PASS / 22 PARTIAL / 6 BLOCKED

- 7.5: PASS for the exact documentation criterion, not release approval. [Release notes](https://github.com/smresponsibilities/repotidy/commit/074fc29d2be964dfd8e15f62c467376dbf4195a6) and [quickstart](https://github.com/smresponsibilities/repotidy/commit/4a5c089c3c9d45b50babf17a56696e98cda259b5) bind availability, platforms, screenshot and native artifact inventory to certified #480. Independent artifact audit and owner gates remain separate.
- 5.1/5.3/11.2: observed exact-head failed check preserved without required status or actor; historical provenance mandatory. Implementation `697f7a7`, provenance test `73175f8`, integrated acquisition `6de05d9`, mandatory contract `d4ac5c0`, formatter repair `23f4af8`. Runtime pending; all remain PARTIAL. Actual stack/deployment coverage still bounded.
- 10.3/13.3: candidate [49297146144](https://github.com/smresponsibilities/repotidy/actions/runs/49297146144) failed release-history corruption fixture because reordered JSON was not canonical; `442aa31` restores canonical bytes. SQLite primitive checks 6/6 passed, Rust successor pending. Both remain PARTIAL.
- #480 now 21/21 successful, predecessor only. New tests not certified; no merge, signing or distribution.

## Public-provider comparison batch — 10.2, 6.4 and 10.3

Read current public [Scoop jq manifest](https://github.com/ScoopInstaller/Main/blob/master/bucket/jq.json) (blob d7e67b920e2817ff0d689e436f7a1e67fd53c050) and [WinGet installer manifest](https://github.com/microsoft/winget-pkgs/blob/master/manifests/j/jqlang/jq/1.8.2/jqlang.jq.installer.yaml) (blob 3dd5dc070cb4646de352e9a1e07dc1b108567955). Programmatic comparison: identical version 1.8.2, 3/3 architecture-specific URL matches after stripping Scoop rename fragment, and 3/3 SHA-256 declaration matches after case normalization. x86=32bit, x64=64bit, ARM64=arm64. Scoop checkver/autoupdate declarations remain inert, not proof of updater execution. WinGet schema 1.12.0 observed, not native validation. No artifact downloads, installation, credentials supplied to RepoTidy, or package writes.

Public Homebrew jq formula and VS Code cask API data dated December 14 were inspected independently: jq stable 1.8.2, revision 0, bottle rebuild 1 and seven platform bottle entries; cask 1.150.0 with version 1.106.3 on Big Sur and explicit null Linux version/checksum overrides. Source: https://formulae.brew.sh/api/formula/jq.json and https://formulae.brew.sh/api/cask/visual-studio-code.json. Direct sparse-index request from local environment failed DNS and web retrieval was unavailable; no live crates.io evidence claimed.

New fixed adapter probe `c42cf9c`, independent bounded GET comparison `cbb9aaa`, and CI integration `68c64ff` exercise actual Homebrew formula/cask and Cargo sparse-index adapters in hosted CI, comparing typed projections against separately fetched before/after observations. No redirects, proxy, inherited credential environment or install authority. Changed/unavailable evidence is incomplete, never success. This is not independent syscall tracing, authenticated persistence, complete WinGet/Scoop acquisition execution, or native installation. Runtime pending; criteria 10.2, 6.4, 10.3 remain PARTIAL; score unchanged 30/22/6. No merge or publication.

## Five-criterion execution batch: 5.1, 5.3, 6.4, 10.2, 10.3

- 5.1/5.3: `8c71ccc` preserves revalidated exact-head changes-requested evidence on forbidden policy access without assigning a specific addressee. `d1bdd20` exercises current member, old head, external and own-author reviews through real acquisition, historical action/actor/source and GET-only mock traces. No merge authority.
- 6.4: `4ee1e5c` adds independent local HTTP listener checking public registry GET requests, no auth/proxy-auth/cookie/referer headers, 302 refusal, 401 and 429 without response-body disclosure. Independent full-process egress review remains open.
- 10.2: `e649e34` and `48b6f74` reject malformed Scoop architecture shape/version, withhold global SHA256 when architecture-specific URL lacks its own digest, and preserve unknown for malformed URL. Actual hosted [public registry job](https://github.com/smresponsibilities/repotidy/actions/runs/49299446673/job/151690466037) PASSED all 3 independent before/after comparisons: jq formula 1.8.2, VS Code cask 1.150.0, semver crate 1.0.28 (not yanked), adapter runtime 0.245996s. Combined with 3/3 public Scoop/WinGet URL and 3/3 digest matches; GitHub authenticated adapter live execution and full installed bytes not claimed. Response hashes in job artifact. Prior local DNS failure superseded by hosted success.
- 10.3: `70bd374` binds live GitHub release metadata report to selected account scope, source and acquisition time, `7ff1cfb` asserts exact identity/provenance in existing fixture. Persisted manual evidence remains unverified; authenticated all-channel ingestion still open.
- `4e77bfe` requires all three new regression names in feature contract. [49301062724](https://github.com/smresponsibilities/repotidy/actions/runs/49301062724) stopped at formatting; `84f9d5e` applies exact logged correction. New Rust tests not yet executed at this checkpoint. All five remain PARTIAL, 30 PASS / 22 PARTIAL / 6 BLOCKED. No merge, credentials supplied to live fixture, mutation or publication.

## Next five criteria: 2.4, 2.5, 3.2, 3.3, 8.4

- 2.4/8.4: `3e0425f`, `e49caa1`, `3f7dbc2` extend the independent Linux tracer and 59 refusal/offline cases with three disposable credential-file open-path canaries, fake environment tokens, no disclosed contents, immutable fixture assertion and a three-open positive control. Only selected open syscall paths, not a complete secret-read or descendant/real-provider security audit. Runtime pending.
- 3.2: `8733186` rejects zero selection and control-character cursors, detects normalized path collisions across distinct IDs, retains accepted rows and partial status. `83dd6f4` exercises all three and checks redaction/no additional request.
- 3.3: `6054f7e` adds integrated persistent cache selection switch, failed refresh, warm 304 replay, exact request counts and secret-body redaction. Existing per-scope classification and account tests retained. `b184055` makes both new test names mandatory.
- 2.5: [P0 evidence checklist](P0_EVIDENCE_CHECKLIST.md) reconciles original gates, actual competitor execution, remaining alternative-library comparisons and consented human evidence. P0 stays open.
- Previous five: [49301249788 candidate](https://github.com/smresponsibilities/repotidy/actions/runs/49301249788/job/151693842302) passed 325 ordinary Rust tests including the three new review/Scoop/registry tests. Prior live provider comparison passed 3/3. New batch not executed yet. No score promotion: 30 PASS / 22 PARTIAL / 6 BLOCKED.

## Next five criteria: 7.3, 8.2, 9.1, 10.1, 10.4

- 7.3/10.1: `6cedfa3` refuses newly linking contributions to a retired workspace, retains exact historical idempotent retries, rejects self/cross-host attachment, and tests recreation with a distinct identity plus duplicate PR binding. D3 human task evidence remains unmeasured.
- 8.2: `acfe869` rejects relative and linked registered protection roots before marker traversal; checks zero traversal and no retained candidates. No claims of global machine inventory or race-free filesystem traversal.
- 9.1: `300b12a` refuses a zero wrapping key and extends actual source-loss recovery test to wrong snapshot, tampered ciphertext, empty scratch and restored exact report. Live provenance, legacy credentials and complete backup freshness remain separate.
- 10.4: `cac2aaf` builds independently compiled 0.1.1 from a disposable version-only workspace/lock copy, preserves exact 0.1.0 candidate, verifies differing binary digests and actual executable version, and uses it in DEB/PKG/MSI upgrade with exact original-byte rollback. Native execution pending. Neither artifact is a published release; no production package operations.
- 10.1 actual read-only rule evidence: [Scoop Main README](https://github.com/ScoopInstaller/Main/blob/master/README.md) blob e3bae563be6d4a3e7b240df8ec93f6751cb14adf links [shared contributing guide](https://github.com/ScoopInstaller/.github/blob/main/.github/CONTRIBUTING.md) blob 987bc2afd847fbe6a253a876def994cf5433c788. Rules include one-manifest PR scope, install/uninstall and autoupdate test, version-only bumps normally refused. Main's root CONTRIBUTING.md returned 404. Two actual owner shared-bucket definitions: Clickless 0.1.3 (blob f94a52235aa307e3d478896bc629a56ba7f8b3d0, x64, no updater fields) and DIYPets 0.4.1 (blob 645b2ec876e009b1608f5979d0913a5c7773b76f, x64, both fields). Shared owner bucket is not upstream Main and these observations do not imply eligibility or missing duplicate PRs.
- Prior batch run 49302163378 failed one cache fixture because it expected no conditional header on 503 refresh; exact fixture expectation corrected in `560e6e0`. `b5d6e69` requires new ledger/discovery tests. Pending runtime; 30 PASS / 22 PARTIAL / 6 BLOCKED unchanged. No merge or publication.

## Remaining seven implementation workstreams: 5.4, 10.5, 11.2, 12.1, 12.2, 12.3, 13.3

- 5.4: `2530510` and `80c4487` run the RepoTidy classifier on the exact same four synthetic open PR records as the pinned actual gh-dash fixture, verify SHA of the shared input, record strict unknown when stack evidence is missing, and check four controlled actor/reason/source decisions with explicitly supplied coverage. Measure classifier process runtime under isolated networking; this is not full equivalent live acquisition/rendering or human GitHub dashboard timing.
- 10.5: `7f52ce1` extends installed repeated-release workflows with conflict refusal, corrected retry duration, and independent exact decision/count verification after recovery. Prior actual pinned GoReleaser/manual packaging recovery already passed; these are different task domains, not a speed superiority claim.
- 11.2: `a836e03` enforces scope and historical/non-authoritative flags at the TUI attention rendering boundary and tests no disclosure of a mismatched scope. Existing CLI projection and MCP scope binding remain separately tested; broader interface/hostile DB matrix incomplete.
- 12.1/12.2: `29064a4` adds exact persisted target key to journal read and transition, refuses non-GitHub plans and demonstrates uncertain replay does not resolve a tampered target. No live approval, async provider response or destructive call.
- 12.3: `4756397` disallows reuse of the capture evidence ID as a restore observation, refuses restore observation predating capture, and tests positive separate-observation case. These are necessary synthetic preflight conditions, not independently authenticated recovery proof or authorization.
- 13.3: `0a24f13`, `0766e45`, `fc446aa` enforce exact original 54 RT IDs, direct execution for original PASS rows, no promotion of related-only evidence, and reject diagnostic-only/failed test labels. Independent reconciliation of predecessor logs found 33/33 named PASS-case references present; not an execution of the new checker. `2b89953` makes three added safety regression names mandatory; 248 mappings, 247 distinct names. Seven new distinct names absent in the predecessor run as expected.
- Prior [49303354156](https://github.com/smresponsibilities/repotidy/actions/runs/49303354156) stopped on E0277 recovery key reader array type; `6b0f6cc` passes a slice. [49301249788](https://github.com/smresponsibilities/repotidy/actions/runs/49301249788) 20 successful jobs, one macOS desktop credential job cancelled, aggregate refused certification. [49314566052](https://github.com/smresponsibilities/repotidy/actions/runs/49314566052) is the new candidate/aggregate run, not yet verified. Native independent 0.1.1 executable upgrade still needs actual execution. All 22 partial workstreams now have implementation or evidence increments across the recent batches, not closure. Score remains 30 PASS / 22 PARTIAL / 6 BLOCKED. Six external owner/security/pilot gates remain untouched; no merge, real mutation or publication.

## Current closure — 32 PASS / 20 PARTIAL / 6 BLOCKED

[49299446673](https://github.com/smresponsibilities/repotidy/actions/runs/49299446673) finished all 22 jobs successfully, including the public registry comparison. [49314566052](https://github.com/smresponsibilities/repotidy/actions/runs/49314566052) individually passed the cache selection and failed-refresh isolation, scope/classification, historical golden and provider-specific malformed/checksum/yank/lag tests; two unrelated ledger regressions failed. Portable reconstruction now replays contribution links before applying final workspace tombstones, and migration fixtures require a new active workspace for new links (`d525228`). [49315304545](https://github.com/smresponsibilities/repotidy/actions/runs/49315304545) is the successor runtime check. Maintainer scope/coverage table `69a4852` and canonical scorecard `b609d70` close 3.3 and 10.2 against the exact stated requirements. No whole-tree certification or live private account coverage is inferred from individual passing tests. Remaining 20 partial rows and six external gates remain open. No merge or publication.

## Actual test closure and research-backed implementation — 34 PASS / 18 PARTIAL / 6 BLOCKED

- [Linux candidate 49315304545/job/151743577274](https://github.com/smresponsibilities/repotidy/actions/runs/49315304545/job/151743577274): 332 ordinary Rust tests passed; both ledger migration and portable restoration now pass; coverage contract, installed CLI, 59 independently traced refusal routes with credential canary calibration, native terminal, offline Cargo and MCP SDK passed. Canonical 2.4 and 3.2 now PASS within synthetic scope; not full independent security certification.
- [Actual gh-dash comparison](https://github.com/smresponsibilities/repotidy/actions/runs/49315304545/job/151746471664): seven render/assert/quit runs passed (three mock searches each); four controlled same-fixture RepoTidy decisions matched, all four strict cases unknown without stack evidence. RepoTidy classifier 0.011593s; open gh-dash renders 0.147927–0.150679s. Different execution scopes, no speed superiority, native GitHub human task not measured. 5.4 remains partial.
- [Linux native](https://github.com/smresponsibilities/repotidy/actions/runs/49315304545/job/151746695613): actual distinct 0.1.0 / 0.1.1 DEB upgrade and downgrade passed; base SHA256 833196580a4a03a828cc46d53213ca887fd143771c9e6628d2ba0b07a1b5755d, upgrade SHA256 58594ad92fac218d1fdc5060a02fe50a622ba900c3fba5827649a1a364bbcb96. Remaining native platforms not yet verified for this change. Installed repeat-release conflict/retry checks retained 6 and 12 rows with zero decision errors. 10.4/10.5 remain partial.
- Upstream research: [GitHub fork endpoint](https://docs.github.com/en/rest/repos/forks) documents asynchronous creation; [transfer endpoint](https://docs.github.com/en/rest/repos/repos) documents asynchronous acceptance; [REST troubleshooting](https://docs.github.com/en/rest/using-the-rest-api/troubleshooting-the-rest-api) explains hidden private resources may return 404; [pull API](https://docs.github.com/en/rest/pulls/pulls?apiVersion=2022-11-28) defines null mergeability as computation pending; [SQLite synchronous](https://www.sqlite.org/pragma.html#pragma_synchronous) documents stronger rollback-journal durability with EXTRA. Also consulted Git config isolation, fine-grained token permissions, release asset digest and conditional request guidance. Applied to code, not just citations.
- New code: `185f616`/`2dcad4b` read-only asynchronous fork/transfer observation with repeated destination identity and parent checks, ambiguous absence, no retry or success authority; `edc6f12` exposes CLI reconcile-repository fork|transfer SOURCE_ID DESTINATION --token-stdin --json; `0685cb0` CLI refusal tests, `3a80755`/`f771303` 63-case trace gate, `faf6bb8` SQLite EXTRA durability, `d7bc46d` mandatory tests. `8be831e`/`6998589`/`2c2aee3` revalidate PR mergeability without guessing actor or interpreting null as false; historical provenance and mandatory exact fixture. New code not yet runtime-certified. 12.2/5.1/5.3 remain partial. No actual remote fork/transfer mutation, release or publication.

## Verified engineering increment — 34 PASS / 18 PARTIAL / 6 BLOCKED

- [CI #504 candidate](https://github.com/smresponsibilities/repotidy/actions/runs/49322152274/job/151768121656), exact code `ca3422d253483d3a25ffdc79c1a9c0cf2110df3b`: 338 ordinary tests passed, zero failures, one ignored. Strict formatting/Clippy, locked build, feature execution, ext4 recovery, signed Git, installed Linux CLI, terminal lifecycle, offline installation and official MCP SDK passed. 67 distinct independent synthetic refusal/offline cases passed with 4,964 syscall entries and calibrated credential canaries. No full positive-path or descendant security certification inferred.
- Criteria 12.2/8.4: durable local operation identity, GET-only generation reservation, ambiguous pending observation, restart recovery and hostile binding refusal passed. Actual externally initiated operation and independent complete security coverage remain unresolved. Source: [GitHub forks](https://docs.github.com/en/rest/repos/forks), [SQLite atomic commit](https://www.sqlite.org/atomiccommit.html), [SQLite synchronous](https://www.sqlite.org/pragma.html#pragma_synchronous).
- Release metadata recheck handles forward observation-clock progression without relaxing exact scope/asset binding; regression passed in candidate #503 and #504. [GitHub release assets](https://docs.github.com/en/rest/releases/assets) exposes digest metadata, not downloaded byte or installed executable verification.
- #503 failed only at stale audit-inventory assertion after passing ordinary Rust tests; #504 repaired exact expected counts and added independent journal routes. #504 aggregate native and comparator certification not yet observed complete. New GitHub acquisition-to-history code `2d3d0b8`/`842ae57` and exact formatter correction `0fcbe84` are separate implementation candidates; #505 failed formatting, [#506](https://github.com/smresponsibilities/repotidy/actions/runs/49323417809) not yet certified. No evidence promotion for 10.3 or 11.2. No change to acceptance totals or six external gates.

## Authenticated release integration verified — 34 PASS / 18 PARTIAL / 6 BLOCKED

- [CI #506 candidate](https://github.com/smresponsibilities/repotidy/actions/runs/49323417809/job/151772639569), exact tested code `0fcbe84e0ef57e52d439a99733044363bdee2101`: 340 ordinary Rust tests passed, zero failures, one ignored; authenticated release persistence and migration regressions passed. 69 independent refusal/offline cases and calibration passed, 5,111 traced syscall entries. [Public registry](https://github.com/smresponsibilities/repotidy/actions/runs/49323417809/job/151775642133), [release comparator](https://github.com/smresponsibilities/repotidy/actions/runs/49323417809/job/151775642263), [dashboard comparator](https://github.com/smresponsibilities/repotidy/actions/runs/49323417809/job/151775642160), [security](https://github.com/smresponsibilities/repotidy/actions/runs/49323417809/job/151775642736) and [Linux native](https://github.com/smresponsibilities/repotidy/actions/runs/49323417809/job/151775914127) jobs succeeded. Aggregate native certification not yet complete.
- New competing-generation journal regression `a37a1c3` ([#507](https://github.com/smresponsibilities/repotidy/actions/runs/49324925106)) and Scoop authenticated pinned manifest assessment `a4816f0` ([#508](https://github.com/smresponsibilities/repotidy/actions/runs/49325386443)) authored, not yet certified. [Scoop app manifests](https://github.com/ScoopInstaller/Scoop/wiki/App-Manifests), [autoupdate](https://github.com/ScoopInstaller/Scoop/wiki/App-Manifest-Autoupdate), [SQLite transactions](https://sqlite.org/lang_transaction.html) and [WinGet manifest specification](https://learn.microsoft.com/en-us/windows/package-manager/package/manifest) support architecture-specific declaration and transaction distinctions. A matching manifest declaration is not installation, package publication, product ownership or automation deadline proof. No acceptance promotion; no merge/publication.

## All 18 partial criteria — execution reconciliation (no promotion)

Exact verified Linux candidate [CI #513 candidate](https://github.com/smresponsibilities/repotidy/actions/runs/49328163106/job/151789621647), code 5b65b18: 344 ordinary tests, no failures, one ignored; 75 independent synthetic refusal cases and 5,552 syscall entries. Existing signed Git, unique branch/tag, unavailable root, two-product repeat-release, provider history and recovery faults verified in logs. Current latest code d738fab is not yet certified; #514 mixed PR fixture failed because child status SHA was wrong and #515–516 failed rustfmt; correction chain 9561776/8f0ee8b. Subsequent implementation b67b730 caller-selected registry; d738fab positive local syscall trace. The following table is evidence, not a substitute for acceptance or a claim all work is finished.

| Partial | Verified progress or implemented increment | Unclosed criterion |
|---|---|---|
| 2.5 | [CI #513 candidate](https://github.com/smresponsibilities/repotidy/actions/runs/49328163106/job/151789621647) passed 344 ordinary Rust tests and 75 refusal cases / 5,552 syscall entries; [gh-dash #506](https://github.com/smresponsibilities/repotidy/actions/runs/49323417809/job/151775642160) and [GoReleaser #506](https://github.com/smresponsibilities/repotidy/actions/runs/49323417809/job/151775642263) passed, [Linux #506](https://github.com/smresponsibilities/repotidy/actions/runs/49323417809/job/151775914127) and [Windows #506](https://github.com/smresponsibilities/repotidy/actions/runs/49323417809/job/151775914054) passed. Equivalent library benchmarks and independent human evidence remain open. | PARTIAL |
| 5.1 | Stack/lifecycle and exact-head regression passed in [CI #513 candidate](https://github.com/smresponsibilities/repotidy/actions/runs/49328163106/job/151789621647). New mixed reopen/deployment case in 2382b3f initially failed because status fixture used old SHA; corrected 9561776, not yet certified. | PARTIAL |
| 5.3 | Exact prior action/provenance tests passed in [CI #513 candidate](https://github.com/smresponsibilities/repotidy/actions/runs/49328163106/job/151789621647). New mixed reopen/deployment fixture pending corrected runtime; no inferred approver or merge authority. | PARTIAL |
| 5.4 | [gh-dash #506](https://github.com/smresponsibilities/repotidy/actions/runs/49323417809/job/151775642160) passed pinned render/comparison again. Native GitHub human comparison not measured; do not equate classifier timing to UI timing. | PARTIAL |
| 6.4 | [CI #509 candidate](https://github.com/smresponsibilities/repotidy/actions/runs/49325699102/job/151780801576), [CI #511 candidate](https://github.com/smresponsibilities/repotidy/actions/runs/49327494203/job/151787230893) and [CI #513 candidate](https://github.com/smresponsibilities/repotidy/actions/runs/49328163106/job/151789621647) passed acquisition/history or storage tests, inert recipes and 75 independent refusal routes. End-to-end WinGet/Homebrew GET-only tests individually passed in #514 before unrelated mixed PR fixture failure. Positive local trace authored d738fab, pending. Full real-account egress/permission review remains. | PARTIAL |
| 7.3 | [CI #513 candidate](https://github.com/smresponsibilities/repotidy/actions/runs/49328163106/job/151789621647) passed integrated two-product repeat-release and attention fixture. D3 independent human execution remains unmeasured. | PARTIAL |
| 8.2 | [CI #513 candidate](https://github.com/smresponsibilities/repotidy/actions/runs/49328163106/job/151789621647) passed unavailable registered protection root, signed exact-ref Git and unique branch/tag + single-branch local-only tests. New caller-declared machine registry b67b730 refuses unselected-device access, pending CI. No remote machine identity or all-machine completeness. | PARTIAL |
| 8.4 | [CI #513 candidate](https://github.com/smresponsibilities/repotidy/actions/runs/49328163106/job/151789621647) verified 75 synthetic refusal/offline routes, 5,552 syscall entries. d738fab adds three positive local read-only routes and unchanged fixture hashes, pending CI. No descendant/full live provider security attestation. | PARTIAL |
| 9.1 | [CI #513 candidate](https://github.com/smresponsibilities/repotidy/actions/runs/49328163106/job/151789621647) passed existing recovery fault and signed Git tests. 4d22a54 adds exact snapshot+authenticated manifest+key package receipt and cross-capture substitution test; corrected formatting 8f0ee8b, pending. Receipt does not authenticate provider capture freshness or original identity. | PARTIAL |
| 10.1 | [CI #513 candidate](https://github.com/smresponsibilities/repotidy/actions/runs/49328163106/job/151789621647) passed integrated two-product repeat-release fixture and pinned overlap/rename checks. Homebrew overlap/history storage test passed, full provider mapping/duplicate absence and human review still unknown. | PARTIAL |
| 10.3 | [CI #509 candidate](https://github.com/smresponsibilities/repotidy/actions/runs/49325699102/job/151780801576), [CI #511 candidate](https://github.com/smresponsibilities/repotidy/actions/runs/49327494203/job/151787230893), [CI #513 candidate](https://github.com/smresponsibilities/repotidy/actions/runs/49328163106/job/151789621647): GitHub release, Scoop, WinGet and Homebrew persisted evidence paths now tested at their stated metadata scope. No inferred publication from recipe, installation or verified submission. Live registry-to-state and all-channel integrated installation/submission proof remain open. | PARTIAL |
| 10.4 | [Linux #506](https://github.com/smresponsibilities/repotidy/actions/runs/49323417809/job/151775914127) and [Windows #506](https://github.com/smresponsibilities/repotidy/actions/runs/49323417809/job/151775914054) passed distinct locally compiled 0.1.0/0.1.1 native install, launch, upgrade, rollback, remove; Intel/ARM macOS exact successor pending. No published or signed distribution asserted. | PARTIAL |
| 10.5 | [GoReleaser #506](https://github.com/smresponsibilities/repotidy/actions/runs/49323417809/job/151775642263) passed actual pinned GoReleaser versus manual two-version compiler-fault/retry packaging. [CI #513 candidate](https://github.com/smresponsibilities/repotidy/actions/runs/49328163106/job/151789621647) passed installed repeat workflow; not equivalent human workflow timing. | PARTIAL |
| 11.2 | [CI #513 candidate](https://github.com/smresponsibilities/repotidy/actions/runs/49328163106/job/151789621647) passed existing installed CLI/MCP evidence parity and new provider history storage. 9561776 adds historical state/reason/actor/time terminal view and installed mixed-provider parity test, pending. | PARTIAL |
| 12.1 | [CI #513 candidate](https://github.com/smresponsibilities/repotidy/actions/runs/49328163106/job/151789621647) passed existing action/target replay and revocation guards. 4d22a54 adds cross-account selection and replacement recovery-receipt confirmation refusal; pending. No authenticated owner approval or remote mutation race. | PARTIAL |
| 12.2 | [CI #507 candidate](https://github.com/smresponsibilities/repotidy/actions/runs/49324925106/job/151778039638) passed independent competing refresh connections, latest-generation-only CAS, duplicate completion refusal and case-insensitive destination collision. No external operation initiation, real interruption or approval authority. | PARTIAL |
| 12.3 | [CI #513 candidate](https://github.com/smresponsibilities/repotidy/actions/runs/49328163106/job/151789621647) passed existing independent portable recovery tests. 4d22a54 adds content-bound receipt and same-snapshot/different-capture refusal, pending. Provider scope and freshness remain unknown; no deletion path. | PARTIAL |
| 13.3 | [CI #513 candidate](https://github.com/smresponsibilities/repotidy/actions/runs/49328163106/job/151789621647) executed required feature contract, 344 ordinary tests, 75 independent refusal cases; RT-U15, RT-U20 and RT-U12 related direct fixtures recovered in exact logs. Full remaining direct RT cases and final release revision remain open. | PARTIAL |

All six external gates remain unchanged. No merge, signing, publication or real destructive operation. Sources consulted: [GitHub REST pull requests](https://docs.github.com/en/rest/pulls/pulls), [Homebrew Formula Cookbook](https://docs.brew.sh/Formula-Cookbook), [Homebrew bottles](https://docs.brew.sh/Bottles), [Git config isolation](https://git-scm.com/docs/git-config).

## Recovery receipt and library comparisons — implementation and verified limits

- [CI #521 Linux candidate](https://github.com/smresponsibilities/repotidy/actions/runs/49359197933/job/151901264977), source a49d1929: 350 ordinary Rust tests passed, zero failures, one ignored; zero component/wrapping key and invalid snapshot refusal passed; 75 synthetic refusal/offline cases, 5,552 syscall entries and three independently traced positive local read-only routes passed. No exact successor certification. CI #519 retry again cancelled ARM desktop credentials; aggregate certification correctly failed.
- [CI #524 candidate](https://github.com/smresponsibilities/repotidy/actions/runs/49361046244/job/151907918247) succeeded. Git library comparator c96748c and HTTP comparator 2473619 are implemented, not yet runtime-verified. Each generates and retains an isolated dependency lock, not a precommitted transitive lock. Git CLI is the synthetic HEAD/tree oracle; loopback mock server is the GET/JSON oracle. Neither claims full product equivalence, live account evidence or speed superiority.
- Recovery package handle checks 5a23167/02c0bfe bind observed regular-file size and Unix device/inode before and after reading; Windows reparse attributes checked, no ancestor pinning or race-free traversal claim. [CI #528](https://github.com/smresponsibilities/repotidy/actions/runs/49362044649) queued at inspection.
- f1fe49d/a6a4f4e/e258e94/6fb3835 add optional independently retained recovery receipt digest via `backup rehearse-portable ... --expect-binding SHA256 --key-stdin --trusted --json`. Fresh authenticated rehearsal must reproduce the pinned digest; same-snapshot replacement capture plus its own valid keys fails against the earlier digest. Malformed pins refuse before stdin; no signature, trusted timestamp, provider coverage, key custody or authorization claim. New tests pending CI. Criteria 9.1/12.3 remain PARTIAL.
- Totals unchanged: 34 PASS, 18 PARTIAL, 6 BLOCKED. No merge, publication or remote mutation.

## Verified Git library benchmark (synthetic identity scope)

- [CI #524 comparator](https://github.com/smresponsibilities/repotidy/actions/runs/49361046244/job/151910765427), code c96748c: gix 0.73.0 and git2 0.20.2 both matched independent Git CLI in six scenarios (symbolic, detached, packed, broken, bare, unborn). 30 measured repetitions per client per case, 360 total. Fixture tree unchanged; runtime network namespace enforced by harness.
- [Artifact 16797275991](https://github.com/smresponsibilities/repotidy/actions/runs/49361046244/artifacts/16797275991) independently downloaded and inspected: ZIP SHA256 2813fec5261732efede92ceed7cee8d12d97fadd700b04c9a409cae0562fbb41 agrees with GitHub; included lock SHA256 bbb42dfd9c25cf0d15f9d684cd1ca74308b1870060392fe9cef588222e80a1bc recomputed. All 360 sample counts, positive durations and medians independently recomputed. Compiler rustc 1.90.0; Linux x86_64; Git 2.56.1.
- Per-case median microseconds (gix/git2): symbolic 107.10/88.69; detached 104.19/85.83; packed 117.02/103.13; broken 99.25/81.94; bare 136.80/119.10; unborn 98.07/78.33. Not a full product comparison or cold-cache measurement; no general superiority claim. Binary/fixture digests reported by CI, not independently replayed. Transitive lock retained in artifact, not committed.
- [CI #528 candidate](https://github.com/smresponsibilities/repotidy/actions/runs/49362044649/job/151911520586): 351 ordinary Rust tests, zero failures, one ignored, recovery opened-handle regression passed; 75 synthetic refusal/offline cases and three positive routes passed. #532/#533 failed rustfmt before tests; f62102b applies exact corrections, [#537](https://github.com/smresponsibilities/repotidy/actions/runs/49365066964) queued.
- P0 library evidence is now partial (Git identity fixture executed; reqwest/Octocrab still pending). No change to 34 PASS / 18 PARTIAL / 6 BLOCKED or owner/security gates.

## Verified receipt pinning; further backup and retention hardening

- [CI #537 Linux candidate](https://github.com/smresponsibilities/repotidy/actions/runs/49365066964/job/151922388875), source f62102b: 352 ordinary Rust tests, zero failures, one ignored. Explicit CLI pin refusal, independently rewrapped package rejection and same-snapshot substitution tests passed. 75 synthetic refusal/offline cases, 5,552 syscall entries and three positive local read-only routes passed. Native aggregate and HTTP comparator pending.
- f0d4017/9878cca/74399fa: reject all-zero AES-256 keys at bounded-envelope and streaming-artifact opening boundaries; streaming restore rejects invalid key before opening source or staging output; opened stream file checked for ordinary type, size, Unix identity and Windows reparse attributes. This is not complete race-free traversal. Both new tests create correctly authenticated zero-key ciphertext directly through the underlying AEAD primitive. Independently reproduced both formats with Python AESGCM and verified the fixtures authenticate; Rust refusal pending CI.
- a339b60: invalid capture/restore observation relationships now remove the rejected restore evidence from the accepted gate map; manual preview cannot label that gate accepted while classification refuses it. Regression checks prior-to-capture and reused evidence IDs, then positive independent receipt. No mutation path.
- f44c1f9/7348d75: correctly authenticated malformed key package count, length, order, duplicate and unknown identifiers refused by required regression; structurally valid incomplete key package must fail full manifest reconciliation. Runtime pending.
- 34 PASS / 18 PARTIAL / 6 BLOCKED remains the honest compound acceptance count. No merge, signing, publication or remote mutation.

## HTTP library comparator runtime and independent artifact inspection

- [CI #537 HTTP comparator](https://github.com/smresponsibilities/repotidy/actions/runs/49365066964/job/151930533128), source f62102b: reqwest 0.13.5 and Octocrab 0.44.0 both passed eight matched GET/JSON scenarios, 160 measured observations, 352 checked requests and 16 independent oracle calibration requests. This exact revision predates explicit Rustls provider pin 978540e; the prior #528 initialization panic was real, the newer corrected-feature configuration in #537 succeeded.
- [Artifact 16799151250](https://github.com/smresponsibilities/repotidy/actions/runs/49365066964/artifacts/16799151250) downloaded; ZIP SHA256 748aa2db7c1ec7f39c47b7a9fe08effed739e6036f0e68b36f1dd3734acf7b92 and internal Cargo.lock SHA256 4e48d9caec4e5ce304a3dc166b753c70e3e7dd201a9fb13394e4e5b181282f1d independently recomputed. All 16 case/library rows, 160 positive samples, 352 reported requests and per-row medians checked.
- Median microseconds reqwest/Octocrab: good 421.908/296.453; forbidden 416.675/408.227; malformed 282.002/303.003; duplicate 277.199/289.172; rate-limited 289.638/288.972; late duplicate 286.583/287.941; zero ID 286.683/285.802; oversized page 418.077/313.769. Synthetic loopback only, not general speed superiority or real GitHub latency.
- Scoped library evidence checklist PASS; canonical P0 criterion 2.5 remains PARTIAL because compound comparison and independent human workflow remain open. #544 failed only at strict formatting; 49f2ff2 applies exact formatter output. [#555](https://github.com/smresponsibilities/repotidy/actions/runs/49370327843) queued. No promotion of compound acceptance, no merge/publication.

## Mandatory library evidence and PR attention boundary regressions

- fb086a6 reconciles the scoped library PASS in compound criterion 2.5; the compound criterion stays PARTIAL.
- c99c344/a1f4f06 reject ambiguous JSON keys, non-finite constants and boolean median values; 467c471 adds the offline verifier regression suite to mandatory candidate CI; 78c1911 extends complete synthetic Git and HTTP archive contracts with 19 tampering refusal cases. These are evidence-integrity checks, not fresh comparator runs.
- 1c27cba normalizes an explicitly absent actor for failed checks/workflow approval to Unknown rather than None. The required attention regressions now cover zero, expired, future and inclusive-boundary observation timestamps, alongside exact reason/source/time preservation. Rust execution and full certification pending.
- At inspection CI #555, #558 and #559 remained queued; no newer runtime success inferred. Compound totals remain 34 PASS / 18 PARTIAL / 6 BLOCKED. No merge, publication or remote mutation.

## Backup runtime verification and portable preflight successor

- [CI #555 Linux candidate](https://github.com/smresponsibilities/repotidy/actions/runs/49370327843/job/151941079448) checked out synthetic merge 2d68c84 of source 49f2ff288506bb3c3d5b16f832aaf709b46d7cb2. Actual logs show 358 ordinary Rust tests (49+282+13+11+2+1), zero failures, one ignored native credential fixture; 75 synthetic refusal/offline cases, 5,552 syscall entries and three positive local read-only routes passed. Downstream native/security jobs queued at inspection.
- Confirmed execution of authenticated zero-key envelope and stream refusal, portable malformed-key-package and same-snapshot substitution regressions, injected storage-full restore preservation, recovery journal faults, and retention evidence chronology/binding checks. The ignored native key interruption requires its isolated credential fixture; ordinary candidate success is not full native certification.
- 4a60372 adds early portable recovery capture/scratch directory validation and four no-secret-read refusal fixtures. This successor is not covered by #555. Caller-private quiescent directory contract remains; no race-free filesystem traversal claim.
- Concurrent 6c9fca7 structured library evidence validation and 69eeb6e canonical scorecard bookkeeping gate preserved. #563 queued at inspection. No acceptance promotion: 34 PASS / 18 PARTIAL / 6 BLOCKED. No merge or publication.


### Crates.io release history — implementation continuation (10.3)

`894b19e` introduces a public sparse-index acquisition path into the existing scoped release queue, with two matching reads, exact version/checksum binding, immutable same-time retries, yank and stale-state preservation, and explicit unknown architecture and ownership. A caller-selected repository mapping is not authenticated. No archive download, installation, publication authority or external mutation. Mandatory core and CLI regressions authored; native installed guard extended. Exact Rust runtime pending; 10.3 remains PARTIAL and totals remain 34/18/6.


### Same-artifact release comparator (10.5)

Expanded the pinned GoReleaser/manual two-version fixture to feed the four independently measured generated archive SHA-256 values into the actual RepoTidy CLI in the existing isolated network namespace. Local scope, manual synthetic publication/submission assumptions, immutable retries, conflicting checksum refusal, corrected retry and two-version history are separately checked and timed. Packaging times and obligation-task times remain distinct; no full product equivalence or human task savings claimed. Exact CI execution pending; 10.5 remains PARTIAL.

## Expanded competitor comparison candidates

- 676ecaf isolates manual and GoReleaser execution in a network namespace after public hash-pinned acquisition, verifies the execution environment and records binary/archive digests. No runtime result yet.
- d09b1ea/9e6f68f extend the pinned gh-dash synthetic queue from four to eight distinct PR states (draft, running checks, unknown mergeability, approved). Completed versus running check evidence is distinguished. Strict classification retains unknown stack coverage (draft retains unknown intent); counterfactual controlled results require separately supplied coverage. Actual competitor rendering and Rust classifier runtime pending; no human timing or full product equivalence claimed.
- CI #555 candidate and security audit succeeded; downstream native matrix incomplete. No compound promotion, merge, publication or remote mutation.


### Crates.io yank action and installed interface parity (10.3 / 11.2)

A fresh yanked source archive now has a distinct blocked/yanked_version decision and review_yanked_version follow-up, with checksum mismatch still visible when both conditions occur. Stale records remain unknown, with historical yank state retained. Installed CI checks mixed manual, WinGet and crates.io history, exact CLI/MCP row parity, explicit TUI yank reason, scope isolation and unchanged database hashes. New runtime checks pending; no live account authority, actual archive installation or acceptance promotion.


### PR CI queue coalescing

At the observed checkpoint, successive PR revisions were separately queued because full CI used a distinct SHA-based concurrency group for every revision. PR-triggered full CI now shares a PR-number group with cancel-in-progress disabled: retain running evidence, coalesce superseded pending revisions under GitHub's default single-pending behavior. Main pushes and explicit dispatches retain SHA-based groups. No validation gate, artifact rule or exact-revision certification requirement is removed. This does not retroactively cancel runs already queued under older group names; no historical evidence is discarded manually. See https://docs.github.com/en/actions/concepts/workflows-and-actions/concurrency. Runtime effect pending.


### Independent archived comparator report verification — CI #506

Downloaded the actual [release comparator ZIP](https://github.com/smresponsibilities/repotidy/actions/runs/49323417809/artifacts/16774302737) and [dashboard comparator ZIP](https://github.com/smresponsibilities/repotidy/actions/runs/49323417809/artifacts/16772108623) for 0fcbe84e. Independently recomputed SHA-256 of both outer archives (release: ed88704fce32f55db95985b70bfed260315d5c4be3959bc26ea9e569a1e485fb; dashboard: b5396212962ec18fd7db8c5f79d695eca0ad1ec1deb968698a28ba47010fe596), matched API digests and verified ZIP CRCs. Parsed actual JSON: four unique packaging method/version rows, two failure/retry rows with matching successor timings and operation counts, seven unique render scenarios, 21 search request markers in retained output, four exact controlled classifier tuples and four strict unknown results. Manual packaging sum 8.419670374 s; GoReleaser 4.404213854 s; seven-render median 0.15873726 s. Report consistency only: underlying packaged binaries and original input fixture bytes were not included in these ZIPs for independent rehash; no equivalent human task timing, actual publication, or latest-head certification. 5.4, 10.5 and 2.5 remain PARTIAL.


### Native provenance closure — criterion 10.4 (CI #506)

Both macOS jobs succeeded on merge 160edc3e57c474ed695b1b21dcc24a7a18b1e0cf, tree e607bcf5c1149e1d6665e9d626623fbc4b2e9b40 (tree independently matched GitHub commit API). ARM artifact 16780067582 outer SHA-256 35281caefdbb287b01b3815ce8f1f534382a6044a522844b673517f2b9fe6b4b; Intel artifact 16781010020 outer SHA-256 008c47afba9fec5e46c0faf9bbb01a61039d073546187003da39e41ae64faca6. Both CRC checks passed, all 10 SHA256SUMS payload hashes matched, two inner ZIP executable hashes and all four Mach-O CPU headers matched, base/upgrade binaries differ, reported checkout/blob lock hashes agree, and 0.1.0/0.1.1 version logs agree. Independently checked 88 native command records, 44 Homebrew step records, 1,520 installed case records, 16 repeat-workflow phases and 680 test pass counts from actual archives. Four #506 native jobs successful. Move criterion 10.4 to PASS for its original local native output and provenance requirement, not broader distribution or latest-head certification. No local Mac execution or PKG extraction asserted. Updated canonical acceptance 35 PASS / 17 PARTIAL / 6 BLOCKED.

### Local credential license policy regression verification

At source 74678f3, reconstructed the validator and two TOML inputs and checked their Git blob identities before executing `python ci/check-license-policy.py deny.toml ci/credential-spike/deny.toml`: validator 12fd63b2274694c1d3c9c81aa67005186f770013, application 9832f1726f6a0efa5ed73c4e13c396eb8b3b8d0f, credential dffd3fbbd8f3611868e52cac7360dfb20619b018. One unittest with eight refusal subcases passed locally; real config comparison reported 10 application allowances and five credential allowances. This verifies policy parity and subset logic, not actual dependency licenses or the updated cargo-deny runtime. Current canonical scorecard remains 35 PASS / 17 PARTIAL / 6 BLOCKED; #555 has 17 successful jobs and six queued macOS jobs. Latest #583 pending at inspection. No release authorization.


### Independent public registry and dependency evidence replay — CI #555

Downloaded both actual CI #555 ZIPs, independently rehashed and CRC-tested: [public registry artifact 16801883071](https://github.com/smresponsibilities/repotidy/actions/runs/49370327843/artifacts/16801883071) SHA-256 139f3fdec057a6e2cc009a7a04821f2a3229d16e045aa31a12031cc3998cef53; [dependency security artifact 16800623738](https://github.com/smresponsibilities/repotidy/actions/runs/49370327843/artifacts/16800623738) SHA-256 b1544bb2edba0b42c162481bde2ec000d6619e298e9bf1f30924f0eefa631615. Both match API digests. Reports identify tested merge 2d68c8415d36b92ef1dff0dc9434a6c15d3c16bf. Three distinct formula/cask/crate projections compared equal to independently fetched projections recorded by CI; response digest strings present, original response bytes not retained, so no independent HTTP response rehash claimed. Cargo-deny 0.22.2 report has zero advisory/license/source errors, one unmatched CDLA-Permissive-2.0 allowance warning, two license notes. This is archived evidence, not a new vulnerability scan.

Executed the current policy checker locally at 74678f39: all three Git blob hashes matched the fetched repository files (checker 12fd63b2274694c1d3c9c81aa67005186f770013, application policy 9832f1726f6a0efa5ed73c4e13c396eb8b3b8d0f, credential policy dffd3fbbd8f3611868e52cac7360dfb20619b018). One test method including eight mutation refusal subtests passed; actual TOML comparison passed, application 10 allowed licenses, credential 5, identical other policy fields. No latest-head Cargo audit or Rust runtime claimed. No criterion promotion.

### Offline registry replay exact-source local verification

At 8b2e462, independently reconstructed three committed files and verified Git blob identities: comparator fe4a15a7e6ba261de437330968b4f27207075180, verifier 9d72b56d4de89144c53b764d1d89ef9d0e282e37, tests 2311a83f4fd3e16985daa458a8a6fa1e19f5d102. Local Python 3.13 execution of test-public-registry-evidence.py passed both test methods, including all fourteen tamper refusal subcases and the positive three-provider/six-response fixture. The duplicate ZIP member test emits an expected warning. This is synthetic archive replay only; actual successor public HTTP evidence and Rust execution remain pending. The live comparator now gates success on replay before artifact upload (8b2e462). No compound acceptance promotion.


### Independent candidate archive cross-check — CI #555

Downloaded [candidate-validation artifact 16799554343](https://github.com/smresponsibilities/repotidy/actions/runs/49370327843/artifacts/16799554343) and independently recomputed outer SHA-256 `1149fa516bbeee663a8dddd0bd5571df227674e672bab0556ecc1cd2f6d23536`, matching the API; all ZIP CRCs passed. Local Python replay parsed the actual archived tests.log: 359 pass records including one separately selected ignored-test execution; 358 ordinary passes reported by feature coverage, 357 distinct successful test names, all 274 required test references across 39 feature groups present in the log. All 93 mapped/observed test references across 54 original RT cases were corroborated; original statuses remain 18 PASS, 25 PARTIAL, 10 NOT RUN, one BLOCKED, not 54 certified cases. Both installed reports are identical, 192 expected exits each (384 records). All 75 unique refusal commands (5,552 traced entries) report zero network, spawn, mutation attempts, stdin reads and credential-canary opens. Three positive read-only routes (356 entries) report zero network, spawn, mutation attempts and credential-canary opens; registered discovery intentionally reads stdin. Independently rehashed the SBOM bytes to match its archived digest. Feature, RT and base commit fields agree on tested merge 2d68c8415d36b92ef1dff0dc9434a6c15d3c16bf. This is independent archived-report consistency verification, not a fresh Rust run or re-execution of syscalls, independent SBOM dependency inventory, complete live egress certification, or promotion of an acceptance criterion. Canonical scorecard unchanged.
