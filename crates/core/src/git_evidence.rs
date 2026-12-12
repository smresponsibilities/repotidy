//! Conservative parsers for explicit Git porcelain evidence.
//! No Git process execution on arbitrary user repositories, no path deletion,
//! no fetch, and no assertion that a registered-machine inventory is complete.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ParseError {
    Truncated,
    Invalid,
    Duplicate,
    Oversized,
}

const LIMIT: usize = 16 * 1024 * 1024;

#[derive(Clone, Debug, Default, Eq, PartialEq, serde::Serialize)]
pub struct WorktreeStatus {
    pub staged: usize,
    pub unstaged: usize,
    pub untracked: usize,
    pub ignored: usize,
    pub conflicts: usize,
    pub submodule_changes: usize,
}
impl WorktreeStatus {
    pub fn clean_observed(&self) -> bool {
        self.staged == 0
            && self.unstaged == 0
            && self.untracked == 0
            && self.ignored == 0
            && self.conflicts == 0
            && self.submodule_changes == 0
    }
}

fn records(input: &[u8]) -> Result<Vec<&[u8]>, ParseError> {
    if input.len() > LIMIT {
        return Err(ParseError::Oversized);
    }
    if input.is_empty() {
        return Ok(Vec::new());
    }
    if !input.ends_with(&[0]) {
        return Err(ParseError::Truncated);
    }
    Ok(input[..input.len() - 1].split(|b| *b == 0).collect())
}
fn xy_valid(x: u8) -> bool {
    matches!(x, b'.' | b'M' | b'T' | b'A' | b'D' | b'R' | b'C' | b'U')
}
fn sub_valid(sub: &[u8]) -> bool {
    sub == b"N..."
        || (sub.len() == 4
            && sub[0] == b'S'
            && matches!(sub[1], b'.' | b'C')
            && matches!(sub[2], b'.' | b'M')
            && matches!(sub[3], b'.' | b'U'))
}
fn hex_oid(bytes: &[u8]) -> bool {
    matches!(bytes.len(), 40 | 64) && bytes.iter().all(u8::is_ascii_hexdigit)
}
fn mode(bytes: &[u8]) -> bool {
    bytes.len() == 6 && bytes.iter().all(|b| matches!(b, b'0'..=b'7'))
}

