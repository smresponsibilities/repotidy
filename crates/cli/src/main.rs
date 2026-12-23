#![forbid(unsafe_code)]

use repotidy_core::credentials::{CredentialSlot, NativeStore, SessionToken};
use repotidy_core::github::Github;
use repotidy_core::inventory::{
    failed_scan_json, scan, valid_path, Failure, RepoId, ScanSession, Scope,
};
use repotidy_core::snapshots::{Snapshot, SnapshotStore};
use repotidy_core::{review_eligible, Evidence, Outcome};
use std::io::IsTerminal;
use std::path::Path;
use std::process::ExitCode;

const HELP: &str = "RepoTidy (read-only foundation)\n\nUsage: repotidy <doctor|demo> [--json]\n       repotidy --help | --version\n\n       repotidy scan --token-stdin --json [--snapshot-db PATH]\n       repotidy scan --token-stdin --json --cache ABSOLUTE_DB\n       repotidy scan-graphql [--org LOGIN ID | --organizations] --token-stdin --json\n       repotidy scan --token-stdin --json --snapshot-db PATH --page-budget N\n       repotidy scan --token-stdin --json --snapshot-db PATH --resume N\n       repotidy history --db PATH --actor ID --selection ID [--changes] --json\n       repotidy groups --db PATH --actor ID --selection ID --json\n       repotidy inventory-page --db PATH --actor ID --selection ID OFFSET LIMIT --json\n       repotidy preferences record --db PATH --actor ID --selection ID --stdin --json\n       repotidy inventory-view --db PATH --preferences PATH --actor ID --selection ID --json\n       repotidy mcp --db PATH --actor ID --selection ID [--ledger PATH] [--attention-db PATH] [--releases PATH] [--journal SNAPSHOT SCRATCH]\n       repotidy tui --db PATH --actor ID --selection ID [--ledger PATH] [--releases PATH] [--attention PATH | --attention-db PATH] [--journal SNAPSHOT SCRATCH] [--live-refresh | --live-refresh-on-focus] [--view NAME] [--theme-file ABSOLUTE_PATH] [--render WIDTH HEIGHT]\n       repotidy tui --demo [--theme-file ABSOLUTE_PATH] [--render WIDTH HEIGHT]\n       repotidy authors PREFIX PAGE_BUDGET --token-stdin --json\n       repotidy notifications --token-stdin --json\n       repotidy pulls [--open] [--limit N] --token-stdin --json\n       repotidy forks --db PATH --actor ID --selection ID [--offset O] [--limit N] [--token-stdin] --json\n       repotidy attention LIMIT [--view ABSOLUTE_JSON_FILE] --token-stdin --json\n       repotidy attention record --db PATH --actor ID --selection ID --revision N --stdin --json\n       repotidy attention history --db PATH --actor ID --selection ID --json\n       repotidy pull-threads OWNER/REPO BASE_ID PR --token-stdin --json\n       repotidy pull-checks OWNER/REPO BASE_ID PR --token-stdin --json\n       repotidy winget-manifest PACKAGE VERSION --token-stdin --json\n       repotidy winget-presence PACKAGE VERSION --token-stdin --json\n       repotidy winget-content PACKAGE VERSION --token-stdin --json\n       repotidy scoop-manifest BUCKET PACKAGE --token-stdin --json\n       repotidy package-target OWNER/REPO ID BRANCH FILE --token-stdin --json\n       repotidy transfer-preflight OWNER/REPO ID TARGET_OWNER NAME --token-stdin --json\n       repotidy reconcile-repository fork|transfer SOURCE_ID DESTINATION --token-stdin --json\n       repotidy reconcile-repository fork|transfer SOURCE_ID DESTINATION --journal ABSOLUTE_DB NONCE ATTEMPTED_AT --token-stdin --json\n       repotidy package-presence OWNER/REPO ID BRANCH FILE --token-stdin --json\n       repotidy package-history OWNER/REPO ID BRANCH FILE --token-stdin --json\n       repotidy package-first-add OWNER/REPO ID BRANCH FILE --token-stdin --json\n       repotidy package-preview scoop|brew|winget ARTIFACT --stdin --json\n       repotidy package-preview brew-multi --stdin --json\n       repotidy package-verify-multi RELEASE_ID SUMS CONFIG --token-stdin --json\n       repotidy package-plan-multi RELEASE_ID SUMS CONFIG --token-stdin --json\n       repotidy package-verify-preview KIND RELEASE_ID ASSET_ID ARTIFACT SUMS CONFIG --token-stdin --json\n       repotidy package-plan KIND RELEASE_ID ASSET_ID ARTIFACT SUMS CONFIG --token-stdin --json\n       repotidy package-new-scoop RELEASE_ID ASSET_ID ARTIFACT SUMS CONFIG --token-stdin --json\n       repotidy package-new-brew RELEASE_ID ASSET_ID ARTIFACT SUMS CONFIG --token-stdin --json\n       repotidy crate-index PACKAGE VERSION --json\n       repotidy brew-info KIND PACKAGE --json\n       repotidy inspect OWNER/REPO ID --token-stdin --json\n       repotidy network OWNER/REPO ID MEMBERS --token-stdin --json\n       repotidy credential-save --actor ID --selection ID --token-stdin\n       repotidy credential-remove --actor ID --selection ID\n       repotidy scan --credential ACTOR SELECTION --json\n       repotidy knowledge list --db PATH --json\n       repotidy knowledge show --db PATH HOST ID NAME REVISION --json\n       repotidy knowledge export --db PATH HOST ID NAME REVISION --json\n       repotidy knowledge import --db PATH --stdin\n       repotidy knowledge export-ledger --db PATH --output ABSOLUTE_PATH --include-private\n       repotidy knowledge restore-ledger --db ABSOLUTE_NEW_PATH --stdin --include-private\n       repotidy knowledge recheck --db PATH HOST ID NAME REVISION --stdin --json\n       repotidy knowledge guideline OWNER/REPO ID COMMIT DOCUMENT --token-stdin --json\n       repotidy backup verify-ledger PATH BYTES SHA256 --json\n       repotidy backup rehearse-bundle GIT CAPTURE SCRATCH --trusted --json\n       repotidy backup rehearse-portable SNAPSHOT CAPTURE SCRATCH GIT PACKAGE [--expect-binding SHA256] --key-stdin --trusted --json\n       repotidy backup capture-native SNAPSHOT DEST SCRATCH GIT --stdin --trusted --json\n       repotidy backup capture-release SNAPSHOT DEST SCRATCH GIT OWNER/REPO REPO_ID RELEASE_ID --token-stdin --trusted --json\n       repotidy backup capture-forge SNAPSHOT DEST SCRATCH GIT OWNER/REPO ID --token-stdin --trusted --json\n       repotidy backup capture-remote-git|capture-remote-wiki|capture-remote-lfs SNAPSHOT DEST SCRATCH GIT OWNER/REPO ID --token-stdin --trusted --json\n       repotidy backup journal SNAPSHOT SCRATCH --json\n       repotidy backup export-portable SNAPSHOT CAPTURE SCRATCH GIT PACKAGE --key-stdin --trusted --json\n       repotidy retention preview --stdin --json\n       repotidy local status --stdin --json\n       repotidy local worktrees --stdin --json\n       repotidy discover ROOT DEPTH LIMIT --json\n       repotidy discover registered --stdin --json\n       repotidy release inspect OWNER/REPO REPO_ID RELEASE_ID --token-stdin --json\n       repotidy release sync CONFIG --db ABSOLUTE_DB --token-stdin --json\n       repotidy release observe-github OWNER/REPO REPO_ID RELEASE_ID ASSET_ID NAME TAG ARCH SHA256 --db ABSOLUTE_DB --token-stdin --json\n       repotidy release observe-scoop OWNER/REPO REPO_ID BUCKET PACKAGE VERSION ARCH SHA256 --db ABSOLUTE_DB --token-stdin --json\n       repotidy release observe-winget OWNER/REPO REPO_ID PACKAGE VERSION ARCH SHA256 --db ABSOLUTE_DB --token-stdin --json\n       repotidy release observe-brew OWNER/REPO REPO_ID TAP TAP_ID BRANCH FILE VERSION ARCH SHA256 --db ABSOLUTE_DB --token-stdin --json\n       repotidy release observe-crate REPO_ID PACKAGE VERSION ARCHIVE_SHA256 --db ABSOLUTE_DB --actor ID --selection ID --json\n       repotidy release verify-asset OWNER/REPO REPO_ID RELEASE_ID ASSET_ID NAME ARTIFACT SUMS --token-stdin --json\n       repotidy release status --stdin --json\n       repotidy release record --db PATH --actor ID --selection ID --stdin --json\n       repotidy release queue --db PATH --actor ID --selection ID --json\n       repotidy release demo --json\n       repotidy report --demo --output PATH\n       repotidy report --db PATH --actor ID --selection ID --output PATH\n\nScan is read-only; credentials must be supplied through noninteractive stdin. Native credential storage is explicit opt-in; no remote mutation.";

