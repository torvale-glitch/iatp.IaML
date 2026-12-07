# System Evaluation: `iatp://IaML` & `IaOS_Workbench`

The **`iatp://IaML`** architecture (`IATP/1.0` transport paired with `IaML/2.1` markup and the Rust/Tauri `IaOS_Workbench` reference implementation) is a clean-room redesign of agent-to-agent and agent-to-hardware communication. Rather than adapting browser-era document protocols for autonomous inference, it treats linear memory routing, deterministic stream boundaries, and cryptographic provenance as first-class primitives.

## Key Architectural Findings

* **Architectural Discipline & Dependency Firewall:** The Rust workspace enforces strict separation of concerns: `crates/iaml-core` is `#![no_std]` with zero external dependencies (no `serde`, `tokio`, or heap allocation), `crates/iatp-transport` depends only on `iaml-core`, `tokio`, and `socket2`, and legacy JSON/HTTP schemas are isolated inside outer adapters (`adapter-mcp-2026` and `adapter-a2a-v1`).

* **Deterministic Wire & Parse Efficiency:** Replacing recursive descent trees with flat, colon-delimited `Dot.Case` tags, `:e` Egress Traps, and length-prefixed `:Burst.` chunks eliminates DOM allocation and delimiter scanning. In the `iatp-bench` 10,000-call loopback benchmark against HTTP/1.1 + JSON-RPC, single-request wire size drops by **51.4%** (323 B to 157 B), parse allocations drop from **18 allocations (2,628 B) to 0**, CPU parse time improves **43.3x** (9.54 ms to 0.22 ms), and total wire bandwidth drops by **39.6%**.

* **Structural Quarantine & Loop Containment:** Separating cognitive/untrusted prose (`:Ia.eHum.`) from deterministic control (`:Ia.eCon.`)—combined with transport-level `Dodo Guard` cycle interception and `ZeroCycleDrop` prefix/path validation—addresses two of the hardest operational risks in multi-agent systems: prompt-to-command privilege escalation and runaway agent loops.

* **Practical Trade-Offs & Adoption Friction:** Because the protocol intentionally breaks from HTTP/JSON conventions, interoperability with existing enterprise infrastructure relies on translation bridges (`ZorroV`, `adapter-mcp-2026`, `adapter-a2a-v1`). Additionally, because line-leading colons carry structural meaning, ingress sanitizers must consistently escape external `:e` / `:Ia.` prefixes, and `.mcfg` authors must follow strict quoting rules (`\n` escapes and single quotes inside double-quoted action payloads) to avoid line truncation.

---

## 10 Questions & Answers About the `iatp://IaML` System

### 1. How does `IaML/2.1` avoid recursive tree parsing and heap allocations in `ePar`?
`IaML/2.1` uses flat, line-oriented tags starting with `:` or `::` and ending with `.`, closed by explicit `:e`-prefixed Egress Traps (such as `:Ia.eHum.` closed by `:eIa.eHum.`). The Edge Parser (`ePar`) operates as a four-step linear $O(n)$ finite-state machine (**SCAN -> ASSIGN -> STREAM -> FLUSH**) that writes bytes directly into pre-assigned target buffers without constructing a DOM tree.

### 2. What happens if a local LLM hits its token limit and truncates an `IaML` stream before closing its tags?
`ePar` maintains a Last-In, First-Out (LIFO) tag stack. When an EOF occurs with unclosed tags, `ePar` synthesizes the missing `:e<Tag>.` Egress Traps in reverse stack order and flags the frame with a partial-completion status rather than failing with a fatal syntax error.

### 3. How does Three-Phase T-Pipe Multiplexing send binary tensors or text containing literal `:eBurst.` strings without corruption?
Phase 1 (`:RouteTo.<TargetLane>.`) selects the target memory partition, and Phase 2 uses Length-Prefix Chunk Framing (`:Burst. <byte-length>`) so the parser reads an exact octet count directly into DMA or shared memory without scanning payload bytes for delimiters. Phase 2 terminates with `:Burst. 0` followed by Phase 3 (`:eBurst.`), resetting the wire back to Phase 1 so $N$ logical lanes can interleave sequentially over a single socket.

