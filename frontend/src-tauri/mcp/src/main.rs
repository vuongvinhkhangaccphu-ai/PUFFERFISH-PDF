mod engine;
mod tools;
mod watermark;

use engine::EngineClient;
use serde_json::{json, Value};
use std::io::{self, BufRead, Write};

const SERVER_NAME: &str = "pufferfish-pdf";
const SERVER_VERSION: &str = env!("CARGO_PKG_VERSION");
const DEFAULT_PROTOCOL_VERSION: &str = "2024-11-05";

fn write_message(out: &mut impl Write, payload: &Value) -> io::Result<()> {
    let encoded = serde_json::to_string(payload)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
    writeln!(out, "{}", encoded)?;
    out.flush()
}

fn jsonrpc_ok(id: Value, result: Value) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "result": result
    })
}

fn jsonrpc_err(id: Value, code: i64, message: impl Into<String>) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "error": {
            "code": code,
            "message": message.into()
        }
    })
}

fn handle_request(engine: &mut EngineClient, req: Value) -> Option<Value> {
    let id = req.get("id").cloned();
    let method = req.get("method").and_then(|v| v.as_str()).unwrap_or("");
    let params = req.get("params").cloned().unwrap_or_else(|| json!({}));

    // Notifications do not have an `id` and must not receive a response.
    let id = id?;

    match method {
        "initialize" => {
            let protocol_version = params
                .get("protocolVersion")
                .and_then(|v| v.as_str())
                .unwrap_or(DEFAULT_PROTOCOL_VERSION);
            Some(jsonrpc_ok(
                id,
                json!({
                    "protocolVersion": protocol_version,
                    "capabilities": {
                        "tools": {
                            "listChanged": false
                        }
                    },
                    "serverInfo": {
                        "name": SERVER_NAME,
                        "version": SERVER_VERSION
                    },
                    "instructions": "PufferFish PDF local offline MCP server. Connects automatically to the running PufferFish PDF desktop app (or launches the bundled PDF engine headlessly). Use open_in_pufferfish_pdf after creating a PDF to display it live in the desktop app."
                }),
            ))
        }
        "ping" => Some(jsonrpc_ok(id, json!({}))),
        "tools/list" => Some(jsonrpc_ok(
            id,
            json!({
                "tools": tools::tool_definitions()
            }),
        )),
        "tools/call" => {
            let Some(tool_name) = params.get("name").and_then(|v| v.as_str()) else {
                return Some(jsonrpc_err(id, -32602, "Missing tool name in tools/call"));
            };
            let tool_args = params
                .get("arguments")
                .cloned()
                .unwrap_or_else(|| json!({}));

            let result = match tools::dispatch_tool(engine, tool_name, &tool_args) {
                Ok(data) => {
                    let pretty =
                        serde_json::to_string_pretty(&data).unwrap_or_else(|_| data.to_string());
                    json!({
                        "content": [
                            {
                                "type": "text",
                                "text": pretty
                            }
                        ],
                        "isError": false
                    })
                }
                Err(err_msg) => json!({
                    "content": [
                        {
                            "type": "text",
                            "text": err_msg
                        }
                    ],
                    "isError": true
                }),
            };
            Some(jsonrpc_ok(id, result))
        }
        "resources/list" => Some(jsonrpc_ok(id, json!({ "resources": [] }))),
        "prompts/list" => Some(jsonrpc_ok(id, json!({ "prompts": [] }))),
        other => Some(jsonrpc_err(
            id,
            -32601,
            format!("Method not found: {}", other),
        )),
    }
}

fn main() {
    let mut engine = match EngineClient::new() {
        Ok(client) => client,
        Err(err) => {
            eprintln!("[pufferfish-pdf-mcp] Startup error: {}", err);
            std::process::exit(1);
        }
    };

    let stdin = io::stdin();
    let stdout = io::stdout();
    let mut out = io::BufWriter::new(stdout.lock());

    for line in stdin.lock().lines() {
        let Ok(raw) = line else {
            break;
        };
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            continue;
        }

        let response = match serde_json::from_str::<Value>(trimmed) {
            Ok(req) => handle_request(&mut engine, req),
            Err(err) => Some(jsonrpc_err(
                Value::Null,
                -32700,
                format!("Parse error: {}", err),
            )),
        };

        let Some(resp) = response else {
            continue;
        };
        if let Err(err) = write_message(&mut out, &resp) {
            eprintln!("[pufferfish-pdf-mcp] Failed writing stdout: {}", err);
            break;
        }
    }
}
