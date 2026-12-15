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
    pub secret_name_warning: bool,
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
            "secret_name_warning": self.secret_name_warning,
            "secret_contents_scanned": false,
            "secret_absence_proven": false,
            "retention_authorized": false,
            "remote_mutation": false
        })
    }

    /// Only declared traversal completed. Markers do not authenticate repos.
    pub fn complete(&self) -> bool {
        self.warnings.is_empty()
    }
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct RegisteredMachine {
    id: String,
    roots: Vec<PathBuf>,
    #[serde(default)]
    protected: Vec<PathBuf>,
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct RegisteredDiscovery {
    schema_version: u32,
    selected_machine: String,
    machines: Vec<RegisteredMachine>,
    max_depth: usize,
    max_entries: usize,
}

/// Enumerate an explicitly supplied registry without contacting any machine.
/// Selection is caller-asserted, not authenticated host identity. Only roots
/// of that one selected local machine are touched; all others remain unknown.
pub fn registered_report(bytes: &[u8]) -> Option<serde_json::Value> {
    if bytes.len() > 64 * 1024 {
        return None;
    }
    let input: RegisteredDiscovery = serde_json::from_slice(bytes).ok()?;
    if input.schema_version != 1
        || input.machines.is_empty()
        || input.machines.len() > 64
        || input.max_depth > 32
        || !(1..=100_000).contains(&input.max_entries)
    {
        return None;
    }
    let mut ids = BTreeSet::new();
    for machine in &input.machines {
        if machine.id.is_empty()
            || machine.id.len() > 64
            || !machine
                .id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
            || !ids.insert(machine.id.as_str())
            || machine.roots.len() > 16
            || machine.protected.len() > 16
        {
            return None;
        }
        let mut roots = BTreeSet::new();
        for (path, protected) in machine
            .roots
            .iter()
            .map(|path| (path, false))
            .chain(machine.protected.iter().map(|path| (path, true)))
        {
            if !path.is_absolute()
                || path.parent().is_none()
                || !roots.insert((path, protected))
                || path
                    .to_str()
                    .is_none_or(|text| text.len() > 4096 || text.chars().any(char::is_control))
            {
                return None;
            }
        }
    }
    if !ids.contains(input.selected_machine.as_str()) {
        return None;
    }
    let mut remaining = input.max_entries;
    let mut rows = Vec::new();
    for machine in &input.machines {
        if machine.id != input.selected_machine {
            rows.push(serde_json::json!({
                "machine_id":machine.id,
                "state":"not_observed",
                "declared_root_count":machine.roots.len(),
                "declared_protected_count":machine.protected.len(),
                "roots":[],
                "host_identity_verified":false,
                "marker_coverage_complete":false
            }));
            continue;
        }
        let mut roots = Vec::new();
        let mut complete = !machine.roots.is_empty();
        for path in &machine.roots {
            if remaining == 0 {
                complete = false;
                roots.push(serde_json::json!({"state":"budget_exhausted","root":path}));
                continue;
            }
            let result = discover(path, &machine.protected, input.max_depth, remaining);
            remaining = remaining.saturating_sub(result.visited);
            complete &= result.complete();
            let mut report = result.json();
            report["root"] = serde_json::json!(path);
            roots.push(report);
        }
        rows.push(serde_json::json!({
            "machine_id":machine.id,
            "state":"selected_local_marker_observation",
            "declared_root_count":machine.roots.len(),
            "declared_protected_count":machine.protected.len(),
            "roots":roots,
            "host_identity_verified":false,
            "marker_coverage_complete":complete
        }));
    }
    Some(serde_json::json!({
        "schema_version":1,
        "scope":"caller_declared_machine_registry",
        "completeness":"partial",
        "selected_machine":input.selected_machine,
        "machines":rows,
        "registered_machine_count":input.machines.len(),
        "unobserved_machine_count":input.machines.len()-1,
        "visited":input.max_entries-remaining,
        "registry_completeness_verified":false,
        "registered_machine_coverage_verified":false,
        "retention_authorized":false,
        "remote_mutation":false
    }))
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
        let ancestors: Vec<_> = path.ancestors().collect();
        if ancestors
            .into_iter()
            .rev()
            .any(|part| fs::symlink_metadata(part).map_or(true, |m| linked(&m)))
        {
            out.warnings.insert(Warning::LinkSkipped);
            continue;
        }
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
        // Metadata-only warning: do not read, print or follow credential files.
        out.secret_name_warning |= [".env", ".git-credentials", "id_rsa", "id_ed25519"]
            .iter()
            .any(|name| fs::symlink_metadata(path.join(name)).is_ok());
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
    fn registered_machine_report_never_scans_unavailable_machine_roots() {
        let root = tempfile::tempdir().unwrap();
        let base = fs::canonicalize(root.path()).unwrap();
        let local = base.join("local");
        let remote = base.join("remote-sentinel");
        fs::create_dir_all(local.join(".git")).unwrap();
        fs::create_dir_all(remote.join(".git")).unwrap();
        let mut input = serde_json::json!({
            "schema_version":1,"selected_machine":"desktop",
            "machines":[
                {"id":"desktop","roots":[local]},
                {"id":"laptop","roots":[remote]}
            ],
            "max_depth":4,"max_entries":100
        });
        let report = registered_report(&serde_json::to_vec(&input).unwrap()).unwrap();
        assert_eq!(report["unobserved_machine_count"], 1);
        assert_eq!(report["machines"][0]["marker_coverage_complete"], true);
        assert_eq!(report["machines"][1]["state"], "not_observed");
        assert_eq!(report["machines"][1]["roots"], serde_json::json!([]));
        assert_eq!(report["registered_machine_coverage_verified"], false);
        assert_eq!(report["retention_authorized"], false);
        assert!(!report.to_string().contains("remote-sentinel"));
        input["machines"][0]["roots"] = serde_json::json!([base.join("missing")]);
        let report = registered_report(&serde_json::to_vec(&input).unwrap()).unwrap();
        assert_eq!(report["machines"][0]["marker_coverage_complete"], false);
        input["machines"][1]["id"] = "desktop".into();
        assert!(registered_report(&serde_json::to_vec(&input).unwrap()).is_none());
    }

    #[test]
    fn registered_protection_and_secret_names_remain_read_only() {
        let root = tempfile::tempdir().unwrap();
        let base = fs::canonicalize(root.path()).unwrap();
        let selected = base.join("selected");
        let blocked = selected.join("protected");
        let known = selected.join("known");
        fs::create_dir_all(blocked.join(".git")).unwrap();
        fs::create_dir_all(known.join(".git")).unwrap();
        fs::write(known.join(".env"), b"synthetic-private-canary").unwrap();
        let mut input = serde_json::json!({
            "schema_version":1,"selected_machine":"desktop",
            "machines":[{"id":"desktop","roots":[selected],"protected":[blocked]}],
            "max_depth":4,"max_entries":100
        });
        let report = registered_report(&serde_json::to_vec(&input).unwrap()).unwrap();
        let observed = &report["machines"][0]["roots"][0];
        assert_eq!(observed["secret_name_warning"], true);
        assert_eq!(observed["secret_contents_scanned"], false);
        assert_eq!(observed["secret_absence_proven"], false);
        assert_eq!(observed["marker_traversal_complete"], false);
        assert_eq!(observed["candidates"].as_array().unwrap().len(), 1);
        assert!(!report.to_string().contains("synthetic-private-canary"));
        assert_eq!(
            fs::read(known.join(".env")).unwrap(),
            b"synthetic-private-canary"
        );
        input["machines"][0]["protected"] = serde_json::json!([base.join("missing")]);
        let report = registered_report(&serde_json::to_vec(&input).unwrap()).unwrap();
        assert_eq!(report["visited"], 0);
        assert_eq!(report["machines"][0]["marker_coverage_complete"], false);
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
