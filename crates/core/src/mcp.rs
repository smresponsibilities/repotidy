//! Bounded dual-era MCP stdio, fixed historical snapshot, no privileged tools.
use crate::snapshots::Snapshot;
use serde_json::{json, Value};
use std::io::{self, BufRead, Read, Write};

const VERSION: &str = "2025-11-25";
const MODERN_VERSION: &str = "2026-07-28";
const VERSION_FIELD: &str = "io.modelcontextprotocol/protocolVersion";
const CAPABILITIES_FIELD: &str = "io.modelcontextprotocol/clientCapabilities";
const MAX_LINE: u64 = 65536;
const MAX_MESSAGES: usize = 128;

fn response(id: &Value, result: Value) -> Value {
    json!({"jsonrpc":"2.0","id":id,"result":result})
}

fn error(id: &Value, code: i32, message: &str) -> Value {
    json!({"jsonrpc":"2.0","id":id,"error":{"code":code,"message":message}})
}

fn tool() -> Value {
    json!({
        "name": "inventory_summary",
        "description": "Summarize explicitly selected historical inventory; never live authority.",
        "inputSchema": {"type":"object","properties":{},"additionalProperties":false},
        "annotations": {"readOnlyHint":true,"destructiveHint":false,"openWorldHint":false}
    })
}

fn page_tool() -> Value {
    json!({
        "name":"inventory_page",
        "description":"Read at most 100 stable-ID-ordered historical repository observations from the fixed snapshot.",
        "inputSchema":{"type":"object","properties":{
            "offset":{"type":"integer","minimum":0,"maximum":100000},
            "limit":{"type":"integer","minimum":1,"maximum":100}
        },"required":["offset","limit"],"additionalProperties":false},
        "annotations":{"readOnlyHint":true,"destructiveHint":false,"openWorldHint":false}
    })
}

fn page(snapshot: &Snapshot, arguments: Option<&Value>) -> Option<Value> {
    let args = arguments?.as_object()?;
    if args.len() != 2 {
        return None;
    }
    let offset = usize::try_from(args.get("offset")?.as_u64()?).ok()?;
    let limit = usize::try_from(args.get("limit")?.as_u64()?).ok()?;
    snapshot.inventory_page(offset, limit).ok()
}

fn changes_tool() -> Value {
    json!({
        "name":"inventory_changes",
        "description":"Compare the two pinned historical observations, or report unknown if no previous observation exists.",
        "inputSchema":{"type":"object","properties":{},"additionalProperties":false},
        "annotations":{"readOnlyHint":true,"destructiveHint":false,"openWorldHint":false}
    })
}

/// Optional evidence is pinned by trusted startup selection, never by a tool call.
#[derive(Default)]
pub struct Supplemental {
    scope: Option<crate::inventory::Scope>,
    attention: Option<Value>,
    releases: Option<Value>,
    journal: Option<Value>,
    knowledge: Option<Value>,
}