fn main() -> ExitCode {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let args: Vec<_> = args.iter().map(|arg| arg.to_str().unwrap_or("")).collect();
    let outcome = match args.as_slice() {
        [] | ["--help"] | ["-h"] => {
            println!("{HELP}");
            Outcome::Complete
        }
        ["--version"] | ["-V"] => {
            println!("repotidy {}", env!("CARGO_PKG_VERSION"));
            Outcome::Complete
        }
        ["doctor"] => {
            println!("Read-only foundation: explicit native credential selection supported; store availability not probed; snapshot storage is opt-in.");
            Outcome::Partial
        }
        ["doctor", "--json"] => {
            println!(
                r#"{{"schema_version":1,"scope":"local-build","completeness":"partial","os":"{}","arch":"{}","remote_mutation":false,"warnings":["Native credential availability not probed"]}}"#,
                std::env::consts::OS,
                std::env::consts::ARCH
            );
            Outcome::Partial
        }
        ["scan-graphql", "--organizations", "--token-stdin", "--json"] => graphql_organizations(),
        ["scan-graphql", "--token-stdin", "--json"] => graphql_scan(None),
        ["scan-graphql", "--org", login, id, "--token-stdin", "--json"] => {
            let Ok(id) = id.parse::<u64>() else {
                return ExitCode::from(Outcome::Invalid.code());
            };
            graphql_scan(Some((login, id)))
        }
        ["scan", "--token-stdin", "--json", "--cache", path] => cached_scan(Path::new(path)),
        ["scan", "--token-stdin", "--json"] => scan_session(None),
        ["credential-save", "--actor", actor, "--selection", selection, "--token-stdin"] => {
            save_credential(actor, selection)
        }
        ["credential-remove", "--actor", actor, "--selection", selection] => {
            remove_credential(actor, selection)
        }
        ["scan", "--credential", actor, selection, "--json"] => stored_scan(actor, selection),
        ["authors", prefix, pages, "--token-stdin", "--json"] => author_session(prefix, pages),
        ["notifications", "--token-stdin", "--json"] => notification_session(),
        ["pulls", "--token-stdin", "--json"] => pull_session(false, 1000),
        ["pulls", "--open", "--token-stdin", "--json"] => pull_session(true, 100),
        ["pulls", "--limit", limit, "--token-stdin", "--json"] => {
            pull_session_bounded(false, limit)
        }
        ["pulls", "--open", "--limit", limit, "--token-stdin", "--json"] => {
            pull_session_bounded(true, limit)
        }
        ["forks", "--db", path, "--actor", actor, "--selection", selection, "--json"]
            if !path.is_empty() =>
        {
            forks_session(Path::new(path), actor, selection, "0", "100", false)
        }
        ["forks", "--db", path, "--actor", actor, "--selection", selection, "--offset", offset, "--limit", limit, "--json"]
            if !path.is_empty() =>
        {
            forks_session(Path::new(path), actor, selection, offset, limit, false)
        }
        ["forks", "--db", path, "--actor", actor, "--selection", selection, "--token-stdin", "--json"]
            if !path.is_empty() =>
        {
            forks_session(Path::new(path), actor, selection, "0", "10", true)
        }
        ["forks", "--db", path, "--actor", actor, "--selection", selection, "--offset", offset, "--limit", limit, "--token-stdin", "--json"]
            if !path.is_empty() =>
        {
            forks_session(Path::new(path), actor, selection, offset, limit, true)
        }
        ["attention", "record", "--db", path, "--actor", actor, "--selection", selection, "--revision", revision, "--stdin", "--json"] => {
            attention_history(Path::new(path), actor, selection, Some(revision))
        }
        ["attention", "history", "--db", path, "--actor", actor, "--selection", selection, "--json"] => {
            attention_history(Path::new(path), actor, selection, None)
        }
        ["attention", limit, "--token-stdin", "--json"] => attention_session(limit, None),
        ["attention", limit, "--view", path, "--token-stdin", "--json"] => {
            attention_session(limit, Some(Path::new(path)))
        }
        ["pull-threads", path, id, number, "--token-stdin", "--json"] => {
            thread_session(path, id, number)
        }
        ["pull-checks", path, id, number, "--token-stdin", "--json"] => {
            pull_checks_session(path, id, number)
        }
        ["inspect", path, id, "--token-stdin", "--json"] => dependency_session(path, id, None),
        ["network", path, id, members, "--token-stdin", "--json"] => {
            match members.parse::<usize>() {
                Ok(n) if (1..=20).contains(&n) => dependency_session(path, id, Some(n)),
                _ => Outcome::Invalid,
            }
        }
        ["crate-index", package, version, "--json"] => public_registry(false, package, version),
        ["brew-info", kind, package, "--json"] => public_registry(true, kind, package),
        ["winget-content", package, version, "--token-stdin", "--json"] => {
            package_content_session("winget", package, version)
        }
        ["package-new-scoop", release, asset, artifact, sums, config, "--token-stdin", "--json"] => {
            verified_preview("scoop-new", release, asset, (artifact, sums, config), true)
        }
        ["package-new-brew", release, asset, artifact, sums, config, "--token-stdin", "--json"] => {
            verified_preview("brew-new", release, asset, (artifact, sums, config), true)
        }
        [command @ ("package-verify-preview" | "package-plan"), kind, release, asset, artifact, sums, config, "--token-stdin", "--json"] => {
            verified_preview(
                kind,
                release,
                asset,
                (artifact, sums, config),
                *command == "package-plan",
            )
        }
        ["package-preview", "brew-multi", "--stdin", "--json"] => brew_multi_preview(),
        [command @ ("package-verify-multi" | "package-plan-multi"), release, sums, config, "--token-stdin", "--json"] => {
            verified_multi(
                release,
                Path::new(sums),
                Path::new(config),
                *command == "package-plan-multi",
            )
        }
        ["package-preview", kind @ ("scoop" | "brew" | "winget"), artifact, "--stdin", "--json"] => {
            package_preview(Path::new(artifact), kind)
        }
        [command @ ("package-target" | "package-presence" | "package-history"
        | "package-first-add"), path, id, branch, file, "--token-stdin", "--json"] => {
            package_target_session(path, id, branch, file, command)
        }
        ["scoop-manifest", bucket, package, "--token-stdin", "--json"] => {
            package_content_session("scoop", bucket, package)
        }
        ["reconcile-repository", kind @ ("fork" | "transfer"), id, destination, "--token-stdin", "--json"] => {
            reconcile_repository_session(kind, id, destination)
        }
        ["reconcile-repository", kind @ ("fork" | "transfer"), id, destination, "--journal", db, nonce, attempted, "--token-stdin", "--json"] => {
            reconcile_journal_session(kind, id, destination, db, nonce, attempted)
        }
        ["transfer-preflight", path, id, owner, name, "--token-stdin", "--json"] => {
            transfer_preflight_session(path, id, owner, name)
        }
        ["winget-presence", package, version, "--token-stdin", "--json"] => {
            winget_presence_session(package, version)
        }
        ["winget-manifest", package, version, "--token-stdin", "--json"] => {
            manifest_session(package, version)
        }
        ["scan", "--token-stdin", "--json", "--snapshot-db", path] if !path.is_empty() => {
            scan_session(Some(Path::new(path)))
        }
        ["scan", "--token-stdin", "--json", "--snapshot-db", path, flag @ ("--page-budget" | "--resume"), pages]
            if !path.is_empty() =>
        {
            checkpoint_scan(Path::new(path), pages, *flag == "--resume")
        }
        ["history", "--db", path, "--actor", actor, "--selection", selection, "--changes", "--json"]
            if !path.is_empty() =>
        {
            history(Path::new(path), actor, selection, true)
        }
        ["history", "--db", path, "--actor", actor, "--selection", selection, "--json"]
            if !path.is_empty() =>
        {
            history(Path::new(path), actor, selection, false)
        }
        ["preferences", "record", "--db", path, "--actor", actor, "--selection", selection, "--stdin", "--json"]
            if !path.is_empty() =>
        {
            preferences_record(Path::new(path), actor, selection)
        }
        ["inventory-view", "--db", path, "--preferences", prefs, "--actor", actor, "--selection", selection, "--json"]
            if !path.is_empty() && !prefs.is_empty() =>
        {
            inventory_view(Path::new(path), Path::new(prefs), actor, selection)
        }
        ["groups", "--db", path, "--actor", actor, "--selection", selection, "--json"]
            if !path.is_empty() =>
        {
            scoped_summary(Path::new(path), actor, selection)
        }
        ["inventory-page", "--db", path, "--actor", actor, "--selection", selection, offset, limit, "--json"]
            if !path.is_empty() =>
        {
            historical_page(Path::new(path), actor, selection, offset, limit)
        }
        ["tui", rest @ ..] => tui_command(rest),
        ["mcp", "--db", path, "--actor", actor, "--selection", selection, rest @ ..]
            if !path.is_empty() =>
        {
            mcp_command(Path::new(path), actor, selection, rest)
        }
        ["knowledge", "list", "--db", path, "--json"] if !path.is_empty() => {
            knowledge_list(Path::new(path))
        }
        ["knowledge", "show", "--db", path, host, id, name, revision, "--json"]
            if !path.is_empty() =>
        {
            knowledge_show(Path::new(path), host, id, name, revision)
        }
        ["knowledge", "export", "--db", path, host, id, name, revision, "--json"]
            if !path.is_empty() =>
        {
            knowledge_export(Path::new(path), host, id, name, revision)
        }
        ["knowledge", "guideline", path, id, commit, document, "--token-stdin", "--json"] => {
            guideline_session(path, id, commit, document)
        }
        ["knowledge", "recheck", "--db", path, host, id, name, revision, "--stdin", "--json"]
            if !path.is_empty() =>
        {
            knowledge_recheck(Path::new(path), host, id, name, revision)
        }
        ["knowledge", "export-ledger", "--db", path, "--output", output, "--include-private"]
            if !path.is_empty() && !output.is_empty() =>
        {
            knowledge_export_ledger(Path::new(path), Path::new(output))
        }
        ["knowledge", "restore-ledger", "--db", path, "--stdin", "--include-private"]
            if !path.is_empty() =>
        {
            knowledge_restore_ledger(Path::new(path))
        }
        ["knowledge", "import", "--db", path, "--stdin"] if !path.is_empty() => {
            knowledge_import(Path::new(path))
        }
        ["backup", "journal", snapshot, scratch, "--json"] => backup_journal(snapshot, scratch),
        ["backup", "verify-ledger", path, bytes, sha, "--json"] if !path.is_empty() => {
            verify_ledger(Path::new(path), bytes, sha)
        }
        ["backup", "capture-release", snapshot, destination, scratch, git, path, id, release, "--token-stdin", "--trusted", "--json"] => {
            capture_release(snapshot, (destination, scratch, git), (path, id, release))
        }
        ["backup", kind @ ("capture-forge"
        | "capture-remote-git"
        | "capture-remote-wiki"
        | "capture-remote-lfs"), snapshot, destination, scratch, git, path, id, "--token-stdin", "--trusted", "--json"] => {
            capture_provider_backup(snapshot, (destination, scratch, git), (path, id), kind)
        }
        ["backup", "capture-native", snapshot, destination, scratch, git, "--stdin", "--trusted", "--json"] => {
            capture_native(snapshot, destination, scratch, git)
        }
        ["backup", "export-portable", snapshot, capture, scratch, git, package, "--key-stdin", "--trusted", "--json"] => {
            export_portable(snapshot, capture, scratch, git, package)
        }
        ["backup", "rehearse-portable", snapshot, capture, scratch, git, package, "--key-stdin", "--trusted", "--json"] => {
            portable_rehearsal(snapshot, capture, scratch, git, package, None)
        }
        ["backup", "rehearse-portable", snapshot, capture, scratch, git, package, "--expect-binding", binding, "--key-stdin", "--trusted", "--json"] => {
            portable_rehearsal(snapshot, capture, scratch, git, package, Some(binding))
        }
        ["backup", "rehearse-bundle", git, capture, scratch, "--trusted", "--json"] => {
            rehearse_bundle(Path::new(git), Path::new(capture), Path::new(scratch))
        }
        ["retention", "preview", "--stdin", "--json"] => retention_preview(),
        ["local", "status", "--stdin", "--json"] => imported_git_report(false),
        ["local", "worktrees", "--stdin", "--json"] => imported_git_report(true),
        ["discover", "registered", "--stdin", "--json"] => discover_registered(),
        ["discover", root, depth, limit, "--json"] => discover_root(root, depth, limit),
        ["release", "verify-asset", path, repo, release, asset, name, artifact, sums, "--token-stdin", "--json"] => {
            release_verify_asset(path, repo, release, asset, name, (artifact, sums))
        }
        ["release", "inspect", path, repo, release, "--token-stdin", "--json"] => {
            release_inspect(path, repo, release)
        }
        ["release", "sync", config, "--db", db, "--token-stdin", "--json"] => {
            sync_release(Path::new(config), Path::new(db))
        }
        ["release", "observe-github", path, repo, release, asset, name, tag, arch, sha, "--db", db, "--token-stdin", "--json"] => {
            observe_github_release([path, repo, release, asset, name, tag, arch, sha], db)
        }
        ["release", "observe-scoop", path, repo, bucket, package, version, arch, sha, "--db", db, "--token-stdin", "--json"] => {
            observe_scoop_release([path, repo, bucket, package, version, arch, sha], db)
        }
        ["release", "observe-winget", path, repo, package, version, arch, sha, "--db", db, "--token-stdin", "--json"] => {
            observe_winget_release([path, repo, package, version, arch, sha], db)
        }
        ["release", "observe-brew", path, repo, tap_path, tap, branch, file, version, arch, sha, "--db", db, "--token-stdin", "--json"] => {
            observe_brew_release(
                [path, repo, tap_path, tap, branch, file, version, arch, sha],
                db,
            )
        }
        ["release", "observe-crate", repo, package, version, sha, "--db", db, "--actor", actor, "--selection", selection, "--json"] => {
            observe_crate_release([repo, package, version, sha, actor, selection], db)
        }
        ["release", "status", "--stdin", "--json"] => release_status(),
        ["release", "record", "--db", path, "--actor", actor, "--selection", selection, "--stdin", "--json"]
            if !path.is_empty() =>
        {
            release_history(Path::new(path), actor, selection, true)
        }
        ["release", "queue", "--db", path, "--actor", actor, "--selection", selection, "--json"]
            if !path.is_empty() =>
        {
            release_history(Path::new(path), actor, selection, false)
        }
        ["release", "demo", "--json"] => {
            println!("{}", repotidy_core::obligations::demo_report());
            Outcome::Partial
        }
        ["report", "--demo", "--output", path] if !path.is_empty() => {
            write_report(Path::new(path), &repotidy_core::report::demo(), true)
        }
        ["report", "--db", db, "--actor", actor, "--selection", selection, "--output", path]
            if !db.is_empty() && !path.is_empty() =>
        {
            historical_report(Path::new(db), actor, selection, Path::new(path))
        }
        ["demo"] | ["demo", "--json"] => {
            let eligible = review_eligible(&[Evidence::Pass, Evidence::Unknown]);
            println!(
                r#"{{"schema_version":1,"scope":"synthetic","completeness":"partial","review_eligible":{eligible},"remote_mutation":false,"warnings":["Missing dependency evidence"]}}"#
            );
            Outcome::Partial
        }
        _ => {
            eprintln!("Invalid command. See --help.");
            Outcome::Invalid
        }
    };
    ExitCode::from(outcome.code())
}

fn connect_session() -> Result<Github, Outcome> {
    let stdin = std::io::stdin();
    if stdin.is_terminal() || std::env::var_os("GITHUB_ACTIONS").is_some() {
        println!("{}", failed_scan_json(Failure::Unauthorized));
        eprintln!(
            "Live observations require explicit noninteractive session credentials outside CI."
        );
        return Err(Outcome::Blocked);
    }
    let token = match SessionToken::from_reader(stdin.lock()) {
        Ok(token) => token,
        Err(_) => {
            println!("{}", failed_scan_json(Failure::Unauthorized));
            return Err(Outcome::Blocked);
        }
    };
    match Github::connect_token(&token) {
        Ok(provider) => Ok(provider),
        Err(failure) => {
            println!("{}", failed_scan_json(failure));
            Err(match failure {
                Failure::Unauthorized | Failure::Forbidden => Outcome::Blocked,
                _ => Outcome::Operational,
            })
        }
    }
}

fn thread_session(path: &str, id: &str, number: &str) -> Outcome {
    let (Ok(id), Ok(number)) = (id.parse::<u64>(), number.parse::<u64>()) else {
        return Outcome::Invalid;
    };
    if !valid_path(path) || id == 0 || number == 0 || number > i32::MAX as u64 {
        return Outcome::Invalid;
    }
    let provider = match connect_session() {
        Ok(provider) => provider,
        Err(outcome) => return outcome,
    };
    match provider.review_threads_report(path, id, number, 10) {
        Ok(mut report) => {
            report["request_progress"] = serde_progress(&provider);
            println!("{report}");
        }
        Err(failure) => println!("{}", failed_scan_json(failure)),
    }
    Outcome::Partial
}

