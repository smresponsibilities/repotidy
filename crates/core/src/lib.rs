#![forbid(unsafe_code)]

//! Read-only evidence primitives. Missing evidence is never permission.

pub mod attention;
pub mod attention_store;
pub mod backup;
pub mod backup_crypto;
pub mod backup_manifest;
pub mod backup_stream;
pub mod backup_transaction;
pub mod credentials;
mod db_guard;
pub mod deep_scan;
pub mod discovery;
pub mod forge_capture;
pub mod git_capture;
pub mod git_evidence;
pub mod github;
pub mod inventory;
pub mod ledger;
mod lfs_capture;
pub mod local_archive;
pub mod mcp;
pub mod mutation_rehearsal;
pub mod obligations;
pub mod private_root;
pub mod pull_evidence;
pub mod pulls;
pub mod recovery_export;
pub mod registry;
pub mod report;
pub mod required_checks;
pub mod retention;
pub mod semantic_backup;
pub mod snapshots;
pub mod tui;
pub mod winget;

/// Evidence for an applicable safety condition.
///
/// ```
/// use repotidy_core::{review_eligible, Evidence};
/// assert!(!review_eligible(&[Evidence::Pass, Evidence::Unknown]));
/// ```
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Evidence {
    Pass,
    Fail,
    Unknown,
}

/// Preliminary review only, never authorization for a remote operation.
pub fn review_eligible(checks: &[Evidence]) -> bool {
    !checks.is_empty() && checks.iter().all(|check| *check == Evidence::Pass)
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Outcome {
    Complete = 0,
    Partial = 2,
    Blocked = 3,
    Invalid = 4,
    Operational = 5,
}

impl Outcome {
    pub const fn code(self) -> u8 {
        self as u8
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_unknown_or_failure_blocks() {
        let states = [Evidence::Pass, Evidence::Fail, Evidence::Unknown];
        for a in states {
            for b in states {
                for c in states {
                    let checks = [a, b, c];
                    assert_eq!(review_eligible(&checks), checks == [Evidence::Pass; 3]);
                }
            }
        }
        assert!(!review_eligible(&[]));
    }

    #[test]
    fn exit_codes_are_stable() {
        assert_eq!(Outcome::Complete.code(), 0);
        assert_eq!(Outcome::Partial.code(), 2);
        assert_eq!(Outcome::Blocked.code(), 3);
        assert_eq!(Outcome::Invalid.code(), 4);
        assert_eq!(Outcome::Operational.code(), 5);
    }
}
