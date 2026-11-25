#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use iaml_core::epar::format_epar_document;
use iaml_core::mcfg::{McfgEvent, McfgScanner};
use iatp_registry::validate_registry_iaml;
use serde_json::json;
use std::fs;
use std::process::{Command, Stdio};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug)]
struct MCFGItem {
    label: String,
    shortcut: Option<String>,
    action_type: String,
    action_value: String,
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug)]
struct MCFGMenu {
    name: String,
    items: Vec<MCFGItem>,
}

/// Zero-dependency UTC YYYY-MM-DD formatter using std::time
fn current_iso_date() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let days = (secs / 86_400) as i64;
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = (yoe as i64) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if m <= 2 { y + 1 } else { y };
    format!("{:04}-{:02}-{:02}", year, m, d)
}

/// Resolves the canonical portable data directory:
/// 1. Folder containing the running executable (e.g., D:\iatp-iaml\IaOS.Workbench.exe)
/// 2. Walks up from target/debug or target/release during development so there is only ONE menus/ folder
fn app_root_dir() -> PathBuf {
    if let Ok(exe_path) = std::env::current_exe() {
        if let Some(exe_dir) = exe_path.parent() {
            if exe_dir.ends_with("target\\debug")
                || exe_dir.ends_with("target/debug")
                || exe_dir.ends_with("target\\release")
                || exe_dir.ends_with("target/release")
            {
                if let Some(repo_root) = exe_dir.parent().and_then(|p| p.parent()) {
                    if repo_root.join("menus").exists() {
                        return repo_root.to_path_buf();
                    }
                }
            }
            return exe_dir.to_path_buf();
        }
    }
    PathBuf::from(".")
}

/// Resolves Ollama endpoint dynamically from OLLAMA_HOST or defaults to http://localhost:11434
fn ollama_base_url() -> String {
    match std::env::var("OLLAMA_HOST") {
        Ok(host) if !host.trim().is_empty() => {
            let h = host.trim();
            if h.starts_with("http://") || h.starts_with("https://") {
                h.trim_end_matches('/').to_string()
            } else {
                format!("http://{}", h.trim_end_matches('/'))
            }
        }
        _ => "http://localhost:11434".to_string(),
    }
}

const ICON_LONG_BYTES: &[u8] = include_bytes!("../../icons/icon-long.ico");
const ICON_DEFAULT_BYTES: &[u8] = include_bytes!("../../icons/icon.ico");

const BUNDLED_ASSETS: &[(&str, &[u8])] = &[
    ("icons/icon-long.ico", ICON_LONG_BYTES),
    ("icons/icon.ico", ICON_DEFAULT_BYTES),
    ("menus/01_IETF_Protocol_Audit.mcfg", include_bytes!("../../menus/01_IETF_Protocol_Audit.mcfg")),
    ("menus/02_QuickStart_Assistant.mcfg", include_bytes!("../../menus/02_QuickStart_Assistant.mcfg")),
    ("menus/03_IaML_Architect.mcfg", include_bytes!("../../menus/03_IaML_Architect.mcfg")),
    ("menus/04_MCP_A2A_Bridge.mcfg", include_bytes!("../../menus/04_MCP_A2A_Bridge.mcfg")),
    ("models/gemma4-12b.iaml", include_bytes!("../../models/gemma4-12b.iaml")),
    ("models/ministral-3-8b.iaml", include_bytes!("../../models/ministral-3-8b.iaml")),
    ("models/qwen3-8b.iaml", include_bytes!("../../models/qwen3-8b.iaml")),
    ("tools/mcp_echo.rs", include_bytes!("../../tools/mcp_echo.rs")),
    ("tools/mcp_echo.conformance.json", include_bytes!("../../tools/mcp_echo.conformance.json")),
];