fn attention_history(path: &Path, actor: &str, selection: &str, revision: Option<&str>) -> Outcome {
    use repotidy_core::attention_store::AttentionStore;
    use std::io::Read;
    let Some(scope) = preference_scope(actor, selection) else {
        return Outcome::Invalid;
    };
    if let Some(revision) = revision {
        let Ok(revision) = revision.parse::<u32>() else {
            return Outcome::Invalid;
        };
        let stdin = std::io::stdin();
        if stdin.is_terminal() || revision == 0 {
            return Outcome::Invalid;
        }
        let mut bytes = Vec::new();
        if stdin
            .lock()
            .take(1024 * 1024 + 1)
            .read_to_end(&mut bytes)
            .is_err()
        {
            return Outcome::Operational;
        }
        if repotidy_core::pull_evidence::historical_attention(&scope, &bytes).is_err() {
            return Outcome::Invalid;
        }
        match AttentionStore::open(path)
            .and_then(|mut store| store.record(&scope, revision, &bytes))
        {
            Ok(report) => println!("{report}"),
            Err(_) => return Outcome::Operational,
        }
    } else {
        match AttentionStore::open_read_only(path).and_then(|store| store.latest(&scope)) {
            Ok(Some(report)) => println!("{report}"),
            Ok(None) => {}
            Err(_) => return Outcome::Operational,
        }
    }
    Outcome::Partial
}

fn attention_session(limit: &str, view: Option<&Path>) -> Outcome {
    let Ok(limit) = limit.parse::<usize>() else {
        return Outcome::Invalid;
    };
    if !(1..=20).contains(&limit) {
        return Outcome::Invalid;
    }
    let view = match view.map(read_attention_view).transpose() {
        Ok(view) => view,
        Err(outcome) => return outcome,
    };
    let provider = match connect_session() {
        Ok(provider) => provider,
        Err(outcome) => return outcome,
    };
    if view
        .as_ref()
        .is_some_and(|view| !view.matches_scope(&provider.scope()))
    {
        println!("{}", failed_scan_json(Failure::Forbidden));
        return Outcome::Blocked;
    }
    let mut report = provider.attention_queue(limit);
    if let Err(failure) = view
        .map(|view| view.apply_with_descriptions(&provider, &mut report))
        .transpose()
    {
        println!("{}", failed_scan_json(failure));
        return Outcome::Operational;
    }
    report["request_progress"] = serde_progress(&provider);
    println!("{report}");
    Outcome::Partial
}

fn read_attention_view(
    path: &Path,
) -> Result<repotidy_core::pull_evidence::AttentionView, Outcome> {
    use std::io::Read;
    if !path.is_absolute() {
        return Err(Outcome::Invalid);
    }
    let meta = std::fs::symlink_metadata(path).map_err(|_| Outcome::Operational)?;
    if !meta.is_file() || meta.file_type().is_symlink() || meta.len() > 16384 {
        return Err(Outcome::Invalid);
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if meta.file_attributes() & 0x400 != 0 {
            return Err(Outcome::Invalid);
        }
    }
    let file = std::fs::File::open(path).map_err(|_| Outcome::Operational)?;
    let mut bytes = Vec::new();
    file.take(16385)
        .read_to_end(&mut bytes)
        .map_err(|_| Outcome::Operational)?;
    repotidy_core::pull_evidence::AttentionView::parse(&bytes).map_err(|_| Outcome::Invalid)
}

fn author_session(prefix: &str, pages: &str) -> Outcome {
    let Ok(pages) = pages.parse::<usize>() else {
        return Outcome::Invalid;
    };
    if !repotidy_core::github::valid_author_prefix(prefix) || !(1..=10).contains(&pages) {
        return Outcome::Invalid;
    }
    let provider = match connect_session() {
        Ok(provider) => provider,
        Err(outcome) => return outcome,
    };
    match provider.author_suggestions(prefix, pages) {
        Ok(mut report) => {
            report["request_progress"] = serde_progress(&provider);
            println!("{report}");
            Outcome::Partial
        }
        Err(_) => Outcome::Operational,
    }
}

fn notification_session() -> Outcome {
    let provider = match connect_session() {
        Ok(provider) => provider,
        Err(outcome) => return outcome,
    };
    let mut report = provider.notification_report();
    report["request_progress"] = serde_progress(&provider);
    println!("{report}");
    Outcome::Partial
}

fn pull_session_bounded(open_only: bool, limit: &str) -> Outcome {
    let Ok(limit) = limit.parse::<usize>() else {
        return Outcome::Invalid;
    };
    if !(1..=200).contains(&limit) {
        return Outcome::Invalid;
    }
    pull_session(open_only, limit)
}

fn pull_session(open_only: bool, detail_budget: usize) -> Outcome {
    let provider = match connect_session() {
        Ok(provider) => provider,
        Err(outcome) => return outcome,
    };
    let result = if open_only {
        provider.authored_open_pulls(detail_budget)
    } else {
        provider.authored_pulls(10, detail_budget)
    };
    let mut output = result.json();
    output["request_progress"] = serde_progress(&provider);
    println!("{output}");
    if result.complete() {
        Outcome::Complete
    } else {
        Outcome::Partial
    }
}

fn forks_session(
    path: &Path,
    actor: &str,
    selection: &str,
    offset: &str,
    limit: &str,
    live: bool,
) -> Outcome {
    use repotidy_core::deep_scan::{fork_triage_json, offline_fork_triage};
    let Some(scope) = preference_scope(actor, selection) else {
        return Outcome::Invalid;
    };
    let (Ok(offset), Ok(limit)) = (offset.parse::<usize>(), limit.parse::<usize>()) else {
        return Outcome::Invalid;
    };
    let max_limit = if live { 15 } else { 100 };
    if offset > 100_000 || !(1..=max_limit).contains(&limit) {
        return Outcome::Invalid;
    }
    let provider = if live {
        match connect_session() {
            Ok(provider) => Some(provider),
            Err(outcome) => return outcome,
        }
    } else {
        None
    };
    let snapshot = match SnapshotStore::open_read_only(path).and_then(|db| db.latest(&scope)) {
        Ok(Some(snapshot)) => snapshot,
        Ok(None) => return Outcome::Partial,
        Err(_) => return Outcome::Operational,
    };
    if let Some(provider) = provider {
        match provider.remote_fork_triage(&snapshot, offset, limit) {
            Ok(report) => {
                let mut output = fork_triage_json(&report);
                output["request_progress"] = serde_progress(&provider);
                println!("{output}");
                Outcome::Partial
            }
            Err(Failure::Forbidden) => {
                println!("{}", failed_scan_json(Failure::Forbidden));
                Outcome::Blocked
            }
            Err(failure) => {
                println!("{}", failed_scan_json(failure));
                Outcome::Invalid
            }
        }
    } else {
        match offline_fork_triage(&snapshot, offset, limit) {
            Some(report) => {
                println!("{}", fork_triage_json(&report));
                Outcome::Partial
            }
            None => Outcome::Invalid,
        }
    }
}

fn pull_checks_session(path: &str, id: &str, number: &str) -> Outcome {
    let (Ok(id), Ok(number)) = (id.parse::<u64>(), number.parse::<u64>()) else {
        return Outcome::Invalid;
    };
    if !valid_path(path) || id == 0 || number == 0 {
        return Outcome::Invalid;
    }
    let provider = match connect_session() {
        Ok(provider) => provider,
        Err(outcome) => return outcome,
    };
    match provider.required_head_report(path, id, number) {
        Ok(mut report) => {
            report["request_progress"] = serde_progress(&provider);
            println!("{report}");
        }
        Err(failure) => println!("{}", failed_scan_json(failure)),
    }
    Outcome::Partial
}

fn public_registry(brew: bool, first: &str, second: &str) -> Outcome {
    use repotidy_core::registry::{brew_report, crate_report, valid_brew, valid_crate};
    if !(if brew {
        valid_brew(first, second)
    } else {
        valid_crate(first, second)
    }) {
        return Outcome::Invalid;
    }
    if std::env::var_os("GITHUB_ACTIONS").is_some() {
        return Outcome::Blocked;
    }
    let report = if brew {
        brew_report(first, second)
    } else {
        crate_report(first, second)
    };
    match report {
        Ok(report) => println!("{report}"),
        Err(failure) => println!("{}", failed_scan_json(failure)),
    }
    Outcome::Partial
}

fn verified_preview(
    kind: &str,
    release: &str,
    asset: &str,
    files: (&str, &str, &str),
    plan: bool,
) -> Outcome {
    use std::io::Read;
    let (Ok(release), Ok(asset)) = (release.parse::<u64>(), asset.parse::<u64>()) else {
        return Outcome::Invalid;
    };
    let (artifact, sums, config) = (Path::new(files.0), Path::new(files.1), Path::new(files.2));
    if !matches!(kind, "scoop" | "brew" | "winget" | "scoop-new" | "brew-new")
        || (!plan && matches!(kind, "scoop-new" | "brew-new"))
        || release == 0
        || asset == 0
        || [artifact, sums, config]
            .iter()
            .any(|path| !path.is_absolute())
        || artifact == sums
        || config == artifact
        || config == sums
    {
        return Outcome::Invalid;
    }
    let provider = match connect_session() {
        Ok(provider) => provider,
        Err(outcome) => return outcome,
    };
    let Ok(meta) = std::fs::symlink_metadata(config) else {
        return Outcome::Operational;
    };
    if !meta.is_file() || meta.file_type().is_symlink() || meta.len() > 512 * 1024 {
        return Outcome::Invalid;
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if meta.file_attributes() & 0x400 != 0 {
            return Outcome::Invalid;
        }
    }
    let mut bytes = Vec::new();
    let Ok(file) = std::fs::File::open(config) else {
        return Outcome::Operational;
    };
    if file.take(512 * 1024 + 1).read_to_end(&mut bytes).is_err() {
        return Outcome::Operational;
    }
    if bytes.len() > 512 * 1024 {
        return Outcome::Invalid;
    }
    let result = if matches!(kind, "scoop-new" | "brew-new") {
        provider.first_add_plan(kind, release, asset, (artifact, sums), &bytes)
    } else if plan && kind == "winget" {
        provider.winget_plan_report(release, asset, (artifact, sums), &bytes)
    } else if plan {
        provider.package_plan_report(kind, release, asset, (artifact, sums), &bytes)
    } else {
        provider.verified_package_preview(kind, release, asset, (artifact, sums), &bytes)
    };
    match result {
        Ok(mut report) => {
            report["request_progress"] = serde_progress(&provider);
            println!("{report}");
        }
        Err(failure) => println!("{}", failed_scan_json(failure)),
    }
    Outcome::Partial
}

fn verified_multi(release: &str, sums: &Path, config: &Path, plan: bool) -> Outcome {
    use std::io::Read;
    let Ok(release) = release.parse::<u64>() else {
        return Outcome::Invalid;
    };
    if release == 0 || !sums.is_absolute() || !config.is_absolute() || sums == config {
        return Outcome::Invalid;
    }
    let provider = match connect_session() {
        Ok(provider) => provider,
        Err(outcome) => return outcome,
    };
    let Ok(meta) = std::fs::symlink_metadata(config) else {
        return Outcome::Operational;
    };
    if !meta.is_file() || meta.file_type().is_symlink() || meta.len() > 512 * 1024 {
        return Outcome::Invalid;
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if meta.file_attributes() & 0x400 != 0 {
            return Outcome::Invalid;
        }
    }
    let Ok(file) = std::fs::File::open(config) else {
        return Outcome::Operational;
    };
    let mut bytes = Vec::new();
    if file.take(512 * 1024 + 1).read_to_end(&mut bytes).is_err() {
        return Outcome::Operational;
    }
    let result = if plan {
        provider.brew_multi_plan(release, sums, &bytes)
    } else {
        provider.verified_brew_multi(release, sums, &bytes)
    };
    match result {
        Ok(mut report) => {
            report["request_progress"] = serde_progress(&provider);
            println!("{report}");
        }
        Err(failure) => println!("{}", failed_scan_json(failure)),
    }
    Outcome::Partial
}

fn brew_multi_preview() -> Outcome {
    use std::io::Read;
    let stdin = std::io::stdin();
    if stdin.is_terminal() {
        return Outcome::Invalid;
    }
    let mut bytes = Vec::new();
    if stdin
        .lock()
        .take(512 * 1024 + 1)
        .read_to_end(&mut bytes)
        .is_err()
    {
        return Outcome::Operational;
    }
    match repotidy_core::winget::brew_multi_preview(&bytes) {
        Ok(report) => {
            println!("{report}");
            Outcome::Partial
        }
        Err(_) => Outcome::Invalid,
    }
}

