#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use iaml_core::epar::format_epar_document;
use iaml_core::mcfg::{McfgEvent, McfgScanner};
use iatp_registry::validate_registry_iaml;
use serde_json::json;
use std::collections::HashMap;
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::future::Future;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tauri::api::dialog::FileDialogBuilder;
use tauri::{Manager, WindowBuilder, WindowUrl};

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

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug)]
struct GuideLink {
    label: String,
    target_node: String,
    target_guide: Option<String>,
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug)]
struct GuideNode {
    id: String,
    title: String,
    prev: Option<String>,
    next: Option<String>,
    toc: Option<String>,
    body: String,
    links: Vec<GuideLink>,
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug)]
struct GuideDocument {
    file_name: String,
    guide_name: String,
    guide_title: String,
    root_node: String,
    nodes: HashMap<String, GuideNode>,
    order: Vec<String>,
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug)]
struct GuideViewerPayload {
    document: GuideDocument,
    active_node: String,
    history: Vec<String>,
}

#[derive(Clone, Default)]
struct StreamCancelState(Arc<AtomicBool>);

#[tauri::command]
fn stop_model_stream(cancel_state: tauri::State<'_, StreamCancelState>) -> String {
    cancel_state.0.store(true, Ordering::SeqCst);
    "Kill switch signaled: stopping active model stream.".to_string()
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

/// Resolves the canonical portable data directory (the repository/workspace root):
/// 1. Repository root when running from target/debug or target/release (or nested crate target dirs)
/// 2. Folder containing the running executable
fn app_root_dir() -> PathBuf {
    if let Ok(exe_path) = std::env::current_exe() {
        if let Some(exe_dir) = exe_path.parent() {
            let mut cur = Some(exe_dir);
            while let Some(dir) = cur {
                let name = dir.file_name().and_then(|n| n.to_str()).unwrap_or("");
                if name.eq_ignore_ascii_case("debug") || name.eq_ignore_ascii_case("release") {
                    if let Some(parent_of_profile) = dir.parent() {
                        let p_name = parent_of_profile
                            .file_name()
                            .and_then(|n| n.to_str())
                            .unwrap_or("");
                        if p_name.eq_ignore_ascii_case("target") {
                            if let Some(grand) = parent_of_profile.parent() {
                                let g_name = grand.file_name().and_then(|n| n.to_str()).unwrap_or("");
                                if g_name.eq_ignore_ascii_case("src-tauri") {
                                    if let Some(repo_root) = grand.parent() {
                                        return repo_root.to_path_buf();
                                    }
                                }
                                if grand.join("menus").exists()
                                    || grand.join("IaMLGuides").exists()
                                    || grand.join("src-tauri").exists()
                                    || grand.join("Cargo.toml").exists()
                                {
                                    return grand.to_path_buf();
                                }
                            }
                        }
                    }
                }
                cur = dir.parent();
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
const BASIC_GUIDE_BYTES: &[u8] = br#":Guide.Name. Value="IaML_QuickStart"
:Guide.Title. Value="IaML QuickStart Guide"
:Guide.Root. Node="MAIN"

:Guide.Node. Id="MAIN" Title="Welcome to IaMLGuides" Prev="MAIN" Next="SYNTAX" Toc="MAIN"
IaML QuickStart Guide (First-Launch Starter)

This starter guide was generated automatically under <iatp-iaml-root>/IaMLGuides/ on first launch.

What you can do here:
- Use Prev / Next to step through nodes sequentially.
- Use Contents to jump back to MAIN.
- Click links below to jump directly to a topic node.

:Guide.Link. Label="Node Syntax & Links" Target="SYNTAX"
:Guide.Link. Label="Workbench & Paths" Target="WORKBENCH"
:eGuide.Node.

:Guide.Node. Id="SYNTAX" Title="Node Syntax & Links" Prev="MAIN" Next="WORKBENCH" Toc="MAIN"
Basic *.guide Node Format

Each node starts with :Guide.Node. and ends with :eGuide.Node.

Attributes supported on :Guide.Node.:
  Id="..."     Unique node identifier
  Title="..."  Heading shown in the viewer header
  Prev="..."   Previous node ID
  Next="..."   Next node ID
  Toc="..."    Contents/index node ID

Links inside a node:
  :Guide.Link. Label="Go to Workbench" Target="WORKBENCH"
  :Guide.Link. Label="Open Complex Guide" Target="MAIN" Guide="IaML_Architecture_Reference.guide"

:Guide.Link. Label="Back to MAIN" Target="MAIN"
:Guide.Link. Label="Next: Workbench & Paths" Target="WORKBENCH"
:eGuide.Node.

:Guide.Node. Id="WORKBENCH" Title="Workbench & Paths" Prev="SYNTAX" Next="WORKBENCH" Toc="MAIN"
Portable Workspace Layout

Guides are resolved relative to the iatp-iaml root folder (no hard-coded drive letters):
  <root>/IaMLGuides/   Default folder for *.guide files
  <root>/menus/        Hot-swappable *.mcfg menu profiles
  <root>/models/       Mounted model sidecars (*.iaml)
  <root>/learning/     Session learning archives

:Guide.Link. Label="Return to MAIN" Target="MAIN"
:eGuide.Node.
"#;

const COMPLEX_GUIDE_BYTES: &[u8] = br#":Guide.Name. Value="IaML_Architecture_Reference"
:Guide.Title. Value="IaML & IATP Architecture Reference"
:Guide.Root. Node="MAIN"

:Guide.Node. Id="MAIN" Title="System Architecture Overview" Prev="MAIN" Next="EPAR_MCFG" Toc="MAIN"
IaML & IATP Architecture Reference

This reference guide covers core subsystems, hypertext node topology, and portable workspace conventions.

Sections:
1. ePar Segmentation & MCFG Profiles
2. Registry, Verification & MCP Runners
3. Cross-Guide Linking & Navigation Stack

:Guide.Link. Label="1. ePar & MCFG" Target="EPAR_MCFG"
:Guide.Link. Label="2. Registry, Audit & MCP" Target="REGISTRY_MCP"
:Guide.Link. Label="3. Cross-Guide Topology" Target="TOPOLOGY"
:eGuide.Node.

:Guide.Node. Id="EPAR_MCFG" Title="ePar Segmentation & MCFG Profiles" Prev="MAIN" Next="REGISTRY_MCP" Toc="MAIN"
ePar & MCFG Subsystem Notes

- ePar formats raw user prompts into structured IaML blocks with ISO dates.
- MCFG profiles under <root>/menus/ define menus, shortcuts, and actions parsed by McfgScanner.
- Escaped sequences like \n and \t are normalized when loading menu items.

:Guide.Link. Label="Next: Registry, Audit & MCP" Target="REGISTRY_MCP"
:Guide.Link. Label="Back to Overview" Target="MAIN"
:eGuide.Node.

:Guide.Node. Id="REGISTRY_MCP" Title="Registry, Audit & MCP Runners" Prev="EPAR_MCFG" Next="TOPOLOGY" Toc="MAIN"
Registry & MCP Execution Notes

- Registry entries live under <root>/<sector>/<country>/<Node>.iaml.
- Verification checks descriptor rules and optional *.conformance.json signatures.
- MCP runners execute over stdio JSON-RPC with path-traversal guards and timeouts.

:Guide.Link. Label="Next: Cross-Guide Topology" Target="TOPOLOGY"
:Guide.Link. Label="Previous: ePar & MCFG" Target="EPAR_MCFG"
:eGuide.Node.

:Guide.Node. Id="TOPOLOGY" Title="Cross-Guide Topology" Prev="REGISTRY_MCP" Next="TOPOLOGY" Toc="MAIN"
Cross-Guide Linking & History

- A link can target another node in the current guide or jump to another *.guide file in IaMLGuides/.
- Navigation pushes prior node IDs onto history so Back unwinds cleanly.

:Guide.Link. Label="Jump to QuickStart Guide" Target="MAIN" Guide="IaML_QuickStart.guide"
:Guide.Link. Label="Return to Overview" Target="MAIN"
:eGuide.Node.
"#;

const BUNDLED_ASSETS: &[(&str, &[u8])] = &[
    ("icons/icon-long.ico", ICON_LONG_BYTES),
    ("icons/icon.ico", ICON_DEFAULT_BYTES),
    ("D/.HZE", include_bytes!("../../D/.HZE")),
    ("H/.NEY", include_bytes!("../../H/.NEY")),
    ("S/.NEE", include_bytes!("../../S/.NEE")),
    ("menus/01_IETF_Protocol_Audit.mcfg", include_bytes!("../../menus/01_IETF_Protocol_Audit.mcfg")),
    ("menus/02_QuickStart_Assistant.mcfg", include_bytes!("../../menus/02_QuickStart_Assistant.mcfg")),
    ("menus/03_IaML_Architect.mcfg", include_bytes!("../../menus/03_IaML_Architect.mcfg")),
    ("menus/04_MCP_A2A_Bridge.mcfg", include_bytes!("../../menus/04_MCP_A2A_Bridge.mcfg")),
    ("menus/05_IATP_Registry_Mint.mcfg", include_bytes!("../../menus/05_IATP_Registry_Mint.mcfg")),
    ("menus/06_IaMLGuide_Editor.mcfg", include_bytes!("../../menus/06_IaMLGuide_Editor.mcfg")),
    ("tools/mcp_echo.rs", include_bytes!("../../tools/mcp_echo.rs")),
    ("tools/mcp_echo.conformance.json", include_bytes!("../../tools/mcp_echo.conformance.json")),
    ("IaMLGuides/Human_Guide_to_iatp_and_IaML.guide", BASIC_GUIDE_BYTES),
    ("IaMLGuides/IaML_QuickStart.guide", BASIC_GUIDE_BYTES),
    ("IaMLGuides/IaML_Architecture_Reference.guide", COMPLEX_GUIDE_BYTES),
    ("IaMLGuides/iatp-iaml_Agents_Guardrails.guide", include_bytes!("../../IaMLGuides/iatp-iaml_Agents_Guardrails.guide")),
    ("IaMLGuides/iatp-IaML_Architecture_AI_Perspective.guide", include_bytes!("../../IaMLGuides/iatp-IaML_Architecture_AI_Perspective.guide")),
];

/// Ensures all workspace directories and bundled starter assets exist under app_root_dir()
fn ensure_directories_exist() {
    let root = app_root_dir();
    for dir in ["docs", "IaMLGuides", "icons", "menus", "models", "learning", "tools"] {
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

fn resolve_learning_path(filename: &str) -> Result<PathBuf, String> {
    if filename.contains("..") {
        return Err("Dodo Guard: Directory traversal blocked.".to_string());
    }
    let learning_dir = app_root_dir().join("learning");
    let p = Path::new(filename);
    if p.is_absolute() {
        Ok(p.to_path_buf())
    } else if filename.contains('/') || filename.contains('\\') {
        Ok(app_root_dir().join(filename.trim_start_matches("./").trim_start_matches(".\\")))
    } else {
        Ok(learning_dir.join(filename))
    }
}

fn resolve_guide_path(filename: &str) -> Result<PathBuf, String> {
    let trimmed = filename.trim();
    if trimmed.contains("..") {
        return Err("Dodo Guard: Directory traversal blocked in .guide path.".to_string());
    }
    if trimmed.is_empty() {
        return Err("Dodo Guard: Empty .guide filename.".to_string());
    }

    let root = app_root_dir();
    let p = Path::new(trimmed);
    let candidate = if p.is_absolute() {
        p.to_path_buf()
    } else if trimmed.contains('/') || trimmed.contains('\\') {
        root.join(trimmed.trim_start_matches("./").trim_start_matches(".\\"))
    } else {
        let guides_dir = root.join("IaMLGuides");
        let in_guides = guides_dir.join(trimmed);
        if in_guides.exists() {
            in_guides
        } else {
            root.join(trimmed)
        }
    };

    let ext_ok = candidate
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.eq_ignore_ascii_case("guide"))
        .unwrap_or(false);

    if !ext_ok {
        return Err(format!(
            "Guide_ERR: Expected a *.guide file, got '{}'.",
            candidate.display()
        ));
    }

    Ok(candidate)
}

fn extract_tag_attr(line: &str, attr_name: &str) -> Option<String> {
    let needle = format!("{}=\"", attr_name);
    let start = line.find(&needle)? + needle.len();
    let rest = &line[start..];
    let end = rest.find('"')?;
    Some(rest[..end].trim().to_string())
}

fn extract_bracket_value(line: &str) -> Option<String> {
    let start = line.find('[')? + 1;
    let rest = &line[start..];
    let end = rest.find(']')?;
    Some(rest[..end].trim().to_string())
}

fn parse_guide_link(line: &str) -> Option<GuideLink> {
    let trimmed = line.trim();
    if !trimmed.starts_with(":Guide.Link.") {
        return None;
    }
    let label = extract_tag_attr(trimmed, "Label")
        .or_else(|| extract_bracket_value(trimmed))
        .unwrap_or_else(|| "Jump".to_string());
    let target_node = extract_tag_attr(trimmed, "Target")
        .or_else(|| extract_tag_attr(trimmed, "Node"))
        .unwrap_or_else(|| "MAIN".to_string());
    let target_guide = extract_tag_attr(trimmed, "Guide");
    Some(GuideLink {
        label,
        target_node,
        target_guide,
    })
}

/// Parses an AmigaGuide-inspired IaOS.guide document into a single-window node map [Testing Added AB 27 XI 2026]
fn parse_iaml_guide_content(file_name: String, content: &str) -> GuideDocument {
    let mut guide_name = file_name.clone();
    let mut guide_title = file_name.clone();
    let mut root_node = String::from("MAIN");
    let mut nodes: HashMap<String, GuideNode> = HashMap::new();
    let mut order: Vec<String> = Vec::new();

    let mut current_node: Option<GuideNode> = None;
    let mut body_lines: Vec<String> = Vec::new();

    for raw_line in content.lines() {
        let trimmed = raw_line.trim();
        if current_node.is_none() {
            if trimmed.starts_with(":Guide.Name.") {
                if let Some(v) = extract_tag_attr(trimmed, "Value").or_else(|| extract_bracket_value(trimmed)) {
                    guide_name = v;
                }
            } else if trimmed.starts_with(":Guide.Title.") {
                if let Some(v) = extract_tag_attr(trimmed, "Value").or_else(|| extract_bracket_value(trimmed)) {
                    guide_title = v;
                }
            } else if trimmed.starts_with(":Guide.Root.") {
                if let Some(v) = extract_tag_attr(trimmed, "Node").or_else(|| extract_bracket_value(trimmed)) {
                    root_node = v;
                }
            } else if trimmed.starts_with(":Guide.Node.") {
                let id = extract_tag_attr(trimmed, "Id")
                    .or_else(|| extract_tag_attr(trimmed, "Name"))
                    .or_else(|| extract_bracket_value(trimmed))
                    .unwrap_or_else(|| format!("NODE_{}", order.len() + 1));
                let title = extract_tag_attr(trimmed, "Title").unwrap_or_else(|| id.clone());
                let prev = extract_tag_attr(trimmed, "Prev");
                let next = extract_tag_attr(trimmed, "Next");
                let toc = extract_tag_attr(trimmed, "Toc");

                body_lines.clear();
                current_node = Some(GuideNode {
                    id,
                    title,
                    prev,
                    next,
                    toc,
                    body: String::new(),
                    links: Vec::new(),
                });
            }
        } else if trimmed == ":eGuide.Node." {
            if let Some(mut node) = current_node.take() {
                node.body = body_lines.join("\n").trim().to_string();
                let node_id = node.id.clone();
                if !order.contains(&node_id) {
                    order.push(node_id.clone());
                }
                nodes.insert(node_id, node);
            }
            body_lines.clear();
        } else if trimmed.starts_with(":Guide.Link.") {
            if let Some(link) = parse_guide_link(trimmed) {
                if let Some(ref mut node) = current_node {
                    node.links.push(link);
                }
            }
        } else {
            body_lines.push(raw_line.to_string());
        }
    }

    if let Some(mut node) = current_node.take() {
        node.body = body_lines.join("\n").trim().to_string();
        let node_id = node.id.clone();
        if !order.contains(&node_id) {
            order.push(node_id.clone());
        }
        nodes.insert(node_id, node);
    }

    if nodes.is_empty() {
        let fallback_id = "MAIN".to_string();
        order.push(fallback_id.clone());
        nodes.insert(
            fallback_id.clone(),
            GuideNode {
                id: fallback_id.clone(),
                title: guide_title.clone(),
                prev: None,
                next: None,
                toc: None,
                body: content.trim().to_string(),
                links: Vec::new(),
            },
        );
        root_node = fallback_id;
    } else if !nodes.contains_key(&root_node) {
        if let Some(first) = order.first() {
            root_node = first.clone();
        }
    }

    GuideDocument {
        file_name,
        guide_name,
        guide_title,
        root_node,
        nodes,
        order,
    }
}

fn guide_viewer_html() -> &'static str {
    r##"<!doctype html>
<html>
<head>
<meta charset="utf-8" />
<title>IaMLGuide Viewer</title>
<style>
  :root {
    --bg: #0f1419;
    --panel: #171f27;
    --ink: #e6edf3;
    --muted: #9fb0c0;
    --accent: #58a6ff;
    --border: #2b3947;
  }
  * { box-sizing: border-box; }
  body {
    margin: 0;
    font-family: "Segoe UI", system-ui, -apple-system, sans-serif;
    background: var(--bg);
    color: var(--ink);
    display: flex;
    flex-direction: column;
    height: 100vh;
  }
  header.guide-header {
    position: relative;
    z-index: 30;
    display: flex;
    align-items: center;
    justify-content: flex-start;
    gap: 12px;
    padding: 10px 14px;
    padding-right: 172px;
    background: var(--panel);
    border-bottom: 1px solid var(--border);
  }
  .guide-nav {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
  }
  button {
    background: #222e3a;
    color: var(--ink);
    border: 1px solid var(--border);
    border-radius: 6px;
    padding: 6px 11px;
    cursor: pointer;
    font-size: 13px;
  }
  button:hover:not(:disabled) {
    border-color: var(--accent);
    color: #ffffff;
  }
  button:disabled {
    opacity: 0.45;
    cursor: default;
  }
  .btn-return {
    background: #1f3a52;
    border-color: var(--accent);
    font-weight: 600;
  }
  .guide-icon-rhs {
    position: fixed;
    top: 10px;
    right: 12px;
    width: 150px;
    height: 150px;
    border: 1px solid var(--border);
    border-radius: 8px;
    background: var(--panel);
    overflow: hidden;
    display: flex;
    align-items: center;
    justify-content: center;
    z-index: 40;
    cursor: pointer;
    transform-origin: top right;
    transition: transform 0.2s ease, opacity 0.2s ease, border-color 0.2s ease;
  }
  .guide-icon-rhs:hover {
    transform: translate(115px, -115px) scale(0.85);
    opacity: 0.35;
  }
  #cornerBadge.pinned-small,
  #cornerBadge.pinned-small:hover {
    transform: scale(0.32);
    opacity: 1;
    border-color: #00a2ff;
  }
  .guide-icon-rhs img {
    width: 100%;
    height: 100%;
    object-fit: contain;
    display: block;
  }
  .picker-bar {
    display: none;
    align-items: center;
    gap: 8px;
    padding: 8px 14px;
    background: #18222c;
    border-bottom: 1px solid var(--border);
    position: relative;
    z-index: 20;
  }
  .picker-bar.open {
    display: flex;
  }
  .picker-bar select {
    background: #0f1419;
    color: var(--ink);
    border: 1px solid var(--border);
    border-radius: 6px;
    padding: 6px 10px;
    font-size: 13px;
    min-width: 240px;
  }
  .meta-bar {
    position: relative;
    z-index: 10;
    padding: 8px 14px;
    padding-right: 172px;
    font-size: 12px;
    color: var(--muted);
    background: #12181f;
    border-bottom: 1px solid var(--border);
    display: flex;
    justify-content: space-between;
    gap: 12px;
  }
  main {
    position: relative;
    z-index: 5;
    flex: 1;
    overflow: auto;
    padding: 18px 22px;
  }
  pre.node-body {
    white-space: pre-wrap;
    word-break: break-word;
    font-family: "Cascadia Code", "JetBrains Mono", Consolas, monospace;
    font-size: 13.5px;
    line-height: 1.55;
    margin: 0 0 18px 0;
  }
  .links {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    padding-top: 12px;
    border-top: 1px solid var(--border);
  }
</style>
</head>
<body>
  <header class="guide-header">
    <div class="guide-nav">
      <button id="btnBack" type="button" onclick="goBack()">Back</button>
      <button id="btnPrev" type="button" onclick="goPrev()">Prev</button>
      <button id="btnNext" type="button" onclick="goNext()">Next</button>
      <button id="btnToc" type="button" onclick="goToc()">Contents</button>
      <button id="btnOpenGuide" type="button" onclick="toggleGuidePicker()">Open .guide...</button>
      <button id="btnBackToWb" type="button" class="btn-return" onclick="backToWorkbench()">Back to IaOS.WB</button>
    </div>
  </header>

  <div id="cornerBadge" class="guide-icon-rhs" title="icons/icon.ico — hover to retract, click to pin small">
    <img id="guideCornerIcon" alt="IaOS Icon" />
  </div>

  <div id="pickerBar" class="picker-bar">
    <label for="guideSelect">IaMLGuides:</label>
    <select id="guideSelect"></select>
    <button id="pickerLoadBtn" type="button" onclick="loadSelectedGuide()">Load</button>
    <button id="pickerBrowseBtn" type="button" onclick="browseAndOpenGuide()">Browse...</button>
    <button id="pickerCloseBtn" type="button" onclick="closeGuidePicker()">Close</button>
  </div>

  <div class="meta-bar">
    <span id="guideTitle">Loading .guide...</span>
    <span id="nodeLabel"></span>
  </div>

  <main>
    <pre id="nodeBody" class="node-body"></pre>
    <div id="nodeLinks" class="links"></div>
  </main>

  <script>
    const invoke = window.__TAURI__?.tauri?.invoke || window.__TAURI__?.invoke;
    let state = null;

    function bindCornerBadgePinToggle() {
      const badge = document.getElementById("cornerBadge");
      if (!badge || badge.dataset.pinBound === "1") return;
      badge.dataset.pinBound = "1";
      badge.addEventListener("click", (e) => {
        e.stopPropagation();
        badge.classList.toggle("pinned-small");
      });
    }

    function currentNode() {
      if (!state || !state.document || !state.document.nodes) return null;
      return state.document.nodes[state.active_node] || null;
    }

    function render() {
      bindCornerBadgePinToggle();
      const node = currentNode();
      if (!state || !state.document || !node) return;
      document.title = `${state.document.guide_title} — ${node.title} (IaMLGuide)`;
      document.getElementById("guideTitle").textContent =
        `${state.document.guide_title} [${state.document.file_name}]`;
      document.getElementById("nodeLabel").textContent =
        `Node: ${node.id} — ${node.title}`;
      document.getElementById("nodeBody").textContent = node.body || "";

      document.getElementById("btnBack").disabled = !state.history || state.history.length === 0;
      document.getElementById("btnPrev").disabled = !node.prev;
      document.getElementById("btnNext").disabled = !node.next;
      document.getElementById("btnToc").disabled = !(node.toc || state.document.root_node);

      const linksEl = document.getElementById("nodeLinks");
      linksEl.innerHTML = "";
      (node.links || []).forEach(link => {
        const btn = document.createElement("button");
        btn.type = "button";
        btn.textContent = `→ ${link.label}`;
        btn.onclick = () => jumpTo(link.target_node, link.target_guide);
        linksEl.appendChild(btn);
      });
    }

    async function populateGuideDropdown(selectedFile = "") {
      const sel = document.getElementById("guideSelect");
      if (!sel || !invoke) return;
      try {
        const items = await invoke("list_iaml_guides");
        sel.innerHTML = "";
        for (const entry of items || []) {
          const fname = typeof entry === "string"
            ? entry
            : (entry.filename || entry.file_name || entry.name || "");
          if (!fname) continue;
          const opt = document.createElement("option");
          opt.value = fname;
          opt.textContent = fname;
          if (selectedFile && fname === selectedFile) {
            opt.selected = true;
          }
          sel.appendChild(opt);
        }
      } catch (err) {
        console.error("Failed to list guides:", err);
      }
    }

    function closeGuidePicker() {
      document.getElementById("pickerBar")?.classList.remove("open");
    }

    async function toggleGuidePicker() {
      const bar = document.getElementById("pickerBar");
      if (!bar) return;
      const willOpen = !bar.classList.contains("open");
      bar.classList.toggle("open", willOpen);
      if (willOpen) {
        const currentFile = state?.document?.file_name || "";
        await populateGuideDropdown(currentFile);
      }
    }

    async function loadSelectedGuide() {
      const sel = document.getElementById("guideSelect");
      if (!sel || !sel.value || !invoke) return;
      const chosenFile = sel.value;
      try {
        const nextState = await invoke("open_iaml_guide", {
          filename: chosenFile,
          startNode: null
        });
        if (!nextState || !nextState.document) {
          throw new Error("Empty guide payload returned for " + chosenFile);
        }
        window.__INITIAL_GUIDE_PAYLOAD__ = nextState;
        state = nextState;
        render();
        closeGuidePicker();
      } catch (err) {
        console.error("Load guide failed:", err);
        alert("Could not load guide: " + err);
      }
    }

    async function browseAndOpenGuide() {
      if (!invoke) return;
      try {
        const nextState = await invoke("pick_and_open_guide");
        if (!nextState || !nextState.document) return;
        window.__INITIAL_GUIDE_PAYLOAD__ = nextState;
        state = nextState;
        render();
        closeGuidePicker();
      } catch (err) {
        console.error("Browse guide failed:", err);
      }
    }

    async function loadCornerIcon() {
      bindCornerBadgePinToggle();
      if (!invoke) return;
      const dataUrl = await invoke("get_viewer_icon");
      const img = document.getElementById("guideCornerIcon");
      if (img && dataUrl) {
        img.src = dataUrl;
      }
    }

    async function jumpTo(targetNode, targetGuide) {
      if (!invoke) return;
      const nextState = await invoke("navigate_iaml_guide", {
        targetNode,
        targetGuide: targetGuide || null
      });
      if (nextState) {
        window.__INITIAL_GUIDE_PAYLOAD__ = nextState;
        state = nextState;
        render();
      }
    }

    async function goBack() {
      if (!invoke) return;
      const nextState = await invoke("back_iaml_guide");
      if (nextState) {
        window.__INITIAL_GUIDE_PAYLOAD__ = nextState;
        state = nextState;
        render();
      }
    }

    function goPrev() {
      const node = currentNode();
      if (node && node.prev) jumpTo(node.prev, null);
    }

    function goNext() {
      const node = currentNode();
      if (node && node.next) jumpTo(node.next, null);
    }

    function goToc() {
      const node = currentNode();
      const target = (node && node.toc) ? node.toc : state?.document?.root_node;
      if (target) jumpTo(target, null);
    }

    async function backToWorkbench() {
      if (!invoke) return;
      await invoke("return_to_workbench");
    }

    window.addEventListener("DOMContentLoaded", async () => {
      bindCornerBadgePinToggle();
      if (!invoke) return;
      await loadCornerIcon();
      if (window.__INITIAL_GUIDE_PAYLOAD__) {
        state = window.__INITIAL_GUIDE_PAYLOAD__;
      } else {
        state = await invoke("get_iaml_guide_state");
      }
      render();
    });
  </script>
</body>
</html>
"##
}

fn build_viewer_init_script(payload: &GuideViewerPayload) -> String {
    let html = guide_viewer_html();
    let payload_json = serde_json::to_string(payload).unwrap_or_else(|_| "null".to_string());
    let html_json = serde_json::to_string(&html)
        .unwrap_or_else(|_| "\"\"".to_string())
        .replace("</script>", "<\\/script>");
    let safe_payload_json = payload_json.replace("</script>", "<\\/script>");

    format!(
        r#"
        (function() {{
            window.__INITIAL_GUIDE_PAYLOAD__ = {1};
            const targetHtml = {0};

            function applyPayload() {{
                if (typeof bindCornerBadgePinToggle === "function") {{
                    bindCornerBadgePinToggle();
                }}
                if (window.__INITIAL_GUIDE_PAYLOAD__ && typeof render === "function") {{
                    state = window.__INITIAL_GUIDE_PAYLOAD__;
                    render();
                }}
            }}

            if (!document.getElementById("nodeBody")) {{
                document.open();
                document.write(targetHtml);
                document.close();
            }}

            if (document.readyState === "complete" || document.readyState === "interactive") {{
                applyPayload();
            }} else {{
                window.addEventListener("DOMContentLoaded", applyPayload, {{ once: true }});
            }}
        }})();
        "#,
        html_json, safe_payload_json
    )
}

fn open_or_focus_guide_window(
    app: &tauri::AppHandle,
    payload: &GuideViewerPayload,
) -> Result<(), String> {
    let label = "iaml-guide-window";
    let title = format!("{} — IaMLGuide", payload.document.guide_title);
    let init_script = build_viewer_init_script(payload);

    if let Some(existing) = app.get_window(label) {
        let _ = existing.set_title(&title);
        let _ = existing.unminimize();
        let _ = existing.show();
        let _ = existing.set_focus();
        let _ = existing.eval(&init_script);
        return Ok(());
    }

    let win = WindowBuilder::new(
        app,
        label,
        WindowUrl::App("index.html".into()),
    )
    .title(&title)
    .inner_size(920.0, 680.0)
    .min_inner_size(520.0, 360.0)
    .resizable(true)
    .build()
    .map_err(|e| format!("Failed opening IaMLGuide window: {}", e))?;

    let _ = win.eval(&init_script);
    let _ = win.show();
    let _ = win.set_focus();
    Ok(())
}

#[allow(dead_code)]
fn urlencoding_minimal(input: &str) -> String {
    let mut out = String::with_capacity(input.len() * 2);
    for b in input.bytes() {
        match b {
            b'A'..=b'Z'
            | b'a'..=b'z'
            | b'0'..=b'9'
            | b'-'
            | b'_'
            | b'.'
            | b'~'
            | b'!'
            | b'*'
            | b'\''
            | b'('
            | b')'
            | b';'
            | b':'
            | b'@'
            | b'&'
            | b'='
            | b'+'
            | b'$'
            | b','
            | b'/'
            | b'?'
            | b'#'
            | b'['
            | b']' => out.push(b as char),
            _ => out.push_str(&format!("%{:02X}", b)),
        }
    }
    out
}

#[tauri::command]
async fn pick_and_open_guide(app: tauri::AppHandle) -> Result<GuideViewerPayload, String> {
    ensure_directories_exist();
    let default_dir = app_root_dir().join("IaMLGuides");

    let (tx, rx) = std::sync::mpsc::channel::<Option<PathBuf>>();

    FileDialogBuilder::new()
        .add_filter("IaML Guide (*.guide)", &["guide"])
        .set_directory(&default_dir)
        .pick_file(move |picked| {
            let _ = tx.send(picked);
        });

    let chosen_path = tauri::async_runtime::spawn_blocking(move || rx.recv())
        .await
        .map_err(|e| format!("Task join error: {}", e))?
        .map_err(|_| "File dialog cancelled or closed unexpectedly.".to_string())?
        .ok_or_else(|| "No .guide file selected.".to_string())?;

    let ext_ok = chosen_path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.eq_ignore_ascii_case("guide"))
        .unwrap_or(false);
    if !ext_ok {
        return Err(format!(
            "Guide_ERR: Expected a *.guide file, got '{}'.",
            chosen_path.display()
        ));
    }

    let path_for_read = chosen_path.clone();
    let doc = tauri::async_runtime::spawn_blocking(move || {
        let content = fs::read_to_string(&path_for_read)
            .map_err(|e| format!("Guide_ERR reading '{}': {}", path_for_read.display(), e))?;
        let file_name = path_for_read
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("guide.guide")
            .to_string();
        Ok::<GuideDocument, String>(parse_iaml_guide_content(file_name, &content))
    })
    .await
    .map_err(|e| format!("Task join error: {}", e))??;

    let active_node = doc.root_node.clone();
    let payload = GuideViewerPayload {
        document: doc,
        active_node,
        history: Vec::new(),
    };

    if let Some(slot) = app.try_state::<std::sync::Mutex<Option<GuideViewerPayload>>>() {
        if let Ok(mut guard) = slot.lock() {
            *guard = Some(payload.clone());
        }
    }

    open_or_focus_guide_window(&app, &payload)?;
    Ok(payload)
}

#[tauri::command]
async fn save_guide_to_file(
    content: String,
    suggested_name: Option<String>,
    append: Option<bool>,
) -> Result<String, String> {
    ensure_directories_exist();
    let guides_dir = app_root_dir().join("IaMLGuides");

    let mut builder = FileDialogBuilder::new()
        .add_filter("IaML Guide (*.guide)", &["guide"])
        .set_directory(&guides_dir);

    if let Some(name) = suggested_name.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        let clean_name = if name.to_ascii_lowercase().ends_with(".guide") {
            name.to_string()
        } else {
            format!("{}.guide", name)
        };
        builder = builder.set_file_name(&clean_name);
    }

    let (tx, rx) = std::sync::mpsc::channel::<Option<PathBuf>>();
    builder.save_file(move |picked| {
        let _ = tx.send(picked);
    });

    let mut target_path = tauri::async_runtime::spawn_blocking(move || rx.recv())
        .await
        .map_err(|e| format!("Task join error: {}", e))?
        .map_err(|_| "Save dialog cancelled or closed unexpectedly.".to_string())?
        .ok_or_else(|| "Save cancelled.".to_string())?;

    if target_path.extension().is_none() {
        target_path.set_extension("guide");
    }

    let ext_ok = target_path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.eq_ignore_ascii_case("guide"))
        .unwrap_or(false);
    if !ext_ok {
        return Err(format!(
            "Guide_ERR: Target must be a *.guide file, got '{}'.",
            target_path.display()
        ));
    }

    let should_append = append.unwrap_or(false);
    tauri::async_runtime::spawn_blocking(move || {
        if let Some(parent) = target_path.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("Failed creating directory '{}': {}", parent.display(), e))?;
        }

        if should_append && target_path.exists() {
            let mut existing = fs::read_to_string(&target_path)
                .map_err(|e| format!("Failed reading '{}': {}", target_path.display(), e))?;
            if !existing.ends_with('\n') {
                existing.push('\n');
            }
            existing.push('\n');
            existing.push_str(content.trim_end());
            existing.push('\n');
            fs::write(&target_path, existing)
                .map_err(|e| format!("Failed appending to '{}': {}", target_path.display(), e))?;
        } else {
            let mut out = content.trim_end().to_string();
            out.push('\n');
            fs::write(&target_path, out)
                .map_err(|e| format!("Failed writing '{}': {}", target_path.display(), e))?;
        }

        Ok(format!("Saved {}", target_path.display()))
    })
    .await
    .map_err(|e| format!("Task join error: {}", e))?
}

