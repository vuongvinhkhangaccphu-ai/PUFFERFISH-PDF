use reqwest::blocking::{multipart::Form, Client};
use serde::{Deserialize, Serialize};
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const BRIDGE_FILENAME: &str = "runtime-bridge.json";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RuntimeBridgeState {
    pub pid: u32,
    pub engine_port: Option<u16>,
    pub bridge_port: Option<u16>,
    pub app_exe: Option<String>,
    pub resource_dir: Option<String>,
    pub updated_at_ms: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct EngineStatus {
    pub connected: bool,
    pub mode: String,
    pub engine_url: Option<String>,
    pub desktop_bridge_url: Option<String>,
    pub desktop_app_running: bool,
    pub app_exe: Option<String>,
    pub resource_dir: Option<String>,
}

struct ManagedEngine {
    child: Child,
    base_url: String,
    shutdown_file: PathBuf,
}

pub struct EngineClient {
    http: Client,
    managed: Option<ManagedEngine>,
}

impl Drop for EngineClient {
    fn drop(&mut self) {
        if let Some(mut managed) = self.managed.take() {
            let _ = std::fs::write(&managed.shutdown_file, b"stop");
            let deadline = Instant::now() + Duration::from_secs(5);
            while Instant::now() < deadline {
                if let Ok(Some(_)) = managed.child.try_wait() {
                    let _ = std::fs::remove_file(&managed.shutdown_file);
                    return;
                }
                std::thread::sleep(Duration::from_millis(80));
            }
            let _ = managed.child.kill();
            let _ = managed.child.wait();
            let _ = std::fs::remove_file(&managed.shutdown_file);
        }
    }
}

pub fn app_data_dir() -> PathBuf {
    if let Ok(custom) = std::env::var("PUFFERFISH_PDF_DATA_DIR") {
        let trimmed = custom.trim();
        if !trimmed.is_empty() {
            return normalize_host_path(trimmed);
        }
    }

    if cfg!(target_os = "macos") {
        let home = std::env::var("HOME").unwrap_or_else(|_| "/tmp".to_string());
        PathBuf::from(home)
            .join("Library")
            .join("Application Support")
            .join("PufferFish-PDF")
    } else if cfg!(target_os = "windows") {
        let appdata = std::env::var("APPDATA")
            .unwrap_or_else(|_| std::env::temp_dir().to_string_lossy().to_string());
        PathBuf::from(appdata).join("PufferFish-PDF")
    } else {
        if let Some(wsl_dir) = find_wsl_windows_app_data_dir() {
            return wsl_dir;
        }
        let home = std::env::var("HOME").unwrap_or_else(|_| "/tmp".to_string());
        PathBuf::from(home).join(".config").join("PufferFish-PDF")
    }
}

/// Parse the WSL2 Windows host gateway IP from `/proc/net/route` (e.g. `172.18.48.1`).
#[cfg(target_os = "linux")]
fn wsl_host_ip() -> Option<String> {
    let content = std::fs::read_to_string("/proc/net/route").ok()?;
    for line in content.lines().skip(1) {
        let cols: Vec<&str> = line.split_whitespace().collect();
        if cols.len() >= 3 && cols[1] == "00000000" {
            let gw = u32::from_str_radix(cols[2], 16).ok()?;
            if gw != 0 {
                let bytes = gw.to_le_bytes();
                return Some(format!(
                    "{}.{}.{}.{}",
                    bytes[0], bytes[1], bytes[2], bytes[3]
                ));
            }
        }
    }
    None
}

fn candidate_hosts() -> Vec<String> {
    let mut hosts = vec!["127.0.0.1".to_string()];
    #[cfg(target_os = "linux")]
    if let Some(ip) = wsl_host_ip().filter(|ip| ip != "127.0.0.1") {
        hosts.push(ip);
    }
    hosts
}

/// Convert a Windows path (`D:\Docs\file.pdf`) <-> WSL path (`/mnt/d/Docs/file.pdf`)
/// to match the current OS filesystem.
pub fn normalize_host_path(raw: &str) -> PathBuf {
    let trimmed = raw.trim();
    #[cfg(target_os = "linux")]
    {
        let bytes = trimmed.as_bytes();
        if bytes.len() >= 3
            && bytes[0].is_ascii_alphabetic()
            && bytes[1] == b':'
            && (bytes[2] == b'\\' || bytes[2] == b'/')
        {
            let drive = (bytes[0] as char).to_ascii_lowercase();
            let rest = trimmed[3..].replace('\\', "/");
            return PathBuf::from(format!("/mnt/{}/{}", drive, rest));
        }
    }
    #[cfg(target_os = "windows")]
    {
        if trimmed.starts_with("/mnt/") {
            return PathBuf::from(to_windows_path(Path::new(trimmed)));
        }
    }
    PathBuf::from(trimmed)
}

/// Discover recent engine ports from `logs/info.log` so MCP can attach to an
/// already-running PufferFish PDF desktop app even if it predates `runtime-bridge.json`.
fn recent_ports_from_info_log() -> Vec<u16> {
    let log_path = app_data_dir().join("logs").join("info.log");
    let Ok(content) = std::fs::read_to_string(&log_path) else {
        return Vec::new();
    };
    let mut ports = Vec::new();
    for line in content.lines().rev() {
        let Some(port) = extract_port_from_log(line) else {
            continue;
        };
        if !ports.contains(&port) {
            ports.push(port);
            if ports.len() >= 5 {
                break;
            }
        }
    }
    ports
}

/// Convert a WSL `/mnt/<drive>/...` path to a Windows `<DRIVE>:\...` path for Windows `.exe` interop.
pub fn to_windows_path(path: &Path) -> String {
    let raw = path.to_string_lossy();
    if let Some(rest) = raw.strip_prefix("/mnt/") {
        let mut chars = rest.chars();
        if let Some(drive) = chars.next().filter(|c| c.is_ascii_alphabetic()) {
            let tail = chars.as_str();
            if tail.is_empty() {
                return format!("{}:\\", drive.to_ascii_uppercase());
            }
            if let Some(after_slash) = tail.strip_prefix('/') {
                return format!(
                    "{}:\\{}",
                    drive.to_ascii_uppercase(),
                    after_slash.replace('/', "\\")
                );
            }
        }
    }
    raw.to_string()
}

fn find_wsl_windows_app_data_dir() -> Option<PathBuf> {
    #[cfg(target_os = "linux")]
    {
        let users_dir = Path::new("/mnt/c/Users");
        let entries = std::fs::read_dir(users_dir).ok()?;
        let mut best_with_bridge: Option<(u64, PathBuf)> = None;
        let mut existing_dir: Option<PathBuf> = None;

        for entry in entries.flatten() {
            let candidate = entry
                .path()
                .join("AppData")
                .join("Roaming")
                .join("PufferFish-PDF");
            if !candidate.is_dir() {
                continue;
            }
            if let Ok(content) = std::fs::read_to_string(candidate.join(BRIDGE_FILENAME)) {
                if let Ok(state) = serde_json::from_str::<RuntimeBridgeState>(&content) {
                    let replace = best_with_bridge
                        .as_ref()
                        .map(|(ts, _)| state.updated_at_ms > *ts)
                        .unwrap_or(true);
                    if replace {
                        best_with_bridge = Some((state.updated_at_ms, candidate.clone()));
                    }
                }
            }
            if existing_dir.is_none() {
                existing_dir = Some(candidate);
            }
        }

        best_with_bridge.map(|(_, p)| p).or(existing_dir)
    }
    #[cfg(not(target_os = "linux"))]
    {
        None
    }
}

fn read_runtime_bridge() -> Option<RuntimeBridgeState> {
    let mut paths = vec![app_data_dir().join(BRIDGE_FILENAME)];
    #[cfg(target_os = "linux")]
    {
        if let Ok(entries) = std::fs::read_dir("/mnt/c/Users") {
            for entry in entries.flatten() {
                paths.push(
                    entry
                        .path()
                        .join("AppData")
                        .join("Roaming")
                        .join("PufferFish-PDF")
                        .join(BRIDGE_FILENAME),
                );
            }
        }
    }

    let mut newest: Option<RuntimeBridgeState> = None;
    for path in paths {
        let Ok(content) = std::fs::read_to_string(&path) else {
            continue;
        };
        let Ok(state) = serde_json::from_str::<RuntimeBridgeState>(&content) else {
            continue;
        };
        let take = newest
            .as_ref()
            .map(|cur| state.updated_at_ms > cur.updated_at_ms)
            .unwrap_or(true);
        if take {
            newest = Some(state);
        }
    }
    newest
}

fn extract_port_from_log(line: &str) -> Option<u16> {
    let idx = line.find("running on port: ")?;
    let digits: String = line[idx + 17..]
        .chars()
        .take_while(|c| c.is_ascii_digit())
        .collect();
    digits.parse::<u16>().ok()
}

fn find_bundled_jre(resource_dir: &Path) -> Option<PathBuf> {
    let bin = resource_dir.join("runtime").join("jre").join("bin");
    if cfg!(windows) {
        let exe = bin.join("java.exe");
        exe.is_file().then_some(exe)
    } else {
        let native = bin.join("java");
        if native.is_file() {
            return Some(native);
        }
        let win_exe = bin.join("java.exe");
        win_exe.is_file().then_some(win_exe)
    }
}

fn find_engine_jar(resource_dir: &Path) -> Option<PathBuf> {
    let libs = resource_dir.join("libs");
    let entries = std::fs::read_dir(libs).ok()?;
    let mut jars: Vec<PathBuf> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.extension()
                .and_then(|s| s.to_str())
                .map(|ext| ext.eq_ignore_ascii_case("jar"))
                .unwrap_or(false)
                && p.file_name()
                    .and_then(|n| n.to_str())
                    .map(|n| {
                        let lower = n.to_ascii_lowercase();
                        lower.contains("pufferfish-pdf") || lower.contains("stirling-pdf")
                    })
                    .unwrap_or(false)
        })
        .collect();
    jars.sort();
    jars.pop()
}

