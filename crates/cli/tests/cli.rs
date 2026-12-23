use std::process::Command;

fn invoke(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_repotidy"))
        .args(args)
        .output()
        .expect("launch CLI")
}

#[test]
fn version_and_help() {
    let version = invoke(&["--version"]);
    assert!(version.status.success());
    assert_eq!(
        String::from_utf8(version.stdout).unwrap().trim(),
        concat!("repotidy ", env!("CARGO_PKG_VERSION"))
    );
    let help = invoke(&["--help"]);
    assert!(help.status.success());
    assert!(String::from_utf8(help.stdout).unwrap().contains("doctor"));
}

#[test]
fn partial_demo_never_authorizes() {
    let output = invoke(&["demo", "--json"]);
    assert_eq!(output.status.code(), Some(2));
    let json = String::from_utf8(output.stdout).unwrap();
    assert!(json.contains(r#""review_eligible":false"#));
    assert!(json.contains(r#""remote_mutation":false"#));
}

#[test]
fn invalid_command_does_not_echo_input() {
    let output = invoke(&["delete", "SYNTHETIC_SECRET"]);
    assert_eq!(output.status.code(), Some(4));
    assert!(output.stdout.is_empty());
    assert!(!String::from_utf8(output.stderr)
        .unwrap()
        .contains("SYNTHETIC_SECRET"));
}

#[test]
fn doctor_is_explicitly_partial() {
    let output = invoke(&["doctor", "--json"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(String::from_utf8(output.stdout)
        .unwrap()
        .contains(r#""completeness":"partial"#));
}

#[test]
fn live_scan_is_blocked_in_ci_without_reading_credentials() {
    let output = Command::new(env!("CARGO_BIN_EXE_repotidy"))
        .args(["scan", "--token-stdin", "--json"])
        .env("GITHUB_ACTIONS", "true")
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(3));
    let json = String::from_utf8(output.stdout).unwrap();
    assert!(json.contains(r#""scope":null"#));
    assert!(json.contains(r#""remote_mutation":false"#));
}

#[test]
fn history_missing_database_is_not_created() {
    let path = std::env::temp_dir().join(format!(
        "repotidy-missing-history-{}.db",
        std::process::id()
    ));
    assert!(!path.exists());
    let result = Command::new(env!("CARGO_BIN_EXE_repotidy"))
        .args(["history", "--db"])
        .arg(&path)
        .args(["--actor", "1", "--selection", "1", "--json"])
        .output()
        .unwrap();
    assert_eq!(result.status.code(), Some(5));
    assert!(!path.exists());
}

#[test]
fn ci_scan_refuses_before_creating_snapshot_database() {
    let path = std::env::temp_dir().join(format!(
        "repotidy-blocked-snapshot-{}.db",
        std::process::id()
    ));
    assert!(!path.exists());
    let result = Command::new(env!("CARGO_BIN_EXE_repotidy"))
        .args(["scan", "--token-stdin", "--json", "--snapshot-db"])
        .arg(&path)
        .env("GITHUB_ACTIONS", "true")
        .output()
        .unwrap();
    assert_eq!(result.status.code(), Some(3));
    assert!(!path.exists());
}

#[test]
fn new_live_commands_are_blocked_in_ci() {
    for args in [
        vec!["pulls", "--token-stdin", "--json"],
        vec![
            "winget-manifest",
            "Microsoft.WindowsTerminal",
            "1.2.3",
            "--token-stdin",
            "--json",
        ],
    ] {
        let result = Command::new(env!("CARGO_BIN_EXE_repotidy"))
            .args(args)
            .env("GITHUB_ACTIONS", "true")
            .output()
            .unwrap();
        assert_eq!(result.status.code(), Some(3));
        let json = String::from_utf8(result.stdout).unwrap();
        assert!(json.contains(r#""remote_mutation":false"#));
    }
}

#[test]
fn invalid_manifest_input_is_rejected_without_echo() {
    let output = invoke(&[
        "winget-manifest",
        "../SYNTHETIC_SECRET",
        "1",
        "--token-stdin",
        "--json",
    ]);
    assert_eq!(output.status.code(), Some(4));
    assert!(!String::from_utf8(output.stderr)
        .unwrap()
        .contains("SYNTHETIC_SECRET"));
}

#[test]
fn deep_and_network_cli_validate_before_reading_credentials() {
    let exe = env!("CARGO_BIN_EXE_repotidy");
    for args in [
        vec!["inspect", "../bad", "1", "--token-stdin", "--json"],
        vec!["inspect", "owner/repo", "0", "--token-stdin", "--json"],
        vec![
            "network",
            "owner/repo",
            "1",
            "21",
            "--token-stdin",
            "--json",
        ],
    ] {
        let output = Command::new(exe)
            .args(args)
            .env("GITHUB_ACTIONS", "true")
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(4));
        assert!(output.stdout.is_empty());
    }
    for args in [
        vec!["inspect", "owner/repo", "7", "--token-stdin", "--json"],
        vec!["network", "owner/repo", "7", "5", "--token-stdin", "--json"],
    ] {
        let output = Command::new(exe)
            .args(args)
            .env("GITHUB_ACTIONS", "true")
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(3));
        assert!(String::from_utf8(output.stdout)
            .unwrap()
            .contains(r#""remote_mutation":false"#));
    }
}

#[test]
fn report_creates_new_file_without_overwriting() {
    let root = std::env::temp_dir().join(format!("repotidy-report-{}", std::process::id()));
    std::fs::create_dir(&root).unwrap();
    let path = root.join("report.html");
    let exe = env!("CARGO_BIN_EXE_repotidy");
    let run = || {
        Command::new(exe)
            .args(["report", "--demo", "--output"])
            .arg(&path)
            .output()
            .unwrap()
    };
    assert_eq!(run().status.code(), Some(2));
    let original = std::fs::read(&path).unwrap();
    assert!(String::from_utf8_lossy(&original).contains("Synthetic demonstration"));
    assert_eq!(run().status.code(), Some(5));
    assert_eq!(std::fs::read(&path).unwrap(), original);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn native_credential_cli_is_explicit_and_blocks_real_slots_in_ci() {
    let exe = env!("CARGO_BIN_EXE_repotidy");
    for args in [
        vec![
            "credential-save",
            "--actor",
            "1",
            "--selection",
            "1",
            "--token-stdin",
        ],
        vec!["credential-remove", "--actor", "1", "--selection", "1"],
        vec!["scan", "--credential", "1", "1", "--json"],
    ] {
        let output = Command::new(exe)
            .args(args)
            .env("GITHUB_ACTIONS", "true")
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(3));
    }
    assert_eq!(
        Command::new(exe)
            .args(["scan", "--credential", "0", "1", "--json"])
            .env("GITHUB_ACTIONS", "true")
            .output()
            .unwrap()
            .status
            .code(),
        Some(4)
    );
}

#[test]
fn pull_checks_cli_validates_before_authentication() {
    let exe = env!("CARGO_BIN_EXE_repotidy");
    for (path, id, number) in [
        ("../bad", "42", "1"),
        ("fixture/repo", "0", "1"),
        ("fixture/repo", "42", "0"),
        ("fixture/repo", "42", "invalid"),
    ] {
        let output = Command::new(exe)
            .args(["pull-checks", path, id, number, "--token-stdin", "--json"])
            .env("GITHUB_ACTIONS", "true")
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(4));
        assert!(output.stdout.is_empty());
    }
    let output = Command::new(exe)
        .args([
            "pull-checks",
            "fixture/repo",
            "42",
            "1",
            "--token-stdin",
            "--json",
        ])
        .env("GITHUB_ACTIONS", "true")
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(3));
    assert!(String::from_utf8(output.stdout)
        .unwrap()
        .contains(r#""remote_mutation":false"#));
}

#[test]
fn local_commands_validate_and_never_create_missing_ledger() {
    let root = std::env::temp_dir().join(format!("repotidy-local-{}", std::process::id()));
    std::fs::create_dir(&root).unwrap();
    let db = root.join("missing.db");
    let output = Command::new(env!("CARGO_BIN_EXE_repotidy"))
        .args(["knowledge", "list", "--db"])
        .arg(&db)
        .arg("--json")
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(5));
    assert!(!db.exists());
    let output = invoke(&["discover", "relative", "3", "50", "--json"]);
    assert_eq!(output.status.code(), Some(4));
    std::fs::create_dir(root.join(".git")).unwrap();
    let root = std::fs::canonicalize(root).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_repotidy"))
        .arg("discover")
        .arg(&root)
        .args(["3", "50", "--json"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(2));
    let report = String::from_utf8(output.stdout).unwrap();
    assert!(report.contains("working_tree_marker"));
    assert!(report.contains(r#""retention_authorized":false"#));
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn release_demo_distinguishes_repeat_submission_and_install() {
    let output = invoke(&["release", "demo", "--json"]);
    assert_eq!(output.status.code(), Some(2));
    let report = String::from_utf8(output.stdout).unwrap();
    assert!(report.contains(r#""scope":"synthetic_two_product_repeat_release""#));
    assert!(report.contains(r#""reason":"existing_submission""#));
    assert!(report.contains(r#""installation_verified":false"#));
    assert!(report.contains(r#""submission_authorized":false"#));
}

#[test]
fn portable_import_and_backup_cli_reject_missing_or_malformed_input() {
    let output = invoke(&["knowledge", "import", "--db", "", "--stdin"]);
    assert_eq!(output.status.code(), Some(4));
    let output = invoke(&["backup", "verify-ledger", "missing", "1", "bad", "--json"]);
    assert_eq!(output.status.code(), Some(4));
    assert!(output.stdout.is_empty());
    let sha = "a".repeat(64);
    let output = invoke(&["backup", "verify-ledger", "missing", "1", &sha, "--json"]);
    assert_eq!(output.status.code(), Some(5));
    assert!(output.stdout.is_empty());
}

#[test]
fn release_inspect_rejects_invalid_identity() {
    let output = invoke(&[
        "release",
        "inspect",
        "fixture/repo",
        "0",
        "7",
        "--token-stdin",
        "--json",
    ]);
    assert_eq!(output.status.code(), Some(4));
    assert!(output.stdout.is_empty());
}

#[test]
fn attention_cli_rejects_excessive_budget() {
    let output = invoke(&["attention", "21", "--token-stdin", "--json"]);
    assert_eq!(output.status.code(), Some(4));
    assert!(output.stdout.is_empty());
}

#[test]
fn scoped_interfaces_reject_zero_selection() {
    for command in ["groups", "mcp"] {
        let mut args = vec![
            command,
            "--db",
            "missing",
            "--actor",
            "1",
            "--selection",
            "0",
        ];
        if command == "groups" {
            args.push("--json");
        }
        assert_eq!(invoke(&args).status.code(), Some(4));
    }
}

#[test]
fn thread_cli_rejects_invalid_target() {
    let output = invoke(&[
        "pull-threads",
        "fixture/repo",
        "42",
        "0",
        "--token-stdin",
        "--json",
    ]);
    assert_eq!(output.status.code(), Some(4));
    assert!(output.stdout.is_empty());
}

#[test]
fn bundle_rehearsal_requires_explicit_trusted_absolute_paths() {
    for args in [
        vec![
            "backup",
            "rehearse-bundle",
            "git",
            "capture",
            "scratch",
            "--json",
        ],
        vec![
            "backup",
            "rehearse-bundle",
            "git",
            "capture",
            "scratch",
            "--trusted",
            "--json",
        ],
    ] {
        let output = invoke(&args);
        assert_eq!(output.status.code(), Some(4));
        assert!(output.stdout.is_empty());
    }
}

#[test]
fn package_content_rejects_untrusted_paths_before_authentication() {
    for args in [
        ["winget-content", "../bad", "1", "--token-stdin", "--json"],
        [
            "scoop-manifest",
            "custom",
            "fixture",
            "--token-stdin",
            "--json",
        ],
        [
            "scoop-manifest",
            "main",
            "../bad",
            "--token-stdin",
            "--json",
        ],
    ] {
        assert_eq!(invoke(&args).status.code(), Some(4));
    }
}

#[test]
fn public_registry_cli_blocks_network_in_ci_and_invalid_paths() {
    for args in [
        ["crate-index", "fixture", "1.0.0", "--json"],
        ["brew-info", "formula", "fixture", "--json"],
    ] {
        let output = Command::new(env!("CARGO_BIN_EXE_repotidy"))
            .args(args)
            .env("GITHUB_ACTIONS", "true")
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(3));
    }
    assert_eq!(
        invoke(&["brew-info", "formula", "../bad", "--json"])
            .status
            .code(),
        Some(4)
    );
}

#[test]
fn crate_release_observation_refuses_ci_before_database_creation() {
    let path =
        std::env::temp_dir().join(format!("repotidy-blocked-crate-{}.db", std::process::id()));
    assert!(!path.exists());
    let hash = "a".repeat(64);
    let output = Command::new(env!("CARGO_BIN_EXE_repotidy"))
        .args([
            "release",
            "observe-crate",
            "42",
            "fixture",
            "1.0.0",
            &hash,
            "--db",
        ])
        .arg(&path)
        .args(["--actor", "9", "--selection", "1", "--json"])
        .env("GITHUB_ACTIONS", "true")
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(3));
    assert!(!path.exists());
}

#[test]
fn release_sync_refuses_ci_before_database_creation() {
    let path =
        std::env::temp_dir().join(format!("repotidy-blocked-sync-{}.db", std::process::id()));
    assert!(!path.exists());
    let output = Command::new(env!("CARGO_BIN_EXE_repotidy"))
        .args(["release", "sync"])
        .arg(path.with_extension("json"))
        .arg("--db")
        .arg(&path)
        .args(["--token-stdin", "--json"])
        .env("GITHUB_ACTIONS", "true")
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(3));
    assert!(!path.exists());
}

#[test]
fn release_queue_missing_database_is_not_created() {
    let path = std::env::temp_dir().join(format!(
        "repotidy-missing-release-{}.db",
        std::process::id()
    ));
    assert!(!path.exists());
    let output = Command::new(env!("CARGO_BIN_EXE_repotidy"))
        .args(["release", "queue", "--db"])
        .arg(&path)
        .args(["--actor", "1", "--selection", "2", "--json"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(5));
    assert!(!path.exists());
}

#[test]
fn preferences_reject_invalid_scope_before_storage() {
    let output = invoke(&[
        "preferences",
        "record",
        "--db",
        "never-preferences.db",
        "--actor",
        "1",
        "--selection",
        "0",
        "--stdin",
        "--json",
    ]);
    assert_eq!(output.status.code(), Some(4));
}

#[test]
fn portable_rehearsal_rejects_invalid_snapshot_before_reading_key() {
    let output = invoke(&[
        "backup",
        "rehearse-portable",
        "invalid",
        "capture",
        "scratch",
        "git",
        "package",
        "--key-stdin",
        "--trusted",
        "--json",
    ]);
    assert_eq!(output.status.code(), Some(4));
    assert!(output.stdout.is_empty());
}

#[test]
fn portable_rehearsal_rejects_invalid_expected_binding() {
    let snapshot = "09".repeat(32);
    let zero = "00".repeat(32);
    let uppercase = "AB".repeat(32);
    let root = std::env::temp_dir();
    assert!(root.is_absolute());
    let run = |binding: &str| {
        Command::new(env!("CARGO_BIN_EXE_repotidy"))
            .args(["backup", "rehearse-portable", &snapshot])
            .arg(root.join("unused-capture"))
            .arg(root.join("unused-scratch"))
            .arg(root.join("unused-git"))
            .arg(root.join("unused-package"))
            .args([
                "--expect-binding",
                binding,
                "--key-stdin",
                "--trusted",
                "--json",
            ])
            .env("GITHUB_ACTIONS", "true")
            .output()
            .unwrap()
    };
    for binding in ["bad", zero.as_str(), uppercase.as_str()] {
        let output = run(binding);
        assert_eq!(output.status.code(), Some(4));
        assert!(output.stdout.is_empty());
    }
    // A well-formed pin reaches the separate CI safety guard.
    let output = run(&"ab".repeat(32));
    assert_eq!(output.status.code(), Some(3));
    assert!(output.stdout.is_empty());
}

#[test]
fn retention_preview_rejects_missing_input() {
    let output = invoke(&["retention", "preview", "--stdin", "--json"]);
    assert_eq!(output.status.code(), Some(4));
    assert!(output.stdout.is_empty());
}

#[test]
fn eligibility_recheck_validates_identity_before_opening_ledger() {
    let output = invoke(&[
        "knowledge",
        "recheck",
        "--db",
        "missing.db",
        "github.com",
        "0",
        "eligibility",
        "1",
        "--stdin",
        "--json",
    ]);
    assert_eq!(output.status.code(), Some(4));
    assert!(output.stdout.is_empty());
}

#[test]
fn guideline_rejects_arbitrary_document_paths() {
    let output = invoke(&[
        "knowledge",
        "guideline",
        "fixture/upstream",
        "42",
        &"a".repeat(40),
        "../secret",
        "--token-stdin",
        "--json",
    ]);
    assert_eq!(output.status.code(), Some(4));
}

#[test]
fn package_target_rejects_traversal_before_authentication() {
    let output = invoke(&[
        "package-target",
        "fixture/tap",
        "42",
        "main",
        "Formula/../secret.rb",
        "--token-stdin",
        "--json",
    ]);
    assert_eq!(output.status.code(), Some(4));
}

#[test]
fn scoop_preview_refuses_relative_artifact() {
    let output = invoke(&[
        "package-preview",
        "scoop",
        "fixture.zip",
        "--stdin",
        "--json",
    ]);
    assert_eq!(output.status.code(), Some(4));
}

#[test]
fn brew_preview_refuses_relative_artifact() {
    let output = invoke(&[
        "package-preview",
        "brew",
        "fixture.tar.gz",
        "--stdin",
        "--json",
    ]);
    assert_eq!(output.status.code(), Some(4));
}

#[test]
fn winget_preview_refuses_relative_artifact() {
    let output = invoke(&[
        "package-preview",
        "winget",
        "fixture.zip",
        "--stdin",
        "--json",
    ]);
    assert_eq!(output.status.code(), Some(4));
}

#[test]
fn release_asset_rejects_relative_paths_before_authentication() {
    let output = invoke(&[
        "release",
        "verify-asset",
        "fixture/repo",
        "42",
        "7",
        "9",
        "fixture.zip",
        "fixture.zip",
        "SHA256SUMS.txt",
        "--token-stdin",
        "--json",
    ]);
    assert_eq!(output.status.code(), Some(4));
}

#[test]
fn verified_preview_rejects_invalid_paths_before_authentication() {
    let output = invoke(&[
        "package-verify-preview",
        "scoop",
        "7",
        "9",
        "fixture.zip",
        "SHA256SUMS.txt",
        "config.json",
        "--token-stdin",
        "--json",
    ]);
    assert_eq!(output.status.code(), Some(4));
}

#[test]
fn package_plan_refuses_unsupported_kind_before_authentication() {
    let output = invoke(&[
        "package-plan",
        "unknown",
        "7",
        "9",
        "fixture.zip",
        "SHA256SUMS.txt",
        "config.json",
        "--token-stdin",
        "--json",
    ]);
    assert_eq!(output.status.code(), Some(4));
}

#[test]
fn package_presence_rejects_traversal_before_authentication() {
    let output = invoke(&[
        "package-presence",
        "fixture/tap",
        "42",
        "main",
        "Formula/../fixture.rb",
        "--token-stdin",
        "--json",
    ]);
    assert_eq!(output.status.code(), Some(4));
}

#[test]
fn package_history_rejects_traversal_before_authentication() {
    let output = invoke(&[
        "package-history",
        "fixture/tap",
        "42",
        "main",
        "Formula/../fixture.rb",
        "--token-stdin",
        "--json",
    ]);
    assert_eq!(output.status.code(), Some(4));
}

#[test]
fn package_first_add_rejects_traversal_before_authentication() {
    let output = invoke(&[
        "package-first-add",
        "fixture/tap",
        "42",
        "main",
        "Formula/../fixture.rb",
        "--token-stdin",
        "--json",
    ]);
    assert_eq!(output.status.code(), Some(4));
}

#[test]
fn scoop_first_add_plan_refuses_relative_paths() {
    let output = invoke(&[
        "package-new-scoop",
        "7",
        "9",
        "fixture.zip",
        "SHA256SUMS.txt",
        "config.json",
        "--token-stdin",
        "--json",
    ]);
    assert_eq!(output.status.code(), Some(4));
}

#[test]
fn brew_first_add_plan_refuses_relative_paths() {
    let output = invoke(&[
        "package-new-brew",
        "7",
        "9",
        "fixture.zip",
        "SHA256SUMS.txt",
        "config.json",
        "--token-stdin",
        "--json",
    ]);
    assert_eq!(output.status.code(), Some(4));
}

#[test]
fn winget_presence_rejects_invalid_package_before_authentication() {
    let output = invoke(&[
        "winget-presence",
        "../fixture",
        "1.0.0",
        "--token-stdin",
        "--json",
    ]);
    assert_eq!(output.status.code(), Some(4));
}

#[test]
fn winget_plan_refuses_relative_paths() {
    let output = invoke(&[
        "package-plan",
        "winget",
        "7",
        "9",
        "fixture.zip",
        "SHA256SUMS.txt",
        "config.json",
        "--token-stdin",
        "--json",
    ]);
    assert_eq!(output.status.code(), Some(4));
}

#[test]
fn repository_reconciliation_validates_before_auth_and_blocks_live_ci() {
    for (kind, id, path, code) in [
        ("fork", "42", "target/source", 3),
        ("transfer", "42", "target/source", 3),
        ("fork", "0", "target/source", 4),
        ("transfer", "42", "../source", 4),
        ("delete", "42", "target/source", 4),
    ] {
        let output = invoke(&[
            "reconcile-repository",
            kind,
            id,
            path,
            "--token-stdin",
            "--json",
        ]);
        assert_eq!(output.status.code(), Some(code));
    }
    let db = std::env::temp_dir().join(format!(
        "repotidy-external-attempt-{}.db",
        std::process::id()
    ));
    assert!(!db.exists());
    let nonce = "1".repeat(64);
    for (attempt, nonce, code) in [
        ("1", nonce.as_str(), 3),
        ("0", nonce.as_str(), 4),
        ("1", "bad", 4),
    ] {
        let output = invoke(&[
            "reconcile-repository",
            "fork",
            "42",
            "target/source",
            "--journal",
            db.to_str().unwrap(),
            nonce,
            attempt,
            "--token-stdin",
            "--json",
        ]);
        assert_eq!(output.status.code(), Some(code));
        assert!(!db.exists());
    }
}

#[test]
fn transfer_preflight_refuses_invalid_target_before_authentication() {
    let output = invoke(&[
        "transfer-preflight",
        "fixture/source",
        "42",
        "../target",
        "source",
        "--token-stdin",
        "--json",
    ]);
    assert_eq!(output.status.code(), Some(4));
}

#[test]
fn portable_export_rejects_invalid_snapshot_before_reading_key() {
    let output = invoke(&[
        "backup",
        "export-portable",
        "invalid",
        "capture",
        "scratch",
        "git",
        "package",
        "--key-stdin",
        "--trusted",
        "--json",
    ]);
    assert_eq!(output.status.code(), Some(4));
    assert!(output.stdout.is_empty());
}

#[test]
fn tui_render_is_read_only_and_invalid_dimensions_are_refused() {
    let screen = invoke(&["tui", "--demo", "--render", "100", "18"]);
    assert_eq!(screen.status.code(), Some(2));
    let text = String::from_utf8(screen.stdout).unwrap();
    assert!(text.contains("HISTORICAL"));
    assert!(text.contains("NOT LIVE AUTHORITY"));
    let invalid = invoke(&["tui", "--demo", "--render", "0", "18"]);
    assert_eq!(invalid.status.code(), Some(4));
    let non_terminal = invoke(&["tui", "--demo"]);
    assert_eq!(non_terminal.status.code(), Some(4));
}

#[test]
fn graphql_inventory_refuses_invalid_organization_before_authentication() {
    let invalid = invoke(&[
        "scan-graphql",
        "--org",
        "../bad",
        "1",
        "--token-stdin",
        "--json",
    ]);
    assert_eq!(invalid.status.code(), Some(4));
    assert!(invalid.stdout.is_empty());
}

#[test]
fn pulls_cli_validates_limit_and_blocks_in_ci() {
    for limit in ["0", "201", "abc"] {
        let invalid = invoke(&[
            "pulls",
            "--open",
            "--limit",
            limit,
            "--token-stdin",
            "--json",
        ]);
        assert_eq!(invalid.status.code(), Some(4));
        assert!(invalid.stdout.is_empty());
    }
    let blocked = Command::new(env!("CARGO_BIN_EXE_repotidy"))
        .args([
            "pulls",
            "--open",
            "--limit",
            "10",
            "--token-stdin",
            "--json",
        ])
        .env("GITHUB_ACTIONS", "true")
        .output()
        .unwrap();
    assert_eq!(blocked.status.code(), Some(3));
}

#[test]
fn forks_cli_lists_snapshot_forks_and_blocks_live_in_ci() {
    let missing = invoke(&[
        "forks",
        "--db",
        "missing-forks.db",
        "--actor",
        "1",
        "--selection",
        "2",
        "--limit",
        "0",
        "--json",
    ]);
    assert_eq!(missing.status.code(), Some(4));
    let live_excess = invoke(&[
        "forks",
        "--db",
        "missing-forks.db",
        "--actor",
        "1",
        "--selection",
        "2",
        "--offset",
        "0",
        "--limit",
        "16",
        "--token-stdin",
        "--json",
    ]);
    assert_eq!(live_excess.status.code(), Some(4));
    let blocked = Command::new(env!("CARGO_BIN_EXE_repotidy"))
        .args([
            "forks",
            "--db",
            "missing-forks.db",
            "--actor",
            "1",
            "--selection",
            "2",
            "--token-stdin",
            "--json",
        ])
        .env("GITHUB_ACTIONS", "true")
        .output()
        .unwrap();
    assert_eq!(blocked.status.code(), Some(3));
    assert!(!std::path::Path::new("missing-forks.db").exists());
}
