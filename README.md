# `iatp://IaML` & `IaOS_Workbench`

[![License: Apache-2.0 / Commercial](https://img.shields.io/badge/License-Apache--2.0%20%7C%20Commercial-blue.svg)](LICENSE)
[![Rust: 2021 Edition](https://img.shields.io/badge/Rust-2021_Edition-orange.svg)](https://www.rust-lang.org/)
[![IATP-Verified](https://img.shields.io/badge/IATP--Verified%E2%84%A2-Ed25519_Pinned_Root-brightgreen.svg)](#cryptographic-conformance-iatp-audit)
[![IETF Drafts](https://img.shields.io/badge/IETF-draft--barker--iatp--transport%20%7C%20iaml--syntax-green.svg)](#ietf-specifications)

**`iatp://IaML`** is a clean-room Rust reference implementation of the **Intelligent Architecture Transfer Protocol (`IATP/1.0`)** and **Intelligent Agent Markup Language (`IaML/2.1`)**—an inference-aware (aka "Inference-Aware Markup Language" :-), linear $O(n) serialization syntax paired with **`IaOS_Workbench`**, a self-contained, zero-dependency Tauri desktop terminal for deterministic cognitive routing and local LLM orchestration.

It separates non-deterministic human and LLM prose (`:Ia.eHum.`) from deterministic machine control (`:Ia.eCon.`) using a zero-allocation, single-pass $O(n) `#![no_std]` Edge Parser (`ePar`), explicit `:e` Egress Traps, transport-level cycle termination (**Dodo Guard**), and pinned Ed25519 cryptographic tool verification (**`IATP-Verified™`**).

---

## Why `iatp://IaML`?

Enterprise agent meshes rely heavily on verbose HTTP/1.1+JSON-RPC and HTML/DOM pipelines designed for human web browsers rather than high-frequency machine-to-machine inference:

1. **Zero Heap Allocations & $O(n) Edge Parsing:** `IaML/2.1` replaces nested recursive trees (JSON/XML) with flat, colon-delimited `Dot.Case` tags and explicit `:e` Egress Traps. Its Edge Parser (`ePar`) slices inbound octet streams directly into isolated memory partitions in a single linear $O(n) pass with **zero heap allocations**.

2. **Structural Prompt Quarantine & Bounded Extensibility:** `IaML` partitions wire payloads into strict memory lanes (`:Ia.Identity.`, `:Ia.eCon.`, `:Ia.eHum.`, `:Ia.Traffic.Flow.`), structurally isolating untrusted external tool and agent text (`:Ia.eHum.`) so it cannot spoof reserved system directives (`:Ia.`, `:IaML.`, `::System.`), while allowing unrestricted custom domain prefixes (such as `:KHS.`, `:Sensor.`, or `:Plan.`).

3. **Deterministic Loop Cutoff (Dodo Guard):** Recursive `Agent A -> Agent B -> Agent A` delegation loops burn compute before application-layer timeouts fire. `IATP`'s **Dodo Guard** inspects 16-byte Burst Frame headers and `:Ia.auto.` route digests at the transport layer, severing runaway loops in microseconds.

4. **Cryptographic Supply-Chain Verification (`IATP-Verified™`):** `iatp-audit` probes MCP/HTTP tools for compliance and signs conformance reports with Ed25519. Both the CLI auditor and `IaOS_Workbench` verify reports against a hardcoded root public key, rejecting forged or single-byte tampered certificates before execution.

---

## Release Benchmark Results (`HTTP/1.1 + JSON-RPC` vs. `iatp://IaML`)

Measured via `cargo run --release -p iatp-bench` across 10,000 stateless `MCP 2026-07-28` tool invocations on loopback TCP:

| Metric | HTTP/1.1 + JSON-RPC | `iatp://IaML` (Burst Frame) | Delta / Improvement |
| :--- | :---: | :---: | :---: |
| **Single Request Wire Size** | 323 B | 157 B | **-51.4% wire bytes** |
| **Heap Allocations / Parse** | 18 allocs (2,628 B) | 0 allocs (0 B) | **100% zero-alloc** |
| **10k Parse Time (CPU)** | 9.54 ms | 0.22 ms | **43.3x faster parse** |
| **10k E2E Socket Throughput** | 32,851 ops/s (304.41 ms) | 33,522 ops/s (298.31 ms) | **1.02x throughput** |
| **Total Wire Data (10k Calls)** | 4.70 MiB | 2.84 MiB | **-39.6% bandwidth** |
| **100-Hop Runaway Agent Loop** | 100/100 executed (unbounded) | Killed at hop 4 in 132 µs | **Deterministic cutoff** |

> **Reproduce locally:**
> ```bash
> cargo run --release -p iatp-bench
> ```

---

## Architecture & Workspace Layout

The workspace enforces a strict layered boundary: `iaml-core` and `iatp-transport` have **zero dependencies** on JSON, HTTP, MCP, or A2A. Ecosystem adapters, cryptographic auditors, and the Tauri desktop workbench sit cleanly above the wire layer.

```text
  [ IaOS_Workbench ]   [ iatp-audit ]   [ iatp-registry ]
           \                 |                 /
            v                v                v
  [ adapter-mcp-2026 ]      [ adapter-a2a-v1 ]      (Stateless MCP 2026-07-28 & A2A v1.0.0)
           \                        /
            v                      v
        [    iatp-transport    ]                    (Port 57027/7027, Burst Frames, Dodo Guard, cop)
                       |
                       v
        [      iaml-core       ]                    (#![no_std], 0-alloc O(n) ePar scanner & lanes)
```

| Path | Role |
| :--- | :--- |
| `crates/iaml-core` | `#![no_std]` zero-allocation $O(n) `ePar` state machine, `:e` Egress Trap closure, lane quarantine (`:Ia.eCon.` / `:Ia.eHum.`), Thought-Unit chunking, and `.mcfg` menu profile parser. |
| `crates/iatp-transport` | 16-byte Burst Frame codec, `Dodo Guard` cycle detector, `CopClock`, and `AutoRouter` (TCP port `57027` dev / `7027` target IANA). |
| `crates/iatp-audit` | Conformance probe runner, Ed25519 report signer, and pinned-root verifier (`IATP-Verified™`) for `stdio` MCP and HTTP endpoints. |
| `crates/iatp-registry` | Cryptographic node identity and manifest validation against `IATP-CHARTER-001`. |
| `crates/adapter-mcp-2026` | Stateless MCP `2026-07-28` bridge (`SEP-2243` zero-body routing, `SEP-2575` `_meta`, `SEP-2322` multi round-trip, quarantined `:Ia.eHum.mcp.result`). |
| `crates/adapter-a2a-v1` | Agent2Agent (`A2A v1.0.0`) binding (`AgentCard`, multi-tenant delegation context, quarantined `Message` and `Artifact` lanes). |
| `src-tauri/` | Console-free, multi-instance Tauri IPC backend with embedded asset auto-provisioning (`run_epar`, `load_menu_config`, `execute_zorrov_mcp`, `verify_registry_node`). |
| `src/` | Lightweight 4-Pane / Chat-Focus terminal UI (`EdIAML` Composer, `eHum` Stream, `Canvas Viewer`, `ZorroV` Diagnostics). |
| `menus/` | Hot-swappable Amiga `EdHT`-inspired `.mcfg` menu configuration profiles (`01`–`04`). |
| `models/` | Pre-seeded `.iaml` capability sidecars (`gemma4-12b.iaml`, `ministral-3-8b.iaml`, `qwen3-8b.iaml`). |
| `tools/` | Reference Scale-to-Zero `stdio` MCP echo server (`mcp_echo.rs`) and its signed `IATP-Verified™` certificate (`mcp_echo.conformance.json`). |
| `specs/` | Canonical IETF Internet-Drafts (`draft-barker-iaml-syntax-00.txt`, `draft-barker-iatp-transport-00.txt`). |
| `bench/` | Reproducible release benchmark suite (`iatp-bench`). |

---

## Portable Desktop Workbench (`IaOS_Workbench`)

`IaOS_Workbench.exe` is compiled as a **self-contained, console-free, multi-instance GUI binary** (`windows_subsystem = "windows"`). On first launch in any clean directory, it automatically unpacks its bundled assets without overwriting existing user edits:

```text
IaOS_Workbench.exe
├── icons/       # Companion UI icons (icon.ico, icon-long.ico)
├── menus/       # 4 default hot-swappable .mcfg profiles (01_IETF_Protocol_Audit through 04_MCP_A2A_Bridge)
├── models/      # Pre-seeded .iaml model sidecars + auto-discovered Ollama models
├── tools/       # Reference mcp_echo.rs source & signed mcp_echo.conformance.json certificate
├── learning/    # Persistent .iaml session logs (auto-created)
└── docs/        # Local reference documents (auto-created)
```
[Ia.AutoScan >>>>>>>>>>>>>>>>>>>>>>>>> *G2 Note > UPDATE with new main.rs implementation to scan for Several types eg data centres,V1 others? ADD in HERE - AB 26 XI 2026 GuruII]

[ePar Description > Output from a local LLM via a MenuConfig (user configurable) command running in the IaOS.Workbech.exe Model Gemma4:12b supplied in this bundle - Asking it to describe iatp://IaML's ePar system.] 

[Sovereign Response Matrix] -> Output Sensed:
                    
<channel|>This document describes the "ePar Thought-Unit stream," a structured framework for organizing and processing information within a specific AI operating environment. It outlines the technical protocols, metadata, and structural constraints required to manage these data units effectively.

### Under the Hood Breakdown

*   **Data Architecture (IaML/eIaML):** The system uses a nested, hierarchical notation (IaML) to define the structure of the "Thought-Unit." This ensures that every piece of data has a specific location, type, and relationship to other components.

*   **Contextual Routing (System.Context):** By defining the `System.Context` and `TargetModel`, the stream ensures that the processing logic is optimized for the specific hardware and model architecture (in this case, a GGUF quantized model).

*   **Task Sequencing (Ia.Inst / Ia.Cont):** The document uses a modular command structure. It separates the **Task** (what to do, e.g., "Explain" or "Summarize") from the **Clause** (how to do it, e.g., "Give a 2-sentence explanation" or "into 5 crisp bullet points").

*   **Constraint Enforcement (eCon):** The `eCon` field acts as a logical guardrail, explicitly forbidding certain actions (like external tool execution) to maintain the integrity of the "eHum" (human-aligned/human-centric) data environment.

*   **Protocol Standardization:** By referencing `IATP/1.0` and `IATP-CHARTER-001`, the system ensures that these data streams are interoperable and compliant with a predefined set of communication standards.

### Local LLM Discovery (Ollama)
`IaOS_Workbench` queries `http://localhost:11434/api/tags` on startup (or reads `OLLAMA_HOST` if configured for a custom port or LAN host) and generates `.iaml` capability sidecars inside `./models/`.

### Hot-Swappable `.mcfg` Menu Profiles
Drop any `.mcfg` file into `menus/` and switch profiles live from the `MenuSelect` dropdown in the top bar:

```plaintext
:IaML.MenuConfig.Profile.
:Profile.Identity. "Custom_Tools"
:Menu. "Actions"
:Item. "Insert Header"
:Shortcut. "Ctrl+H"
:Action. -> :TextInsert. "::System.Context.\n:eSystem.Context."
:Item. "Inspect Docs Folder"
:Action. -> :ZorroV.Hotplug. "docs"
:Item. "Run MCP Tool"
:Action. -> :ZorroV.MCP. "./tools/mcp_echo.exe|{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"tools/list\",\"params\":{}}"
```

---

## Cryptographic Conformance (`iatp-audit`)

`iatp-audit` validates tool binaries and endpoints against the IATP conformance suite and verifies Ed25519 signatures against the pinned root public key (`e3810fa052a297856b84eeb8df1b858fe128853d4f29e68e986366c4f950f15d`). Certificates signed by untrusted keys fail with `UNTRUSTED_SIGNER`, and single-byte payload edits fail signature verification.

```powershell
# Verify the bundled reference MCP conformance certificate
cargo run --release -p iatp-audit -- verify --report tools/mcp_echo.conformance.json

# Audit a Scale-to-Zero stdio MCP binary and issue a signed report
cargo run --release -p iatp-audit -- audit-mcp `
  --binary ./tools/mcp_echo.exe `
  --key iatp_auditor.key `
  --out ./tools/mcp_echo.conformance.json
```

---

## Building from Source & Testing

### Prerequisites
* **Rust toolchain (1.75+):** <https://rustup.rs>
* **Tauri CLI v1** (for desktop Workbench builds): `cargo install tauri-cli --version "^1.5"`
* **Windows:** Microsoft Edge WebView2 Runtime (pre-installed on Windows 10/11)
* **Linux (Debian/Ubuntu):** `sudo apt install -y libwebkit2gtk-4.0-dev build-essential curl wget file libssl-dev libgtk-3-dev libayatana-appindicator3-dev librsvg2-dev`
* **macOS:** `xcode-select --install`

### Run Workspace Tests & Benchmarks
```bash
# Run unit and integration tests across all crates
cargo test --workspace

# Run the release loopback TCP benchmark (HTTP/1.1+JSON-RPC vs iatp://IaML)
cargo run --release -p iatp-bench
```

### Build `IaOS_Workbench`
```bash
cd src-tauri
cargo build --release
# Windows output: ../target/release/IaOS_Workbench.exe
```

---

## Port Allocation (`57027` Dev / `7027` Target IANA)

* **Experimental / Development Default (`57027`):** `iatp-transport` defaults to TCP port **`57027`** (IANA Dynamic/Private range `49152–65535`) with `SO_REUSEADDR` enabled so local benchmarks and multi-agent tests run without colliding with registered system services.
* **Target Standard Port (`7027`):** User Port **`7027`** is requested in `draft-barker-iatp-transport` (*IANA Considerations*).
* **Runtime Override:** Set `IATP_PORT=7027` to bind a custom port.

---

## IATP - iatp://*.* - IaTP Namespace Registry - Intelligent Architecture Transport Protocol

What it is: The iatp-registry crate and iatp-registry-check CLI enforce IATP-CHARTER-001 rules, <sector>/<country>/<Node>.iaml path and metadata consistency, Status="Testing" on PR submissions, and Ed25519 challenge signatures (<file>.sig).

Authorized TLDs: glam, gov, edu, org, hum, and corp.

Quick local commands: cargo test -p iatp-registry and cargo run -p iatp-registry --bin iatp-registry-check -- <path/to/node.iaml>.

Links to detailed docs: Point to crates/iatp-registry/README.md, docs/Namespace-Registry-README.md, and docs/Namespace-Registry-CONTRIBUTING.md.

## IaTP Namespace Registry (`iatp-registry`)

Validates `iatp://` namespace entries (`<sector>/<country>/<Node>.iaml` -> `iatp://<node>.<sector>.<country>`) across the six authorized TLDs (`glam`, `gov`, `edu`, `org`, `hum`, `corp`), enforces `Status="Testing"` on new PR submissions, and checks Ed25519 challenge signatures (`<file>.sig`) via `.github/workflows/iatp-registry-gatekeeper.yml`.

* `hum` is strictly for human individuals and citizens and their own IAs 
*  Sovereign or autonomous agents register as AI to become IA under `org/` (non-profit/open) or `corp/` (commercial/corporate) rather than `hum` or a separate `ai/` TLD. [These changes made AB 26 XI 2026]
* Never commit private keys or signing secrets to the repository.
* Agent and workspace guardrails live in [`AGENTS.iaml`](AGENTS.iaml) and [`AGENTS.md`](AGENTS.md).

## Installation

Building and Unpacking IaOS Workbench
Windows users can download IaOS.Workbench.exe from the GitHub Releases page, while Linux and macOS users can clone the repository and build from source using the Cargo workspace.   

1. Clone and Unpack the Repository
   Linux & macOS
   :Bash
      git clone https://github.com/torvale-glitch/iatp.IaML.git
      cd iatp.IaML

    Windows (PowerShell):
      PowerShell
       git clone https://github.com/torvale-glitch/iatp.IaML.git
       Set-Location .\iatp.IaML

2. Build From Source (Cargo Workspace)
     The root Cargo.toml defines a workspace (resolver = "2") containing src-tauri (IaOS.Workbench / IaOS_Workbench), bench, and the local protocol and adapter crates (iaml-core, iatp-audit, iatp-transport, iatp-registry, adapter-mcp-2026, adapter-a2a-v1).

     Build the iaos-workbench release binary on Linux or macOS:
      Bash
        cargo build --release -p iaos-workbench

     Or run/build src-tauri directly:
      Bash
        cd src-tauri
        cargo build --release

3. Platform Notes Before You Build
      Tauri v1 asset path (src-tauri/tauri.conf.json): distDir points to ../src with product
Name set to IaOS.Workbench, so keep the ../src directory intact when building src-tauri.   

      Linux & macOS system dependencies: Ensure a current Rust toolchain (cargo / rustc) and your platform's Tauri system dependencies (such as WebKitGTK / build tools on Linux, or Xcode Command Line Tools on macOS) are installed before compiling.

Interim testing port: Use TCP port 57027 for local/interim testing while port 7027 is tracked for IANA registration.

### Quick Commands

```bash
cargo test -p iatp-registry
cargo run -p iatp-registry --bin iatp-registry-check -- <sector>/<country>/<Node>.iaml

---

## IETF Specifications

* **`specs/draft-barker-iaml-syntax-00.txt`** — *Intelligent Agent Markup Language (IaML/2.1) Syntax* (`application/iaml`)
* **`specs/draft-barker-iatp-transport-00.txt`** — *Intelligent Architecture Transfer Protocol (IATP/1.0): Length-Prefixed Burst Framing and Deterministic Cycle Termination*

---

## License

Dual-licensed under the [Apache License, Version 2.0](LICENSE-APACHE-BSD.txt) and [Commercial License](LICENSE-COMMERCIAL.txt). See [LICENSE](LICENSE) and [NOTICE](NOTICE) for details.