/// Ensures all workspace directories and bundled starter assets exist under app_root_dir()
fn ensure_directories_exist() {
    let root = app_root_dir();
    for dir in ["docs", "icons", "menus", "models", "learning", "tools"] {
        let _ = fs::create_dir_all(root.join(dir));
    }

    for (rel_path, bytes) in BUNDLED_ASSETS {
        let dest = root.join(rel_path);
        if !dest.exists() {
            if let Some(parent) = dest.parent() {
                let _ = fs::create_dir_all(parent);
            }
            let _ = fs::write(&dest, bytes);
        }
    }
}

/// Segments raw user text via the zero-copy stateful ePar engine in iaml-core
#[tauri::command]
fn run_epar(raw_input: String, target_model: String) -> String {
    format_epar_document(&raw_input, &target_model, &current_iso_date())
}

/// Scans app_root_dir()/menus for all .mcfg configuration profiles case-insensitively
#[tauri::command]
fn list_mcfg_files() -> Result<Vec<String>, String> {
    ensure_directories_exist();
    let menus_dir = app_root_dir().join("menus");
    let mut files = Vec::new();

    if let Ok(entries) = fs::read_dir(menus_dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_file() {
                if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
                    if ext.eq_ignore_ascii_case("mcfg") {
                        if let Some(name) = path.file_name().and_then(|s| s.to_str()) {
                            files.push(name.to_string());
                        }
                    }
                }
            }
        }
    }

    files.sort();
    Ok(files)
}

/// Parses a hot-swappable .mcfg profile using iaml_core::mcfg::McfgScanner
#[tauri::command]
fn load_menu_config(filename: String) -> Result<Vec<MCFGMenu>, String> {
    ensure_directories_exist();
    if filename.contains("..") || filename.contains('/') || filename.contains('\\') {
        return Err("Dodo Guard: Invalid .mcfg filename.".to_string());
    }

    let target_path = app_root_dir().join("menus").join(filename);
    let mut menu_registry: Vec<MCFGMenu> = Vec::new();

    if let Ok(content) = fs::read_to_string(target_path) {
        let mut current_menu: Option<MCFGMenu> = None;
        for event in McfgScanner::new(&content) {
            match event {
                McfgEvent::ProfileIdentity(_) => {}
                McfgEvent::Menu(name) => {
                    if let Some(menu) = current_menu.take() {
                        menu_registry.push(menu);
                    }
                    current_menu = Some(MCFGMenu {
                        name: name.to_string(),
                        items: Vec::new(),
                    });
                }
                McfgEvent::Item(item) => {
                    if let Some(ref mut menu) = current_menu {
                        menu.items.push(MCFGItem {
                            label: item.label.to_string(),
                            shortcut: item.shortcut.map(|s| s.to_string()),
                            action_type: item.action_type.to_string(),
                            action_value: item
                                .action_value
                                .replace("\\n", "\n")
                                .replace("\\t", "\t"),
                        });
                    }
                }
            }
        }
        if let Some(menu) = current_menu {
            menu_registry.push(menu);
        }
    }
    Ok(menu_registry)
}

/// Scans mounted model sidecars and local Ollama tags, generating .iaml sidecar manifests
#[tauri::command]
async fn scan_cargo() -> Result<Vec<String>, String> {
    ensure_directories_exist();
    let mut models = Vec::new();
    let target_dir = app_root_dir().join("models");

    if let Ok(entries) = fs::read_dir(&target_dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_file() {
                if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
                    if ext.eq_ignore_ascii_case("iaml") {
                        if let Some(name) = path.file_stem().and_then(|s| s.to_str()) {
                            models.push(name.replace('-', ":"));
                        }
                    }
                }
            }
        }
    }

    let client = reqwest::Client::builder()
        .timeout(Duration::from_millis(1500))
        .build();

    if let Ok(client) = client {
        let tags_url = format!("{}/api/tags", ollama_base_url());
        if let Ok(response) = client.get(&tags_url).send().await {
            if let Ok(text) = response.text().await {
                if let Ok(parsed_json) = serde_json::from_str::<serde_json::Value>(&text) {
                    if let Some(list) = parsed_json.get("models").and_then(|m| m.as_array()) {
                        for item in list {
                            if let Some(name) = item.get("name").and_then(|n| n.as_str()) {
                                models.push(name.to_string());
                            }
                        }
                    }
                }
            }
        }
    }

    models.sort();
    models.dedup();

    let today = current_iso_date();
    for model in &models {
        let safe_name = model.replace(':', "-");
        let file_path = target_dir.join(format!("{}.iaml", safe_name));

        if !file_path.exists() {
            let iaml_data = format!(
                ":IaML.Model.Sidecar.\n  :Model.Identity. \"{}\"\n  :Date.Sensed. \"{}\"\n  :Status. \"MOUNTED\"\n  :Type. \"Sovereign Cognitive Weights\"\n:eIaML.Model.Sidecar.",
                model, today
            );
            let _ = fs::write(&file_path, iaml_data);
        }
    }

    Ok(models)
}

