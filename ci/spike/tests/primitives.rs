use rusqlite::{backup::Backup, Connection};
use std::io::{Read, Write};
use std::net::TcpListener;
use std::thread;
use std::time::Duration;

#[test]
fn independent_knowledge_survives_tombstone_and_new_identity() {
    let db = Connection::open_in_memory().unwrap();
    db.execute_batch(
        "PRAGMA foreign_keys=ON;
        CREATE TABLE upstream(id TEXT PRIMARY KEY);
        CREATE TABLE workspace(id TEXT PRIMARY KEY, upstream_id TEXT NOT NULL REFERENCES upstream(id), retired INTEGER NOT NULL DEFAULT 0);
        CREATE TABLE recipe(id TEXT PRIMARY KEY, upstream_id TEXT NOT NULL REFERENCES upstream(id));
        INSERT INTO upstream VALUES ('u');
        INSERT INTO workspace VALUES ('old','u',0);
        INSERT INTO recipe VALUES ('rule','u');
        UPDATE workspace SET retired=1 WHERE id='old';
        INSERT INTO workspace VALUES ('new','u',0);",
    )
    .unwrap();
    let upstream: String = db
        .query_row("SELECT upstream_id FROM recipe", [], |r| r.get(0))
        .unwrap();
    assert_eq!(upstream, "u");
    let count: i64 = db
        .query_row("SELECT count(*) FROM workspace", [], |r| r.get(0))
        .unwrap();
    assert_eq!(count, 2);
    assert!(db.execute("DELETE FROM upstream WHERE id='u'", []).is_err());
}

#[test]
fn backup_includes_wal_and_passes_integrity_checks() {
    let root = tempfile::tempdir().unwrap();
    let db = Connection::open(root.path().join("source.db")).unwrap();
    db.execute_batch(
        "PRAGMA journal_mode=WAL; PRAGMA wal_autocheckpoint=0; PRAGMA foreign_keys=ON;
         CREATE TABLE upstream(id TEXT PRIMARY KEY);
         CREATE TABLE recipe(id TEXT PRIMARY KEY, upstream_id TEXT REFERENCES upstream(id));
         INSERT INTO upstream VALUES ('u');
         INSERT INTO recipe VALUES ('wal-only','u');",
    )
    .unwrap();
    let mut snapshot = Connection::open(root.path().join("snapshot.db")).unwrap();
    {
        let backup = Backup::new(&db, &mut snapshot).unwrap();
        backup
            .run_to_completion(16, Duration::from_millis(1), None)
            .unwrap();
    }
    let count: i64 = snapshot
        .query_row("SELECT count(*) FROM recipe", [], |r| r.get(0))
        .unwrap();
    assert_eq!(count, 1);
    let integrity: String = snapshot
        .query_row("PRAGMA integrity_check", [], |r| r.get(0))
        .unwrap();
    assert_eq!(integrity, "ok");
    let mut stmt = snapshot.prepare("PRAGMA foreign_key_check").unwrap();
    assert!(stmt.query([]).unwrap().next().unwrap().is_none());
}

#[test]
fn transactional_schema_rollback() {
    let mut db = Connection::open_in_memory().unwrap();
    {
        let tx = db.transaction().unwrap();
        tx.execute_batch("CREATE TABLE migration_partial(id INT);")
            .unwrap();
        // Simulate interruption before commit.
    }
    let count: i64 = db
        .query_row(
            "SELECT count(*) FROM sqlite_master WHERE name='migration_partial'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(count, 0);
}

fn mock(response: &'static str) -> (String, thread::JoinHandle<String>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let handle = thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        stream.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        let mut request = Vec::new();
        while !request.ends_with(b"\r\n\r\n") {
            let mut byte = [0];
            if stream.read(&mut byte).unwrap() == 0 {
                break;
            }
            request.push(byte[0]);
            assert!(request.len() < 8192);
        }
        stream.write_all(response.as_bytes()).unwrap();
        String::from_utf8(request).unwrap()
    });
    (format!("http://{address}/user/repos"), handle)
}

fn client() -> reqwest::blocking::Client {
    reqwest::blocking::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .no_proxy()
        .timeout(Duration::from_secs(5))
        .build()
        .unwrap()
}

#[test]
fn redirects_not_followed_and_http_get_only() {
    let (url, trace) = mock(
        "HTTP/1.1 302 Found\r\nLocation: http://127.0.0.1:1/forbidden\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
    );
    let result = client().get(url).send().unwrap();
    assert_eq!(result.status().as_u16(), 302);
    let trace = trace.join().unwrap();
    assert!(trace.starts_with("GET /user/repos HTTP/1.1"));
    assert!(!trace.to_ascii_lowercase().contains("authorization:"));
}

#[test]
fn bounded_json_response_and_typed_identity() {
    let (url, trace) = mock(
        "HTTP/1.1 200 OK\r\nContent-Length: 8\r\nConnection: close\r\n\r\n[1,2,3] ",
    );
    let response = client().get(url).send().unwrap();
    let mut body = Vec::new();
    response.take(17).read_to_end(&mut body).unwrap();
    assert!(body.len() <= 16);
    let ids: Vec<u64> = serde_json::from_slice(&body).unwrap();
    assert_eq!(ids, vec![1, 2, 3]);
    assert!(trace.join().unwrap().starts_with("GET "));
}
