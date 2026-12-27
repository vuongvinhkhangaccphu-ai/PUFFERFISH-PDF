use crate::state::connection_state::AppConnectionState;
use crate::utils::{add_log, app_data_dir};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tauri::Manager;
use tauri_plugin_shell::ShellExt;

/// Removes shutdown markers left by previous sessions. The current path cannot
/// exist yet, so it is never a sweep target.
fn sweep_stale_shutdown_files(work_dir: &Path, keep: &Path) {
    let Ok(entries) = std::fs::read_dir(work_dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path == keep {
            continue;
        }
        let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
            continue;
        };
        if name.starts_with(".backend-stop") {
            let _ = std::fs::remove_file(&path);
        }
    }
}

// Store backend process handle and port globally
static BACKEND_PROCESS: Mutex<Option<tauri_plugin_shell::process::CommandChild>> = Mutex::new(None);
static BACKEND_STARTING: Mutex<bool> = Mutex::new(false);
static BACKEND_PORT: Mutex<Option<u16>> = Mutex::new(None);
// Set by the event loop when the backend exits, so cleanup can wait for it.
static BACKEND_EXITED: AtomicBool = AtomicBool::new(true);
static BACKEND_SHUTDOWN_FILE: Mutex<Option<PathBuf>> = Mutex::new(None);

// Helper function to reset starting flag
fn reset_starting_flag() {
    let mut starting_guard = BACKEND_STARTING.lock().unwrap();
    *starting_guard = false;
}

// Extract port number from "Stirling-PDF running on port: PORT" log line
fn extract_port_from_running_log(log_line: &str) -> Option<u16> {
    // Look for pattern: "running on port: PORT"
    if let Some(start) = log_line.find("running on port: ") {
        let after_prefix = &log_line[start + 17..]; // Skip "running on port: "
                                                    // Take digits until whitespace or end of line
        let port_str: String = after_prefix
            .chars()
            .take_while(|c| c.is_ascii_digit())
            .collect();
        return port_str.parse::<u16>().ok();
    }
    None
}

// Check if backend is already running or starting
fn check_backend_status() -> Result<(), String> {
    {
        let process_guard = BACKEND_PROCESS.lock().unwrap();
        if process_guard.is_some() {
            return Err("Backend already running".to_string());
        }
    }

    {
        let mut starting_guard = BACKEND_STARTING.lock().unwrap();
        if *starting_guard {
            return Err("Backend startup already in progress".to_string());
        }
        *starting_guard = true;
    }

    Ok(())
}

fn find_bundled_jre(resource_dir: &Path) -> Result<PathBuf, String> {
    let jre_dir = resource_dir.join("runtime").join("jre");
    let java_executable = if cfg!(windows) {
        jre_dir.join("bin").join("java.exe")
    } else {
        jre_dir.join("bin").join("java")
    };

    if !java_executable.exists() {
        let error_msg = format!("[engine] Bundled JRE not found: {:?}", java_executable);
        add_log(error_msg.clone());
        return Err(error_msg);
    }

    Ok(java_executable)
}

#[cfg(not(windows))]
fn jpdfium_native_dir(java_path: &Path) -> Option<PathBuf> {
    let (os, bridge) = if cfg!(target_os = "macos") {
        ("darwin", "libjpdfium.dylib")
    } else {
        ("linux", "libjpdfium.so")
    };
    let arch = match std::env::consts::ARCH {
        "aarch64" => "arm64",
        "x86_64" => "x64",
        other => other,
    };
    let dir = java_path
        .parent()?
        .parent()?
        .join("natives")
        .join(format!("{os}-{arch}"));
    dir.join(bridge).is_file().then_some(dir)
}

#[cfg(windows)]
fn jpdfium_native_dir(java_path: &Path) -> Option<PathBuf> {
    let bin_dir = java_path.parent()?;
    bin_dir
        .join("jpdfium.dll")
        .is_file()
        .then(|| bin_dir.to_path_buf())
}