impl Supplemental {
    pub fn load(
        scope: &crate::inventory::Scope,
        attention: Option<&std::path::Path>,
        releases: Option<&std::path::Path>,
        now: u64,
    ) -> io::Result<Self> {
        let invalid = |_| io::Error::new(io::ErrorKind::InvalidData, "invalid selected evidence");
        let attention = match attention {
            Some(path) if path.is_absolute() => {
                crate::attention_store::AttentionStore::open_read_only(path)
                    .and_then(|store| store.latest(scope))
                    .map_err(invalid)?
            }
            Some(_) => {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidInput,
                    "absolute path required",
                ))
            }
            None => None,
        };
        let releases = match releases {
            Some(path) if path.is_absolute() => Some(
                crate::obligations::ReleaseStore::open_read_only(path)
                    .and_then(|store| store.queue(scope, now))
                    .map_err(|_| {
                        io::Error::new(
                            io::ErrorKind::InvalidData,
                            "invalid selected release evidence",
                        )
                    })?,
            ),
            Some(_) => {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidInput,
                    "absolute path required",
                ))
            }
            None => None,
        };
        Ok(Self {
            scope: Some(scope.clone()),
            attention,
            releases,
            journal: None,
            knowledge: None,
        })
    }

    /// Explicit local selection only. The marker has no authenticated
    /// association with the inventory scope or a verified backup.
    pub fn with_journal(
        mut self,
        snapshot: [u8; 32],
        scratch: &std::path::Path,
    ) -> io::Result<Self> {
        if self.scope.is_none() || !scratch.is_absolute() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "explicit scope and absolute scratch required",
            ));
        }
        self.journal = Some(
            crate::backup_transaction::capture_journal_report(snapshot, scratch).map_err(|_| {
                io::Error::new(io::ErrorKind::InvalidData, "invalid selected journal")
            })?,
        );
        Ok(self)
    }

    /// The explicitly selected ledger is local, not an account-scoped database.
    /// Expose only the bounded upstream index, never recipe bodies.
    pub fn with_knowledge(mut self, path: &std::path::Path) -> io::Result<Self> {
        if self.scope.is_none() || !path.is_absolute() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "explicit scope and absolute ledger required",
            ));
        }
        self.knowledge = Some(
            crate::ledger::Ledger::open_read_only(path)
                .and_then(|db| db.knowledge_index())
                .map_err(|_| {
                    io::Error::new(io::ErrorKind::InvalidData, "invalid selected ledger")
                })?,
        );
        Ok(self)
    }

    fn report(&self, snapshot: &Snapshot, name: &str) -> Option<Value> {
        if self
            .scope
            .as_ref()
            .is_some_and(|scope| scope != &snapshot.scope)
        {
            return None;
        }
        if name == "knowledge_index" {
            return Some(json!({
                "schema_version":1,"session_scope":snapshot.scope,
                "ledger":self.knowledge,"ledger_scope_authenticated":false,
                "completeness":if self.knowledge.is_some() {"historical"} else {"unknown"},
                "live_authority":false,"remote_mutation":false
            }));
        }
        if name == "backup_journal" {
            return Some(json!({
                "schema_version":1,"session_scope":snapshot.scope,
                "journal":self.journal,"journal_scope_authenticated":false,
                "completeness":if self.journal.is_some() {"unauthenticated_marker"} else {"unknown"},
                "live_authority":false,"restore_rehearsed":false,
                "retention_authorized":false,"retry_authorized":false,"remote_mutation":false
            }));
        }
        let value = match name {
            "attention_history" => &self.attention,
            "release_queue" => &self.releases,
            _ => return None,
        };
        if name == "release_queue"
            && value.as_ref().is_some_and(|report| {
                !crate::obligations::historical_queue_matches_scope(report, &snapshot.scope)
            })
        {
            return None;
        }
        Some(value.clone().unwrap_or_else(|| {
            json!({
                "schema_version":1,"scope":snapshot.scope,"completeness":"unknown",
                "reason":"no selected historical evidence","live_authority":false,
                "remote_mutation":false,"submission_authorized":false,"merge_authorized":false
            })
        }))
    }
}

fn supplemental_tool(name: &str, description: &str) -> Value {
    json!({
        "name":name,"description":description,
        "inputSchema":{"type":"object","properties":{},"additionalProperties":false},
        "annotations":{"readOnlyHint":true,"destructiveHint":false,"openWorldHint":false}
    })
}

fn tools() -> Vec<Value> {
    vec![
        tool(), page_tool(), changes_tool(),
        supplemental_tool("attention_history", "Read the explicitly selected historical attention projection, never current merge authority."),
        supplemental_tool("release_queue", "Read the explicitly selected historical release obligations, never installation or submission authority."),
        supplemental_tool("backup_journal", "Inspect explicitly selected local journal markers; no authenticated scope, restore, retention or retry authority."),
        supplemental_tool("knowledge_index", "Read the selected local upstream index only; no recipe bodies or authenticated account association."),
    ]
}

fn tool_result(
    snapshot: &Snapshot,
    previous: Option<&Snapshot>,
    supplemental: &Supplemental,
    params: &Value,
) -> Option<Value> {
    let arguments = params.get("arguments");
    match params["name"].as_str() {
        Some("inventory_summary")
            if arguments.is_none_or(|v| v.as_object().is_some_and(|o| o.is_empty())) =>
        {
            Some(snapshot.group_summary())
        }
        Some("inventory_page") => page(snapshot, arguments),
        Some("inventory_changes")
            if arguments.is_none_or(|v| v.as_object().is_some_and(|o| o.is_empty())) =>
        {
            match previous {
                Some(previous) => snapshot.changes_since(previous).ok(),
                None => Some(json!({
                    "schema_version":1,"scope":snapshot.scope,
                    "observed_at_unix":snapshot.observed_at,
                    "completeness":"unknown","reason":"two historical observations required",
                    "live_authority":false,"retention_authorized":false,"remote_mutation":false
                })),
            }
        }
        Some(
            name @ ("attention_history" | "release_queue" | "backup_journal" | "knowledge_index"),
        ) if arguments.is_none_or(|v| v.as_object().is_some_and(|o| o.is_empty())) => {
            supplemental.report(snapshot, name)
        }
        _ => None,
    }
}