fn package_preview(artifact: &Path, kind: &str) -> Outcome {
    use std::io::Read;
    let stdin = std::io::stdin();
    if !artifact.is_absolute() || stdin.is_terminal() {
        return Outcome::Invalid;
    }
    let mut bytes = Vec::new();
    if stdin
        .lock()
        .take(512 * 1024 + 1)
        .read_to_end(&mut bytes)
        .is_err()
    {
        return Outcome::Operational;
    }
    let result = match kind {
        "brew" => repotidy_core::winget::brew_update_preview(&bytes, artifact),
        "scoop" => repotidy_core::winget::scoop_update_preview(&bytes, artifact),
        "winget" => repotidy_core::winget::winget_preview(&bytes, artifact),
        _ => return Outcome::Invalid,
    };
    match result {
        Ok(report) => {
            println!("{report}");
            Outcome::Partial
        }
        Err(_) => Outcome::Invalid,
    }
}

fn package_target_session(
    path: &str,
    id: &str,
    branch: &str,
    file: &str,
    command: &str,
) -> Outcome {
    let Some(repo) = id
        .parse::<u64>()
        .ok()
        .and_then(|id| RepoId::new("github.com", id))
    else {
        return Outcome::Invalid;
    };
    if !valid_path(path) || !repotidy_core::forge_capture::valid_package_target(branch, file) {
        return Outcome::Invalid;
    }
    let provider = match connect_session() {
        Ok(provider) => provider,
        Err(outcome) => return outcome,
    };
    let result = match command {
        "package-presence" => provider.package_presence_report(&repo, path, branch, file),
        "package-history" => provider.package_history_report(&repo, path, branch, file),
        "package-first-add" => provider.package_first_add_report(&repo, path, branch, file),
        "package-target" => provider.package_target_report(&repo, path, branch, file),
        _ => return Outcome::Invalid,
    };
    match result {
        Ok(mut report) => {
            report["request_progress"] = serde_progress(&provider);
            println!("{report}");
        }
        Err(failure) => println!("{}", failed_scan_json(failure)),
    }
    Outcome::Partial
}

fn package_content_session(channel: &str, first: &str, second: &str) -> Outcome {
    let valid = match channel {
        "winget" => repotidy_core::winget::valid_package_version(first, second),
        "scoop" => repotidy_core::winget::valid_scoop_target(first, second),
        _ => false,
    };
    if !valid {
        return Outcome::Invalid;
    }
    let provider = match connect_session() {
        Ok(provider) => provider,
        Err(outcome) => return outcome,
    };
    let report = if channel == "winget" {
        provider.winget_content_report(first, second)
    } else {
        provider.scoop_report(first, second)
    };
    match report {
        Ok(mut report) => {
            report["request_progress"] = serde_progress(&provider);
            println!("{report}");
        }
        Err(failure) => println!("{}", failed_scan_json(failure)),
    }
    Outcome::Partial
}

fn reconcile_repository_session(kind: &str, id: &str, destination: &str) -> Outcome {
    let Some(source) = id
        .parse::<u64>()
        .ok()
        .and_then(|id| RepoId::new("github.com", id))
    else {
        return Outcome::Invalid;
    };
    if !valid_path(destination) {
        return Outcome::Invalid;
    }
    let provider = match connect_session() {
        Ok(provider) => provider,
        Err(outcome) => return outcome,
    };
    match provider.reconcile_repository_operation(&source, destination, kind == "fork") {
        Ok(mut report) => {
            report["request_progress"] = serde_progress(&provider);
            println!("{report}");
        }
        Err(failure) => println!("{}", failed_scan_json(failure)),
    }
    Outcome::Partial
}

fn reconcile_journal_session(
    kind: &str,
    id: &str,
    destination: &str,
    db: &str,
    nonce: &str,
    attempted: &str,
) -> Outcome {
    use repotidy_core::mutation_rehearsal::{ExternalAttempt, ReconciliationJournal};
    let Some(source) = id
        .parse::<u64>()
        .ok()
        .and_then(|id| RepoId::new("github.com", id))
    else {
        return Outcome::Invalid;
    };
    let Ok(attempted_at) = attempted.parse::<u64>() else {
        return Outcome::Invalid;
    };
    if !Path::new(db).is_absolute()
        || !ExternalAttempt::valid_arguments(destination, nonce, attempted_at)
    {
        return Outcome::Invalid;
    }
    let provider = match connect_session() {
        Ok(provider) => provider,
        Err(outcome) => return outcome,
    };
    let attempt = ExternalAttempt {
        scope: provider.scope(),
        source,
        destination: destination.to_owned(),
        fork: kind == "fork",
        nonce: nonce.to_owned(),
        attempted_at,
    };
    let Ok(mut journal) = ReconciliationJournal::open(Path::new(db)) else {
        return Outcome::Operational;
    };
    match journal.observe(&provider, &attempt) {
        Ok(mut report) => {
            report["request_progress"] = serde_progress(&provider);
            println!("{report}");
        }
        Err(failure) => println!("{}", failed_scan_json(failure)),
    }
    Outcome::Partial
}

fn transfer_preflight_session(path: &str, id: &str, owner: &str, name: &str) -> Outcome {
    let Some(repo) = id
        .parse::<u64>()
        .ok()
        .and_then(|id| RepoId::new("github.com", id))
    else {
        return Outcome::Invalid;
    };
    if !valid_path(path) || !repotidy_core::forge_capture::valid_transfer_target(owner, name) {
        return Outcome::Invalid;
    }
    let provider = match connect_session() {
        Ok(provider) => provider,
        Err(outcome) => return outcome,
    };
    match provider.transfer_preflight(&repo, path, owner, name) {
        Ok(mut report) => {
            report["request_progress"] = serde_progress(&provider);
            println!("{report}");
        }
        Err(failure) => println!("{}", failed_scan_json(failure)),
    }
    Outcome::Partial
}

fn winget_presence_session(package: &str, version: &str) -> Outcome {
    if !repotidy_core::winget::valid_package_version(package, version) {
        return Outcome::Invalid;
    }
    let provider = match connect_session() {
        Ok(provider) => provider,
        Err(outcome) => return outcome,
    };
    match provider.winget_presence_report(package, version) {
        Ok(mut report) => {
            report["request_progress"] = serde_progress(&provider);
            println!("{report}");
        }
        Err(failure) => println!("{}", failed_scan_json(failure)),
    }
    Outcome::Partial
}

fn manifest_session(package: &str, version: &str) -> Outcome {
    if !repotidy_core::winget::valid_package_version(package, version) {
        eprintln!("Invalid package or version.");
        return Outcome::Invalid;
    }
    let provider = match connect_session() {
        Ok(provider) => provider,
        Err(outcome) => return outcome,
    };
    match provider.winget_manifest(package, version) {
        Ok(observation) => {
            let mut output = observation.json();
            output["request_progress"] = serde_progress(&provider);
            println!("{output}");
            // Manifest presence never establishes publication or installation.
            Outcome::Partial
        }
        Err(failure) => {
            println!("{}", failed_scan_json(failure));
            Outcome::Partial
        }
    }
}

fn graphql_organizations() -> Outcome {
    let provider = match connect_session() {
        Ok(provider) => provider,
        Err(outcome) => return outcome,
    };
    let report = provider.graphql_organizations_report();
    println!("{report}");
    if report["completeness"] == "complete" {
        Outcome::Complete
    } else {
        Outcome::Partial
    }
}

fn graphql_scan(organization: Option<(&str, u64)>) -> Outcome {
    if organization.is_some_and(|(login, id)| id == 0 || !valid_path(&format!("{login}/repo"))) {
        return Outcome::Invalid;
    }
    let provider = match connect_session() {
        Ok(provider) => provider,
        Err(outcome) => return outcome,
    };
    let report = provider.graphql_inventory_report(organization, 100);
    println!("{report}");
    if report["completeness"] == "complete" {
        Outcome::Complete
    } else {
        Outcome::Partial
    }
}

fn cached_scan(path: &Path) -> Outcome {
    if !path.is_absolute() {
        return Outcome::Invalid;
    }
    let mut provider = match connect_session() {
        Ok(provider) => provider,
        Err(outcome) => return outcome,
    };
    match provider.cached_inventory_report(path) {
        Ok(report) => {
            println!("{report}");
            if report["completeness"] == "complete" {
                Outcome::Complete
            } else {
                Outcome::Partial
            }
        }
        Err(failure) => {
            println!("{}", failed_scan_json(failure));
            Outcome::Operational
        }
    }
}

fn scan_session(snapshot_db: Option<&Path>) -> Outcome {
    let provider = match connect_session() {
        Ok(provider) => provider,
        Err(outcome) => return outcome,
    };
    scan_provider(provider, snapshot_db)
}

fn checkpoint_scan(path: &Path, pages: &str, resume: bool) -> Outcome {
    let Ok(pages) = pages.parse::<usize>() else {
        return Outcome::Invalid;
    };
    if !(1..=100).contains(&pages) || !path.is_absolute() {
        return Outcome::Invalid;
    }
    let mut provider = match connect_session() {
        Ok(provider) => provider,
        Err(outcome) => return outcome,
    };
    let scope = provider.scope();
    let previous = if resume {
        match SnapshotStore::open_read_only(path).and_then(|db| db.latest(&scope)) {
            Ok(Some(snapshot))
                if snapshot.failure == Some(Failure::PageBudget)
                    && snapshot.pages > 0
                    && snapshot.pages <= 100 - pages =>
            {
                Some(snapshot)
            }
            Ok(_) => return Outcome::Invalid,
            Err(_) => return Outcome::Operational,
        }
    } else {
        None
    };
    let mut session = ScanSession::new(&mut provider, scope.clone());
    if let Some(snapshot) = previous {
        session.advance(snapshot.pages);
        if !session.prefix_matches(&scope, snapshot.pages, &snapshot.repositories) {
            let mut output = session.finish().json();
            output["completeness"] = "partial".into();
            output["checkpoint_replayed"] = false.into();
            output["checkpoint_warning"] = "saved_prefix_not_revalidated".into();
            output["request_progress"] = serde_progress(&provider);
            println!("{output}");
            return Outcome::Partial;
        }
    }
    session.advance(pages);
    let paused = session.is_paused();
    let result = session.finish();
    let mut output = result.json();
    output["checkpoint_replayed"] = resume.into();
    output["checkpoint_paused"] = paused.into();
    output["request_progress"] = serde_progress(&provider);
    let observed_at = output["observed_at_unix"].as_u64().unwrap_or(0);
    let snapshot = Snapshot::from_inventory(&result, observed_at);
    if paused || result.complete() {
        let stored = SnapshotStore::open(path).and_then(|mut db| db.record(&snapshot));
        if stored.is_err() {
            output["completeness"] = "partial".into();
            output["snapshot_storage"] = "failed".into();
            println!("{output}");
            return Outcome::Operational;
        }
        output["snapshot_storage"] = "recorded".into();
    } else {
        output["snapshot_storage"] = "not_recorded_provider_failure".into();
    }
    println!("{output}");
    if result.complete() {
        Outcome::Complete
    } else {
        Outcome::Partial
    }
}

fn scan_provider(mut provider: Github, snapshot_db: Option<&Path>) -> Outcome {
    let scope = provider.scope();
    let result = scan(&mut provider, scope, 100);
    let mut output = result.json();
    output["request_progress"] = serde_progress(&provider);
    if let Some(path) = snapshot_db {
        let observed_at = output["observed_at_unix"].as_u64().unwrap_or(0);
        let snapshot = Snapshot::from_inventory(&result, observed_at);
        let stored = SnapshotStore::open(path).and_then(|mut db| db.record(&snapshot));
        if stored.is_err() {
            eprintln!("Snapshot storage failed; live result has not been persisted.");
            output["completeness"] = "partial".into();
            output["snapshot_storage"] = "failed".into();
            println!("{output}");
            return Outcome::Operational;
        }
        output["snapshot_storage"] = "recorded".into();
    }
    println!("{output}");
    if result.complete() {
        Outcome::Complete
    } else {
        Outcome::Partial
    }
}

fn dependency_session(path: &str, id: &str, members: Option<usize>) -> Outcome {
    let Some(target) = id
        .parse::<u64>()
        .ok()
        .and_then(|id| RepoId::new("github.com", id))
    else {
        return Outcome::Invalid;
    };
    if !valid_path(path) {
        return Outcome::Invalid;
    }
    let provider = match connect_session() {
        Ok(provider) => provider,
        Err(outcome) => return outcome,
    };
    let observation = match members {
        Some(n) => {
            repotidy_core::deep_scan::network_json(&provider.network_observation(&target, path, n))
        }
        None => repotidy_core::deep_scan::deep_json(&provider.deep_observation(&target, path)),
    };
    let mut output = observation;
    output["request_progress"] = serde_progress(&provider);
    println!("{output}");
    Outcome::Partial
}

fn serde_progress(provider: &Github) -> repotidy_core::github::ProgressJson {
    provider.request_progress_json()
}