// Find the Stirling-PDF JAR file
fn find_stirling_jar(resource_dir: &Path) -> Result<PathBuf, String> {
    let libs_dir = resource_dir.join("libs");
    let mut jar_files: Vec<_> = std::fs::read_dir(&libs_dir)
        .map_err(|e| {
            let error_msg = format!(
                "Failed to read libs directory: {}. Make sure the JAR is copied to libs/",
                e
            );
            add_log(error_msg.clone());
            error_msg
        })?
        .filter_map(|entry| entry.ok())
        .filter(|entry| {
            let path = entry.path();
            path.extension()
                .and_then(|s| s.to_str())
                .map(|ext| ext.eq_ignore_ascii_case("jar"))
                .unwrap_or(false)
                && path
                    .file_name()
                    .and_then(|f| f.to_str())
                    .map(|name| {
                        let lower = name.to_ascii_lowercase();
                        lower.contains("pufferfish-pdf") || lower.contains("stirling-pdf")
                    })
                    .unwrap_or(false)
        })
        .collect();

    if jar_files.is_empty() {
        let error_msg = "[engine] No PufferFish PDF engine JAR found in libs directory.".to_string();
        add_log(error_msg.clone());
        return Err(error_msg);
    }

    // Sort by parsed version, newest first. A name sort would rank 3.9.0 above
    // 3.10.0, launching an older backend than the one that shipped.
    jar_files.sort_by(|a, b| {
        let key_a = version_key(&a.file_name().to_string_lossy());
        let key_b = version_key(&b.file_name().to_string_lossy());
        key_b.cmp(&key_a)
    });

    let jar_path = jar_files[0].path();
    Ok(jar_path)
}

/// One component of a prerelease suffix. Recognized stages sort by maturity
/// (snapshot < alpha < beta < milestone < rc) rather than alphabetically, so a
/// development `SNAPSHOT` cannot outrank a release candidate. Unrecognized words
/// stay text, and a bare stage sorts below the same stage with a number (`rc` <
/// `rc1`) because a shorter token list precedes its own extension.
#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
enum PrereleaseToken {
    Stage(u8),
    Numeric(u64),
    Text(String),
}

/// Maturity rank for a known prerelease stage, or `None` to keep the word as
/// text. Rankings ascend toward the release candidate so a validated build wins.
fn stage_rank(word: &str) -> Option<u8> {
    Some(match word {
        "snapshot" | "dev" => 0,
        "alpha" => 1,
        "beta" => 2,
        "milestone" => 3,
        "rc" => 4,
        _ => return None,
    })
}

/// Split a prerelease suffix into ordered tokens, dropping separators so
/// `rc.10` and `rc10` compare the same.
fn prerelease_tokens(suffix: &str) -> Vec<PrereleaseToken> {
    let mut tokens = Vec::new();
    let mut chars = suffix.chars().peekable();
    while let Some(&current) = chars.peek() {
        if current.is_ascii_digit() {
            let mut value: u64 = 0;
            while let Some(&digit) = chars.peek() {
                match digit.to_digit(10) {
                    Some(d) => {
                        value = value.saturating_mul(10).saturating_add(u64::from(d));
                        chars.next();
                    }
                    None => break,
                }
            }
            tokens.push(PrereleaseToken::Numeric(value));
        } else if current.is_ascii_alphabetic() {
            let mut text = String::new();
            while let Some(&letter) = chars.peek() {
                if letter.is_ascii_alphabetic() {
                    text.push(letter.to_ascii_lowercase());
                    chars.next();
                } else {
                    break;
                }
            }
            match stage_rank(&text) {
                Some(rank) => tokens.push(PrereleaseToken::Stage(rank)),
                None => tokens.push(PrereleaseToken::Text(text)),
            }
        } else {
            chars.next();
        }
    }
    tokens
}

/// Ordering key for `stirling-pdf-<version>.jar`: the numeric release components,
/// whether the version is a final release (1 for final release, 0 for prerelease),
/// and the prerelease identifiers. Anything unparseable counts as zero so comparison never
/// panics, while final releases sort above prereleases, and prereleases order by stage
/// maturity (snapshot < alpha < beta < milestone < rc) then by stage number (rc2 < rc10).
fn version_key(name: &str) -> (Vec<u64>, u8, Vec<PrereleaseToken>) {
    let lower = name.to_ascii_lowercase();
    let version = lower
        .split_once("stirling-pdf-")
        .map(|(_, rest)| rest)
        .and_then(|rest| rest.strip_suffix(".jar"))
        .unwrap_or(&lower);
    let (release, suffix) = match version.split_once(['-', '_']) {
        Some((release, suffix)) => (release, suffix),
        None => (version, ""),
    };
    (
        release
            .split('.')
            .map(|part| part.parse::<u64>().unwrap_or(0))
            .collect(),
        if suffix.is_empty() { 1 } else { 0 },
        prerelease_tokens(suffix),
    )
}

