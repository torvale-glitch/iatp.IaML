# Understanding `iatp://` & `IaML` — A Clear Human Guide

> **Plain-English Companion to `draft-barker-iatp-transport-01` & `draft-barker-iaml-syntax-01`**
> *Maintained alongside `README.iaml` for humans, curators, engineers, and sovereign agent operators.*

---

## 1. The Big Picture: Why Do Both Exist?

Think of **`IaML`** and **`IATP`** like a **letter** and the **postal network** that delivers it:

* **`IaML` (Intelligent Agent Markup Language)** is the **structured language inside the envelope**. Instead of messy, deeply nested JSON or XML brackets that burn AI context tokens and require building big memory trees, `IaML` uses clean, flat, line-oriented tags like `:Ia.eHum.` and `:eIa.eHum.` so both humans and machines can read a stream in a single pass.
* **`IATP` (Intelligent Architecture Transfer Protocol)** is the **addressing system and high-speed transport wire (`iatp://`)**. It defines where nodes live (`hum`, `org`, `corp`, `glam`, `gov`, `edu`), how their identities are verified, how models and tools are discovered, and how data bursts move across local ports (`7027`) or encrypted federated links (`443`) without blocking.

---

## 2. How `IaML` Works (The Markup Language)

### A. Colon Tags and "e-Traps"
Every structural block in `IaML` starts with a colon (`:`) or double-colon (`::`) and ends with a dot (`.`). To close a block, you put a lowercase **`e`** right after the first colon (an **Egress Trap**):

```iaml
:IaML.Document.
  :Ia.eHum.
    Hello from Kununurra Museum. Please check this archive record.
  :eIa.eHum.
  :Ia.Inst.
    Verify sector metadata and return Status='Testing'.
  :eIa.Inst.
:eIaML.Document.
```

* **`:IaML.Document.` / `:eIaML.Document.`** — The outer envelope for a complete unit of work.
* **`:Ia.eHum.` / `:eIa.eHum.`** — The **Human / Cognitive channel**: natural language, notes, or highlighted editor text (`{{SELECTION}}`).
* **`:Ia.eCon.` / `:eIa.eCon.`** — The **Control / Deterministic channel**: machine telemetry, hardware states, and strict execution guardrails.
* **`:Ia.Inq.` & `:Ia.Inst.`** — Separate **inquiries/requests** (`:Ia.Inq.`) from **explicit instructions** (`:Ia.Inst.`) so an AI model never confuses raw user text with system commands.
* **`::System.*`** — Double-colon tags reserved for host/system runtime directives.

### B. Why `ePar` (The Edge Parser) Is Fast
Traditional JSON/XML parsers must read an entire nested tree into memory before acting on it ($O(n)$ memory trees, heavy quote-escaping). An **`ePar` Edge Parser** scans line by line in $O(n)$ linear time:
1. **SCAN** for a leading `:`
2. **ASSIGN** the matching memory buffer
3. **STREAM** bytes straight into that buffer without recursive parsing
4. **FLUSH** immediately when `:e<Tag>.` arrives

If an AI model gets cut off mid-sentence before closing its tags, `ePar` uses a **LIFO (Last-In, First-Out) recovery stack** to automatically synthesize the missing `:e...` closing tags and flag the frame as partial rather than crashing.

### C. Namespace Boundaries (Freedom + Safety)
* **Reserved System Prefixes (`:Ia.`, `:IaML.`, `::System.`):** Locked down for core protocol, security, and routing operations. Under `Level_ZeroTrust`, an unknown tag under a reserved prefix triggers an immediate **Zero-Cycle Drop**.
* **Unrestricted Domain Prefixes (`:KHS.`, `:Museum.`, `:Sensor.`, `:Plan.`, etc.):** Anyone can invent custom domain tags at runtime (such as `:KHS.Artifact.Provenance.`) without recompiling the parser—unknown domain blocks are safely buffered and flushed at `:e<Tag>.`.

### D. Model Sidecars & `.mcfg` Workbench Menus
* **Model Sidecars (`:IaML.Model.Sidecar.`):** When `IaOS Workbench` discovers a local GGUF or remote model, it records a sidecar manifest preserving the **exact original model ID** (`hf.co/AtomicChat/gemma-4-12b-it-GGUF:UD-Q4_K_XL`) inside `:Model.Identity.`, even if the filename replaces `/` and `:` with `-`.
* **Menu Profiles (`.mcfg`):** Define workbench menus (`:Menu.`, `:Item.`, `:Shortcut.`, `:Action. -> :RunPrompt.` / `:TextInsert.`).
  * **Rule of Thumb 1:** Wrap `{{SELECTION}}` inside `:Ia.eHum.` so highlighting text automatically feeds your prompt.
  * **Rule of Thumb 2:** Use `\n` for line breaks and single quotes (`Status='Testing'`) inside double-quoted action strings—avoid `\"` so parsers never truncate a line early.

---

## 3. How `iatp://` Works (Addressing, Sectors & Governance)

### A. The Six Canonical Registry Sectors
Every node in an IATP registry lives under `<sector>/<country>/<Node>.iaml` and is addressed as `iatp://<node>.<sector>.<country>`:

| Sector | Who / What Belongs Here | Example URI |
| :--- | :--- | :--- |
| **`hum`** | **Human individuals only** | `iatp://andrew.barker.hum.au` |
| **`org`** | Non-profit, community, or open sovereign agents | `iatp://khs.agent.org.au` |
| **`corp`** | Commercial or corporate sovereign agents | `iatp://inference.gateway.corp.au` |
| **`glam`** | Galleries, Libraries, Archives & Museums | `iatp://Kununurra.Museum.glam.au` |
| **`gov`** | Government and public-sector bodies | `iatp://heritage.wa.gov.au` |
| **`edu`** | Universities, schools & research institutes | `iatp://kimberley.lab.edu.au` |

### B. The Non-Agent Exclusion Protocol & `"Testing"` Gate
* **Humans stay human:** Under `IATP-CHARTER-001`, autonomous or sovereign AI agents **MUST NOT** be registered under `hum`. Agents belong in `org` or `corp`.
* **Safe onboarding (`Status="Testing"`):** Every newly minted registry entry starts in `Status="Testing"` until gatekeeper validation verifies its sector, URI structure, and keys (`ED25519` or `RSA_4096`).

### C. Dominant GLAM Sub-Labels (`.Gallery`, `.Library`, `.Archive`, `.Museum`)
Many regional cultural institutions wear multiple hats (a museum that also holds archives, a library, and gallery exhibitions). Within the `glam` sector, a node name can carry a dominant-role sub-label:
* `.Gallery`
* `.Library`
* `.Archive`
* `.Museum`

For example, **`iatp://Kununurra.Museum.glam.au`** signals immediately that `Museum` is the dominant role within the `glam` sector in `au`, while secondary GLAM roles (Archive, Library, Gallery) remain preserved in the `.iaml` metadata. These are **IATP protocol sub-labels**—they do not require creating new public DNS top-level domains.

---

## 4. How Data Moves on the Wire (T-Pipe Multiplexing)

### A. Ports & Modes
* **Local / Intranet:** Cleartext TCP **Port `7027`** for air-gapped or local LAN fabrics.
* **Federated / Internet:** Encrypted **TLS 1.3 on Port `443`** (or STARTTLS on `7027`).
* **Execution Modes (`/<mode>/`):**
  * `exec` — Zero-copy shared-memory pointer passing for local agent pipelines.
  * `blit` — Fast contiguous bit-block transfers for tensors and telemetry.
  * `cop` — Synchronized step-by-step hardware/agent scheduling.
  * `auto` — AutoConfig discovery for hot-plugging sub-agents and MCP tools via **ZorroV**.

### B. T-Pipe Framing: How $N$ Pipes Share One Wire
The **"T"** in **T-Pipe** represents a single transport trunk branching into **any number ($N$) of destination lanes**—not just two pipes. Every transfer follows three simple steps:

1. **Phase 1 — Address (`:RouteTo.<TargetLane>.`):** Names the destination lane (e.g., `eHum`, `eCon`, `zorro.mcp.fs`, `khs.Collection.Photos`).
2. **Phase 2 — Length-Prefix Bursts (`:Burst. <bytes>`):** Sends exact byte counts of raw data (`65536`, `1024`, etc.) so binary files or text containing `:eBurst.` never confuse the parser. Ends with `:Burst. 0`.
3. **Phase 3 — Closure (`:eBurst.`):** Flushes the target buffer and resets the wire back to Phase 1, ready to switch immediately to another lane (`Lane A` -> `:eBurst.` -> `Lane B` -> `:eBurst.` -> `Lane A`).

### C. Built-In Safety Watchdogs
* **Dodo Guard:** Counts nested peer-to-peer agent cycles (`DodoCounter`). If two agents get stuck in an infinite loop (> 10 cycles without operator/state confirmation), IATP triggers `Dodo.Drop` and closes the socket.
* **Zero-Cycle Drop:** Rejects unauthorized prefixes, path traversal (`../`), or oversized burst headers *before* allocating memory or waking an AI model.
* **ZorroV / MCP Isolation:** External MCP tools run as sandboxed `stdio` child processes inside `:Ia.ZorroBridge.` frames rather than opening extra network ports.

---

## 5. Multi-Source Discovery & Non-Blocking Workbenches
Modern IATP/IaML workbenches (`IaOS Workbench`) discover available models across:
1. Local `.iaml` sidecar files
2. Ollama (`<OLLAMA_HOST>/api/tags` and `OLLAMA_MODELS` directories/GGUFs)
3. Corporate or data-center OpenAI-compatible `/v1/models` endpoints (using short timeouts like `1500 ms` so unreachable servers never freeze the app)

All disk scans, shell commands, and MCP/transport calls run off the UI thread (`spawn_blocking`), keeping the human interface responsive at all times.

---

## 6. Further Reading
* **Repository Entry Point:** `README.iaml`
* **Wire & Registry Specification:** `draft-barker-iatp-transport-01.txt`
* **Syntax & Markup Specification:** `draft-barker-iaml-syntax-01.txt`