fn server_info() -> Value {
    json!({"name":"repotidy","version":env!("CARGO_PKG_VERSION")})
}

fn modern_response(id: &Value, mut result: Value) -> Value {
    result["resultType"] = json!("complete");
    result["_meta"] = json!({"io.modelcontextprotocol/serverInfo":server_info()});
    response(id, result)
}

fn modern_request(
    id: &Value,
    message: &Value,
    snapshot: &Snapshot,
    previous: Option<&Snapshot>,
    supplemental: &Supplemental,
) -> Value {
    let params = &message["params"];
    let meta = &params["_meta"];
    let Some(version) = meta[VERSION_FIELD].as_str() else {
        return error(id, -32602, "Missing protocol version");
    };
    if version.len() > 64 || version.chars().any(char::is_control) {
        return error(id, -32602, "Invalid protocol version");
    }
    if version != MODERN_VERSION {
        return json!({"jsonrpc":"2.0","id":id,"error":{
            "code":-32022,"message":"Unsupported protocol version",
            "data":{"supported":[MODERN_VERSION,VERSION],"requested":version}
        }});
    }
    if !meta[CAPABILITIES_FIELD].is_object() {
        return error(id, -32602, "Missing client capabilities");
    }
    let Some(fields) = params.as_object() else {
        return error(id, -32602, "Invalid params");
    };
    match message["method"].as_str() {
        Some("server/discover" | "ping" | "tools/list") if fields.len() != 1 => {
            error(id, -32602, "Invalid params or unsupported cursor")
        }
        Some("server/discover") => modern_response(
            id,
            json!({"supportedVersions":[MODERN_VERSION,VERSION],"capabilities":{"tools":{}},
                "cacheScope":"private","ttlMs":0}),
        ),
        Some("ping") => modern_response(id, json!({})),
        Some("tools/list") => modern_response(
            id,
            json!({"tools":tools(),"cacheScope":"private","ttlMs":0}),
        ),
        Some("tools/call")
            if fields
                .keys()
                .all(|key| matches!(key.as_str(), "_meta" | "name" | "arguments")) =>
        {
            match tool_result(snapshot, previous, supplemental, params) {
                Some(value) => modern_response(
                    id,
                    json!({"content":[{"type":"text","text":value.to_string()}],
                        "structuredContent":value,"isError":false}),
                ),
                None => error(id, -32602, "Unknown tool or invalid arguments"),
            }
        }
        Some("tools/call") => error(id, -32602, "Invalid params"),
        _ => error(id, -32601, "Method not available"),
    }
}

/// Fixed allowlist. The client cannot choose a database, scope, URL or command.
pub fn serve(reader: impl BufRead, writer: impl Write, snapshot: &Snapshot) -> io::Result<()> {
    serve_with_previous(reader, writer, snapshot, None)
}

/// Both observations are selected by the caller, never the MCP client.
pub fn serve_with_previous(
    reader: impl BufRead,
    writer: impl Write,
    snapshot: &Snapshot,
    previous: Option<&Snapshot>,
) -> io::Result<()> {
    serve_with_evidence(reader, writer, snapshot, previous, &Supplemental::default())
}