// Normalize path to remove Windows UNC prefix
fn normalize_path(path: &Path) -> PathBuf {
    if cfg!(windows) {
        let path_str = path.to_string_lossy();
        if let Some(stripped) = path_str.strip_prefix(r"\\?\") {
            return PathBuf::from(stripped);
        }
    }
    path.to_path_buf()
}

fn migrate_legacy_workspace(legacy_dir: &Path, target_root: &Path) -> std::io::Result<()> {
    for entry in std::fs::read_dir(legacy_dir)? {
        let entry = entry?;
        let file_type = entry.file_type()?;
        let src_path = entry.path();
        let dest_path = target_root.join(entry.file_name());

        if file_type.is_dir() {
            copy_dir_recursive(&src_path, &dest_path)?;
        } else if file_type.is_file() {
            if let Some(parent) = dest_path.parent() {
                std::fs::create_dir_all(parent)?;
            }
            std::fs::copy(&src_path, &dest_path)?;
        }
    }

    Ok(())
}

fn copy_dir_recursive(src: &Path, dest: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dest)?;

    for entry in std::fs::read_dir(src)? {
        let entry = entry?;
        let file_type = entry.file_type()?;
        let src_path = entry.path();
        let dest_path = dest.join(entry.file_name());

        if file_type.is_dir() {
            copy_dir_recursive(&src_path, &dest_path)?;
        } else if file_type.is_file() {
            std::fs::copy(&src_path, &dest_path)?;
        }
    }

    Ok(())
}

// Create, configure and run the Java command to run Stirling-PDF JAR
fn run_stirling_pdf_jar(
    app: &tauri::AppHandle,
    java_path: &PathBuf,
    jar_path: &PathBuf,
) -> Result<(), String> {
    // Get platform-specific application data directory for Tauri mode
    let app_data_dir = app_data_dir();

    // Create subdirectories for different purposes
    let config_dir = app_data_dir.join("configs");
    let log_dir = app_data_dir.join("logs");
    let work_dir = app_data_dir.clone();
    let legacy_work_dir = app_data_dir.join("workspace");

    // Create all necessary directories
    std::fs::create_dir_all(&app_data_dir).ok();
    std::fs::create_dir_all(&log_dir).ok();
    std::fs::create_dir_all(&work_dir).ok();
    std::fs::create_dir_all(&config_dir).ok();

    if legacy_work_dir.exists() {
        if let Err(err) = migrate_legacy_workspace(&legacy_work_dir, &app_data_dir) {
            add_log(format!("[engine] Legacy workspace migration failed: {}", err));
        } else if let Err(err) = std::fs::remove_dir_all(&legacy_work_dir) {
            add_log(format!("[engine] Failed to remove legacy workspace: {}", err));
        }
    }

    let log_path_option = format!("-Dlogging.file.path={}", log_dir.display());

    let mut java_options = vec![
        "-Xmx2g",
        "-Dfile.encoding=UTF-8",
        "-Dstdout.encoding=UTF-8",
        "-Dstderr.encoding=UTF-8",
        "-Dspring.main.banner-mode=off",
        "-Dlogging.level.root=WARN",
        "-Dlogging.level.stirling.software.SPDF=INFO",
        "-DBROWSER_OPEN=false",
        "-DSTIRLING_PDF_TAURI_MODE=true",
        &log_path_option,
        "-Dlogging.file.name=pufferfish-pdf.log",
        "-Dserver.port=0",
        "-Dserver.forward-headers-strategy=none",
        "-Dsecurity.enableLogin=false",
        "-Dsecurity.csrfDisabled=true",
    ];

    if crate::commands::connection::login_agreement_enabled(app) {
        java_options.push("-Dlegal.loginAgreement.enabled=true");
    }

    if crate::commands::connection::block_signed_pdf_edits(app) {
        java_options.push("-Dsecurity.blockSignedPdfEdits=true");
    }

    let library_path_option = match jpdfium_native_dir(java_path) {
        Some(dir) => (!cfg!(windows)).then(|| format!("-Djava.library.path={}", dir.display())),
        None => {
            add_log("[engine] Bundled PDFium native libraries not found".to_string());
            None
        }
    };
    if let Some(option) = &library_path_option {
        java_options.push(option);
    }

    java_options.push("-jar");
    java_options.push(jar_path.to_str().unwrap());

    // Sentinel for a graceful stop on every platform; signals are not portable.
    // The name is per launch so a marker a previous session failed to clear can
    // never stop this one; stale markers are swept here, before this launch
    // owns one.
    let shutdown_file = work_dir.join(format!(
        ".backend-stop-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|elapsed| elapsed.as_millis())
            .unwrap_or(0)
    ));
    sweep_stale_shutdown_files(&work_dir, &shutdown_file);
    *BACKEND_SHUTDOWN_FILE.lock().unwrap() = Some(shutdown_file.clone());

    let sidecar_command = app
        .shell()
        .command(java_path.to_str().unwrap())
        .args(java_options)
        .current_dir(&work_dir) // Set working directory to writable location
        .env("TAURI_PARENT_PID", std::process::id().to_string())
        .env("STIRLING_PDF_CONFIG_DIR", config_dir.to_str().unwrap())
        .env("STIRLING_PDF_LOG_DIR", log_dir.to_str().unwrap())
        .env("STIRLING_PDF_WORK_DIR", work_dir.to_str().unwrap())
        .env(
            "STIRLING_PDF_SHUTDOWN_FILE",
            shutdown_file.to_str().unwrap(),
        );

    let (rx, child) = sidecar_command.spawn().map_err(|e| {
        let error_msg = format!("[engine] Failed to spawn local PDF engine: {}", e);
        add_log(error_msg.clone());
        error_msg
    })?;

    BACKEND_EXITED.store(false, Ordering::Release);
    {
        let mut process_guard = BACKEND_PROCESS.lock().unwrap();
        *process_guard = Some(child);
    }

    monitor_backend_output(rx);

    Ok(())
}