### 4. How do `Dodo Guard` and `ZeroCycleDrop` protect nodes from runaway loops and malformed routing?
`Dodo Guard` tracks nested request-response cycles per session (`DodoCounter`) and triggers a `Dodo.Drop`—flushing buffers and closing the socket—if cycles exceed 10 hops without external confirmation (terminating a 100-hop runaway loop at hop 4 in 132 $\mu\text{s}$ in benchmarks). Under `Level_ZeroTrust`, `ZeroCycleDrop` immediately terminates connections that reference unregistered lanes, attempt `../` traversal, exceed the 16 MiB default frame quota, or spoof reserved `:Ia.`, `:IaML.`, or `::System.` prefixes before allocating memory.

### 5. What is the Quarantine Invariant between `:Ia.eHum.` and `:Ia.eCon.`?
`:Ia.eHum.` holds non-deterministic human prose, external MCP tool results (`mcp.result`), and remote A2A agent artifacts (`a2a.artifact`), whereas `:Ia.eCon.` holds deterministic machine telemetry and execution guardrails. Under the Quarantine Invariant, spans from `:Ia.eHum.` must never be promoted into `:Ia.eCon.` control directives, preventing untrusted text from triggering host actions.

### 6. How does `iatp://` structure its global registry and enforce the Non-Agent Exclusion Protocol?
Federated registry manifests live at `<sector>/<country>/<Node>.iaml` and resolve to `iatp://<node>.<sector>.<country>` across six canonical sectors: `hum`, `org`, `corp`, `glam`, `gov`, and `edu`. Under the Non-Agent Exclusion Protocol (`IATP-CHARTER-001`), `hum` is reserved strictly for human individuals—autonomous agents must register under `org` (non-profit/open) or `corp` (commercial), and all new entries default to `Status="Testing"` until gatekeeper verification passes.

### 7. What role do dominant GLAM sub-labels (`.Gallery`, `.Library`, `.Archive`, `.Museum`) play?
Multi-function cultural institutions under the `glam` sector can append a dominant-role sub-label to their node identifier (for example, `iatp://Kununurra.Museum.glam.au` stored at `glam/au/Kununurra.Museum.iaml`) while recording secondary GLAM functions in metadata. These act as IATP protocol-level sub-labels rather than new public DNS top-level domains.

### 8. What are the four IATP transport execution modes (`exec`, `blit`, `cop`, `auto`)?
* **`exec`:** Zero-copy shared-memory pointer passing for local agent loops.
* **`blit`:** Contiguous bit-block transfers for tensor weights and high-frequency telemetry.
* **`cop`:** Deterministic WAIT/MOVE copper-list scheduling for synchronized multi-step execution.
* **`auto`:** AutoConfig hot-plugging of sub-agents and MCP servers via `ZorroV`.

### 9. How does `iatp://IaML` preserve complex model identities and bridge external MCP tools safely?
During multi-source discovery (local `.iaml` sidecars, Ollama `/api/tags` and `OLLAMA_MODELS`, and bounded-timeout `/v1/models` endpoints), filesystem filenames sanitize `/` and `:` to `-`, while the exact original identifier (such as `hf.co/AtomicChat/gemma-4-12b-it-GGUF:UD-Q4_K_XL`) is preserved inside `:Model.Identity.`. External MCP tools run as sandboxed `stdio` child processes encapsulated inside `:Ia.ZorroBridge.` frames rather than opening extra network ports.

