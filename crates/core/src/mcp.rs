//! Legacy MCP 2025-11-25 stdio, fixed historical snapshot, no privileged tools.
use crate::snapshots::Snapshot;
use serde_json::{json, Value};
use std::io::{self, BufRead, Read, Write};

const VERSION: &str = "2025-11-25";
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

/// Fixed allowlist. The client cannot choose a database, scope, URL or command.
pub fn serve(
    mut reader: impl BufRead,
    mut writer: impl Write,
    snapshot: &Snapshot,
) -> io::Result<()> {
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
                        Some("tools/list") if ready => {
                            response(id, json!({"tools":[tool(),page_tool()]}))
                        }
                        Some("tools/call") if ready => {
                            let params = &message["params"];
                            let arguments = params.get("arguments");
                            let result = match params["name"].as_str() {
                                Some("inventory_summary")
                                    if arguments.is_none_or(|v| {
                                        v.as_object().is_some_and(|o| o.is_empty())
                                    }) =>
                                {
                                    Some(snapshot.group_summary())
                                }
                                Some("inventory_page") => page(snapshot, arguments),
                                _ => None,
                            };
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