#[tauri::command]
async fn list_iaml_guides() -> Result<Vec<String>, String> {
    tauri::async_runtime::spawn_blocking(|| {
        ensure_directories_exist();
        let root = app_root_dir();
        let mut files = Vec::new();
        for dir in [root.join("IaMLGuides"), root] {
            if let Ok(entries) = fs::read_dir(dir) {
                for entry in entries.flatten() {
                    let path = entry.path();
                    if path.is_file() {
                        if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
                            if ext.eq_ignore_ascii_case("guide") {
                                if let Some(name) = path.file_name().and_then(|s| s.to_str()) {
                                    files.push(name.to_string());
                                }
                            }
                        }
                    }
                }
            }
        }
        files.sort();
        files.dedup();
        Ok(files)
    })
    .await
    .map_err(|e| format!("Task join error: {}", e))?
}

#[tauri::command]
async fn open_iaml_guide(
    app: tauri::AppHandle,
    filename: Option<String>,
    start_node: Option<String>,
) -> Result<GuideViewerPayload, String> {
    let chosen = filename.unwrap_or_else(|| "IaML_QuickStart.guide".to_string());
    let path = resolve_guide_path(&chosen)?;

    let doc = tauri::async_runtime::spawn_blocking(move || {
        ensure_directories_exist();
        let content = fs::read_to_string(&path)
            .map_err(|e| format!("Guide_ERR reading '{}': {}", path.display(), e))?;
        let file_name = path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("guide.guide")
            .to_string();
        Ok::<GuideDocument, String>(parse_iaml_guide_content(file_name, &content))
    })
    .await
    .map_err(|e| format!("Task join error: {}", e))??;

    let active_node = match start_node {
        Some(n) if doc.nodes.contains_key(&n) => n,
        _ => doc.root_node.clone(),
    };

    let payload = GuideViewerPayload {
        document: doc,
        active_node,
        history: Vec::new(),
    };

    if let Some(slot) = app.try_state::<std::sync::Mutex<Option<GuideViewerPayload>>>() {
        if let Ok(mut guard) = slot.lock() {
            *guard = Some(payload.clone());
        }
    }

    open_or_focus_guide_window(&app, &payload)?;

    Ok(payload)
}