fn release_verify_asset(
    path: &str,
    repo: &str,
    release: &str,
    asset: &str,
    name: &str,
    files: (&str, &str),
) -> Outcome {
    let Some(repo) = repo
        .parse::<u64>()
        .ok()
        .and_then(|id| RepoId::new("github.com", id))
    else {
        return Outcome::Invalid;
    };
    let (Ok(release), Ok(asset)) = (release.parse::<u64>(), asset.parse::<u64>()) else {
        return Outcome::Invalid;
    };
    let files = (Path::new(files.0), Path::new(files.1));
    if !valid_path(path)
        || release == 0
        || asset == 0
        || !repotidy_core::forge_capture::valid_release_asset_name(name)
        || !files.0.is_absolute()
        || !files.1.is_absolute()
        || files.0 == files.1
    {
        return Outcome::Invalid;
    }
    let provider = match connect_session() {
        Ok(provider) => provider,
        Err(outcome) => return outcome,
    };
    match provider.release_asset_report(&repo, path, release, asset, name, files) {
        Ok(mut report) => {
            report["request_progress"] = serde_progress(&provider);
            println!("{report}");
        }
        Err(failure) => println!("{}", failed_scan_json(failure)),
    }
    Outcome::Partial
}

fn sync_release(config: &Path, db: &Path) -> Outcome {
    use repotidy_core::obligations::{ReleaseStore, ReleaseSyncRequest};
    use std::io::Read;

    if !config.is_absolute() || !db.is_absolute() {
        return Outcome::Invalid;
    }
    if std::env::var_os("GITHUB_ACTIONS").is_some() {
        return Outcome::Blocked;
    }
    let Ok(meta) = std::fs::symlink_metadata(config) else {
        return Outcome::Operational;
    };
    if !meta.is_file() || meta.file_type().is_symlink() || meta.len() > 65536 {
        return Outcome::Invalid;
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if meta.file_attributes() & 0x400 != 0 {
            return Outcome::Invalid;
        }
    }
    let Ok(file) = std::fs::File::open(config) else {
        return Outcome::Operational;
    };
    let mut bytes = Vec::new();
    if file.take(65537).read_to_end(&mut bytes).is_err() || bytes.len() > 65536 {
        return Outcome::Invalid;
    }
    let Some(request) = ReleaseSyncRequest::parse(&bytes) else {
        return Outcome::Invalid;
    };
    let provider = match connect_session() {
        Ok(provider) => provider,
        Err(outcome) => return outcome,
    };
    match ReleaseStore::sync_all(db, &provider, &request) {
        Ok(mut report) => {
            report["request_progress"] = serde_progress(&provider);
            println!("{report}");
        }
        Err(failure) => println!("{}", failed_scan_json(failure)),
    }
    Outcome::Partial
}

fn observe_github_release(args: [&str; 8], db: &str) -> Outcome {
    use repotidy_core::obligations::{Arch, Artifact, GithubReleaseRequest, ReleaseStore};
    let [path, repo, release, asset, name, tag, arch, sha] = args;
    let Some(product) = repo
        .parse::<u64>()
        .ok()
        .and_then(|id| RepoId::new("github.com", id))
    else {
        return Outcome::Invalid;
    };
    let (Ok(release_id), Ok(asset_id)) = (release.parse::<u64>(), asset.parse::<u64>()) else {
        return Outcome::Invalid;
    };
    let arch = match arch {
        "x64" => Arch::X64,
        "arm64" => Arch::Arm64,
        "universal" => Arch::Universal,
        _ => return Outcome::Invalid,
    };
    let request = GithubReleaseRequest {
        product,
        path: path.to_owned(),
        release_id,
        asset_id,
        asset_name: name.to_owned(),
        tag: tag.to_owned(),
        expected: Artifact {
            arch,
            sha256: sha.to_owned(),
        },
    };
    if !Path::new(db).is_absolute() || !request.valid() {
        return Outcome::Invalid;
    }
    let provider = match connect_session() {
        Ok(provider) => provider,
        Err(outcome) => return outcome,
    };
    match ReleaseStore::acquire_github(Path::new(db), &provider, &request) {
        Ok(mut report) => {
            report["request_progress"] = serde_progress(&provider);
            println!("{report}");
        }
        Err(failure) => println!("{}", failed_scan_json(failure)),
    }
    Outcome::Partial
}

fn observe_scoop_release(args: [&str; 7], db: &str) -> Outcome {
    use repotidy_core::obligations::{Arch, Artifact, ReleaseStore, ScoopReleaseRequest};
    let [path, repo, bucket, package, version, arch, sha] = args;
    let Some(product) = repo
        .parse::<u64>()
        .ok()
        .and_then(|id| RepoId::new("github.com", id))
    else {
        return Outcome::Invalid;
    };
    let arch = match arch {
        "x64" => Arch::X64,
        "arm64" => Arch::Arm64,
        _ => return Outcome::Invalid,
    };
    let request = ScoopReleaseRequest {
        product,
        path: path.to_owned(),
        bucket: bucket.to_owned(),
        package: package.to_owned(),
        version: version.to_owned(),
        expected: Artifact {
            arch,
            sha256: sha.to_owned(),
        },
    };
    if !Path::new(db).is_absolute() || !request.valid() {
        return Outcome::Invalid;
    }
    let provider = match connect_session() {
        Ok(provider) => provider,
        Err(outcome) => return outcome,
    };
    match ReleaseStore::acquire_scoop(Path::new(db), &provider, &request) {
        Ok(mut report) => {
            report["request_progress"] = serde_progress(&provider);
            println!("{report}");
        }
        Err(failure) => println!("{}", failed_scan_json(failure)),
    }
    Outcome::Partial
}

fn observe_winget_release(args: [&str; 6], db: &str) -> Outcome {
    use repotidy_core::obligations::{Arch, Artifact, ReleaseStore, WingetReleaseRequest};
    let [path, repo, package, version, arch, sha] = args;
    let Some(product) = repo
        .parse::<u64>()
        .ok()
        .and_then(|id| RepoId::new("github.com", id))
    else {
        return Outcome::Invalid;
    };
    let arch = match arch {
        "x64" => Arch::X64,
        "arm64" => Arch::Arm64,
        "universal" => Arch::Universal,
        _ => return Outcome::Invalid,
    };
    let request = WingetReleaseRequest {
        product,
        path: path.to_owned(),
        package: package.to_owned(),
        version: version.to_owned(),
        expected: Artifact {
            arch,
            sha256: sha.to_owned(),
        },
    };
    if !Path::new(db).is_absolute() || !request.valid() {
        return Outcome::Invalid;
    }
    let provider = match connect_session() {
        Ok(provider) => provider,
        Err(outcome) => return outcome,
    };
    match ReleaseStore::acquire_winget(Path::new(db), &provider, &request) {
        Ok(mut report) => {
            report["request_progress"] = serde_progress(&provider);
            println!("{report}");
        }
        Err(failure) => println!("{}", failed_scan_json(failure)),
    }
    Outcome::Partial
}

fn observe_crate_release(args: [&str; 6], db: &str) -> Outcome {
    use repotidy_core::obligations::{CrateReleaseRequest, ReleaseStore};
    let [repo, package, version, sha, actor, selection] = args;
    let id = |value: &str| {
        value
            .parse::<u64>()
            .ok()
            .and_then(|id| RepoId::new("github.com", id))
    };
    let (Some(product), Some(actor), Ok(selection)) =
        (id(repo), id(actor), selection.parse::<u64>())
    else {
        return Outcome::Invalid;
    };
    let scope = Scope { actor, selection };
    let request = CrateReleaseRequest {
        product,
        package: package.to_owned(),
        version: version.to_owned(),
        expected_sha256: sha.to_owned(),
    };
    if selection == 0 || !Path::new(db).is_absolute() || !request.valid() {
        return Outcome::Invalid;
    }
    if std::env::var_os("GITHUB_ACTIONS").is_some() {
        return Outcome::Blocked;
    }
    match ReleaseStore::acquire_crate(Path::new(db), &scope, &request) {
        Ok(report) => println!("{report}"),
        Err(failure) => println!("{}", failed_scan_json(failure)),
    }
    Outcome::Partial
}

fn observe_brew_release(args: [&str; 9], db: &str) -> Outcome {
    use repotidy_core::obligations::{Arch, Artifact, BrewReleaseRequest, ReleaseStore};
    let [path, repo, tap_path, tap, branch, file, version, arch, sha] = args;
    let id = |value: &str| {
        value
            .parse::<u64>()
            .ok()
            .and_then(|id| RepoId::new("github.com", id))
    };
    let (Some(product), Some(tap)) = (id(repo), id(tap)) else {
        return Outcome::Invalid;
    };
    let arch = match arch {
        "x64" => Arch::X64,
        "arm64" => Arch::Arm64,
        "universal" => Arch::Universal,
        _ => return Outcome::Invalid,
    };
    let request = BrewReleaseRequest {
        product,
        path: path.to_owned(),
        tap,
        tap_path: tap_path.to_owned(),
        branch: branch.to_owned(),
        file: file.to_owned(),
        version: version.to_owned(),
        expected: Artifact {
            arch,
            sha256: sha.to_owned(),
        },
    };
    if !Path::new(db).is_absolute() || !request.valid() {
        return Outcome::Invalid;
    }
    let provider = match connect_session() {
        Ok(provider) => provider,
        Err(outcome) => return outcome,
    };
    match ReleaseStore::acquire_brew(Path::new(db), &provider, &request) {
        Ok(mut report) => {
            report["request_progress"] = serde_progress(&provider);
            println!("{report}");
        }
        Err(failure) => println!("{}", failed_scan_json(failure)),
    }
    Outcome::Partial
}

fn release_inspect(path: &str, repo: &str, release: &str) -> Outcome {
    let Some(repo) = repo
        .parse::<u64>()
        .ok()
        .and_then(|id| RepoId::new("github.com", id))
    else {
        return Outcome::Invalid;
    };
    let Ok(release) = release.parse::<u64>() else {
        return Outcome::Invalid;
    };
    if !valid_path(path) || release == 0 {
        return Outcome::Invalid;
    }
    let provider = match connect_session() {
        Ok(provider) => provider,
        Err(outcome) => return outcome,
    };
    match provider.release_report(&repo, path, release) {
        Ok(mut report) => {
            report["request_progress"] = serde_progress(&provider);
            println!("{report}");
        }
        Err(failure) => println!("{}", failed_scan_json(failure)),
    }
    Outcome::Partial
}

fn release_history(path: &Path, actor: &str, selection: &str, record: bool) -> Outcome {
    use repotidy_core::obligations::{manual_report, ReleaseStore};
    use std::io::Read;
    let Some(actor) = actor
        .parse::<u64>()
        .ok()
        .and_then(|id| RepoId::new("github.com", id))
    else {
        return Outcome::Invalid;
    };
    let Ok(selection) = selection.parse::<u64>() else {
        return Outcome::Invalid;
    };
    if selection == 0 {
        return Outcome::Invalid;
    }
    let scope = Scope { actor, selection };
    if record {
        let stdin = std::io::stdin();
        if stdin.is_terminal() {
            return Outcome::Invalid;
        }
        let mut bytes = Vec::new();
        if stdin
            .lock()
            .take(1024 * 1024 + 1)
            .read_to_end(&mut bytes)
            .is_err()
        {
            return Outcome::Operational;
        }
        let Some(report) = manual_report(&bytes) else {
            return Outcome::Invalid;
        };
        if ReleaseStore::open(path)
            .and_then(|mut store| store.record(&scope, &bytes))
            .is_err()
        {
            return Outcome::Operational;
        }
        println!("{report}");
    } else {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        match ReleaseStore::open_read_only(path).and_then(|store| store.queue(&scope, now)) {
            Ok(report) => println!("{report}"),
            Err(_) => return Outcome::Operational,
        }
    }
    Outcome::Partial
}

fn release_status() -> Outcome {
    use std::io::Read;
    let stdin = std::io::stdin();
    if stdin.is_terminal() {
        return Outcome::Invalid;
    }
    let mut bytes = Vec::new();
    if stdin
        .lock()
        .take(1024 * 1024 + 1)
        .read_to_end(&mut bytes)
        .is_err()
    {
        return Outcome::Operational;
    }
    match repotidy_core::obligations::manual_report(&bytes) {
        Some(report) => {
            println!("{report}");
            Outcome::Partial
        }
        None => Outcome::Invalid,
    }
}

fn guideline_session(path: &str, id: &str, commit: &str, document: &str) -> Outcome {
    let Some(repo) = id
        .parse::<u64>()
        .ok()
        .and_then(|id| RepoId::new("github.com", id))
    else {
        return Outcome::Invalid;
    };
    if !valid_path(path) || !repotidy_core::forge_capture::valid_guideline(commit, document) {
        return Outcome::Invalid;
    }
    let provider = match connect_session() {
        Ok(provider) => provider,
        Err(outcome) => return outcome,
    };
    match provider.guideline_report(&repo, path, commit, document) {
        Ok(mut report) => {
            report["request_progress"] = serde_progress(&provider);
            println!("{report}");
        }
        Err(failure) => println!("{}", failed_scan_json(failure)),
    }
    Outcome::Partial
}