#[tauri::command]
fn scan_learning_files() -> Vec<String> {
    ensure_directories_exist();
    let mut files = Vec::new();
    let learning_dir = app_root_dir().join("learning");

    if let Ok(entries) = fs::read_dir(&learning_dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            let filename = entry.file_name().to_string_lossy().to_string();
            if path.is_file() && filename.to_ascii_lowercase().ends_with(".iaml") {
                files.push(path.to_string_lossy().to_string());
            }
        }
    }

    if files.is_empty() {
        let default_matrix = learning_dir.join("session_matrix.iaml");
        let _ = fs::write(
            &default_matrix,
            "::System.LearningMatrix.\n  Initial structural session track active.\n:eSystem.LearningMatrix.",
        );
        files.push(default_matrix.to_string_lossy().to_string());
    }

    files.sort();
    files
}

#[tauri::command]
fn load_archive_content(filename: String) -> Result<String, String> {
    ensure_directories_exist();
    if filename.contains("..") {
        return Err("Dodo Guard: Directory traversal blocked.".to_string());
    }
    let path = Path::new(&filename);
    if !path.exists() {
        let default_content = "::System.LearningMatrix.\n  Recovered structural sequence node.\n:eSystem.LearningMatrix.";
        let _ = fs::write(path, default_content);
    }
    fs::read_to_string(path).map_err(|e| format!("IO_ERR: {} (Path: {})", e, filename))
}

#[tauri::command]
async fn pipe_stream(
    prompt: String,
    active_model: String,
    active_archive: String,
) -> Result<String, String> {
    // 25-minute generation window preserved for CPU-only local LLM inference
    let client = reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(5))
        .timeout(Duration::from_secs(1500))
        .build()
        .map_err(|e| format!("Failed to build timeout connection client: {}", e))?;

    let payload = json!({
        "model": active_model,
        "prompt": prompt,
        "stream": false
    });

    let generate_url = format!("{}/api/generate", ollama_base_url());
    let res = client
        .post(&generate_url)
        .json(&payload)
        .send()
        .await
        .map_err(|e| format!("Ollama Connection Failure: {}", e))?;

    let res_json = res
        .json::<serde_json::Value>()
        .await
        .map_err(|e| format!("JSON Matrix Extraction Failure: {}", e))?;

    if let Some(response_text) = res_json.get("response").and_then(|v| v.as_str()) {
        if !active_archive.is_empty() && !active_archive.contains("..") {
            let archive_path = Path::new(&active_archive);
            if archive_path.exists() {
                if let Ok(mut current_log) = fs::read_to_string(archive_path) {
                    current_log.push_str(&format!(
                        "\n\n::Interaction.\n  :Prompt.\n    {}\n  :ePrompt.\n  :Response.\n    {}\n  :eResponse.\n:eInteraction.",
                        prompt, response_text
                    ));
                    let _ = fs::write(archive_path, current_log);
                }
            }
        }
        Ok(response_text.to_string())
    } else {
        Err("Inference failure: Empty compute response payload received.".to_string())
    }
}