#[tauri::command]
fn get_iaml_guide_state(
    app: tauri::AppHandle,
) -> Result<Option<GuideViewerPayload>, String> {
    let slot = app
        .try_state::<std::sync::Mutex<Option<GuideViewerPayload>>>()
        .ok_or_else(|| "IaMLGuide state not initialized".to_string())?;
    let guard = slot
        .lock()
        .map_err(|_| "IaMLGuide state lock poisoned".to_string())?;
    Ok(guard.clone())
}

#[tauri::command]
async fn navigate_iaml_guide(
    app: tauri::AppHandle,
    target_node: String,
    target_guide: Option<String>,
) -> Result<GuideViewerPayload, String> {
    if let Some(guide_name) = target_guide {
        let next_payload = open_iaml_guide(app.clone(), Some(guide_name), Some(target_node)).await?;
        let slot = app
            .try_state::<std::sync::Mutex<Option<GuideViewerPayload>>>()
            .ok_or_else(|| "IaMLGuide state not initialized".to_string())?;
        let mut guard = slot
            .lock()
            .map_err(|_| "IaMLGuide state lock poisoned".to_string())?;
        *guard = Some(next_payload.clone());
        return Ok(next_payload);
    }

    let slot = app
        .try_state::<std::sync::Mutex<Option<GuideViewerPayload>>>()
        .ok_or_else(|| "IaMLGuide state not initialized".to_string())?;
    let mut guard = slot
        .lock()
        .map_err(|_| "IaMLGuide state lock poisoned".to_string())?;
    let current = guard
        .as_mut()
        .ok_or_else(|| "No active IaMLGuide loaded".to_string())?;

    if current.document.nodes.contains_key(&target_node) && target_node != current.active_node {
        current.history.push(current.active_node.clone());
        current.active_node = target_node;
    }

    Ok(current.clone())
}