fn monitor_backend_output(
    mut rx: tauri::async_runtime::Receiver<tauri_plugin_shell::process::CommandEvent>,
) {
    tokio::spawn(async move {
        let mut error_count = 0;

        while let Some(event) = rx.recv().await {
            match event {
                tauri_plugin_shell::process::CommandEvent::Stdout(output) => {
                    let output_str = String::from_utf8_lossy(&output);
                    let output_str = output_str.strip_suffix('\n').unwrap_or(&output_str);

                    if output_str.contains("running on port:") {
                        if let Some(port) = extract_port_from_running_log(output_str) {
                            let mut port_guard = BACKEND_PORT.lock().unwrap();
                            *port_guard = Some(port);
                            drop(port_guard);
                            crate::commands::mcp_bridge::write_runtime_bridge(Some(port));
                            add_log(format!("[engine] PDF engine ready on http://127.0.0.1:{}", port));
                        }
                    } else if output_str.contains("ERROR") || output_str.contains("FATAL") {
                        add_log(format!("[engine] {}", output_str));
                    }
                }
                tauri_plugin_shell::process::CommandEvent::Stderr(output) => {
                    let output_str = String::from_utf8_lossy(&output);
                    let output_str = output_str.strip_suffix('\n').unwrap_or(&output_str);

                    if output_str.contains("ERROR")
                        || output_str.contains("Exception")
                        || output_str.contains("FATAL")
                    {
                        error_count += 1;
                        add_log(format!("[engine] error #{}: {}", error_count, output_str));
                    }
                }
                tauri_plugin_shell::process::CommandEvent::Error(error) => {
                    add_log(format!("[engine] Process error: {}", error));
                }
                tauri_plugin_shell::process::CommandEvent::Terminated(payload) => {
                    if let Some(code) = payload.code {
                        if code != 0 {
                            add_log(format!("[engine] Exited with code {}", code));
                        }
                    }
                    BACKEND_EXITED.store(true, Ordering::Release);
                    let mut process_guard = BACKEND_PROCESS.lock().unwrap();
                    *process_guard = None;
                }
                _ => {}
            }
        }
    });
}