fn has_valid_resources(dir: &Path) -> bool {
    find_bundled_jre(dir).is_some() && find_engine_jar(dir).is_some()
}

fn discover_resource_dir(bridge: Option<&RuntimeBridgeState>) -> Option<PathBuf> {
    let mut candidates: Vec<PathBuf> = Vec::new();

    if let Ok(env_dir) = std::env::var("PUFFERFISH_PDF_RESOURCE_DIR") {
        candidates.push(normalize_host_path(&env_dir));
    }

    if let Some(dir) = bridge.and_then(|s| s.resource_dir.as_deref()) {
        candidates.push(normalize_host_path(dir));
    }

    if let Ok(exe) = std::env::current_exe() {
        let mut cur = exe.parent();
        for _ in 0..5 {
            if let Some(dir) = cur {
                candidates.push(dir.to_path_buf());
                cur = dir.parent();
            } else {
                break;
            }
        }
    }

    #[cfg(target_os = "windows")]
    {
        if let Ok(local) = std::env::var("LOCALAPPDATA") {
            let local_path = PathBuf::from(local);
            candidates.push(local_path.join("PufferFish PDF"));
            candidates.push(local_path.join("Programs").join("PufferFish PDF"));
        }
        if let Ok(pf) = std::env::var("ProgramFiles") {
            candidates.push(PathBuf::from(pf).join("PufferFish PDF"));
        }
    }

    candidates.into_iter().find(|dir| has_valid_resources(dir))
}