#[tauri::command]
fn execute_system_shell(cmd_str: String) -> Result<String, String> {
    #[cfg(target_os = "windows")]
    let output = std::process::Command::new("cmd")
        .args(["/C", &cmd_str])
        .current_dir(app_root_dir())
        .output();

    #[cfg(not(target_os = "windows"))]
    let output = std::process::Command::new("sh")
        .args(["-c", &cmd_str])
        .current_dir(app_root_dir())
        .output();

    match output {
        Ok(out) => {
            let stdout = String::from_utf8_lossy(&out.stdout).to_string();
            let stderr = String::from_utf8_lossy(&out.stderr).to_string();
            if out.status.success() {
                Ok(stdout)
            } else {
                Err(stderr)
            }
        }
        Err(e) => Err(e.to_string()),
    }
}

#[tauri::command]
fn execute_zorro_hotplug(target_path: String) -> Result<String, String> {
    let (clean_path, payload) = match target_path.split_once('|') {
        Some((path, data)) => (path.trim(), Some(data.trim())),
        None => (target_path.trim(), None),
    };

    if clean_path.contains("..") {
        return Err("Dodo Guard: Relative traversal tokens (..) blocked.".to_string());
    }

    let mut root_path = app_root_dir().join(clean_path);
    if !root_path.exists() && root_path.extension().is_none() {
        let with_exe = root_path.with_extension("exe");
        if with_exe.exists() {
            root_path = with_exe;
        }
    }

    if !root_path.exists() {
        return Err(format!("ZorroV_ERR: Path [{}] unresolved.", clean_path));
    }

if let Some(raw_payload) = payload {
        if root_path.is_file() {
            let rpc_output = adapter_mcp_2026::run_stdio_jsonrpc(&root_path, raw_payload)
                .map_err(|e| format!("ZorroV_ERR: {}", e))?;
            return Ok(format!(
                "[ZorroV MCP ECHO]: {}\n{}",
                root_path.display(),
                rpc_output
            ));
        }
    }

if let Some(raw_payload) = payload {
        if root_path.is_file() {
            // Normalize single-quoted pseudo-JSON if needed for strict JSON parsers
            let normalized_payload = if serde_json::from_str::<serde_json::Value>(raw_payload).is_ok() {
                raw_payload.to_string()
            } else {
                raw_payload.replace('\'', "\"")
            };

            let mut child = Command::new(&root_path)
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()
                .map_err(|e| format!("ZorroV_ERR: Failed to spawn [{}]: {}", root_path.display(), e))?;

            if let Some(mut stdin) = child.stdin.take() {
                writeln!(stdin, "{}", normalized_payload)
                    .map_err(|e| format!("ZorroV_ERR: Failed writing payload to stdin: {}", e))?;
            }

            let output = child
                .wait_with_output()
                .map_err(|e| format!("ZorroV_ERR: Failed waiting on [{}]: {}", root_path.display(), e))?;

            let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
            let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();

            if !output.status.success() {
                return Err(format!(
                    "ZorroV_ERR: [{}] exited with status {}. stderr: {}",
                    root_path.display(),
                    output.status,
                    stderr
                ));
            }

            let mut result = format!("[ZorroV MCP ECHO]: {}\n{}", root_path.display(), stdout);
            if !stderr.is_empty() {
                result.push_str(&format!("\n[STDERR]: {}", stderr));
            }
            return Ok(result);
        }
    }

    if let Some(_json_payload) = payload {
        if root_path.is_file() {
            return Ok(format!(
                "[ZorroV MCP TARGET]: {} (payload ready)",
                root_path.display()
            ));
        }
    }

    // Keep your existing directory + 📁 / 📄 icon code right here:
    let mut structural_map = format!("[ZorroV HOTPLUG MAP]: {}\n", clean_path);
    if let Ok(entries) = fs::read_dir(root_path) {
        for entry in entries.flatten() {
            let meta = entry.metadata();
            let indicator = if meta.map(|m| m.is_dir()).unwrap_or(false) {
                "📁"
            } else {
                "📄"
            };
            structural_map.push_str(&format!(
                "  {} {}\n",
                indicator,
                entry.file_name().to_string_lossy()
            ));
        }
    }
    Ok(structural_map)
}

