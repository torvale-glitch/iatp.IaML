# iatp-iaml & IaOS.Workbench

**Sovereign, Zero-Dependency Protocol Stack & Portable Desktop Workbench for Deterministic Cognitive Routing**

`iatp-iaml` separates non-deterministic human/LLM prose (`:Ia.eHum.`) from deterministic machine control (`:Ia.eCon.`) using a zero-copy `#![no_std]` Rust core, cryptographic node validation (`IATP-CHARTER-001`), and a cross-platform Tauri desktop terminal (`IaOS.Workbench`).

---

## Architecture & Workspace Crates

| Path | Role |
| :--- | :--- |
| `crates/iaml-core` | `#![no_std]` zero-dependency parser for IaML binary frames, textual `:Tag.` ... `:eTag.` blocks, stateful `ePar` Thought-Unit chunking (`:Ia.Inst.`, `:Ia.Inq.`, `:Ia.Cont.`), and `.mcfg` menu profiles. |
| `crates/iatp-registry` | Cryptographic node identity and `Dodo Guard` path/manifest validation against `IATP-CHARTER-001`. |
| `crates/iatp-transport` | Quarantine-lane transport framing between cognitive and control buses. |
| `crates/adapter-mcp-2026` | Bridge adapter for Model Context Protocol (MCP) tool schemas and Scale-to-Zero `stdio` execution. |
| `crates/adapter-a2a-v1` | Bridge adapter for Agent-to-Agent (A2A) interoperability packets. |
| `src-tauri/` | Rust IPC backend (`run_epar`, `load_menu_config`, `scan_cargo`, `pipe_stream`, `execute_zorrov_mcp`, `verify_registry_node`). |
| `src/` | Lightweight HTML/JS/Tailwind 4-Pane / Chat-Focus terminal UI (`EdIAML` Composer, `eHum` Stream, `Canvas Viewer`, `ZorroV` Diagnostics). |
| `menus/` | Hot-swappable Amiga `EdHT`-inspired `.mcfg` menu configuration profiles. |

---

## Runtime Directory Layout

Place `IaOS.Workbench` alongside its portable data folders:

```text
IaOS.Workbench(.exe)
├── menus/       # Hot-swappable .mcfg menu profiles (auto-provisioned if missing)
├── icons/       # Companion UI icons (icon-Long.ico / icon.ico)
├── models/      # Auto-generated .iaml sidecars for detected Ollama models
├── learning/    # Persistent .iaml session logs
├── docs/        # Local reference documents
└── prompts/     # Reusable prompt templates

Local LLM Discovery (Ollama)

IaOS.Workbench automatically queries http://localhost:11434/api/tags on startup (or reads the OLLAMA_HOST environment variable if set to a custom port or LAN endpoint) and generates .iaml model sidecars inside ./models/.
Building from Source
Prerequisites

    Rust toolchain (1.75+): https://rustup.rs

    Tauri CLI v1:
    Bash

    cargo install tauri-cli --version "^1.5"

    Ollama (optional, for local LLM inference): https://ollama.com

1. Run Unit Tests (iaml-core & Workspace)
Bash

cargo test --workspace

2. Windows (x86_64)

    Ensure Microsoft Edge WebView2 Runtime is installed (pre-installed on Windows 10/11).

    Build the standalone executable:
    PowerShell

    cargo tauri build

    Output binary: target/release/IaOS.Workbench.exe

3. macOS (Apple Silicon & Intel)

    Install Xcode Command Line Tools:
    Bash

    xcode-select --install

    Build the .app bundle and .dmg installer:
    Bash

    cargo tauri build

    Output bundle: target/release/bundle/macos/IaOS.Workbench.app

4. Linux (Debian / Ubuntu / Arch / Fedora)

    Install system WebKitGTK & OpenSSL development headers (Debian/Ubuntu example):
    Bash

    sudo apt update
    sudo apt install -y libwebkit2gtk-4.0-dev build-essential curl wget file libssl-dev libgtk-3-dev libayatana-appindicator3-dev librsvg2-dev

    Build the .AppImage and .deb packages:
    Bash

    cargo tauri build

    Output binary: target/release/bundle/appimage/

Hot-Swappable .mcfg Menu Profiles

Add any .mcfg file to menus/ and select it from the MenuSelect dropdown in the top bar:
Plaintext

:IaML.MenuConfig.Profile.
:Profile.Identity. "Custom_Tools"
:Menu. "Actions"
:Item. "Insert Header"
:Shortcut. "Ctrl+H"
:Action. -> :TextInsert. "::System.Context.\n:eSystem.Context."
:Item. "Inspect Docs Folder"
:Action. -> :ZorroV.Hotplug. "docs"
:Item. "Run MCP Tool"
:Action. -> :ZorroV.MCP. "./tools/my_mcp_server|{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"tools/list\",\"params\":{}}"

License

Specify project license here (e.g., MIT / Apache-2.0).