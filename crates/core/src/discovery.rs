//! Opt-in, bounded filesystem discovery. No Git commands, config reads, remote
//! calls, symlink traversal, file modifications or claims of global coverage.

use std::collections::BTreeSet;
use std::fs::{self, Metadata};
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Kind {
    WorkingTreeMarker,
    LinkedWorktreeMarker,
    BareMarker,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Candidate {
    pub path: PathBuf,
    pub kind: Kind,
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum Warning {
    RootInvalid,
    ProtectedPath,
    LinkSkipped,
    Unreadable,
    Budget,
    Depth,
    Duplicate,
    MarkerAmbiguous,
    Escape,
}

#[derive(Clone, Debug, Default)]
pub struct Discovery {
    pub candidates: Vec<Candidate>,
    pub visited: usize,
    pub warnings: BTreeSet<Warning>,
}

impl Discovery {
    /// Local marker report, never a proof of repository identity or safe retention.
    pub fn json(&self) -> serde_json::Value {
        let candidates: Vec<_> = self
            .candidates
            .iter()
            .map(|candidate| {
                let kind = match candidate.kind {
                    Kind::WorkingTreeMarker => "working_tree_marker",
                    Kind::LinkedWorktreeMarker => "linked_worktree_marker",
                    Kind::BareMarker => "bare_marker",
                };
                serde_json::json!({"path": candidate.path.to_str(), "kind": kind})
            })
            .collect();
        let warnings: Vec<_> = self.warnings.iter().map(|w| format!("{w:?}")).collect();
        serde_json::json!({
            "schema_version": 1,
            "scope": "explicit_local_root",
            "completeness": "partial",
            "marker_traversal_complete": self.complete(),
            "visited": self.visited,
            "candidates": candidates,
            "warnings": warnings,
            "identity_verified": false,
            "retention_authorized": false,
            "remote_mutation": false
        })
    }

    /// Only declared traversal completed. Markers do not authenticate repos.
    pub fn complete(&self) -> bool {
        self.warnings.is_empty()
    }
}

fn linked(meta: &Metadata) -> bool {
    if meta.file_type().is_symlink() {
        return true;
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        // FILE_ATTRIBUTE_REPARSE_POINT includes directory junctions.
        if meta.file_attributes() & 0x400 != 0 {
            return true;
        }
    }
    false
}

fn marker(path: &Path, out: &mut Discovery) -> Option<Metadata> {
    match fs::symlink_metadata(path) {
        Ok(meta) if linked(&meta) => {
            out.warnings.insert(Warning::LinkSkipped);
            None
        }
        Ok(meta) => Some(meta),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => None,
        Err(_) => {
            out.warnings.insert(Warning::Unreadable);
            None
        }
    }
}

/// Discover candidate markers within an explicitly registered root.
/// Protected paths must be existing canonical paths. Any ambiguity is partial.
/// Depth and entry caps apply even when no candidate is found. Network mount
/// and race-safe no-follow file descriptors remain a separate hardening gate.
pub fn discover(
    root: &Path,
    protected: &[PathBuf],
    max_depth: usize,
    max_entries: usize,
) -> Discovery {
    let mut out = Discovery::default();
    if !root.is_absolute() || max_entries == 0 || max_depth > 32 {
        out.warnings.insert(Warning::RootInvalid);
        return out;
    }
    let mut blocked = Vec::new();
    for p in protected {
        if !p.is_absolute()
            || p.ancestors()
                .any(|part| fs::symlink_metadata(part).map_or(true, |m| linked(&m)))
        {
            out.warnings.insert(Warning::RootInvalid);
            return out;
        }
        match fs::canonicalize(p) {
            Ok(value) => blocked.push(value),
            Err(_) => {
                out.warnings.insert(Warning::RootInvalid);
                return out;
            }
        }
    }
    if root
        .ancestors()
        .any(|p| fs::symlink_metadata(p).map_or(true, |m| linked(&m)))
    {
        out.warnings.insert(Warning::RootInvalid);
        return out;
    }
    let root = match fs::canonicalize(root) {
        Ok(value) if value.parent().is_some() && value.is_dir() => value,
        _ => {
            out.warnings.insert(Warning::RootInvalid);
            return out;
        }
    };
    let mut seen = BTreeSet::new();
    let mut pending = vec![(root.clone(), 0usize)];
    while let Some((path, depth)) = pending.pop() {
        if out.visited >= max_entries {
            out.warnings.insert(Warning::Budget);
            break;
        }
        out.visited += 1;
        let Some(meta) = marker(&path, &mut out) else {
            continue;
        };
        if !meta.is_dir() {
            continue;
        }
        let path = match fs::canonicalize(&path) {
            Ok(value) if value.starts_with(&root) => value,
            _ => {
                out.warnings.insert(Warning::Escape);
                continue;
            }
        };
        if blocked.iter().any(|p| path.starts_with(p)) {
            out.warnings.insert(Warning::ProtectedPath);
            continue;
        }
        if !seen.insert(path.clone()) {
            out.warnings.insert(Warning::Duplicate);
            continue;
        }
        let git = marker(&path.join(".git"), &mut out);
        if let Some(git) = git {
            if git.is_dir() || git.is_file() {
                out.candidates.push(Candidate {
                    path: path.clone(),
                    kind: if git.is_dir() {
                        Kind::WorkingTreeMarker
                    } else {
                        Kind::LinkedWorktreeMarker
                    },
                });
                // Nested clones/submodules require separate roots; don't scan worktree contents.
                continue;
            }
            out.warnings.insert(Warning::MarkerAmbiguous);
        }
        let head = marker(&path.join("HEAD"), &mut out);
        let objects = marker(&path.join("objects"), &mut out);
        let refs = marker(&path.join("refs"), &mut out);
        if head.as_ref().is_some_and(Metadata::is_file)
            && objects.as_ref().is_some_and(Metadata::is_dir)
            && refs.as_ref().is_some_and(Metadata::is_dir)
        {
            out.candidates.push(Candidate {
                path: path.clone(),
                kind: Kind::BareMarker,
            });
            continue;
        }
        let iter = match fs::read_dir(&path) {
            Ok(iter) => iter,
            Err(_) => {
                out.warnings.insert(Warning::Unreadable);
                continue;
            }
        };
        let mut children = Vec::new();
        for entry in iter {
            if out.visited >= max_entries {
                out.warnings.insert(Warning::Budget);
                break;
            }
            out.visited += 1;
            let entry = match entry {
                Ok(entry) => entry,
                Err(_) => {
                    out.warnings.insert(Warning::Unreadable);
                    continue;
                }
            };
            let Some(meta) = marker(&entry.path(), &mut out) else {
                continue;
            };
            if meta.is_dir() {
                if depth >= max_depth {
                    out.warnings.insert(Warning::Depth);
                } else {
                    children.push(entry.path());
                }
            }
        }
        children.sort();
        pending.extend(children.into_iter().rev().map(|p| (p, depth + 1)));
    }
    out.candidates.sort_by(|a, b| a.path.cmp(&b.path));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn opt_in_marker_discovery_never_reads_git_file() {
        let root = tempfile::tempdir().unwrap();
        let base = fs::canonicalize(root.path()).unwrap();
        let normal = base.join("normal repo");
        fs::create_dir_all(normal.join(".git")).unwrap();
        let linked = base.join("linked");
        fs::create_dir(&linked).unwrap();
        fs::write(linked.join(".git"), b"gitdir: /outside/secret").unwrap();
        let bare = base.join("bare.git");
        fs::create_dir_all(bare.join("objects")).unwrap();
        fs::create_dir(bare.join("refs")).unwrap();
        fs::write(bare.join("HEAD"), b"ref: refs/heads/main").unwrap();
        let result = discover(&base, &[], 4, 100);
        assert!(result.complete());
        assert_eq!(result.candidates.len(), 3);
        let report = result.json();
        assert_eq!(report["marker_traversal_complete"], true);
        assert_eq!(report["retention_authorized"], false);
        assert_eq!(report["identity_verified"], false);
        assert!(!report.to_string().contains("/outside/secret"));
        assert!(result
            .candidates
            .iter()
            .any(|c| c.kind == Kind::LinkedWorktreeMarker));
        assert!(result.candidates.iter().any(|c| c.kind == Kind::BareMarker));
    }
    #[test]
    fn unavailable_registered_protection_root_never_claims_coverage() {
        let root = tempfile::tempdir().unwrap();
        let base = fs::canonicalize(root.path()).unwrap();
        fs::create_dir_all(base.join("known").join(".git")).unwrap();
        let missing = base.join("unavailable-machine");
        let result = discover(&base, std::slice::from_ref(&missing), 4, 100);
        assert!(!result.complete());
        assert!(result.warnings.contains(&Warning::RootInvalid));
        assert!(result.candidates.is_empty());
        assert_eq!(result.visited, 0);
        let report = result.json();
        assert_eq!(report["marker_traversal_complete"], false);
        assert_eq!(report["retention_authorized"], false);
        assert_eq!(report["identity_verified"], false);
        assert!(!missing.exists());
    }

    #[test]
    fn relative_or_linked_registered_protection_refuses_all_traversal() {
        let root = tempfile::tempdir().unwrap();
        let base = fs::canonicalize(root.path()).unwrap();
        fs::create_dir_all(base.join("known").join(".git")).unwrap();
        let result = discover(&base, &[PathBuf::from(".")], 4, 100);
        assert!(result.warnings.contains(&Warning::RootInvalid));
        assert_eq!(result.visited, 0);
        assert!(result.candidates.is_empty());
        #[cfg(unix)]
        {
            let outside = tempfile::tempdir().unwrap();
            let link = base.join("registered-link");
            std::os::unix::fs::symlink(outside.path(), &link).unwrap();
            let result = discover(&base, &[link], 4, 100);
            assert!(result.warnings.contains(&Warning::RootInvalid));
            assert_eq!(result.visited, 0);
            assert!(result.candidates.is_empty());
        }
    }

    #[test]
    fn protected_and_budget_are_partial() {
        let root = tempfile::tempdir().unwrap();
        let base = fs::canonicalize(root.path()).unwrap();
        let protected = base.join("protected");
        fs::create_dir_all(protected.join(".git")).unwrap();
        let result = discover(&base, &[protected], 4, 100);
        assert!(result.candidates.is_empty());
        assert!(result.warnings.contains(&Warning::ProtectedPath));
        assert!(discover(&base, &[], 4, 1)
            .warnings
            .contains(&Warning::Budget));
        assert!(discover(&base, &[], 0, 100)
            .warnings
            .contains(&Warning::Depth));
    }
    #[cfg(unix)]
    #[test]
    fn symlink_to_other_root_is_not_followed() {
        let root = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        let base = fs::canonicalize(root.path()).unwrap();
        fs::create_dir(outside.path().join(".git")).unwrap();
        std::os::unix::fs::symlink(outside.path(), base.join("escape")).unwrap();
        let result = discover(&base, &[], 4, 100);
        assert!(result.candidates.is_empty());
        assert!(result.warnings.contains(&Warning::LinkSkipped));
    }
}
