#!/usr/bin/env python3
"""Compare equivalent bounded GET/JSON tasks, not the entire GitHub adapters."""
import hashlib
import http.client
import http.server
import json
import os
from pathlib import Path
import socket
import statistics
import subprocess
import sys
import tempfile
import threading

MANIFEST = """[package]
name = "repotidy-http-library-probe"
version = "0.0.0"
edition = "2021"
rust-version = "1.90"
publish = false
[dependencies]
reqwest = { version = "=0.13.5", default-features = false, features = ["json"] }
octocrab = { version = "=0.44.0", default-features = false, features = ["default-client", "rustls", "rustls-ring"] }
rustls = { version = "=0.23.49", default-features = false, features = ["ring", "std"] }
tokio = { version = "1", features = ["rt", "macros", "time"] }
serde = { version = "1", features = ["derive"] }
serde_json = "1"
[workspace]
"""

SOURCE = r'''
use serde::Deserialize;
use std::{collections::BTreeSet, time::{Duration, Instant}};

#[derive(Deserialize)]
struct Row { id: u64 }

#[tokio::main(flavor = "current_thread")]
async fn main() {
    // Cargo feature unification can enable multiple crypto providers.
    // Select one explicitly before constructing either client.
    rustls::crypto::ring::default_provider().install_default().unwrap();
    let args: Vec<_> = std::env::args().collect();
    let (base, library, scenario) = (&args[1], &args[2], &args[3]);
    let reqwest = reqwest::Client::builder()
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .retry(reqwest::retry::never())
        .timeout(Duration::from_secs(5))
        .build().unwrap();
    let octocrab = octocrab::Octocrab::builder()
        .base_uri(base.as_str()).unwrap().build().unwrap();
    let mut samples = Vec::new();
    for _ in 0..11 {
        let start = Instant::now();
        let mut ids = BTreeSet::new();
        let mut status = "complete";
        for page in 1..=3 {
            let route = format!("/{scenario}/user/repos?per_page=100&page={page}");
            let rows: Option<Vec<Row>> = tokio::time::timeout(Duration::from_secs(5), async {
                if library == "reqwest" {
                    reqwest.get(format!("{base}{route}")).send().await.ok()?
                        .error_for_status().ok()?.json().await.ok()
                } else {
                    octocrab.get(route, None::<&()>).await.ok()
                }
            }).await.ok().flatten();
            let Some(rows) = rows else { status = "partial"; break; };
            let count = rows.len();
            let mut page_ids = BTreeSet::new();
            if count > 100 || rows.iter().any(|row| {
                row.id == 0 || ids.contains(&row.id) || !page_ids.insert(row.id)
            }) {
                status = "partial"; break;
            }
            ids.extend(page_ids);
            if count < 100 { break; }
            if page == 3 { status = "partial"; }
        }
        let elapsed = start.elapsed().as_nanos();
        let expected: BTreeSet<u64> = (1..=if scenario == "good" {101} else {100}).collect();
        assert_eq!(ids, expected);
        assert_eq!(status, if scenario == "good" {"complete"} else {"partial"});
        samples.push(elapsed);
    }
    println!("{}", serde_json::to_string(&samples[1..]).unwrap());
}
'''

SCENARIOS = (
    "good", "forbidden", "malformed", "duplicate", "rate_limited",
    "late_duplicate", "zero_id", "oversized_page",
)


def run(args, cwd, env, timeout=90):
    return subprocess.run(args, cwd=cwd, env=env, check=True, timeout=timeout,
                          text=True, stdout=subprocess.PIPE).stdout


def sha(data):
    return hashlib.sha256(data).hexdigest()