/// Parse status --porcelain=v2 -z with untracked and ignored evidence requested.
/// Unknown record types, malformed fields and missing rename source fail closed.
pub fn parse_status(input: &[u8]) -> Result<WorktreeStatus, ParseError> {
    let mut status = WorktreeStatus::default();
    let rows = records(input)?;
    let mut it = rows.into_iter();
    while let Some(row) = it.next() {
        match row.first().copied() {
            Some(b'1' | b'2' | b'u') => {
                let kind = row[0];
                let n = match kind {
                    b'1' => 9,
                    b'2' => 10,
                    _ => 11,
                };
                let fields: Vec<_> = row.splitn(n, |b| *b == b' ').collect();
                if fields.len() != n
                    || fields[0] != [kind]
                    || fields[1].len() != 2
                    || !fields[1].iter().all(|b| xy_valid(*b))
                    || !sub_valid(fields[2])
                    || fields[n - 1].is_empty()
                {
                    return Err(ParseError::Invalid);
                }
                let xy = fields[1];
                let dirty_submodule = fields[2] != b"N..." && fields[2] != b"S...";
                // Tracked ordinary records describe changes, not clean paths.
                // Conflict codes belong exclusively to unmerged records.
                let conflict = matches!(
                    xy,
                    b"DD" | b"AU" | b"UD" | b"UA" | b"DU" | b"AA" | b"UU"
                );
                if (kind == b'u' && !conflict)
                    || (kind != b'u' && (conflict || xy.contains(&b'U')))
                    || (kind == b'1' && xy.iter().any(|b| matches!(b, b'R' | b'C')))
                    || (xy == b".." && !dirty_submodule)
                {
                    return Err(ParseError::Invalid);
                }
                let (modes, hashes) = if kind == b'u' {
                    (3..7, 7..10)
                } else {
                    (3..6, 6..8)
                };
                if !fields[modes].iter().all(|f| mode(f))
                    || !fields[hashes.clone()].iter().all(|f| hex_oid(f))
                    || fields[hashes.clone()]
                        .iter()
                        .any(|f| f.len() != fields[hashes.start].len())
                {
                    return Err(ParseError::Invalid);
                }
                if kind == b'2' {
                    let score = fields[8];
                    if score.len() < 2
                        || !matches!(score[0], b'R' | b'C')
                        || !score[1..].iter().all(u8::is_ascii_digit)
                        || !xy.contains(&score[0])
                        || std::str::from_utf8(&score[1..])
                            .ok()
                            .and_then(|s| s.parse::<u8>().ok())
                            .is_none_or(|n| n > 100)
                    {
                        return Err(ParseError::Invalid);
                    }
                    if it.next().is_none_or(|old| old.is_empty()) {
                        return Err(ParseError::Truncated);
                    }
                }
                if fields[1][0] != b'.' {
                    status.staged += 1;
                }
                if fields[1][1] != b'.' {
                    status.unstaged += 1;
                }
                if kind == b'u' {
                    status.conflicts += 1;
                }
                if dirty_submodule {
                    status.submodule_changes += 1;
                }
            }
            Some(b'?' | b'!') if row.len() > 2 && row[1] == b' ' => {
                if row[0] == b'?' {
                    status.untracked += 1;
                } else {
                    status.ignored += 1;
                }
            }
            // No branch headers are requested by this parser's caller.
            _ => return Err(ParseError::Invalid),
        }
    }
    Ok(status)
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Worktree {
    /// Opaque platform path bytes, never interpreted as shell text.
    pub path: Vec<u8>,
    pub head: Option<String>,
    pub branch: Option<Vec<u8>>,
    pub detached: bool,
    pub bare: bool,
    pub locked: bool,
    pub prunable: bool,
}

/// Parse worktree list --porcelain -z, preserving paths and lock flags.
pub fn parse_worktrees(input: &[u8]) -> Result<Vec<Worktree>, ParseError> {
    let rows = records(input)?;
    let mut result = Vec::new();
    let mut current: Option<Worktree> = None;
    let mut paths = std::collections::BTreeSet::new();
    for row in rows {
        if row.is_empty() {
            let tree = current.take().ok_or(ParseError::Invalid)?;
            if !tree.bare && (tree.head.is_none() || (tree.detached == tree.branch.is_some())) {
                return Err(ParseError::Invalid);
            }
            if tree.bare && (tree.head.is_some() || tree.branch.is_some() || tree.detached) {
                return Err(ParseError::Invalid);
            }
            result.push(tree);
            continue;
        }
        if let Some(path) = row.strip_prefix(b"worktree ") {
            if current.is_some() || path.is_empty() {
                return Err(ParseError::Invalid);
            }
            if !paths.insert(path.to_vec()) {
                return Err(ParseError::Duplicate);
            }
            current = Some(Worktree {
                path: path.to_vec(),
                head: None,
                branch: None,
                detached: false,
                bare: false,
                locked: false,
                prunable: false,
            });
            continue;
        }
        let tree = current.as_mut().ok_or(ParseError::Invalid)?;
        if let Some(head) = row.strip_prefix(b"HEAD ") {
            if tree.head.is_some() || !hex_oid(head) {
                return Err(ParseError::Invalid);
            }
            tree.head = Some(String::from_utf8(head.to_vec()).map_err(|_| ParseError::Invalid)?);
        } else if let Some(branch) = row.strip_prefix(b"branch ") {
            if tree.branch.is_some() || !branch.starts_with(b"refs/heads/") || branch.len() <= 11 {
                return Err(ParseError::Invalid);
            }
            tree.branch = Some(branch.to_vec());
        } else if row == b"detached" && !tree.detached {
            tree.detached = true;
        } else if row == b"bare" && !tree.bare {
            tree.bare = true;
        } else if (row == b"locked" || row.starts_with(b"locked ")) && !tree.locked {
            tree.locked = true;
        } else if (row == b"prunable" || row.starts_with(b"prunable ")) && !tree.prunable {
            tree.prunable = true;
        } else {
            return Err(ParseError::Invalid);
        }
    }
    if current.is_some() {
        return Err(ParseError::Truncated);
    }
    if result.is_empty() {
        return Err(ParseError::Invalid);
    }
    Ok(result)
}

/// Caller-supplied bytes are not authenticated process output or live evidence.
pub fn status_report(input: &[u8]) -> Result<serde_json::Value, ParseError> {
    let status = parse_status(input)?;
    Ok(serde_json::json!({
        "schema_version":1,
        "provenance":"caller_supplied_git_porcelain_v2",
        "status":status,
        "observed_dirty":!status.clean_observed(),
        "coverage_complete":false,
        "live_authority":false,
        "retention_authorized":false,
        "remote_mutation":false
    }))
}

pub fn worktrees_report(input: &[u8]) -> Result<serde_json::Value, ParseError> {
    let trees = parse_worktrees(input)?;
    Ok(serde_json::json!({
        "schema_version":1,
        "provenance":"caller_supplied_git_worktree_porcelain",
        "worktrees":trees.len(),
        "locked":trees.iter().filter(|tree| tree.locked).count(),
        "detached":trees.iter().filter(|tree| tree.detached).count(),
        "prunable":trees.iter().filter(|tree| tree.prunable).count(),
        "bare":trees.iter().filter(|tree| tree.bare).count(),
        "coverage_complete":false,
        "live_authority":false,
        "retention_authorized":false,
        "remote_mutation":false
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn opaque_paths_and_rename_source_are_preserved() {
        let hash = "a".repeat(40);
        let row = format!("2 R. N... 100644 100644 100644 {hash} {hash} R100 new name\0old name\0");
        let mut bytes = row.into_bytes();
        bytes.extend_from_slice(b"? filename\nwith\xffbytes\0! ignored\0");
        let parsed = parse_status(&bytes).unwrap();
        assert_eq!(parsed.staged, 1);
        assert_eq!(parsed.untracked, 1);
        assert_eq!(parsed.ignored, 1);
        assert!(!parsed.clean_observed());
        assert_eq!(parse_status(b""), Ok(WorktreeStatus::default()));
    }
    #[test]
    fn malformed_and_truncated_status_never_becomes_clean() {
        for raw in [
            b"? no nul".as_slice(),
            b"X strange\0",
            b"1 M. invalid\0",
            b"\0",
            b"# branch.head main\0",
        ] {
            assert!(parse_status(raw).is_err());
        }
        let hash = "a".repeat(40);
        let row = format!("2 R. N... 100644 100644 100644 {hash} {hash} R100 new\0");
        assert_eq!(parse_status(row.as_bytes()), Err(ParseError::Truncated));
    }
    #[test]
    fn malformed_tracked_records_do_not_claim_clean_status() {
        let sha = "a".repeat(40);
        let wide = "b".repeat(64);
        for row in [
            format!("1 .. N... 100644 100644 100644 {sha} {sha} file\0"),
            format!("1 .. S... 160000 160000 160000 {sha} {sha} sub\0"),
            format!("1 UU N... 100644 100644 100644 {sha} {sha} file\0"),
            format!("1 R. N... 100644 100644 100644 {sha} {sha} file\0"),
            format!("1 M. N... 100644 100644 100644 {sha} {wide} file\0"),
            format!("2 R. N... 100644 100644 100644 {sha} {sha} R101 new\0old\0"),
            format!("2 M. N... 100644 100644 100644 {sha} {sha} R100 new\0old\0"),
            format!("u M. N... 100644 100644 100644 100644 {sha} {sha} {sha} file\0"),
        ] {
            assert_eq!(parse_status(row.as_bytes()), Err(ParseError::Invalid));
        }
        let submodule = format!("1 .M S.MU 160000 160000 160000 {sha} {sha} sub\0");
        let parsed = parse_status(submodule.as_bytes()).unwrap();
        assert_eq!(parsed.submodule_changes, 1);
        assert!(!parsed.clean_observed());
        let conflict = format!(
            "u UU N... 100644 100644 100644 100644 {sha} {sha} {sha} file\0"
        );
        assert_eq!(parse_status(conflict.as_bytes()).unwrap().conflicts, 1);
        let wide = format!("1 M. N... 100644 100644 100644 {wide} {wide} file\0");
        assert_eq!(parse_status(wide.as_bytes()).unwrap().staged, 1);
    }

    #[test]
    fn worktree_duplicate_or_missing_end_is_unknown() {
        let hash = "a".repeat(40);
        let row = format!("worktree /path with spaces\0HEAD {hash}\0detached\0locked fixture\0\0");
        let parsed = parse_worktrees(row.as_bytes()).unwrap();
        assert!(parsed[0].detached && parsed[0].locked);
        assert_eq!(
            parse_worktrees(format!("{row}{row}").as_bytes()),
            Err(ParseError::Duplicate)
        );
        assert_eq!(
            parse_worktrees(&row.as_bytes()[..row.len() - 1]),
            Err(ParseError::Truncated)
        );
    }

    #[test]
    fn imported_porcelain_reports_never_authorize_retention() {
        let clean = status_report(b"").unwrap();
        assert_eq!(clean["observed_dirty"], false);
        assert_eq!(clean["coverage_complete"], false);
        assert_eq!(clean["retention_authorized"], false);
        let dirty = status_report(b"? private-name\0! secret-name\0").unwrap();
        assert_eq!(dirty["observed_dirty"], true);
        assert!(!dirty.to_string().contains("private-name"));
        assert!(!dirty.to_string().contains("secret-name"));
        assert!(status_report(b"? truncated").is_err());
        let sha = "a".repeat(40);
        let row = format!("worktree /private\0HEAD {sha}\0detached\0locked\0\0");
        let report = worktrees_report(row.as_bytes()).unwrap();
        assert_eq!(report["locked"], 1);
        assert_eq!(report["detached"], 1);
        assert_eq!(report["retention_authorized"], false);
        assert!(!report.to_string().contains("/private"));
    }
}
