# Original RT-C / RT-U regression evidence matrix

All 54 cases are reconciled against the source research, not invented new requirements. Exact evidence revision `a3cfd8345c53e30b640cb6f2c454901202ccc51d`; [candidate 48940863633/job/150525232611](https://github.com/smresponsibilities/repotidy/actions/runs/48940863633/job/150525232611), 284 ordinary tests. The original named executables were observed as `test … ok` in that job; four canonical rows now additionally cite direct tests observed in [CI #555](https://github.com/smresponsibilities/repotidy/actions/runs/49370327843/job/151941079448). PASS refers ONLY to the indicated synthetic/offline case, not a compound acceptance gate. NOT RUN may have related tests, but no direct equivalent. Source: [competitor deep dive](COMPETITOR_DEEP_DIVE.md), [usage evidence](COMPETITOR_USAGE_AND_USER_EVIDENCE.md).

| ID | Original case | Actual executable evidence | Case status | Limitation |
|---|---|---|---|---|
| RT-C01 | Other author's PR | `github::tests::deep_observation_preserves_other_author_pull_even_with_partial_coverage`; `github::tests::wider_network_detects_other_author_pull_into_sibling_fork` | PASS | Mock positive protection; real provider coverage not proved. |
| RT-C02 | Renamed head repository | `github::tests::renamed_identity_and_cancellation_have_bounded_http_traces`; `snapshots::tests::historical_inventory_and_rename_json_golden` | PARTIAL | Inventory rename covered, renamed PR head integrated fixture remains. |
| RT-C03 | Missing head | `github::tests::authored_external_pr_survives_deleted_head_repository`; `attention::tests::incomplete_stack_conflict_and_deleted_head` | PASS | Mock deleted head retained. |
| RT-C04 | Late page / partial response | `github::tests::deep_pagination_follows_verified_numeric_alias_and_keeps_page_one_on_failure`; `github::tests::static_graphql_owner_and_org_scopes_preserve_identity_and_partial_errors` | PASS | Partial scope stays explicit. |
| RT-C05 | Null/repeated cursor | `missing_and_repeated_cursors_fail_closed`; `github::tests::duplicate_next_link_and_repeated_page_preserve_evidence` | PASS | Inventory and HTTP fixtures; nested provider cursor matrix incomplete. |
| RT-C06 | >10 associated PRs | `github::tests::detail_budget_and_duplicate_search_hits_do_not_claim_completeness`; `github::tests::deep_pagination_retains_later_refs_and_detects_duplicate_rows` | PARTIAL | Not equivalent to actual >10 associated PRs on one branch. |
| RT-C07 | Unique post-merge work | `squash_ancestry_tree_and_later_commit`; `backup::tests::changed_unique_tag_and_failed_restore_are_blocked` | PARTIAL | Real Git plus retention safety; full orchestration open. |
| RT-C08 | Same-day capture collision | `backup_stream::tests::large_artifact_roundtrip_no_clobber_and_recovery_failure`; `backup_transaction::tests::acquisition_claim_serializes_contenders_and_never_authorizes_retry` | PASS | No-clobber and concurrent claim; same-day naming not authority. |
| RT-C09 | LFS and release assets | `lfs_capture::tests::exact_lfs_object_set_refuses_missing_extra_and_size_mismatch`; `semantic_backup::tests::release_set_refuses_missing_tampered_and_unlisted_assets`; `encrypted_bound_lfs_rehearses_without_source_and_refuses_missing_objects` | PARTIAL | Selected bytes; full provider coverage not proved. |
| RT-C10 | Original forge identity loss | `semantic_backup::tests::forge_snapshot_refuses_missing_omissions_and_duplicate_identity`; `github::tests::acquired_forge_metadata_is_encrypted_and_rehearsed_without_plaintext_output` | PARTIAL | Explicit omissions, not original identity restoration. |
| RT-C11 | Scan cap | `github::tests::targeted_deep_scan_measures_actual_http_requests_at_three_scales`; `github::tests::shared_request_budget_counts_auth_and_actual_network_attempts` | PASS | Synthetic HTTP bounds. |
| RT-C12 | Old vs current head | `attention::tests::stale_and_old_head_never_assign_wrong_actor`; `github::tests::evidence_rejects_changed_head_and_truncated_checks` | PASS | Exact-head mock evidence. |
| RT-C13 | Command-level auth scope | `github::tests::credential_slot_binding_refuses_wrong_account_and_sets_explicit_selection`; `github::tests::policy_get_only_preserves_app_binding_and_permission_failure` | PARTIAL | Effective capability on real account not tested. |
| RT-C14 | Dormant but recurring obligation | `retention::tests::every_hard_protection_and_pull_or_obligation_change_invalidates_plan`; `ledger::tests::integrated_two_product_repeat_release_and_attention_fixture` | PARTIAL | Synthetic obligation; popularity metric not used as authority. |
| RT-C15 | Stale cache/database | `github::tests::persisted_conditional_cache_reopens_and_tampering_cannot_supply_rows`; `snapshots::tests::history_survives_reopen_without_scope_leakage` | PASS | No live authority from saved data. |
| RT-C16 | Dry-run HTTP trace | `github::tests::exact_get_trace_and_101_rows`; `retention::tests::manual_preview_never_issues_plan_even_for_all_passes`; `mcp::tests::fixed_tools_reject_mutation_and_scope_override` | PARTIAL | Read-only fixture; no actual destructive remote dry run. |
| RT-C17 | Revoked permission | `github::tests::policy_get_only_preserves_app_binding_and_permission_failure`; `mutation_rehearsal::tests::rehearsal_journal_rejects_replay_drift_and_uncertain_retry` | PARTIAL | No live mutation race tested. |
| RT-C18 | Native packaging | `version_and_help` | PARTIAL | Linux candidate and earlier native jobs; exact four-platform matrix pending. |
| RT-C19 | Privacy egress and redaction | `github::tests::transport_refuses_cross_origin_before_sending_credentials`; `invalid_command_does_not_echo_input`; `mcp::tests::knowledge_tool_pins_index_without_disclosing_recipe_bodies` | PARTIAL | Targeted mock traces and redaction; no independent security review. |
| RT-C20 | Legacy credential remnants | `github::tests::credential_source_failure_never_falls_back_or_connects`; `credentials::tests::bounded_input_and_newline_handling` | PARTIAL | No legacy migration mechanism; legacy-secret discovery/erasure not claimed. |
| RT-C21 | Host-scoped IDs | `identity_is_host_qualified_and_not_path_based`; `scope_switch_and_wrong_host_do_not_mix_observations` | PASS | Only GitHub live adapter; host separation modeled. |
| RT-U01 | Preview by default | `retention::tests::manual_preview_never_issues_plan_even_for_all_passes` | PASS | No owner pilot. |
| RT-U02 | Open PR protection | `github::tests::deep_observation_preserves_other_author_pull_even_with_partial_coverage` | PASS | Mock provider. |
| RT-U03 | Unsubmitted work | `squash_ancestry_tree_and_later_commit`; `backup::tests::changed_unique_tag_and_failed_restore_are_blocked` | PARTIAL | Local all-branch unpushed integration incomplete. |
| RT-U04 | Private repository permission coverage | `github::tests::policy_get_only_preserves_app_binding_and_permission_failure`; `scope_switch_and_wrong_host_do_not_mix_observations` | PARTIAL | No live private account. |
| RT-U05 | Token query vs header | `github::tests::git_header_is_scoped_and_identity_requires_exact_provider_id`; `github::tests::transport_refuses_cross_origin_before_sending_credentials` | PASS | Mock transport. |
| RT-U06 | Notification done state | `github::tests::notification_done_filter_never_equates_read_absent_or_local_dismissal`; `github::tests::notification_pagination_preserves_valid_pages_and_refuses_cursor_rebinding` | PARTIAL | Read-only bounded notification projection; persisted local dismissal and live-provider coverage not proved. |
| RT-U07 | Commit count review context | `github::tests::authored_pull_commit_count_is_observed_context_not_review_effort` | PARTIAL | Observed commit count; reviewer-effort inference and interactive review workflow not established. |
| RT-U08 | Persistent description expansion | `github::tests::saved_description_expansion_is_opt_in_scoped_and_head_bound` | PARTIAL | Saved opt-in JSON preference and head-bound reads; interactive expansion not demonstrated. |
| RT-U09 | Author autocomplete cap | `github::tests::author_suggestions_paginate_and_preserve_partial_results` | PARTIAL | Bounded user suggestions; interactive autocomplete and live completeness not established. |
| RT-U10 | Configurable primary views | `pull_evidence::thread_binding_tests::saved_attention_view_never_discards_unknown_or_changes_coverage`; `tui::tests::terminal_buffer_navigation_search_and_unknowns` | PARTIAL | No user preference study. |
| RT-U11 | Terminal suspend/resume | `tui::tests::focus_changes_never_refresh_or_promote_historical_evidence`; `tui::tests::resize_preserves_historical_selection_filter_and_focus` | PARTIAL | Actual OS suspend/resume not certified. |
| RT-U12 | Hostile branch shell input | `unsafe_path_is_rejected_as_data`; `winget::tests::path_mapping_and_injection_refusal` | PARTIAL | No custom shell bindings; exact hostile branch/title fixture remains. |
| RT-U13 | Unsupported architectures | `version_and_help` | PARTIAL | Explicit native matrix, i686 unsupported. |
| RT-U14 | Stacked PR dependency | `pulls::stack_tests::observed_stack_reports_exact_edges_drift_ambiguity_and_cycles` | PASS | Synthetic edges. |
| RT-U15 | Single-branch clone missing default | `real_partial_clone_and_promisor_config_refuse_complete_capture`; `unique_branch_and_tag_survive_capture_but_single_branch_is_local_only` | PARTIAL | Actual single-branch clone, omitted remote default/tag, local-only capture verified in #555; remote completeness not proved. |
| RT-U16 | Hidden prune failure | `backup_transaction::tests::recovery_faults_preserve_prior_snapshot_and_never_mark_failed_verified` | NOT RUN | No pruning operation exists. |
| RT-U17 | Git failure nonzero | `tests::exit_codes_are_stable`; `portable_import_and_backup_cli_reject_missing_or_malformed_input` | PARTIAL | Actual child Git failure CLI exit matrix incomplete. |
| RT-U18 | Squash merge detection | `squash_ancestry_tree_and_later_commit`; `patch_id_whitespace_is_not_tree_equivalence` | PASS | Real Git fixtures. |
| RT-U19 | Separate push and fetch remotes | `github::tests::git_header_is_scoped_and_identity_requires_exact_provider_id`; `unique_branch_and_tag_survive_capture_but_single_branch_is_local_only` | PARTIAL | Distinct fetch/push URLs preserved in actual Git fixture #555; remote identity and permissions not independently established. |
| RT-U20 | Signed log parsing | `git_evidence::tests::opaque_paths_and_rename_source_are_preserved`; `signed_commit_bundle_preserves_signature_and_exact_ref` | PARTIAL | Actual SSH-signed commit and exact-ref preservation verified in #555; signed-log UI parsing and cross-platform signing not certified. |
| RT-U21 | Outside-repo diagnostics | `discovery::tests::opt_in_marker_discovery_never_reads_git_file`; `discovery::tests::protected_and_budget_are_partial` | PARTIAL | Explicit marker discovery; exact CLI outside repo journey open. |
| RT-U22 | Omitted archived field | `github::tests::omitted_or_invalid_archived_field_fails_closed` | PARTIAL | GitHub malformed/omitted field regression; GitLab adapter absent. |
| RT-U23 | Auth succeeds but endpoint fails | `github::tests::status_mapping_preserves_first_page`; `github::tests::policy_get_only_preserves_app_binding_and_permission_failure` | PARTIAL | Mock effective endpoint failures. |
| RT-U24 | Author presentation filters | `pull_evidence::thread_binding_tests::saved_attention_view_never_discards_unknown_or_changes_coverage`; `github::tests::wider_network_detects_other_author_pull_into_sibling_fork` | PASS | Display filter not retention authority. |
| RT-U25 | Native desktop demand | None | BLOCKED | No consented pilot; GUI not promised. |
| RT-U26 | Contributor follow-up demand | `attention::tests::review_threads_and_waiting`; `ledger::tests::integrated_two_product_repeat_release_and_attention_fixture` | PARTIAL | Synthetic feature evidence, not independent demand. |
| RT-U27 | Preserve selection and focus | `tui::tests::resize_preserves_historical_selection_filter_and_focus`; `tui::tests::refresh_rejects_old_wrong_scope_and_partial_observations` | PARTIAL | Buffer tests; native matrix pending. |
| RT-U28 | Contrast/theme | `tui::tests::terminal_buffer_navigation_search_and_unknowns`; `tui::tests::contrast_palettes_preserve_content_selection_and_unknowns` | PARTIAL | Actual terminal-buffer contrast and selection checks passed in #555; physical rendering, persisted preferences and human usability remain unverified. |
| RT-U29 | Rename leaves old package identity | `github::tests::package_target_preserves_overlapping_rename_and_pinned_base`; `github::tests::winget_overlap_preserves_verified_rename_and_incomplete_search` | PARTIAL | Mock pinned identities; no real submission. |
| RT-U30 | Major release approval | `obligations::tests::manual_report_and_repeat_release_never_authorize` | PASS | No publishing path. |
| RT-U31 | Exact tag artifact provenance | `winget::tests::verified_preview_binding_rejects_release_and_asset_drift` | PARTIAL | Historical provenance exists, exact final signed release blocked. |
| RT-U32 | SQLite migration compatibility | `ledger::tests::migration_preserves_committed_wal_and_old_schema_backup`; `ledger::tests::migration_interrupt_after_ddl_rolls_back_exact_legacy_schema`; `ledger::tests::future_and_foreign_schema_are_refused` | PASS | Actual SQLite migration fixtures. |
| RT-U33 | Retention property checks | `retention::tests::each_gate_independently_blocks_for_unknown_fail_missing_or_stale`; `retention::tests::digest_is_order_independent_and_changes_with_bound_observations` | PASS | 27 independent gates; no destructive authority. |

Case-level totals: PASS 18; PARTIAL 34; NOT RUN 1; BLOCKED 1. The 58 compound criteria remain separately tracked. No live mutation, pilot or full release certification implied.

### Historical fixture candidates (superseded by verified checkpoints below)

RT-C07 / RT-U03 / RT-U15 / RT-U19: actual local Git bundle/ref experiment passed with distinct fetch/push URLs and omitted remote default ref/tag. Production Rust fixture `unique_branch_and_tag_survive_capture_but_single_branch_is_local_only` is authored and mandatory, not executed yet. It tests local capture, not remote identity resolution. The new unavailable protection path test is a proxy for an unavailable registered machine; no networked machine enumeration implemented. RT-U20 remains NOT RUN (local signing tool missing).

RT-U20: actual SSH-signed Git commit preservation regression authored for native Linux candidate, with mandatory exact invocation; execution pending. No claim of cross-platform signed-log parsing or production signing.

## Current case evidence overlay

[289-test candidate at 43b03755](https://github.com/smresponsibilities/repotidy/actions/runs/48942493017/job/150530536935) passed the new production capture fixture `unique_branch_and_tag_survive_capture_but_single_branch_is_local_only` and unavailable local protection root regression. RT-C07 and RT-U03 gain direct actual unique-ref preservation evidence but remain partial pending full retention orchestration. RT-U15 and RT-U19 move NOT RUN -> PARTIAL: real single-branch clone with missing remote default/tag and separate fetch/push URLs preserved and no complete-backup claim, but exact remote identity/registered-machine acquisition remains incomplete. Current case totals: 18 PASS, 27 PARTIAL, 8 NOT RUN, 1 BLOCKED. RT-U20 remains NOT RUN until the native signed-commit fixture executes. Compound scorecard remains independent.

## Signed case and certification overlay

RT-U20 NOT RUN -> PARTIAL: actual SSH-signed Git commit capture, ref and commit bytes preservation and independent signature verification passed on native Linux in [candidate](https://github.com/smresponsibilities/repotidy/actions/runs/48942941070/job/150531991090), also exact invocation. No claim of signed-log integration across all platforms. Updated case totals: 18 PASS, 28 PARTIAL, 7 NOT RUN, 1 BLOCKED. All four native jobs in [run 48942941070](https://github.com/smresponsibilities/repotidy/actions/runs/48942941070) passed; original RT-U13 package architecture case remains partial for unsupported systems, and RT-U25 external pilot remains blocked.


## RT-U28 contrast candidate

Session-local `h` cycles terminal default, explicit white-on-black, explicit black-on-white and back to terminal default; search editing still treats h as text. Selection remains marked by text and bold, not color alone. Independent Python 3.13 sRGB luminance calculation returned 21.00:1 for each explicit RGB pair (W3C minimum text contrast 4.5:1 used as a design benchmark, not a WCAG certification): https://www.w3.org/WAI/WCAG22/Understanding/contrast-minimum . Ratatui 0.30.2 buffer styling API: https://docs.rs/ratatui/0.30.2/ratatui/buffer/struct.Buffer.html . New mandatory actual-buffer test covers seven views, two explicit palettes, normal and undersized viewports, unchanged content and bold selection, default reset and search behavior. Rust execution pending; RT-U28 remains NOT RUN until direct executable evidence, then native rendering/theme behavior remains limited by terminal implementation. No persisted settings or human usability claim.


## RT-U28 verified contrast buffer checkpoint

[#333](https://github.com/smresponsibilities/repotidy/actions/runs/48965660368/job/150604745639) passed 294 ordinary Rust tests, including `tui::tests::contrast_palettes_preserve_content_selection_and_unknowns`; all four native jobs and aggregate certification passed (21/21). RT-U28 moves NOT RUN -> PARTIAL: explicit black/white contrast and real Ratatui buffer checks now executed; physical terminal pixels, persistent theme preference and human usability not measured. Current case totals 18 PASS, 29 PARTIAL, 6 NOT RUN, 1 BLOCKED. New compact-width warning and native theme-cycle journeys authored but not executed. Theme is identified by text in addition to colors, consistent with https://www.w3.org/TR/WCAG22/#use-of-color ; resize-driven full redraw based on https://docs.rs/ratatui/0.30.2/ratatui/struct.Terminal.html .


[#335](https://github.com/smresponsibilities/repotidy/actions/runs/48970756008) executed the 560 compact warning assertions and native theme-cycle journeys on all four targets successfully. [#336 ARM native](https://github.com/smresponsibilities/repotidy/actions/runs/48971132708/job/150623261457) subsequently failed to redraw after rapid resize while cycling theme lite. Corrected potential pre-draw size race by tracking CompletedFrame.area; mandatory deterministic TestBackend reproduction authored, pending execution. RT-U28 remains PARTIAL; no human/physical screen or persistent preference certification.

## Exact #513 case reconciliation

[CI #513 candidate](https://github.com/smresponsibilities/repotidy/actions/runs/49328163106/job/151789621647) at 5b65b18 individually logged:

- RT-U12: hostile provider title/ref inert in attention projection passed; arbitrary external shell bindings not certified.
- RT-U15: `unique_branch_and_tag_survive_capture_but_single_branch_is_local_only` passed; local-only coverage does not prove remote default or all refs.
- RT-U20: `signed_commit_bundle_preserves_signature_and_exact_ref` passed in ordinary and targeted real Git runs; signed-log UI parsing itself remains unimplemented.
- RT-C07/RT-U03: exact unique refs and recovery faults passed, not complete unpushed-work orchestration.
- RT-C13/C16/C19: 75 independent synthetic refusals and 5,552 syscall entries passed. Positive real provider coverage and independent security remain open.
- RT-U29: package target overlap/rename, WinGet pinned file history and Homebrew recipe overlap passed. No real submission.

No compound acceptance promotion. New tests and current exact-head certification pending.


## Canonical matrix reconciliation — CI #555

Confirmed actual `test … ok` log entries in [candidate #555](https://github.com/smresponsibilities/repotidy/actions/runs/49370327843/job/151941079448) for the single-branch/distinct-remotes fixture, SSH-signed commit preservation (ordinary and targeted invocation), and contrast palette buffer test. RT-U15, RT-U19, RT-U20 and RT-U28 canonical rows now agree with the previously recorded PARTIAL overlays. The machine-readable matrix has 18 PASS, 29 PARTIAL, 6 NOT RUN and 1 BLOCKED; the separate 58-criterion acceptance remains 35 PASS / 17 PARTIAL / 6 BLOCKED. No new runtime or broader coverage claim.

## Pending successor regressions — RT-U21 through RT-U33

The original 54-row status matrix remains unchanged until exact executable evidence is inspected. The following newly authored checks are required or exercised by the existing installed CLI journey; they are not yet certified on the successor.

| Case | New executable or installed scenario | Scope still open |
|---|---|---|
| RT-U21 | Installed CLI: discover_outside_repo, discover_missing_root, discover_relative_root | Confirm exact installed-binary execution on the native matrix. |
| RT-U22 | `github::tests::omitted_or_invalid_archived_field_fails_closed` | GitHub only; no GitLab adapter. |
| RT-U23 | `github::tests::authenticated_first_page_failure_is_not_empty_success` | Synthetic HTTP, not live provider permission coverage. |
| RT-U27 | `tui::tests::refresh_preserves_selected_inventory_identity_after_insertion_and_rename` | Native terminal certification and identity-preserving behavior outside Inventory. |
| RT-U28 | `tui::tests::explicit_theme_rejects_unknown_without_changing_state`; installed theme-file restart/refusal scenarios | User-managed read-only file; interactive theme changes are not automatically saved; physical contrast and human usability unverified. |
| RT-U31 | `winget::tests::preview_binding_rejects_missing_identity_size_digest_and_verification_flags` | Signed tag/commit provenance and release approval remain outstanding. |
| RT-U33 | `retention::tests::all_gates_reject_malformed_or_rebound_evidence` | 243 authored adversarial scenarios; no destructive authority. |

All six new Rust test identifiers are mandatory in `ci/feature-contract.json`. The six original NOT RUN cases are RT-U06, RT-U07, RT-U08, RT-U09, RT-U16 and RT-U22. RT-U22 now has a direct GitHub-specific candidate; RT-U16 has no pruning operation and must not be closed via an unrelated test. RT-U25 remains blocked on a consented human pilot. No automatic promotion, release or merge.

### Successor implementation candidates (RT-U06–U09 and U16/U17)

- RT-U06: read-only notification inbox/done projections; bounded pagination, no persisted local dismissal or absence proof.
- RT-U07: provider-observed commit count; unknown when unavailable; no review-effort claim.
- RT-U08: opt-in saved JSON presentation preference; fresh head-bound description reads, bounded text, observation time, no historical projection of body text. No interactive expansion claim.
- RT-U09: bounded paginated user suggestions, identity/type validation, count drift and incomplete-search diagnostics; no interactive autocomplete claim.
- RT-U16/U17: real Git clone/revision failure regression and CLI rehearsal diagnostics; no pruning operation added.

These successor regressions are required by the feature contract but are not certified until exact-head CI executes them. Historical results cannot certify successor source changes.

RT-U20 successor: the real SSH-signed commit preservation fixture is now mandatory on all supported native targets, with explicit signing executable selection and an empty-trust-file negative control. Earlier Linux success does not certify the new cross-platform fixture; native execution remains pending.

Windows terminal successor: a separate real-console fixture records GetConsoleMode input/output before, during and after ordinary quit and Ctrl+C. Its baseline is cooked input with VT output already enabled; it does not certify legacy non-VT mode or arbitrary custom console modes. Execution pending.

Credential successor: session-token writes require exact readback from a freshly bound native entry while holding the existing profile writer lock. Missing, invalid, changed or unreadable values fail closed without automatic deletion, overwrite, or secret diagnostics. The synthetic readback regression is mandatory; native execution remains pending.

## CI #623 successor reconciliation (2026-12-15)

[Full CI #623](https://github.com/smresponsibilities/repotidy/actions/runs/49513718783) passed all 24 jobs for PR head `581c76832a7e04a73a41673e8a444c6b2b70e028` (pull-request merge candidate). Direct successful test-log entries were inspected in candidate and all four native jobs: [Linux](https://github.com/smresponsibilities/repotidy/actions/runs/49513718783/job/152437821600), [Windows](https://github.com/smresponsibilities/repotidy/actions/runs/49513718783/job/152437821553), [Intel macOS](https://github.com/smresponsibilities/repotidy/actions/runs/49513718783/job/152437821546), [ARM macOS](https://github.com/smresponsibilities/repotidy/actions/runs/49513718783/job/152437822081). All 14 distinct successor test identifiers inspected were present on each native platform, including signed commit preservation, exact secret readback, both notification tests, commit count, saved description, author suggestions, invalid archived field, authenticated first-page failure, real Git child failures, selection identity, explicit theme, malformed retention evidence and release preview binding. Five previously NOT RUN cases (U06–U09 and U22) move to PARTIAL as recorded above; U16 remains NOT RUN because no prune operation exists, U25 remains BLOCKED. U20 now has cross-platform signed capture evidence but not signed-log UI parsing. No broader compound closure or release approval is inferred. Installed scenario-level artifact reconciliation is separate from job success. Historical overlays above remain historical.


## Locked V1 Wave 2/3 reconciliation

[CI #628 candidate](https://github.com/smresponsibilities/repotidy/actions/runs/49620878974/job/152815502192) executed 388 ordinary tests, including changed earlier component refusal, registered protected paths and secret-name warnings, authenticated Git boundary, and TUI/MCP release scope/authority refusal. 75 synthetic refusal/offline cases and positive controls passed. RT-C19 has additional metadata-only redaction evidence, not secret-absence proof. RT-C20 is legacy migration N/A for locked V1 (original historical case retained). RT-U16 pruning is excluded, not passed; no prune route. RT-U25 human external pilot remains deferred, owner dogfood separate. Existing signed/partial clone case limitations remain intact. Wave 3 integrates provider acquisition and persistence in one mandatory fixture and executes the owner offline smoke in candidate CI; execution not yet verified. No status change merely from authored tests.


## Final exact #630 V1 case disposition

[CI #630](https://github.com/smresponsibilities/repotidy/actions/runs/49629006647) passed 24/24 jobs at `ef8a4a36f743bebaa380fb3079cadd0d32d625a7` (four native targets, credentials, browser, security, six comparator jobs and aggregate certification). [Candidate logs](https://github.com/smresponsibilities/repotidy/actions/runs/49629006647/job/152936566989) confirm the feature contract, seven offline smoke commands and 75 refusal/offline cases with 5,552 syscall entries. D1/D2/D3 were explicitly NOT RUN. This documentation successor requires its own exact-head certification.

All 54 canonical cases and all 53 rows with executable references checked against successful log entries. U16's related recovery test is not pruning evidence. Original grades retained: 18 PASS, 34 PARTIAL, 1 NOT RUN, 1 BLOCKED. All 36 non-PASS cases explicitly accounted for:

| RT case IDs (prefix RT-) | Residual V1 disposition |
|---|---|
| C02, C06 | Bounded identity/pagination; renamed PR-head and >10 associated PRs direct fixtures remain unproven. |
| C07, U03, U15, U19 | Selected refs, single-branch and distinct-remotes fixtures; global unpushed-work orchestration and complete remote coverage not certified. |
| C09, C10 | Selected encrypted artifacts and rehearsal; full provider history, identity restoration and LFS coverage not promised. |
| C13, U04, U23 | Synthetic account binding and endpoint failure evidence; live account testing owner-only. |
| C14 | Synthetic recurring obligations; real D1/D2 separate. |
| C16, C17, U16 | Read-only boundary verified; destructive dry run, permission race and pruning excluded; U16 stays NOT RUN. |
| C18, U13 | Four supported native targets pass; unsupported architectures excluded; public channel installation separate. |
| C19, C20 | Targeted redaction and name-only warnings; no OS-wide security assertion; legacy migration N/A. |
| U06, U07, U08, U09 | Bounded read-only projections; complete interactive expansion/autocomplete, reviewer-effort inference and persistent dismissal not advertised. |
| U10, U11, U27, U28 | Buffer selection, scope, resize, theme and terminal lifecycle; suspend/resume, all-view persistence, physical contrast and human preferences unproven. |
| U12 | Hostile provider title/ref inert; arbitrary custom shell bindings unsupported. |
| U17, U21 | Git child errors and scoped discovery tested; full error matrix and individual installed discovery artifacts not independently inspected. |
| U20 | Signed Git capture and exact-ref evidence; signed-log UI not promised; paid signing deferred. |
| U22 | GitHub invalid archived field fails closed; GitLab unsupported. |
| U25, U26 | External pilot and independent demand deferred; D1/D2/D3 separate. |
| U29 | Mock package rename and overlap; external submission requires distribution approval. |
| U31 | Binding regression passes; final tagged binaries/checksums/provenance remain pending. |

Criterion 13.3 accepted within locked V1 mapping and truthful documentation scope; no historical grade promoted. Owner testing and distribution separate.