#[tauri::command]
pub async fn start_backend(
    app: tauri::AppHandle,
    connection_state: tauri::State<'_, AppConnectionState>,
) -> Result<String, String> {
    let _mode = {
        let state = connection_state.0.lock().map_err(|e| {
            let error_msg = format!("[engine] Failed to access state: {}", e);
            add_log(error_msg.clone());
            error_msg
        })?;
        state.mode.clone()
    };

    if let Err(msg) = check_backend_status() {
        return Ok(msg);
    }

    add_log("[engine] Starting local PDF engine".to_string());

    let mut resource_dir = app.path().resource_dir().map_err(|e| {
        let error_msg = format!("[engine] Failed to get resource directory: {}", e);
        add_log(error_msg.clone());
        reset_starting_flag();
        error_msg
    })?;

    if cfg!(debug_assertions) && !resource_dir.join("runtime").join("jre").exists() {
        let dev_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        if dev_dir.join("runtime").join("jre").exists() {
            resource_dir = dev_dir;
        }
    }

    let java_executable = find_bundled_jre(&resource_dir).inspect_err(|_| reset_starting_flag())?;
    let jar_path = find_stirling_jar(&resource_dir).inspect_err(|_| reset_starting_flag())?;
    crate::commands::mcp_bridge::set_resource_dir(&resource_dir);

    let normalized_java_path = normalize_path(&java_executable);
    let normalized_jar_path = normalize_path(&jar_path);

    run_stirling_pdf_jar(&app, &normalized_java_path, &normalized_jar_path)
        .inspect_err(|_| reset_starting_flag())?;

    reset_starting_flag();
    Ok("PDF engine started".to_string())
}

// Get the dynamically assigned backend port
#[tauri::command]
pub fn get_backend_port() -> Option<u16> {
    let port_guard = BACKEND_PORT.lock().unwrap();
    *port_guard
}

// Stop the backend on app exit: request a graceful Spring shutdown, then force.
pub fn cleanup_backend() {
    crate::commands::mcp_bridge::remove_runtime_bridge();
    let child = BACKEND_PROCESS.lock().unwrap().take();
    let Some(child) = child else { return };
    let pid = child.pid();
    add_log(format!(
        "App shutting down, stopping backend (PID: {})",
        pid
    ));

    if let Some(path) = BACKEND_SHUTDOWN_FILE.lock().unwrap().clone() {
        if let Err(e) = std::fs::write(&path, b"stop") {
            add_log(format!("Could not write shutdown file: {}", e));
        }
    }

    let deadline = Instant::now() + Duration::from_secs(10);
    while !BACKEND_EXITED.load(Ordering::Acquire) && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(50));
    }

    if BACKEND_EXITED.load(Ordering::Acquire) {
        add_log(format!("Backend (PID: {}) stopped gracefully", pid));
    } else {
        add_log(format!(
            "Backend (PID: {}) did not stop in time, killing",
            pid
        ));
        let _ = child.kill();
    }
}

#[cfg(test)]
mod tests {
    use super::{find_stirling_jar, version_key};

    #[test]
    fn version_key_orders_numerically_not_lexically() {
        let mut names = [
            "stirling-pdf-2.9.0.jar",
            "stirling-pdf-3.9.0.jar",
            "stirling-pdf-3.10.0.jar",
            "stirling-pdf-2.14.2.jar",
        ];
        names.sort_by_key(|name| std::cmp::Reverse(version_key(name)));
        assert_eq!(
            names,
            [
                "stirling-pdf-3.10.0.jar",
                "stirling-pdf-3.9.0.jar",
                "stirling-pdf-2.14.2.jar",
                "stirling-pdf-2.9.0.jar",
            ]
        );
    }

    #[test]
    fn version_key_ranks_prereleases_below_the_release() {
        assert!(
            version_key("stirling-pdf-3.0.0-SNAPSHOT.jar") < version_key("stirling-pdf-3.0.0.jar")
        );
        assert!(version_key("stirling-pdf-3.0.0-rc1.jar") < version_key("stirling-pdf-3.0.0.jar"));
        assert!(
            version_key("stirling-pdf-3.0.0-rc1.jar") < version_key("stirling-pdf-3.0.0-rc2.jar")
        );

        let mut names = [
            "stirling-pdf-3.0.0-rc1.jar",
            "stirling-pdf-3.0.0.jar",
            "stirling-pdf-3.0.0-rc2.jar",
            "stirling-pdf-2.14.3.jar",
        ];
        names.sort_by_key(|name| std::cmp::Reverse(version_key(name)));
        assert_eq!(
            names,
            [
                "stirling-pdf-3.0.0.jar",
                "stirling-pdf-3.0.0-rc2.jar",
                "stirling-pdf-3.0.0-rc1.jar",
                "stirling-pdf-2.14.3.jar",
            ]
        );
    }