fn discover_app_exe(bridge: Option<&RuntimeBridgeState>) -> Option<PathBuf> {
    if let Ok(custom) = std::env::var("PUFFERFISH_PDF_EXE") {
        let path = normalize_host_path(&custom);
        if path.is_file() {
            return Some(path);
        }
    }

    if let Some(exe) = bridge.and_then(|s| s.app_exe.as_deref()) {
        let path = normalize_host_path(exe);
        if path.is_file() {
            return Some(path);
        }
    }

    let exe_names: &[&str] = if cfg!(windows) {
        &["PufferFish-PDF.exe"]
    } else {
        &["PufferFish-PDF", "PufferFish-PDF.exe"]
    };

    if let Some(res_dir) = discover_resource_dir(bridge) {
        for exe_name in exe_names {
            let sibling = res_dir.join(exe_name);
            if sibling.is_file() {
                return Some(sibling);
            }
            let release = res_dir.join("target").join("release").join(exe_name);
            if release.is_file() {
                return Some(release);
            }
        }
    }

    #[cfg(target_os = "linux")]
    {
        if let Ok(entries) = std::fs::read_dir("/mnt/c/Users") {
            for entry in entries.flatten() {
                let p1 = entry
                    .path()
                    .join("AppData")
                    .join("Local")
                    .join("PufferFish PDF")
                    .join("PufferFish-PDF.exe");
                if p1.is_file() {
                    return Some(p1);
                }
                let p2 = entry
                    .path()
                    .join("AppData")
                    .join("Local")
                    .join("Programs")
                    .join("PufferFish PDF")
                    .join("PufferFish-PDF.exe");
                if p2.is_file() {
                    return Some(p2);
                }
            }
        }
        let pf = PathBuf::from("/mnt/c/Program Files/PufferFish PDF/PufferFish-PDF.exe");
        if pf.is_file() {
            return Some(pf);
        }
    }

    #[cfg(target_os = "windows")]
    {
        if let Ok(local) = std::env::var("LOCALAPPDATA") {
            let p1 = PathBuf::from(&local).join("PufferFish PDF").join(exe_name);
            if p1.is_file() {
                return Some(p1);
            }
            let p2 = PathBuf::from(&local)
                .join("Programs")
                .join("PufferFish PDF")
                .join(exe_name);
            if p2.is_file() {
                return Some(p2);
            }
        }
        if let Ok(pf) = std::env::var("ProgramFiles") {
            let p3 = PathBuf::from(pf).join("PufferFish PDF").join(exe_name);
            if p3.is_file() {
                return Some(p3);
            }
        }
    }

    None
}

