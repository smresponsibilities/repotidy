#![forbid(unsafe_code)]

use repotidy_core::{review_eligible, Evidence, Outcome};
use std::process::ExitCode;

const HELP: &str = "RepoTidy (read-only foundation)\n\nUsage: repotidy <doctor|demo> [--json]\n       repotidy --help | --version\n\nOnly synthetic fixtures are supported; no GitHub connection or mutation.";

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
            println!("Read-only foundation: GitHub authentication not implemented.");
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