#[tauri::command]
fn back_iaml_guide(app: tauri::AppHandle) -> Result<GuideViewerPayload, String> {
    let slot = app
        .try_state::<std::sync::Mutex<Option<GuideViewerPayload>>>()
        .ok_or_else(|| "IaMLGuide state not initialized".to_string())?;
    let mut guard = slot
        .lock()
        .map_err(|_| "IaMLGuide state lock poisoned".to_string())?;
    let current = guard
        .as_mut()
        .ok_or_else(|| "No active IaMLGuide loaded".to_string())?;

    if let Some(prev_id) = current.history.pop() {
        if current.document.nodes.contains_key(&prev_id) {
            current.active_node = prev_id;
        }
    }

    Ok(current.clone())
}

#[tauri::command]
fn return_to_workbench(app: tauri::AppHandle) -> Result<(), String> {
    if let Some(guide_win) = app.get_window("iaml-guide-window") {
        let _ = guide_win.minimize();
    }
    if let Some(main_win) = app.get_window("main") {
        let _ = main_win.unminimize();
        let _ = main_win.show();
        let _ = main_win.set_focus();
    }
    Ok(())
}

/// Segments raw user text via the zero-copy stateful ePar engine in iaml-core
#[tauri::command]
fn run_epar(raw_input: String, target_model: String) -> String {
    let date = current_iso_date();
    format_epar_document(&raw_input, &target_model, &date)
}