pub fn serve_with_evidence(
    mut reader: impl BufRead,
    mut writer: impl Write,
    snapshot: &Snapshot,
    previous: Option<&Snapshot>,
    supplemental: &Supplemental,
) -> io::Result<()> {
    if supplemental
        .scope
        .as_ref()
        .is_some_and(|scope| scope != &snapshot.scope)
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "invalid evidence scope",
        ));
    }
    if previous.is_some_and(|old| snapshot.changes_since(old).is_err()) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "invalid historical pair",
        ));
    }
    let mut initialized = false;
    let mut ready = false;
    for _ in 0..MAX_MESSAGES {
        let mut line = Vec::new();
        let count = (&mut reader)
            .take(MAX_LINE + 1)
            .read_until(b'\n', &mut line)?;
        if count == 0 {
            return Ok(());
        }
        if count as u64 > MAX_LINE || !line.ends_with(b"\n") {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "invalid frame"));
        }
        let answer = match serde_json::from_slice::<Value>(&line) {
            Err(_) => error(&Value::Null, -32700, "Parse error"),
            Ok(message) => {
                let id = message.get("id").unwrap_or(&Value::Null);
                let method = message["method"].as_str();
                if message["jsonrpc"] != "2.0" || method.is_none() {
                    error(&Value::Null, -32600, "Invalid request")
                } else if message.get("id").is_none() {
                    if method == Some("notifications/initialized") && initialized {
                        ready = true;
                    }
                    continue;
                } else if !(id.is_string() || id.as_i64().is_some() || id.as_u64().is_some()) {
                    error(&Value::Null, -32600, "Invalid request")
                } else if message["params"]["_meta"].get(VERSION_FIELD).is_some()
                    || method == Some("server/discover")
                    || (!initialized && method != Some("initialize"))
                {
                    modern_request(id, &message, snapshot, previous, supplemental)
                } else {
                    match method {
                        Some("initialize") if !initialized => {
                            if message["params"]["protocolVersion"].as_str().is_none() {
                                error(id, -32602, "Invalid params")
                            } else {
                                initialized = true;
                                response(
                                    id,
                                    json!({
                                        "protocolVersion":VERSION,
                                        "capabilities":{"tools":{}},
                                        "serverInfo":{"name":"repotidy","version":env!("CARGO_PKG_VERSION")}
                                    }),
                                )
                            }
                        }
                        Some("ping") => response(id, json!({})),
                        Some("tools/list") if ready => response(id, json!({"tools":tools()})),
                        Some("tools/call") if ready => {
                            let params = &message["params"];
                            let result = params
                                .as_object()
                                .filter(|fields| {
                                    fields
                                        .keys()
                                        .all(|key| matches!(key.as_str(), "name" | "arguments"))
                                })
                                .and_then(|_| {
                                    tool_result(snapshot, previous, supplemental, params)
                                });
                            match result {
                                Some(value) => response(
                                    id,
                                    json!({
                                        "content":[{"type":"text","text":value.to_string()}],
                                        "structuredContent":value,
                                        "isError":false
                                    }),
                                ),
                                None => error(id, -32602, "Unknown tool or invalid arguments"),
                            }
                        }
                        _ => error(id, -32601, "Method not available"),
                    }
                }
            }
        };
        serde_json::to_writer(&mut writer, &answer)?;
        writer.write_all(b"\n")?;
        writer.flush()?;
    }
    Err(io::Error::new(io::ErrorKind::InvalidData, "message budget"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modern_discovery_and_stateless_calls_preserve_read_only_scope() {
        let snapshot = crate::report::demo();
        let meta = json!({
            "io.modelcontextprotocol/protocolVersion":MODERN_VERSION,
            "io.modelcontextprotocol/clientCapabilities":{}
        });
        let requests = [
            json!({"jsonrpc":"2.0","id":1,"method":"tools/call","params":{
                "_meta":meta,"name":"inventory_page","arguments":{"offset":0,"limit":1}}}),
            json!({"jsonrpc":"2.0","id":2,"method":"server/discover","params":{"_meta":meta}}),
            json!({"jsonrpc":"2.0","id":3,"method":"tools/list","params":{"_meta":meta}}),
            json!({"jsonrpc":"2.0","id":4,"method":"tools/call","params":{
                "_meta":meta,"name":"inventory_summary","arguments":{"db":"private"}}}),
            json!({"jsonrpc":"2.0","id":5,"method":"tools/list","params":{"_meta":{
                "io.modelcontextprotocol/protocolVersion":"1900-01-01",
                "io.modelcontextprotocol/clientCapabilities":{}}}}),
            json!({"jsonrpc":"2.0","id":6,"method":"tools/list","params":{"_meta":{
                "io.modelcontextprotocol/protocolVersion":MODERN_VERSION}}}),
            json!({"jsonrpc":"2.0","id":7,"method":"tools/list"}),
        ];
        let input = requests
            .iter()
            .map(|request| format!("{request}\n"))
            .collect::<String>();
        let mut output = Vec::new();
        serve(input.as_bytes(), &mut output, &snapshot).unwrap();
        let rows: Vec<Value> = String::from_utf8(output)
            .unwrap()
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect();
        assert_eq!(rows.len(), 7);
        assert_eq!(rows[0]["result"]["resultType"], "complete");
        assert_eq!(
            rows[0]["result"]["structuredContent"]["live_authority"],
            false
        );
        assert_eq!(rows[1]["result"]["supportedVersions"][0], MODERN_VERSION);
        assert_eq!(rows[2]["result"]["tools"].as_array().unwrap().len(), 7);
        for row in &rows[1..=2] {
            assert_eq!(row["result"]["cacheScope"], "private");
            assert_eq!(row["result"]["ttlMs"], 0);
        }
        assert!(rows[0]["result"].get("cacheScope").is_none());
        assert!(rows[0]["result"].get("ttlMs").is_none());
        assert_eq!(rows[3]["error"]["code"], -32602);
        assert_eq!(rows[4]["error"]["code"], -32022);
        assert_eq!(rows[5]["error"]["code"], -32602);
        assert_eq!(rows[6]["error"]["code"], -32602);
    }

    #[test]
    fn historical_changes_matches_snapshot_and_preserves_unknown() {
        let mut latest = crate::report::demo();
        let previous = latest.clone();
        latest.observed_at += 1;
        let request = json!({"name":"inventory_changes","arguments":{}});
        assert_eq!(
            tool_result(&latest, Some(&previous), &Supplemental::default(), &request).unwrap(),
            latest.changes_since(&previous).unwrap()
        );
        let unknown = tool_result(&latest, None, &Supplemental::default(), &request).unwrap();
        assert_eq!(unknown["completeness"], "unknown");
        assert_eq!(unknown["live_authority"], false);
        assert!(tool_result(
            &latest,
            Some(&previous),
            &Supplemental::default(),
            &json!({"name":"inventory_changes","arguments":{"scope":7}})
        )
        .is_none());
        assert!(serve_with_previous(b"".as_slice(), Vec::new(), &previous, Some(&latest)).is_err());
    }

    #[test]
    fn supplemental_tools_refuse_unselected_and_cross_scope_evidence() {
        let snapshot = crate::report::demo();
        let empty = Supplemental::default();
        for name in [
            "attention_history",
            "release_queue",
            "backup_journal",
            "knowledge_index",
        ] {
            let result = tool_result(&snapshot, None, &empty, &json!({"name":name})).unwrap();
            assert_eq!(result["completeness"], "unknown");
            assert_eq!(result["live_authority"], false);
            assert!(tool_result(
                &snapshot,
                None,
                &empty,
                &json!({"name":name,"arguments":{"path":"forbidden"}})
            )
            .is_none());
        }
        let mut other = snapshot.scope.clone();
        other.selection += 1;
        let wrong = Supplemental::load(&other, None, None, 1).unwrap();
        assert!(serve_with_evidence(b"".as_slice(), Vec::new(), &snapshot, None, &wrong).is_err());
    }

    #[test]
    fn release_tool_refuses_other_scope_and_asserted_authority() {
        let snapshot = crate::report::demo();
        let report = json!({
            "scope":snapshot.scope,"completeness":"partial","live_authority":false,
            "installation_verified":false,"submission_authorized":false,
            "remote_mutation":false,"rows":[{"decision":{"state":"unknown"}}]
        });
        let mut selected = Supplemental {
            scope: Some(snapshot.scope.clone()),
            releases: Some(report.clone()),
            ..Default::default()
        };
        assert_eq!(
            selected.report(&snapshot, "release_queue"),
            Some(report.clone())
        );
        for field in ["scope", "live_authority", "submission_authorized"] {
            let mut changed = report.clone();
            changed[field] = json!(true);
            selected.releases = Some(changed);
            assert!(selected.report(&snapshot, "release_queue").is_none());
        }
    }

    #[test]
    fn journal_tool_pins_untrusted_markers_without_scope_or_restore_authority() {
        let snapshot = crate::report::demo();
        let root = tempfile::tempdir().unwrap();
        let id = [8; 32];
        let journal = root
            .path()
            .join(format!("repotidy-capture-{}", "08".repeat(32)));
        std::fs::create_dir(&journal).unwrap();
        for phase in ["staged", "captured", "verified"] {
            std::fs::write(journal.join(phase), b"repotidy-capture-journal-v1\n").unwrap();
        }
        let selected = Supplemental::load(&snapshot.scope, None, None, 1)
            .unwrap()
            .with_journal(id, root.path())
            .unwrap();
        std::fs::remove_file(journal.join("verified")).unwrap();
        let report = tool_result(
            &snapshot,
            None,
            &selected,
            &json!({"name":"backup_journal"}),
        )
        .unwrap();
        assert_eq!(
            report["journal"]["journal_state"],
            "verified_marker_observed"
        );
        for key in [
            "journal_scope_authenticated",
            "live_authority",
            "restore_rehearsed",
            "retention_authorized",
            "retry_authorized",
            "remote_mutation",
        ] {
            assert_eq!(report[key], false);
        }
        assert!(Supplemental::default()
            .with_journal(id, root.path())
            .is_err());
        assert!(Supplemental::load(&snapshot.scope, None, None, 1)
            .unwrap()
            .with_journal([0; 32], root.path())
            .is_err());
    }

    #[test]
    fn knowledge_tool_pins_index_without_disclosing_recipe_bodies() {
        let snapshot = crate::report::demo();
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("ledger.db");
        let mut ledger = crate::ledger::Ledger::open(&path).unwrap();
        let upstream = crate::inventory::RepoId::new("github.com", 42).unwrap();
        ledger.observe_upstream(&upstream, "fixture/old").unwrap();
        ledger
            .record_recipe(&upstream, "private", 1, "fixture-private-body")
            .unwrap();
        let expected = ledger.knowledge_index().unwrap();
        let selected = Supplemental::load(&snapshot.scope, None, None, 1)
            .unwrap()
            .with_knowledge(&path)
            .unwrap();
        ledger.observe_upstream(&upstream, "fixture/new").unwrap();
        let report = tool_result(
            &snapshot,
            None,
            &selected,
            &json!({"name":"knowledge_index"}),
        )
        .unwrap();
        assert_eq!(report["ledger"], expected);
        assert_eq!(report["ledger_scope_authenticated"], false);
        assert_eq!(report["live_authority"], false);
        assert!(!report.to_string().contains("fixture-private-body"));
        assert!(!report.to_string().contains("fixture/new"));
        assert!(Supplemental::default().with_knowledge(&path).is_err());
        let missing = root.path().join("missing.db");
        assert!(Supplemental::load(&snapshot.scope, None, None, 1)
            .unwrap()
            .with_knowledge(&missing)
            .is_err());
        assert!(!missing.exists());
    }

    #[test]
    fn inventory_page_rejects_invalid_bounds_and_scope() {
        let snapshot = crate::report::demo();
        let result = page(&snapshot, Some(&json!({"offset":0,"limit":1}))).unwrap();
        assert_eq!(result["next_offset"], 1);
        assert_eq!(result["source_complete"], false);
        assert_eq!(result["live_authority"], false);
        for arguments in [
            json!({"offset":-1,"limit":1}),
            json!({"offset":0,"limit":101}),
            json!({"offset":0,"limit":1,"scope":2}),
            json!({"offset":0,"limit":"1"}),
            json!({"offset":3,"limit":1}),
        ] {
            assert!(page(&snapshot, Some(&arguments)).is_none());
        }
    }

    #[test]
    fn fixed_tools_reject_mutation_and_scope_override() {
        let snapshot = crate::report::demo();
        let requests = [
            json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":VERSION}}),
            json!({"jsonrpc":"2.0","method":"notifications/initialized"}),
            json!({"jsonrpc":"2.0","id":2,"method":"tools/list"}),
            json!({"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"inventory_summary"}}),
            json!({"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"delete_repo"}}),
            json!({"jsonrpc":"2.0","id":5,"method":"tools/call","params":{"name":"inventory_summary","arguments":{"db":"/private"}}}),
        ];
        let input = requests
            .iter()
            .map(|request| format!("{request}\n"))
            .collect::<String>();
        let mut output = Vec::new();
        serve(input.as_bytes(), &mut output, &snapshot).unwrap();
        let text = String::from_utf8(output).unwrap();
        let rows: Vec<Value> = text
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect();
        assert_eq!(rows.len(), 5);
        assert_eq!(rows[1]["result"]["tools"][0]["name"], "inventory_summary");
        assert!(rows[1]["result"].get("cacheScope").is_none());
        assert!(rows[1]["result"].get("ttlMs").is_none());
        assert_eq!(
            rows[2]["result"]["structuredContent"]["live_authority"],
            false
        );
        assert_eq!(rows[3]["error"]["code"], -32602);
        assert_eq!(rows[4]["error"]["code"], -32602);
        assert!(!text.contains("/private"));
        let oversized = vec![b'a'; MAX_LINE as usize + 1];
        assert!(serve(oversized.as_slice(), Vec::new(), &snapshot).is_err());
    }
}