impl EngineClient {
    pub fn new() -> Result<Self, String> {
        let http = Client::builder()
            .timeout(Duration::from_secs(180))
            .connect_timeout(Duration::from_secs(5))
            .build()
            .map_err(|e| format!("Failed to build HTTP client: {}", e))?;
        Ok(Self {
            http,
            managed: None,
        })
    }

    fn probe_engine(&self, base_url: &str) -> bool {
        let url = format!(
            "{}/api/v1/config/app-config",
            base_url.trim_end_matches('/')
        );
        self.http
            .get(&url)
            .timeout(Duration::from_millis(1500))
            .send()
            .map(|r| r.status().is_success())
            .unwrap_or(false)
    }

    fn resolve_engine_url_for_port(&self, port: u16) -> Option<String> {
        for host in candidate_hosts() {
            let url = format!("http://{}:{}", host, port);
            if self.probe_engine(&url) {
                return Some(url);
            }
        }
        None
    }

    fn resolve_desktop_bridge_url(&self, port: u16) -> Option<String> {
        for host in candidate_hosts() {
            let base = format!("http://{}:{}", host, port);
            let url = format!("{}/health", base);
            let ok = self
                .http
                .get(&url)
                .timeout(Duration::from_millis(800))
                .send()
                .map(|r| r.status().is_success())
                .unwrap_or(false);
            if ok {
                return Some(base);
            }
        }
        None
    }

