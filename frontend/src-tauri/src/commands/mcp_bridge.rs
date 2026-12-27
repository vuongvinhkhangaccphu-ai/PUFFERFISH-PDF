use crate::commands::backend::get_backend_port;
use crate::commands::window::{forward_files_to_window, target_window_label, MAIN_WINDOW_LABEL};
use crate::utils::{add_log, app_data_dir};
use serde::{Deserialize, Serialize};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU16, Ordering};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Manager};

const BRIDGE_FILENAME: &str = "runtime-bridge.json";

static BRIDGE_PORT: AtomicU16 = AtomicU16::new(0);
static LAST_RESOURCE_DIR: Mutex<Option<PathBuf>> = Mutex::new(None);

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RuntimeBridgeState {
    pub pid: u32,
    pub engine_port: Option<u16>,
    pub bridge_port: Option<u16>,
    pub app_exe: Option<String>,
    pub resource_dir: Option<String>,
    pub updated_at_ms: u64,
}

#[derive(Debug, Deserialize)]
struct OpenFilesPayload {
    paths: Vec<String>,
}

fn bridge_file_path() -> PathBuf {
    app_data_dir().join(BRIDGE_FILENAME)
}

fn now_millis() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

pub fn set_resource_dir(resource_dir: &Path) {
    if let Ok(mut guard) = LAST_RESOURCE_DIR.lock() {
        *guard = Some(resource_dir.to_path_buf());
    }
}

pub fn write_runtime_bridge(engine_port: Option<u16>) {
    let dir = app_data_dir();
    if let Err(err) = std::fs::create_dir_all(&dir) {
        add_log(format!(
            "[mcp-bridge] Failed to create app data dir: {}",
            err
        ));
        return;
    }

    let bridge_port = match BRIDGE_PORT.load(Ordering::Acquire) {
        0 => None,
        port => Some(port),
    };
    let app_exe = std::env::current_exe()
        .ok()
        .map(|p| p.to_string_lossy().to_string());
    let resource_dir = LAST_RESOURCE_DIR
        .lock()
        .ok()
        .and_then(|g| g.as_ref().map(|p| p.to_string_lossy().to_string()));

    let state = RuntimeBridgeState {
        pid: std::process::id(),
        engine_port,
        bridge_port,
        app_exe,
        resource_dir,
        updated_at_ms: now_millis(),
    };

    let Ok(json) = serde_json::to_string_pretty(&state) else {
        return;
    };

    let target = bridge_file_path();
    if let Err(err) = std::fs::write(&target, json) {
        add_log(format!("[mcp-bridge] Failed to write bridge file: {}", err));
    }
}

pub fn remove_runtime_bridge() {
    let target = bridge_file_path();
    let Ok(content) = std::fs::read_to_string(&target) else {
        return;
    };
    let is_owner = serde_json::from_str::<RuntimeBridgeState>(&content)
        .map(|state| state.pid == std::process::id())
        .unwrap_or(false);
    if is_owner {
        let _ = std::fs::remove_file(&target);
    }
}

fn json_response(
    status: u16,
    body: serde_json::Value,
) -> tiny_http::Response<std::io::Cursor<Vec<u8>>> {
    let bytes = serde_json::to_vec(&body).unwrap_or_else(|_| b"{}".to_vec());
    let mut response = tiny_http::Response::from_data(bytes).with_status_code(status);
    if let Ok(header) =
        tiny_http::Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..])
    {
        response.add_header(header);
    }
    if let Ok(header) = tiny_http::Header::from_bytes(&b"Connection"[..], &b"close"[..]) {
        response.add_header(header);
    }
    response
}

fn handle_request(app: &AppHandle, mut request: tiny_http::Request) {
    let method = request.method().as_str().to_string();
    let url = request.url().to_string();

    if method == "GET" && url == "/health" {
        let bridge_port = BRIDGE_PORT.load(Ordering::Acquire);
        let payload = serde_json::json!({
            "status": "ok",
            "app": "pufferfish-pdf",
            "pid": std::process::id(),
            "engine_port": get_backend_port(),
            "bridge_port": if bridge_port == 0 { None } else { Some(bridge_port) },
        });
        let _ = request.respond(json_response(200, payload));
        return;
    }

    if method == "POST" && url == "/open" {
        let mut raw_body = String::new();
        if let Err(err) = request
            .as_reader()
            .take(64 * 1024)
            .read_to_string(&mut raw_body)
        {
            let _ = request.respond(json_response(
                400,
                serde_json::json!({ "error": format!("Failed to read body: {}", err) }),
            ));
            return;
        }

        let payload: OpenFilesPayload = match serde_json::from_str(&raw_body) {
            Ok(parsed) => parsed,
            Err(err) => {
                let _ = request.respond(json_response(
                    400,
                    serde_json::json!({ "error": format!("Invalid JSON payload: {}", err) }),
                ));
                return;
            }
        };

        let existing: Vec<String> = payload
            .paths
            .into_iter()
            .filter(|p| Path::new(p).is_file())
            .collect();

        if existing.is_empty() {
            let _ = request.respond(json_response(
                400,
                serde_json::json!({ "error": "No existing files were provided" }),
            ));
            return;
        }

        let label = target_window_label(app).unwrap_or_else(|| MAIN_WINDOW_LABEL.to_string());
        forward_files_to_window(app, &label, existing.clone());
        if let Some(window) = app.get_webview_window(&label) {
            let _ = window.unminimize();
            let _ = window.set_focus();
        }
        add_log(format!(
            "[mcp-bridge] Opened {} file(s) in window '{}'",
            existing.len(),
            label
        ));

        let _ = request.respond(json_response(
            200,
            serde_json::json!({ "opened": existing, "window": label }),
        ));
        return;
    }

    let _ = request.respond(json_response(
        404,
        serde_json::json!({ "error": "Not found" }),
    ));
}

pub fn start_mcp_bridge(app: AppHandle) {
    let server = match tiny_http::Server::http("127.0.0.1:0") {
        Ok(srv) => srv,
        Err(err) => {
            add_log(format!(
                "[mcp-bridge] Failed to bind loopback bridge: {}",
                err
            ));
            return;
        }
    };

    let port = match server.server_addr() {
        tiny_http::ListenAddr::IP(addr) => addr.port(),
        #[cfg(unix)]
        tiny_http::ListenAddr::Unix(_) => {
            add_log("[mcp-bridge] Loopback bridge bound to Unix socket instead of TCP".to_string());
            return;
        }
    };

    BRIDGE_PORT.store(port, Ordering::Release);
    add_log(format!(
        "[mcp-bridge] Listening on http://127.0.0.1:{}",
        port
    ));
    write_runtime_bridge(get_backend_port());

    std::thread::spawn(move || {
        for request in server.incoming_requests() {
            handle_request(&app, request);
        }
    });
}