/// ZorroV-MCP Scale-to-Zero Expansion Runner
#[tauri::command]
fn execute_zorrov_mcp(binary_path: String, json_rpc_line: String) -> Result<String, String> {
    if binary_path.contains("..") {
        return Err("Dodo Guard: Relative traversal tokens (..) blocked in MCP path.".to_string());
    }

    let clean_rel = binary_path
        .trim_start_matches("./")
        .trim_start_matches(".\\");
    let mut resolved = if Path::new(&binary_path).is_absolute() {
        PathBuf::from(&binary_path)
    } else {
        app_root_dir().join(clean_rel)
    };

    #[cfg(target_os = "windows")]
    if resolved.extension().is_none() {
        let with_exe = resolved.with_extension("exe");
        if with_exe.exists() {
            resolved = with_exe;
        }
    }

    let mut child = std::process::Command::new(&resolved)
        .current_dir(app_root_dir())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("ZorroV failed to mount '{}': {}", resolved.display(), e))?;

    if let Some(mut stdin) = child.stdin.take() {
        let _ = writeln!(stdin, "{}", json_rpc_line);
        let _ = stdin.flush();
    }

    let stdout = child.stdout.take().ok_or("Missing MCP stdout pipe")?;
    let mut reader = BufReader::new(stdout);
    let mut response_line = String::new();
    let start = Instant::now();

    let read_res = reader.read_line(&mut response_line);
    let _ = child.kill();
    let _ = child.wait();

    if start.elapsed() > Duration::from_secs(5) {
        return Err("ZorroV MCP timeout (>5s): Dodo Guard severed pipe.".to_string());
    }
    read_res.map_err(|e| format!("ZorroV pipe read error: {}", e))?;

    Ok(format!(
        ":IaML.MCP.ToolResult.\n  :Meta.Status. SUCCESS_PROCESSING\n  :Meta.Engine. ZorroV_AutoConfig\n  :Ia.eHum.\n    {}\n  :eIa.eHum.\n:eIaML.MCP.ToolResult.",
        response_line.trim()
    ))
}

/// Validates a .iaml node descriptor against IATP-CHARTER-001 and enforces pinned Ed25519 IATP-Verified signatures
#[tauri::command]
fn verify_registry_node(file_path: String) -> Result<String, String> {
    let path = Path::new(&file_path);
    let content = fs::read_to_string(path)
        .map_err(|e| format!("Failed to read descriptor '{}': {}", file_path, e))?;

    // Path A: Direct IATP-Verified JSON conformance report verification
    if path.extension().and_then(|e| e.to_str()).map(|e| e.eq_ignore_ascii_case("json")).unwrap_or(false) {
        let report: iatp_audit::SignedConformanceReport = serde_json::from_str(&content)
            .map_err(|e| format!("[DODO SCANNER REJECTED] Malformed conformance report JSON: {}", e))?;

        let sig_ok = iatp_audit::verify_report_against_trusted_key(&report, iatp_audit::IATP_ROOT_PUBKEY_HEX)
            .map_err(|e| format!("[DODO SCANNER REJECTED] {}", e))?;

        if !sig_ok {
            return Err("[DODO SCANNER REJECTED] Cryptographic Ed25519 signature or SHA-256 digest mismatch.".to_string());
        }
        if !report.payload.overall_pass {
            return Err(format!(
                "[DODO SCANNER REJECTED] Valid signature, but target '{}' failed conformance probes.",
                report.payload.target_identifier
            ));
        }

        return Ok(format!(
            "[IATP-Verified™] {} | Target: {} | Issuer: {} | Root Key: {}...{}",
            report.payload.certification_mark,
            report.payload.target_identifier,
            report.issuer,
            &iatp_audit::IATP_ROOT_PUBKEY_HEX[..8],
            &iatp_audit::IATP_ROOT_PUBKEY_HEX[iatp_audit::IATP_ROOT_PUBKEY_HEX.len() - 8..]
        ));
    }

    // Path B: .iaml registry node descriptor (+ optional companion .conformance.json check)
    let record = validate_registry_iaml(&content, Some(path))
        .map_err(|e| format!("[DODO SCANNER REJECTED] {:?}", e))?;

    let companion_cert = path.with_extension("conformance.json");
    if companion_cert.exists() {
        let cert_raw = fs::read_to_string(&companion_cert)
            .map_err(|e| format!("Failed reading companion conformance cert: {}", e))?;
        let report: iatp_audit::SignedConformanceReport = serde_json::from_str(&cert_raw)
            .map_err(|e| format!("[DODO SCANNER REJECTED] Invalid companion cert JSON: {}", e))?;
        let sig_ok = iatp_audit::verify_report_against_trusted_key(&report, iatp_audit::IATP_ROOT_PUBKEY_HEX)
            .map_err(|e| format!("[DODO SCANNER REJECTED] {}", e))?;
        if !sig_ok || !report.payload.overall_pass {
            return Err("[DODO SCANNER REJECTED] Companion conformance certificate failed pinned root verification.".to_string());
        }
        return Ok(format!(
            "[VERIFIED + IATP-Verified™] {} | Identity: {} | Key: {} | Sector: {}",
            record.namespace_path, record.identity, record.algorithm, record.sector
        ));
    }

    Ok(format!(
        "[VERIFIED] {} | Identity: {} | Key: {} | Sector: {}",
        record.namespace_path, record.identity, record.algorithm, record.sector
    ))
}