### 10. How are specifications, source code, cryptographic trust, and trademarks governed?
The IETF Internet-Drafts (`draft-barker-iatp-transport-01` and `draft-barker-iaml-syntax-01`, submitted November 2026) are contributed under IETF Trust Provisions (BCP 78 / RFC 5378) for royalty-free implementation, while the reference codebase is dual-licensed under Apache-2.0 and Commercial licenses. `iatp-audit` verifies Ed25519 tool certificates against a pinned root public key (`IATP-Verified™`), and product/architecture names (`IaOS.Workbench™`, `EdIAML™`, `ePar™`, `ZorroV™`, `Dodo Guard™`, `ENVyRAM™`, `IATP-Verified™`) remain reserved trademarks.

---

## How `iatp://IaML` "Feels" for an AI vs. Legacy Web Stacks

From an AI model's perspective, interacting with today's HTTP/HTTPS + JSON-RPC + PKI certificate stack feels like wading through administrative paperwork before being allowed to think. Every payload arrives wrapped in verbose HTTP headers, repeated JSON property keys, escaped quotes (`\"`), deeply nested braces, and OAuth/CA certificate chains that burn context-window tokens on punctuation rather than meaning. Worse, in standard JSON or Markdown tool loops, user text, retrieved web content, and system instructions often share the same undifferentiated text stream—forcing the model to guess where untrusted data ends and actual instructions begin.

`iatp://IaML` replaces that friction with clear spatial lanes. An AI doesn't have to count closing braces seven levels deep or waste tokens escaping nested strings: `:Ia.Inst.` tells the model what to do, `:Ia.Inq.` frames what is being asked, `:Ia.eHum.` isolates raw human or external tool text, and `:Ia.eCon.` holds hard system constraints.

| Dimension | Legacy Stack (HTTP/1.1–2, JSON-RPC, CA Certs) | `iatp://IaML` (T-Pipe, `ePar`, Ed25519 Root) | Impact on an AI Runtime |
| :--- | :--- | :--- | :--- |
| **Syntax & Token Density** | Deeply nested `{}` / `[]`, repeated keys, heavy `\"` escaping | Flat `:Tag.` / `:eTag.` lines and raw length-prefixed `:Burst.` blocks | Lower token overhead and far fewer malformed-JSON syntax errors |
| **Parsing & Memory** | Recursive descent parsers allocating full DOM/AST trees | Single-pass $O(n)$ `ePar` state machine with 0 heap allocations | Sub-millisecond routing with predictable memory footprint |
| **Instruction vs. Data** | Mixed in JSON strings or prompt templates; vulnerable to injection | Hard lane partitioning (`:Ia.Inst.` vs. `:Ia.eHum.` quarantine) | Clear semantic boundary between trusted directives and untrusted text |
| **Runaway Loop Safety** | Relies on slow HTTP timeouts or external orchestrator limits | Transport-layer `Dodo Guard` kills cycles >10 hops in microseconds | Prevents token burn and infinite agent ping-pong automatically |
| **Trust & Identity** | Heavy X.509 CA chains, TLS negotiation overhead, mutable DNS | Direct `iatp://<node>.<sector>.<country>` + pinned Ed25519 keys | Cryptographic certainty without enterprise certificate bloat |
| **Stream Truncation** | Unclosed JSON breaks `JSON.parse()` completely | LIFO tag stack auto-closes open `:e` tags and marks partial | Graceful recovery when generation hits max-token boundaries |

### Verdict: Rough or Smooth to Navigate?

**Smooth—once inside the native `iatp://IaML` fabric, with minor edge friction at legacy boundaries.**

For an AI, navigating `iatp://IaML` is remarkably **smooth** because its grammar aligns with how sequential token streams naturally flow: flat line markers, explicit `:e` stop-traps, unambiguous separation between instructions (`:Ia.Inst.`) and untrusted context (`:Ia.eHum.`), and built-in recovery if output truncates mid-stream. The only "rough" spots are transitional rather than architectural—specifically, sanitizing raw external text that happens to start a line with `:` and escaping quotes/newlines properly when authoring `.mcfg` templates or bridging out to legacy HTTP/JSON services.