    pub fn status(&mut self) -> EngineStatus {
        let bridge = read_runtime_bridge();
        let resource_dir =
            discover_resource_dir(bridge.as_ref()).map(|p| p.to_string_lossy().to_string());
        let app_exe = discover_app_exe(bridge.as_ref()).map(|p| p.to_string_lossy().to_string());

        let desktop_bridge_url = bridge
            .as_ref()
            .and_then(|b| b.bridge_port)
            .and_then(|port| self.resolve_desktop_bridge_url(port));
        let desktop_bridge_running = desktop_bridge_url.is_some();

        if let Ok(env_url) = std::env::var("PUFFERFISH_PDF_ENGINE_URL") {
            let trimmed = env_url.trim().trim_end_matches('/').to_string();
            if !trimmed.is_empty() && self.probe_engine(&trimmed) {
                return EngineStatus {
                    connected: true,
                    mode: "external_env".to_string(),
                    engine_url: Some(trimmed),
                    desktop_bridge_url,
                    desktop_app_running: desktop_bridge_running,
                    app_exe,
                    resource_dir,
                };
            }
        }

        if let Some(url) = bridge
            .as_ref()
            .and_then(|b| b.engine_port)
            .and_then(|port| self.resolve_engine_url_for_port(port))
        {
            return EngineStatus {
                connected: true,
                mode: "desktop_app".to_string(),
                engine_url: Some(url),
                desktop_bridge_url,
                desktop_app_running: true,
                app_exe,
                resource_dir,
            };
        }

        if let Some(managed) = &self.managed {
            if self.probe_engine(&managed.base_url) {
                return EngineStatus {
                    connected: true,
                    mode: "headless_managed".to_string(),
                    engine_url: Some(managed.base_url.clone()),
                    desktop_bridge_url,
                    desktop_app_running: desktop_bridge_running,
                    app_exe,
                    resource_dir,
                };
            }
        }

        for port in recent_ports_from_info_log() {
            if let Some(url) = self.resolve_engine_url_for_port(port) {
                return EngineStatus {
                    connected: true,
                    mode: "desktop_app_log_discovered".to_string(),
                    engine_url: Some(url),
                    desktop_bridge_url,
                    desktop_app_running: true,
                    app_exe,
                    resource_dir,
                };
            }
        }

        EngineStatus {
            connected: false,
            mode: "idle_auto_start_ready".to_string(),
            engine_url: None,
            desktop_bridge_url,
            desktop_app_running: desktop_bridge_running,
            app_exe,
            resource_dir,
        }
    }

    pub fn ensure_engine_url(&mut self) -> Result<String, String> {
        if let Ok(env_url) = std::env::var("PUFFERFISH_PDF_ENGINE_URL") {
            let trimmed = env_url.trim().trim_end_matches('/').to_string();
            if !trimmed.is_empty() && self.probe_engine(&trimmed) {
                return Ok(trimmed);
            }
        }

        let bridge = read_runtime_bridge();
        if let Some(url) = bridge
            .as_ref()
            .and_then(|b| b.engine_port)
            .and_then(|port| self.resolve_engine_url_for_port(port))
        {
            return Ok(url);
        }

        if let Some(managed) = &self.managed {
            if self.probe_engine(&managed.base_url) {
                return Ok(managed.base_url.clone());
            }
            self.managed = None;
        }

        for port in recent_ports_from_info_log() {
            if let Some(url) = self.resolve_engine_url_for_port(port) {
                return Ok(url);
            }
        }

        let resource_dir = discover_resource_dir(bridge.as_ref()).ok_or_else(|| {
            "Khong tim thay PufferFish PDF dang chay va khong tim thay runtime/jre + libs/pufferfish-pdf-engine.jar. Hay mo ung dung PufferFish PDF hoac dat bien moi truong PUFFERFISH_PDF_RESOURCE_DIR.".to_string()
        })?;

        self.spawn_headless_engine(&resource_dir)
    }

    fn spawn_headless_engine(&mut self, resource_dir: &Path) -> Result<String, String> {
        let java_path = find_bundled_jre(resource_dir)
            .ok_or_else(|| format!("Bundled JRE not found in {}", resource_dir.display()))?;
        let jar_path = find_engine_jar(resource_dir)
            .ok_or_else(|| format!("Engine JAR not found in {}", resource_dir.display()))?;

        let data_dir = app_data_dir();
        let config_dir = data_dir.join("configs");
        let log_dir = data_dir.join("logs");
        let _ = std::fs::create_dir_all(&config_dir);
        let _ = std::fs::create_dir_all(&log_dir);

        let millis = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or(0);
        let shutdown_file = data_dir.join(format!(
            ".mcp-backend-stop-{}-{}",
            std::process::id(),
            millis
        ));

        eprintln!(
            "[pufferfish-pdf-mcp] Starting headless PDF engine from {}",
            resource_dir.display()
        );

        let is_windows_java = java_path
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.eq_ignore_ascii_case("exe"))
            .unwrap_or(false);
        let format_java_path = |p: &Path| -> String {
            if is_windows_java {
                to_windows_path(p)
            } else {
                p.to_string_lossy().to_string()
            }
        };