    #[test]
    fn version_key_orders_prerelease_numbers_numerically() {
        assert!(
            version_key("stirling-pdf-3.0.0-rc2.jar") < version_key("stirling-pdf-3.0.0-rc10.jar")
        );

        let mut names = [
            "stirling-pdf-3.0.0-rc10.jar",
            "stirling-pdf-3.0.0-rc2.jar",
            "stirling-pdf-3.0.0-rc1.jar",
        ];
        names.sort_by_key(|name| std::cmp::Reverse(version_key(name)));
        assert_eq!(
            names,
            [
                "stirling-pdf-3.0.0-rc10.jar",
                "stirling-pdf-3.0.0-rc2.jar",
                "stirling-pdf-3.0.0-rc1.jar",
            ]
        );
    }

    #[test]
    fn version_key_tolerates_non_numeric_versions() {
        let key = version_key("not-a-version.jar");
        assert_eq!(key.0, vec![0]);
        assert_eq!(key.1, 0);
        assert_eq!(version_key("stirling-pdf-3.0.0.jar").1, 1);
    }

    #[test]
    fn version_key_parses_the_token_anywhere_in_the_name() {
        // find_stirling_jar accepts any name containing "stirling-pdf", so a
        // prefixed build must still yield a real version rather than 0.
        assert!(
            version_key("stirling-pdf-3.9.0.jar") < version_key("vendor-stirling-pdf-3.10.0.jar")
        );

        let mut names = ["vendor-stirling-pdf-3.10.0.jar", "stirling-pdf-3.9.0.jar"];
        names.sort_by_key(|name| std::cmp::Reverse(version_key(name)));
        assert_eq!(
            names,
            ["vendor-stirling-pdf-3.10.0.jar", "stirling-pdf-3.9.0.jar"]
        );
    }

    #[test]
    fn version_key_ranks_snapshot_below_release_candidates() {
        // A development SNAPSHOT must never outrank a validated release candidate.
        assert!(
            version_key("stirling-pdf-3.0.0-SNAPSHOT.jar")
                < version_key("stirling-pdf-3.0.0-rc1.jar")
        );
        assert!(
            version_key("stirling-pdf-3.0.0-alpha1.jar")
                < version_key("stirling-pdf-3.0.0-beta1.jar")
        );
        assert!(
            version_key("stirling-pdf-3.0.0-beta1.jar") < version_key("stirling-pdf-3.0.0-rc1.jar")
        );

        let mut names = [
            "stirling-pdf-3.0.0-SNAPSHOT.jar",
            "stirling-pdf-3.0.0-rc1.jar",
            "stirling-pdf-3.0.0.jar",
        ];
        names.sort_by_key(|name| std::cmp::Reverse(version_key(name)));
        assert_eq!(
            names,
            [
                "stirling-pdf-3.0.0.jar",
                "stirling-pdf-3.0.0-rc1.jar",
                "stirling-pdf-3.0.0-SNAPSHOT.jar",
            ]
        );
    }

    #[test]
    fn find_stirling_jar_prefers_release_candidate_over_snapshot() {
        let dir = std::env::temp_dir().join(format!("stirling-jar-select-{}", std::process::id()));
        let libs = dir.join("libs");
        std::fs::create_dir_all(&libs).unwrap();
        std::fs::write(libs.join("stirling-pdf-3.0.0-SNAPSHOT.jar"), b"").unwrap();
        std::fs::write(libs.join("stirling-pdf-3.0.0-rc1.jar"), b"").unwrap();

        let selected = find_stirling_jar(&dir).unwrap();

        assert_eq!(selected.file_name().unwrap(), "stirling-pdf-3.0.0-rc1.jar");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(not(windows))]
    #[test]
    fn jpdfium_native_dir_resolves_the_host_platform_inside_the_jre() {
        let jre =
            std::env::temp_dir().join(format!("stirling-jpdfium-natives-{}", std::process::id()));
        let java = jre.join("bin").join("java");
        assert_eq!(super::jpdfium_native_dir(&java), None);

        let arch = if cfg!(target_arch = "aarch64") {
            "arm64"
        } else {
            "x64"
        };
        let (os, bridge) = if cfg!(target_os = "macos") {
            ("darwin", "libjpdfium.dylib")
        } else {
            ("linux", "libjpdfium.so")
        };
        let natives = jre.join("natives").join(format!("{os}-{arch}"));
        std::fs::create_dir_all(&natives).unwrap();
        std::fs::write(natives.join(bridge), b"").unwrap();

        assert_eq!(super::jpdfium_native_dir(&java), Some(natives));
        let _ = std::fs::remove_dir_all(&jre);
    }
}
