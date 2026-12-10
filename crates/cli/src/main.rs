#![forbid(unsafe_code)]

use repotidy_core::github::Github;
use repotidy_core::inventory::{failed_scan_json, scan, Failure};
use repotidy_core::{review_eligible, Evidence, Outcome};
use std::io::{IsTerminal, Read};
use std::process::ExitCode;

const HELP: &str = "RepoTidy (read-only foundation)\n\nUsage: repotidy <doctor|demo> [--json]\n       repotidy --help | --version\n\n       repotidy scan --token-stdin --json\n\nScan is read-only; credentials must be supplied through noninteractive stdin. No credential storage or remote mutation.";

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
            println!("Read-only foundation: Native credential store and persistent synchronization not implemented.");
            Outcome::Partial
        }
        ["doctor", "--json"] => {
            println!(
                r#"{{"schema_version":1,"scope":"local-build","completeness":"partial","os":"{}","arch":"{}","remote_mutation":false,"warnings":["GitHub authentication not implemented"]}}"#,
                std::env::consts::OS,
                std::env::consts::ARCH
            );
            Outcome::Partial
        }
        ["scan", "--token-stdin", "--json"] => scan_session(),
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

fn scan_session() -> Outcome {
    let stdin = std::io::stdin();
    if stdin.is_terminal() || std::env::var_os("GITHUB_ACTIONS").is_some() {
        println!("{}", failed_scan_json(Failure::Unauthorized));
        eprintln!("Live scan requires explicit noninteractive session credentials outside CI.");
        return Outcome::Blocked;
    }
    let mut token = String::new();
    if stdin.lock().take(4098).read_to_string(&mut token).is_err() || token.len() > 4097 {
        println!("{}", failed_scan_json(Failure::Unauthorized));
        return Outcome::Blocked;
    }
    let token = token.trim_end_matches(['\r', '\n']);
    let mut provider = match Github::connect(token) {
        Ok(provider) => provider,
        Err(failure) => {
            println!("{}", failed_scan_json(failure));
            return match failure {
                Failure::Unauthorized | Failure::Forbidden => Outcome::Blocked,
                _ => Outcome::Operational,
            };
        }
    };
    let scope = provider.scope();
    let result = scan(&mut provider, scope, 100);
    println!("{}", result.json());
    if result.complete() {
        Outcome::Complete
    } else {
        Outcome::Partial
    }
}