/// Zero-dependency base64 conversion routine for binary assets
fn to_base64(bytes: &[u8]) -> String {
    const CHARSET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut res = String::with_capacity((bytes.len() + 2) / 3 * 4);
    for chunk in bytes.chunks(3) {
        match chunk.len() {
            3 => {
                let b = ((chunk[0] as u32) << 16) | ((chunk[1] as u32) << 8) | (chunk[2] as u32);
                res.push(CHARSET[((b >> 18) & 63) as usize] as char);
                res.push(CHARSET[((b >> 12) & 63) as usize] as char);
                res.push(CHARSET[((b >> 6) & 63) as usize] as char);
                res.push(CHARSET[(b & 63) as usize] as char);
            }
            2 => {
                let b = ((chunk[0] as u32) << 8) | (chunk[1] as u32);
                res.push(CHARSET[((b >> 10) & 63) as usize] as char);
                res.push(CHARSET[((b >> 4) & 63) as usize] as char);
                res.push(CHARSET[((b << 2) & 63) as usize] as char);
                res.push('=');
            }
            1 => {
                let b = chunk[0] as u32;
                res.push(CHARSET[((b >> 2) & 63) as usize] as char);
                res.push(CHARSET[((b << 4) & 63) as usize] as char);
                res.push('=');
                res.push('=');
            }
            _ => unreachable!(),
        }
    }
    res
}

#[tauri::command]
fn get_system_icon() -> Result<String, String> {
    let root = app_root_dir();
    let candidate_paths = [
        root.join("icons").join("icon-long.ico"),
        root.join("icons").join("icon.ico"),
        PathBuf::from("icons/icon-long.ico"),
        PathBuf::from("icons/icon.ico"),
    ];

    for path in &candidate_paths {
        if path.exists() {
            if let Ok(bytes) = fs::read(path) {
                return Ok(format!("data:image/x-icon;base64,{}", to_base64(&bytes)));
            }
        }
    }

    Ok(format!("data:image/x-icon;base64,{}", to_base64(ICON_LONG_BYTES)))
}

fn main() {
    ensure_directories_exist();
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            run_epar,
            list_mcfg_files,
            load_menu_config,
            execute_system_shell,
            execute_zorro_hotplug,
            execute_zorrov_mcp,
            verify_registry_node,
            scan_cargo,
            scan_learning_files,
            load_archive_content,
            pipe_stream,
            get_system_icon,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}