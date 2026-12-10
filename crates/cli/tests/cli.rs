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