fn knowledge_recheck(path: &Path, host: &str, id: &str, name: &str, revision: &str) -> Outcome {
    use repotidy_core::ledger::Ledger;
    use std::io::Read;
    let Some(id) = id.parse::<u64>().ok().and_then(|id| RepoId::new(host, id)) else {
        return Outcome::Invalid;
    };
    let Ok(revision) = revision.parse::<u32>() else {
        return Outcome::Invalid;
    };
    let stdin = std::io::stdin();
    if stdin.is_terminal() || host != id.host() || revision == 0 || name.is_empty() {
        return Outcome::Invalid;
    }
    let mut bytes = Vec::new();
    if stdin
        .lock()
        .take(64 * 1024 + 1)
        .read_to_end(&mut bytes)
        .is_err()
    {
        return Outcome::Operational;
    }
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    match Ledger::open_read_only(path) {
        Ok(ledger) => match ledger.eligibility_recheck(&id, name, revision, &bytes, now) {
            Ok(report) => println!("{report}"),
            Err(_) => return Outcome::Invalid,
        },
        Err(_) => return Outcome::Operational,
    }
    Outcome::Partial
}

fn knowledge_list(path: &Path) -> Outcome {
    use repotidy_core::ledger::Ledger;
    match Ledger::open_read_only(path).and_then(|ledger| ledger.knowledge_index()) {
        Ok(report) => {
            println!("{report}");
            Outcome::Partial
        }
        Err(_) => Outcome::Operational,
    }
}

fn knowledge_show(path: &Path, host: &str, id: &str, name: &str, revision: &str) -> Outcome {
    use repotidy_core::ledger::Ledger;
    let Some(id) = id.parse::<u64>().ok().and_then(|id| RepoId::new(host, id)) else {
        return Outcome::Invalid;
    };
    let Ok(revision) = revision.parse::<u32>() else {
        return Outcome::Invalid;
    };
    if id.host() != host || revision == 0 || name.is_empty() || name.len() > 128 {
        return Outcome::Invalid;
    }
    match Ledger::open_read_only(path)
        .and_then(|ledger| ledger.knowledge_recipe(&id, name, revision))
    {
        Ok(report) => {
            println!("{report}");
            Outcome::Partial
        }
        Err(_) => Outcome::Operational,
    }
}

fn knowledge_export(path: &Path, host: &str, id: &str, name: &str, revision: &str) -> Outcome {
    use repotidy_core::ledger::Ledger;
    let Some(id) = id.parse::<u64>().ok().and_then(|id| RepoId::new(host, id)) else {
        return Outcome::Invalid;
    };
    let Ok(revision) = revision.parse::<u32>() else {
        return Outcome::Invalid;
    };
    if id.host() != host || revision == 0 || name.is_empty() || name.len() > 128 {
        return Outcome::Invalid;
    }
    match Ledger::open_read_only(path)
        .and_then(|ledger| ledger.export_recipe(&id, name, revision))
        .and_then(|recipe| recipe.json())
    {
        Ok(json) => {
            println!("{json}");
            Outcome::Complete
        }
        Err(_) => Outcome::Operational,
    }
}

fn knowledge_export_ledger(source: &Path, destination: &Path) -> Outcome {
    use repotidy_core::ledger::Ledger;
    match Ledger::open_read_only(source)
        .and_then(|ledger| ledger.export_portable())
        .and_then(|portable| portable.write_private(destination))
    {
        Ok(()) => Outcome::Complete,
        Err(_) => Outcome::Operational,
    }
}

fn knowledge_restore_ledger(destination: &Path) -> Outcome {
    use repotidy_core::ledger::{PortableLedger, MAX_PORTABLE_LEDGER};
    use std::io::Read;
    if std::io::stdin().is_terminal() || !destination.is_absolute() {
        return Outcome::Invalid;
    }
    let mut bytes = Vec::new();
    if std::io::stdin()
        .lock()
        .take(MAX_PORTABLE_LEDGER as u64 + 1)
        .read_to_end(&mut bytes)
        .is_err()
    {
        return Outcome::Operational;
    }
    let Ok(portable) = PortableLedger::parse(&bytes) else {
        return Outcome::Invalid;
    };
    match portable.restore_new(destination) {
        Ok(()) => Outcome::Complete,
        Err(_) => Outcome::Operational,
    }
}

fn knowledge_import(path: &Path) -> Outcome {
    use repotidy_core::ledger::{Ledger, PortableRecipe};
    use std::io::Read;
    let stdin = std::io::stdin();
    if stdin.is_terminal() {
        return Outcome::Invalid;
    }
    let mut bytes = Vec::new();
    if stdin
        .lock()
        .take(512 * 1024 + 1)
        .read_to_end(&mut bytes)
        .is_err()
    {
        return Outcome::Operational;
    }
    let Ok(recipe) = PortableRecipe::parse(&bytes) else {
        return Outcome::Invalid;
    };
    match Ledger::import_recipe(path, &recipe) {
        Ok(()) => Outcome::Complete,
        Err(_) => Outcome::Operational,
    }
}

fn verify_ledger(path: &Path, bytes: &str, sha: &str) -> Outcome {
    use repotidy_core::backup::ArtifactDigest;
    use repotidy_core::ledger::Ledger;
    let Ok(bytes) = bytes.parse::<u64>() else {
        return Outcome::Invalid;
    };
    const MAX: u64 = 1024 * 1024 * 1024;
    if bytes == 0
        || bytes > MAX
        || sha.len() != 64
        || !sha
            .bytes()
            .all(|b| b.is_ascii_digit() || matches!(b, b'a'..=b'f'))
    {
        return Outcome::Invalid;
    }
    let expected = ArtifactDigest {
        bytes,
        sha256: sha.to_owned(),
    };
    if Ledger::verify_backup(path, &expected, MAX).is_err() {
        return Outcome::Operational;
    }
    println!(
        r#"{{"schema_version":1,"ledger_verified":true,"complete_backup":false,"remote_mutation":false}}"#
    );
    Outcome::Partial
}

fn retention_preview() -> Outcome {
    use std::io::Read;
    let stdin = std::io::stdin();
    if stdin.is_terminal() {
        return Outcome::Invalid;
    }
    let mut bytes = Vec::new();
    if stdin
        .lock()
        .take(512 * 1024 + 1)
        .read_to_end(&mut bytes)
        .is_err()
    {
        return Outcome::Operational;
    }
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    match repotidy_core::retention::manual_preview(&bytes, now) {
        Some(report) => {
            println!("{report}");
            Outcome::Partial
        }
        None => Outcome::Invalid,
    }
}

fn imported_git_report(worktrees: bool) -> Outcome {
    use repotidy_core::git_evidence::{status_report, worktrees_report};
    use std::io::Read;
    let stdin = std::io::stdin();
    if stdin.is_terminal() {
        return Outcome::Invalid;
    }
    let mut bytes = Vec::new();
    if stdin
        .lock()
        .take(16 * 1024 * 1024 + 1)
        .read_to_end(&mut bytes)
        .is_err()
    {
        return Outcome::Operational;
    }
    let report = if worktrees {
        worktrees_report(&bytes)
    } else {
        status_report(&bytes)
    };
    match report {
        Ok(report) => {
            println!("{report}");
            Outcome::Partial
        }
        Err(_) => Outcome::Invalid,
    }
}

fn backup_journal(snapshot: &str, scratch: &str) -> Outcome {
    let Some(id) = repotidy_core::recovery_export::snapshot_id(snapshot) else {
        return Outcome::Invalid;
    };
    if !Path::new(scratch).is_absolute() {
        return Outcome::Invalid;
    }
    match repotidy_core::backup_transaction::capture_journal_report(id, Path::new(scratch)) {
        Ok(report) => {
            println!("{report}");
            Outcome::Partial
        }
        Err(_) => Outcome::Operational,
    }
}

fn backup_roots_allowed(scratch: &Path, output: Option<&Path>) -> bool {
    let allowed = repotidy_core::private_root::backup_root_allowed(scratch)
        && output.is_none_or(|path| {
            path.parent()
                .is_some_and(repotidy_core::private_root::backup_root_allowed)
        });
    if !allowed {
        eprintln!("Backup blocked: Windows scratch/output parent ACL is not verified private.");
    }
    allowed
}

fn capture_release(
    snapshot: &str,
    paths: (&str, &str, &str),
    target: (&str, &str, &str),
) -> Outcome {
    use repotidy_core::backup_stream::StreamError;
    let Some(snapshot) = repotidy_core::recovery_export::snapshot_id(snapshot) else {
        return Outcome::Invalid;
    };
    let (path, id, release) = target;
    let Some(repo) = id
        .parse::<u64>()
        .ok()
        .and_then(|id| RepoId::new("github.com", id))
    else {
        return Outcome::Invalid;
    };
    let Ok(release) = release.parse::<u64>() else {
        return Outcome::Invalid;
    };
    let paths = (Path::new(paths.0), Path::new(paths.1), Path::new(paths.2));
    if release == 0
        || !valid_path(path)
        || [paths.0, paths.1, paths.2].iter().any(|p| !p.is_absolute())
    {
        return Outcome::Invalid;
    }
    if !backup_roots_allowed(paths.1, Some(paths.0)) {
        return Outcome::Blocked;
    }
    let provider = match connect_session() {
        Ok(provider) => provider,
        Err(outcome) => return outcome,
    };
    let Ok(store) = NativeStore::open() else {
        return Outcome::Blocked;
    };
    match repotidy_core::backup_transaction::capture_release_report(
        snapshot,
        paths,
        (&provider, &repo, path, release),
        |id, key| {
            store
                .save_recovery_key(id, key)
                .map_err(|_| StreamError::Recovery)
        },
        |id| {
            store
                .load_recovery_key(id)
                .map_err(|_| StreamError::Recovery)
        },
    ) {
        Ok(report) => {
            println!("{report}");
            Outcome::Partial
        }
        Err(_) => Outcome::Operational,
    }
}

fn capture_provider_backup(
    snapshot: &str,
    paths: (&str, &str, &str),
    target: (&str, &str),
    kind: &str,
) -> Outcome {
    use repotidy_core::backup_stream::StreamError;
    let Some(snapshot) = repotidy_core::recovery_export::snapshot_id(snapshot) else {
        return Outcome::Invalid;
    };
    let (path, id) = target;
    let Some(repo) = id
        .parse::<u64>()
        .ok()
        .and_then(|id| RepoId::new("github.com", id))
    else {
        return Outcome::Invalid;
    };
    let paths = (Path::new(paths.0), Path::new(paths.1), Path::new(paths.2));
    if !valid_path(path) || [paths.0, paths.1, paths.2].iter().any(|p| !p.is_absolute()) {
        return Outcome::Invalid;
    }
    if !backup_roots_allowed(paths.1, Some(paths.0)) {
        return Outcome::Blocked;
    }
    let provider = match connect_session() {
        Ok(provider) => provider,
        Err(outcome) => return outcome,
    };
    let Ok(store) = NativeStore::open() else {
        return Outcome::Blocked;
    };
    let save = |id: &[u8; 32], key: &[u8; 32]| {
        store
            .save_recovery_key(id, key)
            .map_err(|_| StreamError::Recovery)
    };
    let load = |id: &[u8; 32]| {
        store
            .load_recovery_key(id)
            .map_err(|_| StreamError::Recovery)
    };
    let result = if kind == "capture-forge" {
        repotidy_core::backup_transaction::capture_forge_report(
            snapshot,
            paths,
            (&provider, &repo, path),
            save,
            load,
        )
    } else {
        repotidy_core::backup_transaction::capture_remote_git_report(
            snapshot,
            paths,
            (
                &provider,
                &repo,
                path,
                kind == "capture-remote-wiki",
                kind == "capture-remote-lfs",
            ),
            save,
            load,
        )
    };
    match result {
        Ok(report) => {
            println!("{report}");
            Outcome::Partial
        }
        Err(_) => Outcome::Operational,
    }
}

fn capture_native(snapshot: &str, destination: &str, scratch: &str, git: &str) -> Outcome {
    use repotidy_core::backup_stream::StreamError;
    use std::io::Read;
    let Some(snapshot) = repotidy_core::recovery_export::snapshot_id(snapshot) else {
        return Outcome::Invalid;
    };
    let paths = (Path::new(destination), Path::new(scratch), Path::new(git));
    let stdin = std::io::stdin();
    if stdin.is_terminal()
        || !paths.0.is_absolute()
        || !paths.1.is_absolute()
        || !paths.2.is_absolute()
    {
        return Outcome::Invalid;
    }
    if std::env::var_os("GITHUB_ACTIONS").is_some() {
        return Outcome::Blocked;
    }
    if !backup_roots_allowed(paths.1, Some(paths.0)) {
        return Outcome::Blocked;
    }
    let mut bytes = Vec::new();
    if stdin
        .lock()
        .take(64 * 1024 + 1)
        .read_to_end(&mut bytes)
        .is_err()
    {
        return Outcome::Operational;
    }
    let Ok(store) = NativeStore::open() else {
        return Outcome::Blocked;
    };
    let save = |id: &[u8; 32], key: &[u8; 32]| {
        store
            .save_recovery_key(id, key)
            .map_err(|_| StreamError::Recovery)
    };
    let load = |id: &[u8; 32]| {
        store
            .load_recovery_key(id)
            .map_err(|_| StreamError::Recovery)
    };
    match repotidy_core::backup_transaction::capture_rehearsed_report(
        snapshot, paths, &bytes, save, load,
    ) {
        Ok(report) => {
            println!("{report}");
            Outcome::Partial
        }
        Err(_) => {
            eprintln!("Capture or rehearsal failed; inspect the destination and recovery keys before retrying.");
            Outcome::Operational
        }
    }
}

