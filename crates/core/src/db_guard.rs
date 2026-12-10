//! Explicit-path database guards. No claim of ownership/ACL verification or
//! race-free directory traversal. New Unix files are private from creation.
use rusqlite::{Connection, OpenFlags};
use std::fs::{self, OpenOptions};
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum PathError {
    Invalid,
    Io,
    Database,
}

fn check_file(path: &Path) -> Result<(), PathError> {
    match fs::symlink_metadata(path) {
        Ok(meta) => {
            if !meta.is_file() || meta.file_type().is_symlink() {
                return Err(PathError::Invalid);
            }
            #[cfg(unix)]
            {
                use std::os::unix::fs::MetadataExt;
                if meta.nlink() != 1 {
                    return Err(PathError::Invalid);
                }
            }
            #[cfg(windows)]
            {
                use std::os::windows::fs::MetadataExt;
                if meta.file_attributes() & 0x400 != 0 {
                    return Err(PathError::Invalid);
                }
            }
            Ok(())
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(_) => Err(PathError::Io),
    }
}

fn sidecars(path: &Path) -> [PathBuf; 3] {
    ["-wal", "-shm", "-journal"].map(|suffix| {
        let mut name = path.as_os_str().to_os_string();
        name.push(suffix);
        PathBuf::from(name)
    })
}

/// Canonicalize the explicitly selected parent (system temp aliases are allowed).
/// Refuse symlink, reparse-point and Unix hard-linked database/sidecar files.
/// The caller must still control the directory and prevent concurrent replacement.
pub(crate) fn open(path: &Path, write: bool, create: bool) -> Result<Connection, PathError> {
    let name = path.file_name().ok_or(PathError::Invalid)?;
    if !matches!(
        path.components().next_back(),
        Some(std::path::Component::Normal(_))
    ) {
        return Err(PathError::Invalid);
    }
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let parent = fs::canonicalize(parent).map_err(|_| PathError::Io)?;
    let path = parent.join(name);
    check_file(&path)?;
    for sidecar in sidecars(&path) {
        check_file(&sidecar)?;
    }
    if create && !path.exists() {
        let mut options = OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        options.open(&path).map_err(|_| PathError::Io)?;
    }
    let flags = if write {
        OpenFlags::SQLITE_OPEN_READ_WRITE
    } else {
        OpenFlags::SQLITE_OPEN_READ_ONLY
    };
    let conn = Connection::open_with_flags(&path, flags | OpenFlags::SQLITE_OPEN_NOFOLLOW)
        .map_err(|_| PathError::Database)?;
    configure(&conn).map_err(|_| PathError::Database)?;
    Ok(conn)
}

pub(crate) fn configure(conn: &Connection) -> rusqlite::Result<()> {
    conn.pragma_update(None, "trusted_schema", false)?;
    conn.pragma_update(None, "foreign_keys", true)?;
    Ok(())
}

pub(crate) fn schema_objects(conn: &Connection) -> rusqlite::Result<Vec<(String, String, String)>> {
    let mut stmt=conn.prepare("SELECT type,name,coalesce(sql,'') FROM sqlite_master WHERE name NOT LIKE 'sqlite_%' ORDER BY type,name")?;
    let rows = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
    rows.collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fresh_file_is_exclusive_and_read_only_does_not_create() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("state.db");
        assert!(open(&path, false, false).is_err());
        assert!(!path.exists());
        let conn = open(&path, true, true).unwrap();
        let trusted: i64 = conn
            .query_row("PRAGMA trusted_schema", [], |r| r.get(0))
            .unwrap();
        assert_eq!(trusted, 0);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(fs::metadata(&path).unwrap().permissions().mode() & 0o077, 0);
        }
        drop(conn);
        assert!(open(&path, false, false).is_ok());
    }

    #[cfg(unix)]
    #[test]
    fn refuses_linked_database_and_sidecar_without_touching_target() {
        let root = tempfile::tempdir().unwrap();
        let original = root.path().join("original");
        fs::write(&original, b"do not touch").unwrap();
        let path = root.path().join("state.db");
        std::os::unix::fs::symlink(&original, &path).unwrap();
        assert!(matches!(open(&path, true, true), Err(PathError::Invalid)));
        fs::remove_file(&path).unwrap();
        fs::hard_link(&original, &path).unwrap();
        assert!(matches!(open(&path, true, true), Err(PathError::Invalid)));
        fs::remove_file(&path).unwrap();
        let wal = root.path().join("state.db-wal");
        std::os::unix::fs::symlink(&original, &wal).unwrap();
        assert!(matches!(open(&path, true, true), Err(PathError::Invalid)));
        assert!(!path.exists());
        assert_eq!(fs::read(&original).unwrap(), b"do not touch");
    }
}