fn sanitize_mcfg_filename(filename: &str) -> Result<String, String> {
    let trimmed = filename.trim();
    if trimmed.is_empty() {
        return Err("MCFG filename cannot be empty.".to_string());
    }
    if trimmed.contains("..") || trimmed.contains('/') || trimmed.contains('\\') {
        return Err("Invalid MCFG filename: path traversal is not allowed.".to_string());
    }
    if !trimmed.ends_with(".mcfg") {
        return Err("Invalid MCFG filename: must end with '.mcfg'.".to_string());
    }
    Ok(trimmed.to_string())
}

fn resolve_mcfg_path(filename: &str) -> Result<PathBuf, String> {
    let safe_name = sanitize_mcfg_filename(filename)?;
    Ok(app_root_dir().join("menus").join(safe_name))
}

#[tauri::command]
async fn read_mcfg_raw(filename: String) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        ensure_directories_exist();
        let path = resolve_mcfg_path(&filename)?;
        if !path.exists() {
            return Err(format!("MCFG file not found: {}", path.display()));
        }
        fs::read_to_string(&path)
            .map_err(|e| format!("Failed to read MCFG '{}': {}", path.display(), e))
    })
    .await
    .map_err(|e| format!("Task join error in read_mcfg_raw: {}", e))?
}