fn export_portable(
    snapshot: &str,
    capture: &str,
    scratch: &str,
    git: &str,
    package: &str,
) -> Outcome {
    use repotidy_core::backup_stream::StreamError;
    use repotidy_core::recovery_export::{export_portable_report, snapshot_id};
    let Some(snapshot) = snapshot_id(snapshot) else {
        return Outcome::Invalid;
    };
    let stdin = std::io::stdin();
    if stdin.is_terminal()
        || [capture, scratch, git, package]
            .iter()
            .any(|path| !Path::new(path).is_absolute())
    {
        return Outcome::Invalid;
    }
    if std::env::var_os("GITHUB_ACTIONS").is_some() {
        return Outcome::Blocked;
    }
    if !backup_roots_allowed(Path::new(scratch), Some(Path::new(package))) {
        return Outcome::Blocked;
    }
    let Ok(store) = NativeStore::open() else {
        return Outcome::Blocked;
    };
    let paths = (
        Path::new(capture),
        Path::new(scratch),
        Path::new(git),
        Path::new(package),
    );
    match export_portable_report(snapshot, paths, stdin.lock(), |id| {
        store
            .load_recovery_key(id)
            .map_err(|_| StreamError::Recovery)
    }) {
        Ok(report) => {
            println!("{report}");
            Outcome::Partial
        }
        Err(_) => {
            eprintln!("Export failed; inspect the destination before retrying.");
            Outcome::Operational
        }
    }
}

fn portable_rehearsal(
    snapshot: &str,
    capture: &str,
    scratch: &str,
    git: &str,
    package: &str,
    expected_binding: Option<&str>,
) -> Outcome {
    use repotidy_core::recovery_export::{
        portable_rehearsal_pinned, portable_rehearsal_report, snapshot_id,
    };
    if expected_binding.is_some_and(|binding| snapshot_id(binding).is_none()) {
        return Outcome::Invalid;
    }
    let Some(snapshot) = snapshot_id(snapshot) else {
        return Outcome::Invalid;
    };
    let stdin = std::io::stdin();
    if stdin.is_terminal()
        || [capture, scratch, git, package]
            .iter()
            .any(|path| !Path::new(path).is_absolute())
    {
        return Outcome::Invalid;
    }
    if std::env::var_os("GITHUB_ACTIONS").is_some() {
        return Outcome::Blocked;
    }
    if !backup_roots_allowed(Path::new(scratch), None) {
        return Outcome::Blocked;
    }
    let result = if let Some(binding) = expected_binding {
        portable_rehearsal_pinned(
            snapshot,
            Path::new(capture),
            Path::new(scratch),
            Path::new(git),
            Path::new(package),
            binding,
            stdin.lock(),
        )
    } else {
        portable_rehearsal_report(
            snapshot,
            Path::new(capture),
            Path::new(scratch),
            Path::new(git),
            Path::new(package),
            stdin.lock(),
        )
    };
    match result {
        Ok(report) => {
            println!("{report}");
            Outcome::Partial
        }
        Err(_) => Outcome::Operational,
    }
}

fn rehearse_bundle(git: &Path, capture: &Path, scratch: &Path) -> Outcome {
    if !git.is_absolute() || !capture.is_absolute() || !scratch.is_absolute() {
        return Outcome::Invalid;
    }
    if !backup_roots_allowed(scratch, None) {
        return Outcome::Blocked;
    }
    match repotidy_core::git_capture::rehearsal_report(git, capture, scratch) {
        Ok(report) => {
            println!("{report}");
            Outcome::Partial
        }
        Err(repotidy_core::git_capture::CaptureError::GitFailed(step, code)) => {
            eprintln!("Git rehearsal failed at {step:?}; exit status: {code:?}");
            Outcome::Operational
        }
        Err(_) => Outcome::Operational,
    }
}

fn discover_registered() -> Outcome {
    use std::io::Read;
    let stdin = std::io::stdin();
    if stdin.is_terminal() {
        return Outcome::Invalid;
    }
    let mut bytes = Vec::new();
    if stdin
        .lock()
        .take(64 * 1024 + 1)
        .read_to_end(&mut bytes)
        .is_err()
    {
        return Outcome::Operational;
    }
    match repotidy_core::discovery::registered_report(&bytes) {
        Some(report) => {
            println!("{report}");
            Outcome::Partial
        }
        None => Outcome::Invalid,
    }
}

fn discover_root(root: &str, depth: &str, limit: &str) -> Outcome {
    let (Ok(depth), Ok(limit)) = (depth.parse::<usize>(), limit.parse::<usize>()) else {
        return Outcome::Invalid;
    };
    let root = Path::new(root);
    if !root.is_absolute()
        || root.parent().is_none()
        || depth > 32
        || !(1..=100000).contains(&limit)
    {
        return Outcome::Invalid;
    }
    let report = repotidy_core::discovery::discover(root, &[], depth, limit);
    println!("{}", report.json());
    Outcome::Partial
}

fn preference_scope(actor: &str, selection: &str) -> Option<Scope> {
    let actor = RepoId::new("github.com", actor.parse().ok()?)?;
    let selection = selection.parse().ok()?;
    (selection > 0).then_some(Scope { actor, selection })
}

fn preferences_record(path: &Path, actor: &str, selection: &str) -> Outcome {
    use repotidy_core::snapshots::{PreferenceStore, Preferences};
    use std::io::Read;
    let Some(scope) = preference_scope(actor, selection) else {
        return Outcome::Invalid;
    };
    let stdin = std::io::stdin();
    if stdin.is_terminal() {
        return Outcome::Invalid;
    }
    let mut bytes = Vec::new();
    if stdin
        .lock()
        .take(512 * 1024 + 1)
        .read_to_end(&mut bytes)
        .is_err()
    {
        return Outcome::Operational;
    }
    if Preferences::parse(&scope, &bytes).is_err() {
        return Outcome::Invalid;
    }
    match PreferenceStore::open(path).and_then(|mut store| store.record(&scope, &bytes)) {
        Ok(revision) => println!(
            r#"{{"schema_version":1,"revision":{revision},"live_authority":false,"remote_mutation":false}}"#
        ),
        Err(_) => return Outcome::Operational,
    }
    Outcome::Partial
}

fn inventory_view(db: &Path, prefs: &Path, actor: &str, selection: &str) -> Outcome {
    use repotidy_core::snapshots::PreferenceStore;
    let Some(scope) = preference_scope(actor, selection) else {
        return Outcome::Invalid;
    };
    let snapshot = match SnapshotStore::open_read_only(db).and_then(|store| store.latest(&scope)) {
        Ok(Some(snapshot)) => snapshot,
        Ok(None) => return Outcome::Partial,
        Err(_) => return Outcome::Operational,
    };
    let preferences =
        match PreferenceStore::open_read_only(prefs).and_then(|store| store.latest(&scope)) {
            Ok(Some(value)) => value,
            Ok(None) => return Outcome::Partial,
            Err(_) => return Outcome::Operational,
        };
    match preferences.view(&snapshot) {
        Ok(report) => println!("{report}"),
        Err(_) => return Outcome::Operational,
    }
    Outcome::Partial
}

// Explicit user-managed preference. No default path lookup or automatic writes.
fn read_tui_theme(path: &Path) -> Result<String, Outcome> {
    use std::io::Read;
    const LIMIT: u64 = 16;
    if !path.is_absolute() {
        return Err(Outcome::Invalid);
    }
    let meta = std::fs::symlink_metadata(path).map_err(|_| Outcome::Operational)?;
    if !meta.is_file() || meta.file_type().is_symlink() || meta.len() > LIMIT {
        return Err(Outcome::Invalid);
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if meta.file_attributes() & 0x400 != 0 {
            return Err(Outcome::Invalid);
        }
    }
    let file = std::fs::File::open(path).map_err(|_| Outcome::Operational)?;
    let mut bytes = Vec::new();
    file.take(LIMIT + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| Outcome::Operational)?;
    if bytes.len() as u64 > LIMIT {
        return Err(Outcome::Invalid);
    }
    let text = std::str::from_utf8(&bytes).map_err(|_| Outcome::Invalid)?;
    match text.trim() {
        "auto" | "dark" | "lite" | "light" => Ok(text.trim().to_owned()),
        _ => Err(Outcome::Invalid),
    }
}

fn tui_command(args: &[&str]) -> Outcome {
    use repotidy_core::tui::{render_text, run, run_live, run_live_on_focus, Dashboard};
    let (selection, mut rest) = match args {
        ["--demo", rest @ ..] => (None, rest),
        ["--db", path, "--actor", actor, "--selection", selection, rest @ ..]
            if !path.is_empty() =>
        {
            let Some(scope) = preference_scope(actor, selection) else {
                return Outcome::Invalid;
            };
            (Some((Path::new(path), scope)), rest)
        }
        _ => return Outcome::Invalid,
    };
    let mut ledger = None;
    let mut releases = None;
    let mut attention = None;
    let mut attention_db = None;
    let mut journal = None;
    if selection.is_some() {
        if let ["--ledger", path, tail @ ..] = rest {
            if path.is_empty() {
                return Outcome::Invalid;
            }
            ledger = Some(Path::new(path));
            rest = tail;
        }
        if let ["--releases", path, tail @ ..] = rest {
            if path.is_empty() {
                return Outcome::Invalid;
            }
            releases = Some(Path::new(path));
            rest = tail;
        }
        if let ["--attention", path, tail @ ..] = rest {
            if path.is_empty() {
                return Outcome::Invalid;
            }
            attention = Some(Path::new(path));
            rest = tail;
        }
        if let ["--attention-db", path, tail @ ..] = rest {
            if path.is_empty() || attention.is_some() {
                return Outcome::Invalid;
            }
            attention_db = Some(Path::new(path));
            rest = tail;
        }
        if let ["--journal", snapshot, scratch, tail @ ..] = rest {
            let Some(id) = repotidy_core::recovery_export::snapshot_id(snapshot) else {
                return Outcome::Invalid;
            };
            if !Path::new(scratch).is_absolute() {
                return Outcome::Invalid;
            }
            journal = Some((id, Path::new(scratch)));
            rest = tail;
        }
    }
    let refresh_on_focus = matches!(rest, ["--live-refresh-on-focus", ..]);
    let live_slot = if let ["--live-refresh" | "--live-refresh-on-focus", tail @ ..] = rest {
        let Some((_, scope)) = &selection else {
            return Outcome::Invalid;
        };
        if std::env::var_os("GITHUB_ACTIONS").is_some() {
            return Outcome::Blocked;
        }
        rest = tail;
        CredentialSlot::new(scope.actor.clone(), scope.selection)
    } else {
        None
    };
    let view = if let ["--view", name, tail @ ..] = rest {
        rest = tail;
        Some(*name)
    } else {
        None
    };
    let theme = if let ["--theme-file", path, tail @ ..] = rest {
        rest = tail;
        match read_tui_theme(Path::new(path)) {
            Ok(value) => Some(value),
            Err(outcome) => return outcome,
        }
    } else {
        None
    };
    let dimensions = match rest {
        [] if std::io::stdin().is_terminal() && std::io::stdout().is_terminal() => None,
        ["--render", width, height] => match (width.parse::<u16>(), height.parse::<u16>()) {
            (Ok(w @ 1..=200), Ok(h @ 1..=100)) => Some((w, h)),
            _ => return Outcome::Invalid,
        },
        _ => return Outcome::Invalid,
    };
    if live_slot.is_some() && dimensions.is_some() {
        return Outcome::Invalid;
    }
    let mut dashboard = if let Some((path, scope)) = selection {
        let Ok(db) = SnapshotStore::open_read_only(path) else {
            return Outcome::Operational;
        };
        let observations = match db.latest_pair(&scope) {
            Ok(value) => value,
            Err(_) => return Outcome::Operational,
        };
        let Some(snapshot) = observations.first() else {
            return Outcome::Partial;
        };
        let changes = match observations.get(1) {
            Some(previous) => match snapshot.changes_since(previous) {
                Ok(value) => Some(value),
                Err(_) => return Outcome::Operational,
            },
            None => None,
        };
        let knowledge = match ledger {
            Some(path) => match repotidy_core::ledger::Ledger::open_read_only(path)
                .and_then(|db| db.knowledge_index())
            {
                Ok(value) => Some(value),
                Err(_) => return Outcome::Operational,
            },
            None => None,
        };
        let releases = match releases {
            Some(path) => {
                let now = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map_or(0, |d| d.as_secs());
                match repotidy_core::obligations::ReleaseStore::open_read_only(path)
                    .and_then(|db| db.queue(&scope, now))
                {
                    Ok(value) => Some(value),
                    Err(_) => return Outcome::Operational,
                }
            }
            None => None,
        };
        let mut dashboard = Dashboard::new(
            snapshot,
            changes.as_ref(),
            knowledge.as_ref(),
            releases.as_ref(),
        );
        if let Some(path) = attention {
            let report = match read_historical_attention(path, &scope) {
                Ok(report) => report,
                Err(outcome) => return outcome,
            };
            dashboard = dashboard.with_attention(&report);
        }
        if let Some(path) = attention_db {
            match repotidy_core::attention_store::AttentionStore::open_read_only(path)
                .and_then(|store| store.latest(&scope))
            {
                Ok(Some(report)) => dashboard = dashboard.with_attention(&report),
                Ok(None) => {}
                Err(_) => return Outcome::Operational,
            }
        }
        if let Some((id, scratch)) = journal {
            let Ok(report) = repotidy_core::backup_transaction::capture_journal_report(id, scratch)
            else {
                return Outcome::Operational;
            };
            dashboard = dashboard.with_journal(&report);
        }
        dashboard
    } else {
        Dashboard::new(&repotidy_core::report::demo(), None, None, None)
    };
    if view.is_some_and(|name| !dashboard.select_view(name)) {
        return Outcome::Invalid;
    }
    if theme
        .as_deref()
        .is_some_and(|name| !dashboard.select_theme(name))
    {
        return Outcome::Invalid;
    }
    let result = match dimensions {
        Some((width, height)) => {
            render_text(&dashboard, width, height).map(|text| print!("{text}"))
        }
        None => match live_slot {
            Some(slot) => {
                let callback = move |cancel: &std::sync::atomic::AtomicBool| {
                    use std::sync::atomic::Ordering;
                    if cancel.load(Ordering::Acquire) {
                        return Err(Failure::Cancelled);
                    }
                    let store = NativeStore::open().map_err(|_| Failure::Unauthorized)?;
                    let mut provider = Github::connect_from(&store, &slot)?;
                    let scope = provider.scope();
                    let mut scan = ScanSession::new(&mut provider, scope);
                    for _ in 0..100 {
                        if cancel.load(Ordering::Acquire) {
                            return Err(Failure::Cancelled);
                        }
                        scan.advance(1);
                        if !scan.is_paused() {
                            break;
                        }
                    }
                    let inventory = scan.finish();
                    if cancel.load(Ordering::Acquire) {
                        return Err(Failure::Cancelled);
                    }
                    if !inventory.complete() {
                        return Err(inventory.failure.unwrap_or(Failure::Unavailable));
                    }
                    let observed = std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .map_or(0, |d| d.as_secs());
                    Ok(Snapshot::from_inventory(&inventory, observed))
                };
                if refresh_on_focus {
                    run_live_on_focus(dashboard, callback)
                } else {
                    run_live(dashboard, callback)
                }
            }
            None => run(dashboard),
        },
    };
    if result.is_ok() {
        Outcome::Partial
    } else {
        Outcome::Operational
    }
}