def isolated(binary, report_path):
    trace = []

    class Handler(http.server.BaseHTTPRequestHandler):
        protocol_version = "HTTP/1.1"

        def setup(self):
            super().setup()
            self.connection.setsockopt(socket.IPPROTO_TCP, socket.TCP_NODELAY, 1)

        def log_message(self, *_):
            pass

        def do_GET(self):
            trace.append((self.command, self.path, self.headers.get("Authorization")))
            scenario = self.path.split("/")[1]
            assert scenario in SCENARIOS
            assert self.headers.get("Authorization") is None
            if self.path == f"/{scenario}/user/repos?per_page=100&page=1":
                status = 200
                body = json.dumps([{"id": i} for i in range(1, 101)]).encode()
            elif self.path == f"/{scenario}/user/repos?per_page=100&page=2":
                status = {"forbidden": 403, "rate_limited": 429}.get(scenario, 200)
                body = {
                    "good": b'[{"id":101}]',
                    "forbidden": b'{"message":"Forbidden"}',
                    "malformed": b'not-json',
                    "duplicate": b'[{"id":1}]',
                    "rate_limited": b'{"message":"Rate limited"}',
                    "late_duplicate": b'[{"id":101},{"id":1}]',
                    "zero_id": b'[{"id":101},{"id":0}]',
                    "oversized_page": json.dumps([{"id": i} for i in range(101, 202)]).encode(),
                }[scenario]
            else:
                raise AssertionError("unplanned request")
            self.send_response(status)
            self.send_header("Content-Type", "application/json")
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            self.wfile.write(body)

    with http.server.ThreadingHTTPServer(("127.0.0.1", 0), Handler) as server:
        thread = threading.Thread(target=server.serve_forever, daemon=True)
        thread.start()
        rows = []
        try:
            # Calibrate the mock independently with Python's HTTP client.
            for scenario in SCENARIOS:
                client = http.client.HTTPConnection("127.0.0.1", server.server_port, timeout=5)
                try:
                    for page in (1, 2):
                        client.request("GET", f"/{scenario}/user/repos?per_page=100&page={page}")
                        response = client.getresponse()
                        body = response.read()
                        if page == 1:
                            assert response.status == 200
                            assert json.loads(body) == [{"id": i} for i in range(1, 101)]
                        elif scenario in ("forbidden", "rate_limited"):
                            assert response.status == (403 if scenario == "forbidden" else 429)
                        elif scenario == "malformed":
                            assert response.status == 200 and body == b"not-json"
                        else:
                            assert response.status == 200
                            expected_ids = {
                                "good": [101],
                                "duplicate": [1],
                                "late_duplicate": [101, 1],
                                "zero_id": [101, 0],
                                "oversized_page": list(range(101, 202)),
                            }[scenario]
                            assert json.loads(body) == [{"id": i} for i in expected_ids]
                finally:
                    client.close()
            assert len(trace) == 2 * len(SCENARIOS)
            if binary is None:
                print("HTTP oracle calibrated: 16 independent requests")
                return
            for scenario in SCENARIOS:
                for library in ("reqwest", "octocrab"):
                    start = len(trace)
                    samples = json.loads(run(
                        [binary, f"http://127.0.0.1:{server.server_port}", library, scenario],
                        Path(binary).parent, os.environ.copy(), timeout=120))
                    expected = [
                        ("GET", f"/{scenario}/user/repos?per_page=100&page={page}", None)
                        for _ in range(11) for page in (1, 2)
                    ]
                    assert trace[start:] == expected, (library, scenario, trace[start:])
                    assert len(samples) == 10
                    rows.append({"library": library, "case": scenario,
                                 "requests": len(expected), "samples_ns": samples,
                                 "median_ns": statistics.median(samples)})
        finally:
            server.shutdown()
            thread.join()
    Path(report_path).write_text(json.dumps(rows, indent=2), encoding="utf-8")


def main():
    if sys.argv[1:] == ["--oracle-only"]:
        isolated(None, None)
        return
    if len(sys.argv) == 4 and sys.argv[1] == "--isolated":
        isolated(sys.argv[2], sys.argv[3])
        return
    destination = Path("evidence").resolve()
    destination.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="repotidy-http-libraries-") as temp:
        root = Path(temp)
        (root / "src").mkdir()
        (root / "Cargo.toml").write_text(MANIFEST, encoding="utf-8")
        (root / "src/main.rs").write_text(SOURCE, encoding="utf-8")
        build_env = os.environ.copy()
        build_env["CARGO_RESOLVER_INCOMPATIBLE_RUST_VERSIONS"] = "fallback"
        run(["cargo", "+1.90.0", "generate-lockfile"], root, build_env, 180)
        run(["cargo", "+1.90.0", "build", "--release", "--locked"], root, build_env, 900)
        binary = root / "target/release/repotidy-http-library-probe"
        lock = (root / "Cargo.lock").read_bytes()
        (destination / "http-library-comparison.Cargo.lock").write_bytes(lock)
        home = root / "home"
        home.mkdir()
        report = root / "rows.json"
        # New network namespace, loopback only; drop root before running fixture.
        run(["sudo", "-n", "unshare", "--net", "--", "/bin/sh", "-ec",
             'ip link set lo up; exec setpriv --reuid "$1" --regid "$2" --clear-groups -- env -i PATH=/usr/bin:/bin HOME="$3" "$4" "$5" --isolated "$6" "$7"',
             "sh", str(os.getuid()), str(os.getgid()), str(home), sys.executable,
             str(Path(__file__).resolve()), str(binary), str(report)], root, build_env, 600)
        rows = json.loads(report.read_text(encoding="utf-8"))
        result = {
            "scope": "synthetic bounded GET and JSON; shared manual pagination; no live credentials",
            "versions": {"reqwest": "0.13.5", "octocrab": "0.44.0"},
            "compiler": run(["rustc", "+1.90.0", "-vV"], root, build_env),
            "source_sha256": sha(SOURCE.encode()), "lock_sha256": sha(lock),
            "binary_sha256": sha(binary.read_bytes()), "rows": rows,
            "network_namespace_required": True, "tls_provider": "ring",
            "oracle_calibration_requests": 2 * len(SCENARIOS),
            "product_equivalence": False,
            "speed_superiority_claimed": False,
        }
        (destination / "http-library-comparison.json").write_text(
            json.dumps(result, indent=2) + "\n", encoding="utf-8")
        print("eight cases per client, 160 timed observations and 352 verified GETs")


if __name__ == "__main__":
    main()