#[tauri::command]
async fn save_mcfg_file(
    filename: String,
    content: String,
    create_if_missing: Option<bool>,
) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        ensure_directories_exist();
        let path = resolve_mcfg_path(&filename)?;
        let allow_create = create_if_missing.unwrap_or(false);

        if !path.exists() && !allow_create {
            return Err(format!(
                "MCFG file '{}' does not exist (set create_if_missing=true to create a new profile).",
                path.display()
            ));
        }

        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("Failed to create menus directory '{}': {}", parent.display(), e))?;
        }

        let trimmed = content.trim();
        if trimmed.is_empty() {
            return Err("Refusing to save empty MCFG content.".to_string());
        }

        let tmp_path = path.with_extension("mcfg.tmp");
        fs::write(&tmp_path, content.as_bytes())
            .map_err(|e| format!("Failed to write temporary MCFG '{}': {}", tmp_path.display(), e))?;

        if path.exists() {
            let _ = fs::remove_file(&path);
        }
        fs::rename(&tmp_path, &path)
            .map_err(|e| format!("Failed to finalize MCFG '{}': {}", path.display(), e))?;

        Ok(format!("Saved MCFG profile to {}", path.display()))
    })
    .await
    .map_err(|e| format!("Task join error in save_mcfg_file: {}", e))?
}

/// Scans app_root_dir()/menus for all .mcfg configuration profiles case-insensitively
#[tauri::command]
async fn list_mcfg_files() -> Result<Vec<String>, String> {
    tauri::async_runtime::spawn_blocking(|| {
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
    })
    .await
    .map_err(|e| format!("Task join error: {}", e))?
}

/// Parses a hot-swappable .mcfg profile using iaml_core::mcfg::McfgScanner
#[tauri::command]
async fn load_menu_config(filename: String) -> Result<Vec<MCFGMenu>, String> {
    if filename.contains("..") || filename.contains('/') || filename.contains('\\') {
        return Err("Dodo Guard: Invalid .mcfg filename.".to_string());
    }

    tauri::async_runtime::spawn_blocking(move || {
        ensure_directories_exist();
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
    })
    .await
    .map_err(|e| format!("Task join error: {}", e))?
}

fn collect_gguf_models_from_dir(dir: &Path, out: &mut Vec<String>) {
    if !dir.exists() {
        return;
    }
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                collect_gguf_models_from_dir(&path, out);
            } else if path.is_file() {
                if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
                    if ext.eq_ignore_ascii_case("gguf") {
                        if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
                            out.push(stem.to_string());
                        }
                    }
                }
            }
        }
    }
}

fn extra_openai_endpoints() -> Vec<String> {
    let mut urls = Vec::new();
    for env_key in ["IATP_MODEL_ENDPOINTS", "OPENAI_BASE_URLS", "IATP_CORP_ENDPOINTS"] {
        if let Ok(raw_val) = std::env::var(env_key) {
            for part in raw_val.split(&[',', ';', '\n'][..]) {
                let trimmed = part.trim().trim_end_matches('/');
                if trimmed.is_empty() {
                    continue;
                }
                let normalized = if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
                    trimmed.to_string()
                } else {
                    format!("http://{}", trimmed)
                };
                if normalized.ends_with("/v1") {
                    urls.push(format!("{}/models", normalized));
                } else if normalized.ends_with("/v1/models") {
                    urls.push(normalized);
                } else {
                    urls.push(format!("{}/v1/models", normalized));
                }
            }
        }
    }
    urls.sort();
    urls.dedup();
    urls
}