fn read_historical_attention(
    path: &Path,
    scope: &Scope,
) -> Result<repotidy_core::pull_evidence::HistoricalAttentionReport, Outcome> {
    use std::io::Read;
    const LIMIT: u64 = 1024 * 1024;
    if !path.is_absolute() {
        return Err(Outcome::Invalid);
    }
    let meta = std::fs::symlink_metadata(path).map_err(|_| Outcome::Operational)?;
    if !meta.is_file() || meta.file_type().is_symlink() || meta.len() > LIMIT {
        return Err(Outcome::Invalid);
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if meta.file_attributes() & 0x400 != 0 {
            return Err(Outcome::Invalid);
        }
    }
    let file = std::fs::File::open(path).map_err(|_| Outcome::Operational)?;
    let mut bytes = Vec::new();
    file.take(LIMIT + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| Outcome::Operational)?;
    repotidy_core::pull_evidence::historical_attention(scope, &bytes).map_err(|_| Outcome::Invalid)
}

fn scoped_summary(path: &Path, actor: &str, selection: &str) -> Outcome {
    let Some(scope) = preference_scope(actor, selection) else {
        return Outcome::Invalid;
    };
    match SnapshotStore::open_read_only(path).and_then(|db| db.latest(&scope)) {
        Ok(Some(snapshot)) => println!("{}", snapshot.group_summary()),
        Ok(None) => return Outcome::Partial,
        Err(_) => return Outcome::Operational,
    }
    Outcome::Partial
}

fn mcp_command(path: &Path, actor: &str, selection: &str, mut rest: &[&str]) -> Outcome {
    let Some(scope) = preference_scope(actor, selection) else {
        return Outcome::Invalid;
    };
    let mut ledger = None;
    if let ["--ledger", path, tail @ ..] = rest {
        if !Path::new(path).is_absolute() {
            return Outcome::Invalid;
        }
        ledger = Some(Path::new(path));
        rest = tail;
    }
    let mut attention = None;
    let mut releases = None;
    if let ["--attention-db", path, tail @ ..] = rest {
        if !Path::new(path).is_absolute() {
            return Outcome::Invalid;
        }
        attention = Some(Path::new(path));
        rest = tail;
    }
    if let ["--releases", path, tail @ ..] = rest {
        if !Path::new(path).is_absolute() {
            return Outcome::Invalid;
        }
        releases = Some(Path::new(path));
        rest = tail;
    }
    let mut journal = None;
    if let ["--journal", snapshot, scratch, tail @ ..] = rest {
        let Some(id) = repotidy_core::recovery_export::snapshot_id(snapshot) else {
            return Outcome::Invalid;
        };
        if !Path::new(scratch).is_absolute() {
            return Outcome::Invalid;
        }
        journal = Some((id, Path::new(scratch)));
        rest = tail;
    }
    if !rest.is_empty() {
        return Outcome::Invalid;
    }
    let observations =
        match SnapshotStore::open_read_only(path).and_then(|db| db.latest_pair(&scope)) {
            Ok(value) => value,
            Err(_) => return Outcome::Operational,
        };
    let Some(snapshot) = observations.first() else {
        return Outcome::Partial;
    };
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let Ok(evidence) = repotidy_core::mcp::Supplemental::load(&scope, attention, releases, now)
    else {
        return Outcome::Operational;
    };
    let evidence = match ledger {
        Some(path) => match evidence.with_knowledge(path) {
            Ok(value) => value,
            Err(_) => return Outcome::Operational,
        },
        None => evidence,
    };
    let evidence = match journal {
        Some((id, scratch)) => match evidence.with_journal(id, scratch) {
            Ok(value) => value,
            Err(_) => return Outcome::Operational,
        },
        None => evidence,
    };
    if repotidy_core::mcp::serve_with_evidence(
        std::io::stdin().lock(),
        std::io::stdout().lock(),
        snapshot,
        observations.get(1),
        &evidence,
    )
    .is_err()
    {
        return Outcome::Operational;
    }
    Outcome::Partial
}

fn historical_page(
    path: &Path,
    actor: &str,
    selection: &str,
    offset: &str,
    limit: &str,
) -> Outcome {
    let Some(scope) = preference_scope(actor, selection) else {
        return Outcome::Invalid;
    };
    let (Ok(offset), Ok(limit)) = (offset.parse::<usize>(), limit.parse::<usize>()) else {
        return Outcome::Invalid;
    };
    if offset > 100000 || !(1..=100).contains(&limit) {
        return Outcome::Invalid;
    }
    match SnapshotStore::open_read_only(path).and_then(|db| db.latest(&scope)) {
        Ok(Some(snapshot)) => match snapshot.inventory_page(offset, limit) {
            Ok(page) => println!("{page}"),
            Err(_) => return Outcome::Invalid,
        },
        Ok(None) => return Outcome::Partial,
        Err(_) => return Outcome::Operational,
    }
    Outcome::Partial
}

fn history(path: &Path, actor: &str, selection: &str, changes: bool) -> Outcome {
    let Ok(actor) = actor.parse::<u64>() else {
        return Outcome::Invalid;
    };
    let Some(actor) = RepoId::new("github.com", actor) else {
        return Outcome::Invalid;
    };
    let Ok(selection) = selection.parse::<u64>() else {
        return Outcome::Invalid;
    };
    if selection == 0 {
        return Outcome::Invalid;
    }
    let scope = Scope { actor, selection };
    if changes {
        return match SnapshotStore::open_read_only(path).and_then(|db| db.latest_changes(&scope)) {
            Ok(Some(report)) => {
                println!("{report}");
                Outcome::Partial
            }
            Ok(None) => {
                eprintln!("Two historical observations are required for the selected scope.");
                Outcome::Partial
            }
            Err(_) => Outcome::Operational,
        };
    }
    match SnapshotStore::open_read_only(path).and_then(|db| db.latest(&scope)) {
        Ok(Some(snapshot)) => {
            println!("{}", snapshot.historical_json());
            // History never satisfies a live completeness gate.
            Outcome::Partial
        }
        Ok(None) => {
            eprintln!("No historical observation for the selected scope.");
            Outcome::Partial
        }
        Err(_) => {
            eprintln!("Cannot read selected historical database.");
            Outcome::Operational
        }
    }
}

fn historical_report(db: &Path, actor: &str, selection: &str, output: &Path) -> Outcome {
    let Some(actor) = actor
        .parse::<u64>()
        .ok()
        .and_then(|id| RepoId::new("github.com", id))
    else {
        return Outcome::Invalid;
    };
    let Ok(selection) = selection.parse::<u64>() else {
        return Outcome::Invalid;
    };
    if selection == 0 {
        return Outcome::Invalid;
    }
    let scope = Scope { actor, selection };
    match SnapshotStore::open_read_only(db).and_then(|store| store.latest(&scope)) {
        Ok(Some(snapshot)) => write_report(output, &snapshot, false),
        Ok(None) => Outcome::Partial,
        Err(_) => Outcome::Operational,
    }
}
fn write_report(path: &Path, snapshot: &Snapshot, synthetic: bool) -> Outcome {
    use std::io::Write;
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let result = options.open(path).and_then(|mut file| {
        file.write_all(repotidy_core::report::render(snapshot, synthetic).as_bytes())?;
        file.sync_all()
    });
    if result.is_err() {
        eprintln!("Cannot create new report; existing files are not overwritten.");
        return Outcome::Operational;
    }
    println!("Offline report created; historical or synthetic evidence only.");
    Outcome::Partial
}

fn slot(actor: &str, selection: &str) -> Option<CredentialSlot> {
    CredentialSlot::new(
        RepoId::new("github.com", actor.parse().ok()?)?,
        selection.parse().ok()?,
    )
}
fn save_credential(actor: &str, selection: &str) -> Outcome {
    let Some(slot) = slot(actor, selection) else {
        return Outcome::Invalid;
    };
    let stdin = std::io::stdin();
    if std::env::var_os("GITHUB_ACTIONS").is_some() || stdin.is_terminal() {
        return Outcome::Blocked;
    }
    let Ok(token) = SessionToken::from_reader(stdin.lock()) else {
        return Outcome::Blocked;
    };
    let Ok(provider) = Github::connect_token(&token) else {
        return Outcome::Blocked;
    };
    if &provider.scope().actor != slot.actor() {
        return Outcome::Blocked;
    }
    match NativeStore::open().and_then(|store| store.save_new(&slot, &token)) {
        Ok(()) => {
            println!("Stored credential in explicitly selected native account slot.");
            Outcome::Complete
        }
        Err(_) => {
            eprintln!("Native store unavailable or slot already exists; no fallback.");
            Outcome::Blocked
        }
    }
}
fn remove_credential(actor: &str, selection: &str) -> Outcome {
    let Some(slot) = slot(actor, selection) else {
        return Outcome::Invalid;
    };
    if std::env::var_os("GITHUB_ACTIONS").is_some() {
        return Outcome::Blocked;
    }
    match NativeStore::open().and_then(|store| store.remove(&slot)) {
        Ok(()) => {
            println!("Removed selected native credential.");
            Outcome::Complete
        }
        Err(_) => {
            eprintln!("Selected native credential could not be removed.");
            Outcome::Blocked
        }
    }
}
fn stored_scan(actor: &str, selection: &str) -> Outcome {
    let Some(slot) = slot(actor, selection) else {
        return Outcome::Invalid;
    };
    if std::env::var_os("GITHUB_ACTIONS").is_some() {
        return Outcome::Blocked;
    }
    match NativeStore::open() {
        Ok(store) => match Github::connect_from(&store, &slot) {
            Ok(provider) => scan_provider(provider, None),
            Err(_) => Outcome::Blocked,
        },
        Err(_) => Outcome::Blocked,
    }
}