        let mut cmd = Command::new(&java_path);
        cmd.arg("-Xmx2g")
            .arg("-Dfile.encoding=UTF-8")
            .arg("-Dstdout.encoding=UTF-8")
            .arg("-Dstderr.encoding=UTF-8")
            .arg("-Dspring.main.banner-mode=off")
            .arg("-Dlogging.level.root=WARN")
            .arg("-Dlogging.level.stirling.software.SPDF=INFO")
            .arg("-DBROWSER_OPEN=false")
            .arg("-DSTIRLING_PDF_TAURI_MODE=true")
            .arg(format!(
                "-Dlogging.file.path={}",
                format_java_path(&log_dir)
            ))
            .arg("-Dlogging.file.name=pufferfish-pdf-mcp.log")
            .arg("-Dserver.port=0")
            .arg("-Dserver.forward-headers-strategy=none")
            .arg("-Dsecurity.enableLogin=false")
            .arg("-Dsecurity.csrfDisabled=true")
            .arg("-jar")
            .arg(format_java_path(&jar_path))
            .current_dir(&data_dir)
            .env("TAURI_PARENT_PID", std::process::id().to_string())
            .env("STIRLING_PDF_CONFIG_DIR", format_java_path(&config_dir))
            .env("STIRLING_PDF_LOG_DIR", format_java_path(&log_dir))
            .env("STIRLING_PDF_WORK_DIR", format_java_path(&data_dir))
            .env(
                "STIRLING_PDF_SHUTDOWN_FILE",
                format_java_path(&shutdown_file),
            )
            .env(
                "WSLENV",
                "STIRLING_PDF_CONFIG_DIR:STIRLING_PDF_LOG_DIR:STIRLING_PDF_WORK_DIR:STIRLING_PDF_SHUTDOWN_FILE",
            )
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());

        let mut child = cmd
            .spawn()
            .map_err(|e| format!("Failed to spawn headless PDF engine: {}", e))?;

        let port_slot: Arc<Mutex<Option<u16>>> = Arc::new(Mutex::new(None));
        if let Some(stdout) = child.stdout.take() {
            let slot_clone = Arc::clone(&port_slot);
            std::thread::spawn(move || {
                let reader = BufReader::new(stdout);
                for line in reader.lines().map_while(Result::ok) {
                    let Some(port) = extract_port_from_log(&line) else {
                        continue;
                    };
                    if let Ok(mut guard) = slot_clone.lock() {
                        *guard = Some(port);
                    }
                }
            });
        }

        let deadline = Instant::now() + Duration::from_secs(45);
        let mut discovered_port = None;
        while Instant::now() < deadline {
            if let Ok(Some(status)) = child.try_wait() {
                return Err(format!(
                    "Headless PDF engine exited prematurely with status: {}",
                    status
                ));
            }
            if let Some(port) = port_slot.lock().ok().and_then(|g| *g) {
                discovered_port = Some(port);
                break;
            }
            std::thread::sleep(Duration::from_millis(120));
        }

        let Some(port) = discovered_port else {
            let _ = child.kill();
            return Err("Timed out waiting for headless PDF engine port".to_string());
        };

        while Instant::now() < deadline {
            if let Some(base_url) = self.resolve_engine_url_for_port(port) {
                eprintln!("[pufferfish-pdf-mcp] Headless engine ready on {}", base_url);
                self.managed = Some(ManagedEngine {
                    child,
                    base_url: base_url.clone(),
                    shutdown_file,
                });
                return Ok(base_url);
            }
            std::thread::sleep(Duration::from_millis(200));
        }

        let _ = child.kill();
        Err(format!(
            "Headless PDF engine bound port {} but health check timed out",
            port
        ))
    }

    pub fn post_multipart_bytes(
        &mut self,
        endpoint: &str,
        form: Form,
    ) -> Result<(Vec<u8>, Option<String>), String> {
        let base_url = self.ensure_engine_url()?;
        let url = format!("{}{}", base_url, endpoint);
        let response = self
            .http
            .post(&url)
            .multipart(form)
            .send()
            .map_err(|e| format!("Request to {} failed: {}", endpoint, e))?;

        let status = response.status();
        let content_type = response
            .headers()
            .get(reqwest::header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .map(|s| s.to_string());

        if !status.is_success() {
            let err_body = response.text().unwrap_or_default();
            let snippet = err_body.chars().take(400).collect::<String>();
            return Err(format!(
                "PDF engine error {} on {}: {}",
                status.as_u16(),
                endpoint,
                snippet
            ));
        }

        let bytes = response
            .bytes()
            .map_err(|e| format!("Failed reading response from {}: {}", endpoint, e))?;
        Ok((bytes.to_vec(), content_type))
    }

    pub fn post_multipart_json(
        &mut self,
        endpoint: &str,
        form: Form,
    ) -> Result<serde_json::Value, String> {
        let (bytes, _) = self.post_multipart_bytes(endpoint, form)?;
        serde_json::from_slice(&bytes)
            .map_err(|e| format!("Invalid JSON response from {}: {}", endpoint, e))
    }

    pub fn open_in_desktop_app(&self, paths: &[String]) -> Result<serde_json::Value, String> {
        let existing_host: Vec<PathBuf> = paths
            .iter()
            .map(|p| normalize_host_path(p))
            .filter(|p| p.is_file())
            .collect();
        if existing_host.is_empty() {
            return Err("No existing files provided to open in PufferFish PDF".to_string());
        }

        let bridge = read_runtime_bridge();
        let bridge_is_windows = bridge
            .as_ref()
            .and_then(|b| b.app_exe.as_deref())
            .map(|exe| exe.to_ascii_lowercase().ends_with(".exe"))
            .unwrap_or(cfg!(windows));

        let desktop_paths: Vec<String> = existing_host
            .iter()
            .map(|p| {
                if bridge_is_windows {
                    to_windows_path(p)
                } else {
                    p.to_string_lossy().to_string()
                }
            })
            .collect();

        if let Some(bridge_base) = bridge
            .as_ref()
            .and_then(|b| b.bridge_port)
            .and_then(|port| self.resolve_desktop_bridge_url(port))
        {
            let url = format!("{}/open", bridge_base);
            let res = self
                .http
                .post(&url)
                .timeout(Duration::from_secs(3))
                .json(&serde_json::json!({ "paths": desktop_paths }))
                .send();
            if let Some(resp) = res.ok().filter(|r| r.status().is_success()) {
                let body = resp
                    .json::<serde_json::Value>()
                    .unwrap_or_else(|_| serde_json::json!({ "opened": desktop_paths }));
                return Ok(serde_json::json!({
                    "mode": "live_bridge",
                    "bridge_url": bridge_base,
                    "result": body
                }));
            }
        }

        if let Some(exe) = discover_app_exe(bridge.as_ref()) {
            let exe_is_windows = exe
                .extension()
                .and_then(|e| e.to_str())
                .map(|e| e.eq_ignore_ascii_case("exe"))
                .unwrap_or(false);
            let launch_args: Vec<String> = existing_host
                .iter()
                .map(|p| {
                    if exe_is_windows {
                        to_windows_path(p)
                    } else {
                        p.to_string_lossy().to_string()
                    }
                })
                .collect();

            Command::new(&exe)
                .args(&launch_args)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .map_err(|e| format!("Failed to launch {}: {}", exe.display(), e))?;
            return Ok(serde_json::json!({
                "mode": "launched_exe",
                "app_exe": exe.to_string_lossy(),
                "opened": launch_args
            }));
        }

        Err("PufferFish PDF desktop app is not running and executable path was not found. Set PUFFERFISH_PDF_EXE or open PufferFish PDF first.".to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::{extract_port_from_log, normalize_host_path, to_windows_path};
    use std::path::{Path, PathBuf};

    #[test]
    fn extracts_engine_port_from_spring_log() {
        assert_eq!(
            extract_port_from_log("INFO Stirling-PDF running on port: 54321"),
            Some(54321)
        );
        assert_eq!(extract_port_from_log("Started application"), None);
    }

    #[test]
    fn translates_wsl_and_windows_paths() {
        assert_eq!(
            to_windows_path(Path::new("/mnt/d/PUFFER-PDF/test.pdf")),
            r"D:\PUFFER-PDF\test.pdf"
        );
        #[cfg(target_os = "linux")]
        assert_eq!(
            normalize_host_path(r"D:\Docs\bao-cao.pdf"),
            PathBuf::from("/mnt/d/Docs/bao-cao.pdf")
        );
    }
}