/// Scans mounted model sidecars, OLLAMA_HOST/api/tags, OLLAMA_MODELS, and optional /v1/models endpoints
#[tauri::command]
async fn scan_cargo() -> Result<Vec<String>, String> {
    let mut models = tauri::async_runtime::spawn_blocking(|| {
        ensure_directories_exist();
        let mut found = Vec::new();
        let target_dir = app_root_dir().join("models");

        if let Ok(entries) = fs::read_dir(&target_dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_file() {
                    if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
                        if ext.eq_ignore_ascii_case("iaml") {
                            if let Some(name) = path.file_stem().and_then(|s| s.to_str()) {
                                found.push(name.replace('-', ":"));
                            }
                        }
                    }
                }
            }
        }

        if let Ok(ollama_models_dir) = std::env::var("OLLAMA_MODELS") {
            let trimmed = ollama_models_dir.trim();
            if !trimmed.is_empty() {
                let models_root = PathBuf::from(trimmed);
                collect_gguf_models_from_dir(&models_root, &mut found);

                let manifests_root = models_root.join("manifests");
                if manifests_root.exists() {
                    let mut stack = vec![manifests_root];
                    while let Some(dir) = stack.pop() {
                        if let Ok(entries) = fs::read_dir(&dir) {
                            for entry in entries.flatten() {
                                let p = entry.path();
                                if p.is_dir() {
                                    stack.push(p);
                                } else if p.is_file() {
                                    if let Ok(rel) = p.strip_prefix(models_root.join("manifests")) {
                                        let parts: Vec<String> = rel
                                            .components()
                                            .map(|c| c.as_os_str().to_string_lossy().to_string())
                                            .collect();
                                        if parts.len() >= 3 {
                                            let host = &parts[0];
                                            let tag = parts.last().unwrap().as_str();
                                            let repo_segments = &parts[1..parts.len() - 1];
                                            let id = if host == "registry.ollama.ai"
                                                && repo_segments.first().map(|s| s.as_str()) == Some("library")
                                                && repo_segments.len() == 2
                                            {
                                                format!("{}:{}", repo_segments[1], tag)
                                            } else if host == "registry.ollama.ai" {
                                                format!("{}:{}", repo_segments.join("/"), tag)
                                            } else {
                                                format!("{}/{}:{}", host, repo_segments.join("/"), tag)
                                            };
                                            found.push(id);
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }

        found
    })
    .await
    .map_err(|e| format!("Task join error: {}", e))?;

    let client = reqwest::Client::builder()
        .timeout(Duration::from_millis(1500))
        .build();

    if let Ok(ref client) = client {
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

        for endpoint_url in extra_openai_endpoints() {
            if let Ok(response) = client.get(&endpoint_url).send().await {
                if let Ok(text) = response.text().await {
                    if let Ok(parsed_json) = serde_json::from_str::<serde_json::Value>(&text) {
                        if let Some(list) = parsed_json.get("data").and_then(|d| d.as_array()) {
                            for item in list {
                                if let Some(id) = item.get("id").and_then(|v| v.as_str()) {
                                    models.push(id.to_string());
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    models.sort();
    models.dedup();

    let models_to_write = models.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let target_dir = app_root_dir().join("models");
        let today = current_iso_date();
        for model in &models_to_write {
            let safe_name = model.replace('/', "-").replace('\\', "-").replace(':', "-");
            let file_path = target_dir.join(format!("{}.iaml", safe_name));
            if !file_path.exists() {
                let iaml_data = format!(
                    ":IaML.Model.Sidecar.\n  :Model.Identity. \"{}\"\n  :Date.Sensed. \"{}\"\n  :Status. \"MOUNTED\"\n  :Type. \"Sovereign Cognitive Weights\"\n:eIaML.Model.Sidecar.",
                    model, today
                );
                let _ = fs::write(&file_path, iaml_data);
            }
        }
    })
    .await
    .map_err(|e| format!("Task join error: {}", e))?;

    Ok(models)
}

#[tauri::command]
async fn scan_learning_files() -> Result<Vec<String>, String> {
    tauri::async_runtime::spawn_blocking(|| {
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
        Ok(files)
    })
    .await
    .map_err(|e| format!("Task join error: {}", e))?
}

#[tauri::command]
async fn load_archive_content(filename: String) -> Result<String, String> {
    let path = resolve_learning_path(&filename)?;
    tauri::async_runtime::spawn_blocking(move || {
        ensure_directories_exist();
        if !path.exists() {
            let default_content = "::System.LearningMatrix.\n  Recovered structural sequence node.\n:eSystem.LearningMatrix.";
            let _ = fs::write(&path, default_content);
        }
        fs::read_to_string(&path).map_err(|e| format!("IO_ERR: {} (Path: {})", e, path.display()))
    })
    .await
    .map_err(|e| format!("Task join error: {}", e))?
}

async fn poll_cancellable<F, T, E>(
    fut: F,
    flag: Arc<AtomicBool>,
    map_err: fn(E) -> String,
    killed_msg: &'static str,
) -> Result<T, String>
where
    F: std::future::Future<Output = Result<T, E>> + Send + 'static,
    T: Send + 'static,
    E: Send + 'static,
{
    let done = Arc::new(AtomicBool::new(false));
    let done_watcher = done.clone();
    let flag_watcher = flag.clone();
    let waker_slot: Arc<std::sync::Mutex<Option<std::task::Waker>>> =
        Arc::new(std::sync::Mutex::new(None));
    let waker_watcher = waker_slot.clone();

    let watcher = tauri::async_runtime::spawn_blocking(move || {
        while !done_watcher.load(Ordering::SeqCst) {
            if flag_watcher.load(Ordering::SeqCst) {
                if let Ok(guard) = waker_watcher.lock() {
                    if let Some(w) = guard.as_ref() {
                        w.wake_by_ref();
                    }
                }
                break;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    });

    let inner_done = done.clone();
    let inner_waker = waker_slot.clone();
    let inner_fut = async move {
        let out = fut.await;
        inner_done.store(true, Ordering::SeqCst);
        if let Ok(guard) = inner_waker.lock() {
            if let Some(w) = guard.as_ref() {
                w.wake_by_ref();
            }
        }
        out
    };
    let mut pinned = std::pin::pin!(inner_fut);

    let result = std::future::poll_fn(|cx| {
        if flag.load(Ordering::SeqCst) {
            return std::task::Poll::Ready(Err(killed_msg.to_string()));
        }
        if let Ok(mut guard) = waker_slot.lock() {
            *guard = Some(cx.waker().clone());
        }
        match pinned.as_mut().poll(cx) {
            std::task::Poll::Ready(res) => {
                done.store(true, Ordering::SeqCst);
                std::task::Poll::Ready(res.map_err(map_err))
            }
            std::task::Poll::Pending => std::task::Poll::Pending,
        }
    })
    .await;

    done.store(true, Ordering::SeqCst);
    let _ = watcher.await;
    result
}

#[tauri::command]
async fn pipe_stream(
    prompt: String,
    active_model: String,
    active_archive: String,
    cancel_state: tauri::State<'_, StreamCancelState>,
) -> Result<String, String> {
    let flag = cancel_state.0.clone();
    flag.store(false, Ordering::SeqCst);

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
    let send_fut = client.post(&generate_url).json(&payload).send();

    let res = poll_cancellable(
        send_fut,
        flag.clone(),
        |e| format!("Ollama Connection Failure: {}", e),
        "Model stream killed by operator (StreamCancelState).",
    )
    .await?;

    if flag.load(Ordering::SeqCst) {
        return Err("Model stream killed before response extraction.".to_string());
    }

    let json_fut = res.json::<serde_json::Value>();
    let res_json = poll_cancellable(
        json_fut,
        flag.clone(),
        |e| format!("JSON Matrix Extraction Failure: {}", e),
        "Model stream killed while reading response.",
    )
    .await?;

    if flag.load(Ordering::SeqCst) {
        return Err("Model stream killed before archiving output.".to_string());
    }

    if let Some(response_text) = res_json.get("response").and_then(|v| v.as_str()) {
        let resp_owned = response_text.to_string();
        if !active_archive.is_empty() {
            let archive_path = resolve_learning_path(&active_archive)?;
            let prompt_owned = prompt.clone();
            let resp_for_log = resp_owned.clone();
            let _ = tauri::async_runtime::spawn_blocking(move || {
                if archive_path.exists() {
                    if let Ok(mut current_log) = fs::read_to_string(&archive_path) {
                        current_log.push_str(&format!(
                            "\n\n::Interaction.\n  :Prompt.\n    {}\n  :ePrompt.\n  :Response.\n    {}\n  :eResponse.\n:eInteraction.",
                            prompt_owned, resp_for_log
                        ));
                        let _ = fs::write(&archive_path, current_log);
                    }
                }
            })
            .await;
        }
        Ok(resp_owned)
    } else {
        Err("Inference failure: Empty compute response payload received.".to_string())
    }
}

#[tauri::command]
async fn execute_system_shell(cmd_str: String) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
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
    })
    .await
    .map_err(|e| format!("Task join error: {}", e))?
}

#[tauri::command]
async fn execute_zorro_hotplug(target_path: String) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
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
    })
    .await
    .map_err(|e| format!("Task join error: {}", e))?
}

/// ZorroV-MCP Scale-to-Zero Expansion Runner
#[tauri::command]
async fn execute_zorrov_mcp(binary_path: String, json_rpc_line: String) -> Result<String, String> {
    if binary_path.contains("..") {
        return Err("Dodo Guard: Relative traversal tokens (..) blocked in MCP path.".to_string());
    }

    tauri::async_runtime::spawn_blocking(move || {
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
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::null())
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
    })
    .await
    .map_err(|e| format!("Task join error: {}", e))?
}

/// Creates a registry node entry under <sector>/<country>/<Node>.iaml with Status="Testing"
/// Enforces authorized TLDs (glam, gov, edu, org, hum, corp) and hum = human individuals only.
#[tauri::command]
async fn generate_registry_entry(
    sector: String,
    country: String,
    node_name: String,
    is_human_individual: bool,
    identity: String,
    public_key: String,
    algorithm: Option<String>,
    network_route: String,
    contact: String,
    locales: String,
) -> Result<String, String> {
    let sec = sector.trim().to_ascii_lowercase();
    let ctry = country.trim().to_ascii_lowercase();
    let node = node_name.trim().to_string();

    if node.is_empty() || node.contains('/') || node.contains('\\') || node.contains("..") {
        return Err("Dodo Guard: Invalid node name.".to_string());
    }
    if ctry.len() != 2 || !ctry.chars().all(|c| c.is_ascii_alphabetic()) {
        return Err("Dodo Guard: Country code must be a 2-letter ISO code (e.g., au, us, fr).".to_string());
    }

    let allowed_sectors = ["glam", "gov", "edu", "org", "hum", "corp"];
    if !allowed_sectors.contains(&sec.as_str()) {
        return Err(format!(
            "Dodo Guard: Unauthorized sector '{}'. Allowed TLDs: glam, gov, edu, org, hum, corp.",
            sec
        ));
    }
    if sec == "hum" && !is_human_individual {
        return Err("Dodo Guard: 'hum' is strictly for human individuals. Use 'org' or 'corp' for sovereign/autonomous agents.".to_string());
    }
    if sec != "hum" && is_human_individual {
        return Err("Dodo Guard: Human individuals must register under 'hum', not an organizational/corporate sector.".to_string());
    }

    let algo = algorithm
        .unwrap_or_else(|| "ED25519".to_string())
        .trim()
        .to_ascii_uppercase();
    if algo != "ED25519" && algo != "RSA_4096" {
        return Err("Dodo Guard: Algorithm must be ED25519 or RSA_4096.".to_string());
    }

    let ns_path = format!("iatp://{}.{}.{}", node, sec, ctry);
    let content = format!(
        ":Ia.Registry.Node. Namespace_Path=\"{}\" Status=\"Testing\"\n  :Ia.Identity. [{}]\n  :Ia.Public_Key. Algorithm=\"{}\" [{}]\n  :Ia.Network_Route. Transport_Type=\"IATP_Native\" [{}]\n  :Ia.Metadata.\n    :Meta.Country. [{}]\n    :Meta.Contact. [{}]\n    :Meta.Sector. [{}]\n    :Meta.Supported_Locales. [{}]\n  :eIa.Metadata.\n:eIa.Registry.Node.\n",
        ns_path,
        identity.trim(),
        algo,
        public_key.trim(),
        network_route.trim(),
        ctry,
        contact.trim(),
        sec,
        locales.trim()
    );

    tauri::async_runtime::spawn_blocking(move || {
        let rel_dir = PathBuf::from(&sec).join(&ctry);
        let out_dir = app_root_dir().join(&rel_dir);
        fs::create_dir_all(&out_dir)
            .map_err(|e| format!("Failed creating registry directory '{}': {}", out_dir.display(), e))?;

        let out_file = out_dir.join(format!("{}.iaml", &node));
        let _ = validate_registry_iaml(&content, Some(&out_file));
        fs::write(&out_file, &content)
            .map_err(|e| format!("Failed writing registry entry '{}': {}", out_file.display(), e))?;

        Ok(format!("Created {}", out_file.display()))
    })
    .await
    .map_err(|e| format!("Task join error: {}", e))?
}

/// Validates a .iaml node descriptor against IATP-CHARTER-001 and enforces pinned Ed25519 IATP-Verified signatures
#[tauri::command]
async fn verify_registry_node(file_path: String) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let path = Path::new(&file_path);
        let content = fs::read_to_string(path)
            .map_err(|e| format!("Failed to read descriptor '{}': {}", file_path, e))?;

        if path
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.eq_ignore_ascii_case("json"))
            .unwrap_or(false)
        {
            let report: iatp_audit::SignedConformanceReport = serde_json::from_str(&content)
                .map_err(|e| format!("[DODO SCANNER REJECTED] Malformed conformance report JSON: {}", e))?;

            let sig_ok =
                iatp_audit::verify_report_against_trusted_key(&report, iatp_audit::IATP_ROOT_PUBKEY_HEX)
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

        let record = validate_registry_iaml(&content, Some(path))
            .map_err(|e| format!("[DODO SCANNER REJECTED] {:?}", e))?;

        let companion_cert = path.with_extension("conformance.json");
        if companion_cert.exists() {
            let cert_raw = fs::read_to_string(&companion_cert)
                .map_err(|e| format!("Failed reading companion conformance cert: {}", e))?;
            let report: iatp_audit::SignedConformanceReport = serde_json::from_str(&cert_raw)
                .map_err(|e| format!("[DODO SCANNER REJECTED] Invalid companion cert JSON: {}", e))?;
            let sig_ok =
                iatp_audit::verify_report_against_trusted_key(&report, iatp_audit::IATP_ROOT_PUBKEY_HEX)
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
    })
    .await
    .map_err(|e| format!("Task join error: {}", e))?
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
fn get_viewer_icon() -> String {
    let icon_path = app_root_dir().join("icons").join("icon.ico");
    let bytes = fs::read(&icon_path).unwrap_or_else(|_| ICON_DEFAULT_BYTES.to_vec());
    format!("data:image/x-icon;base64,{}", to_base64(&bytes))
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

// SESSION LOGs - Added AB 1 XII 2026 to output full Session Logs on close - GII 1 XII 2026
#[tauri::command]
fn save_session_log(content: String, filename: Option<String>) -> Result<String, String> {
    let base_dir = std::env::current_dir()
        .map_err(|e| format!("cwd error: {e}"))?
        .join("Logs");
    std::fs::create_dir_all(&base_dir).map_err(|e| format!("mkdir error: {e}"))?;

    let target_name = filename.unwrap_or_else(|| "IaOS-WB_Session_Data.txt".to_string());
    let mut candidate = base_dir.join(&target_name);

    if candidate.exists() {
        let stem = target_name.strip_suffix(".txt").unwrap_or(&target_name);
        for idx in 2..=999 {
            let alt = base_dir.join(format!("{stem}_{idx}.txt"));
            if !alt.exists() {
                candidate = alt;
                break;
            }
        }
    }

    std::fs::write(&candidate, content).map_err(|e| format!("write error: {e}"))?;
    Ok(candidate.to_string_lossy().to_string())
}

fn main() {
    ensure_directories_exist();
    tauri::Builder::default()
        .manage(StreamCancelState::default())
        .manage(std::sync::Mutex::new(None::<GuideViewerPayload>))
        .invoke_handler(tauri::generate_handler![
            run_epar,
            list_mcfg_files,
            load_menu_config,
            execute_system_shell,
            execute_zorro_hotplug,
            execute_zorrov_mcp,
            generate_registry_entry,
            verify_registry_node,
            scan_cargo,
            scan_learning_files,
            load_archive_content,
            pipe_stream,
            stop_model_stream,
            get_system_icon,
            get_viewer_icon,
            list_iaml_guides,
            open_iaml_guide,
            get_iaml_guide_state,
            navigate_iaml_guide,
            back_iaml_guide,
            return_to_workbench,
            pick_and_open_guide,
            save_guide_to_file,
            read_mcfg_raw,
            save_mcfg_file,
            save_session_log,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}