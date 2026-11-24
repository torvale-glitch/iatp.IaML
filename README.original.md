\# `iatp://IaML` — Zero-Copy Transport \& Linear $O(n)$ Syntax for Autonomous AI Systems



\[!\[License: Apache-2.0](https://img.shields.io/badge/License-Apache--2.0-blue.svg)](LICENSE)

\[!\[Rust: 2021 Edition](https://img.shields.io/badge/Rust-2021\_Edition-orange.svg)](https://www.rust-lang.org/)

\[!\[IETF Drafts](https://img.shields.io/badge/IETF-draft--barker--iatp--transport%20%7C%20iaml--syntax-green.svg)](#ietf-specifications)



\*\*`iatp://IaML`\*\* is a clean-room Rust reference implementation of the \*\*Intelligent Architecture Transport Protocol (`IATP`)\*\* and \*\*Inference-aware Markup Language (`IaML`)\*\*. It provides a zero-allocation, single-pass $O(n)$ framing layer and deterministic loop-termination transport underneath modern agent protocols—including \*\*Model Context Protocol (`MCP 2026-07-28`)\*\* and \*\*Agent2Agent (`A2A v1.0.0`)\*\*.



\---



\## Why `iatp://IaML`?



Enterprise agent meshes rely heavily on verbose HTTP/1.1+JSON-RPC and HTML/DOM pipelines designed for human web browsers rather than high-frequency machine-to-machine inference:



1\. \*\*Host CPU \& Heap Allocation Overhead:\*\* Repeatedly parsing JSON/HTML envelopes on host CPUs wastes memory bandwidth and stalls accelerator pipelines. `IaML`'s Edge Parser (`ePar`) scans incoming socket buffers in a single linear $O(n)$ pass with \*\*zero heap allocations\*\*.

2\. \*\*Structural Prompt Quarantine:\*\* `IaML` partitions wire payloads into strict memory lanes (`:Ia.Identity.`, `:Ia.eCon.`, `:Ia.eHum.`, `:Ia.cop.`, `:Ia.auto.`), structurally isolating untrusted external tool/agent text (`:Ia.eHum.`) so it cannot be promoted into deterministic control directives (`:Ia.eCon.`).

3\. \*\*Unbounded Multi-Agent Loops:\*\* Recursive `Agent A -> Agent B -> Agent A` delegation loops burn compute and API quotas before application-layer timeouts fire. `IATP`'s \*\*Dodo Guard\*\* inspects 16-byte Burst Frame headers and `:Ia.auto.` route digests at the transport layer, severing runaway loops in microseconds.



\---



\## Release Benchmark Results (`HTTP/1.1 + JSON-RPC` vs. `iatp://IaML`)



Measured via `cargo run --release -p iatp-bench` across 10,000 stateless `MCP 2026-07-28` tool invocations on Windows loopback TCP:



| Metric | HTTP/1.1 + JSON-RPC | `iatp://IaML` (Burst Frame) | Delta / Improvement |

| :--- | :---: | :---: | :---: |

| \*\*Single Request Wire Size\*\* | 323 B | 157 B | \*\*-51.4% wire bytes\*\* |

| \*\*Heap Allocations / Parse\*\* | 18 allocs (2,628 B) | 0 allocs (0 B) | \*\*100% zero-alloc\*\* |

| \*\*10k Parse Time (CPU)\*\* | 9.54 ms | 0.22 ms | \*\*43.3x faster parse\*\* |

| \*\*10k E2E Socket Throughput\*\* | 32,851 ops/s (304.41 ms) | 33,522 ops/s (298.31 ms) | \*\*1.02x throughput\*\* |

| \*\*Total Wire Data (10k Calls)\*\* | 4.70 MiB | 2.84 MiB | \*\*-39.6% bandwidth\*\* |

| \*\*100-Hop Runaway Agent Loop\*\* | 100/100 executed (unbounded) | Killed at hop 4 in 132 µs | \*\*Deterministic cutoff\*\* |



> \*\*Reproduce locally:\*\*

> ```bash

> cargo run --release -p iatp-bench

> ```



\---



\## Architecture \& Strict Dependency Firewall



The workspace enforces a strict layered boundary: the core syntax parser (`iaml-core`) and wire transport (`iatp-transport`) have \*\*zero dependencies\*\* on JSON, HTTP, MCP, or A2A. Ecosystem protocols attach cleanly as thin translation adapters above the wire layer.



```text

&#x20; \[ adapter-mcp-2026 ]      \[ adapter-a2a-v1 ]      (Stateless MCP 2026-07-28 \& A2A v1.0.0)

&#x20;          \\                        /

&#x20;           v                      v

&#x20;       \[    iatp-transport    ]                    (Port 57027/7027, Burst Frames, Dodo Guard, cop)

&#x20;                      |

&#x20;                      v

&#x20;       \[      iaml-core       ]                    (#!\[no\_std], 0-alloc O(n) ePar scanner \& lanes)

```



\### Repository Structure



```text

iatp-iaml/

├── Cargo.toml                      # Workspace root

├── specs/                          # IETF Internet-Drafts \& binary wire layout

├── crates/

│   ├── iaml-core/                  # #!\[no\_std] zero-allocation O(n) Edge Parser \& lane quarantine

│   ├── iatp-transport/             # 16-byte Burst Frames, Dodo Guard, CopClock, AutoRouter

│   ├── adapter-mcp-2026/           # Stateless MCP 2026-07-28 binding (SEP-2243, SEP-2575, SEP-2322)

│   └── adapter-a2a-v1/             # A2A v1.0.0 binding (AgentCard, SendMessage, Task Artifacts)

└── bench/                          # Reproducible release benchmark suite (`iatp-bench`)

```



\---



\## Port Allocation (`57027` Dev / `7027` Target IANA)



\* \*\*Experimental / Development Default (`57027`):\*\* `iatp-transport` defaults to TCP port \*\*`57027`\*\* (in the IANA Dynamic/Private range `49152–65535`) with `SO\_REUSEADDR` enabled so local benchmarks and multi-agent tests run without colliding with registered system services.

\* \*\*Target Standard Port (`7027`):\*\* User Port \*\*`7027`\*\* is requested in `draft-barker-iatp-transport` (\*IANA Considerations\*).

\* \*\*Runtime Override:\*\* Set `IATP\_PORT` to bind a custom port:

&#x20; ```bash

&#x20; IATP\_PORT=7027 cargo test

&#x20; ```



\---



\## Protocol Bindings



\### 1. Stateless MCP (`2026-07-28`) — `crates/adapter-mcp-2026`

Maps the stateless \*\*MCP `2026-07-28`\*\* architecture directly onto `IaML` memory lanes without `initialize` handshakes or sticky session tables:

\* \*\*Zero-Body-Parse Routing (`SEP-2243`):\*\* Encodes `Mcp-Method` and `Mcp-Name` into `:Ia.auto.mcp.<method>\[.<name>]` so gateways route frames without parsing payloads.

\* \*\*Stateless `\_meta` \& Arguments (`SEP-2575`):\*\* Carries per-request `protocolVersion` and trace context in `:Ia.eCon.mcp.\_meta` and tool parameters in `:Ia.eCon.mcp.params`.

\* \*\*Multi Round-Trip Requests (`SEP-2322`):\*\* Supports `InputRequiredResult` with `sealedRequestState` handles over discrete Burst Frames without holding open SSE streams.

\* \*\*Quarantined Tool Outputs:\*\* Tool return values are isolated in `:Ia.eHum.mcp.result`, preventing prompt injection from reaching `:Ia.eCon.`.



\### 2. Agent2Agent (`A2A v1.0.0`) — `crates/adapter-a2a-v1`

Registers `IATP` (`protocolBinding: "IATP"`, `protocolVersion: "1.0"`) as a native transport binding for \*\*A2A `v1.0.0`\*\*:

\* \*\*AgentCard Identity (`:Ia.Identity.a2a.card`):\*\* Publishes `AgentCard` descriptors (`supportedInterfaces`, `capabilities`, `skills`, and JWS `signatures`) via `:Ia.auto.a2a.card`.

\* \*\*Multi-Tenant Delegation (`:Ia.eCon.a2a.ctx`):\*\* Tracks `tenantId`, `contextId`, and `delegationDepth` across multi-hop agent chains.

\* \*\*Quarantined Messages \& Artifacts:\*\* Remote agent `Message` parts and `Artifact` deliverables are isolated in `:Ia.eHum.a2a.message` and `:Ia.eHum.a2a.artifact`.



\---



\## Quickstart \& Testing



Run the full workspace unit and integration test suite across all four crates:



```bash

cargo test

```



Run the release-mode comparison benchmark suite:



```bash

cargo run --release -p iatp-bench

```



\---



\## IETF Specifications



\* \*\*`draft-barker-iatp-transport-00`\*\* — \*Intelligent Architecture Transport Protocol (IATP): Length-Prefixed Burst Framing and Deterministic Cycle Termination\*

\* \*\*`draft-barker-iaml-syntax-00`\*\* — \*Inference-aware Markup Language (IaML): Linear $O(n)$ Edge Parsing and Memory-Partitioned Lane Isolation\*



\---



\## License



Licensed under the \[Apache License, Version 2.0](LICENSE).

