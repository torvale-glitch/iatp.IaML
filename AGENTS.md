# AGENTS.md — Repository Guardrails for `iatp-iaml`

Scope: `iatp-iaml` | Version: `1.1` | Charter: `IATP-CHARTER-001`  
Canonical structured agent specification: `AGENTS.iaml`

## Architecture & Dependency Firewall

* **`crates/iaml-core` must remain `#![no_std]` with zero external dependencies:** Never add `serde`, `serde_json`, `tokio`, or `std` I/O to `iaml-core`.
* **`crates/iatp-transport` depends only on `iaml-core`, `tokio`, and `socket2`:** Keep application-layer JSON and protocol schemas strictly inside `adapter-mcp-2026` and `adapter-a2a-v1`.
* **Quarantine Invariant:** Never promote `:Ia.eHum.` spans into `:Ia.eCon.` control directives. Keep external tool outputs (`mcp.result`) and remote agent artifacts (`a2a.artifact`) quarantined in `:Ia.eHum.`.

## Namespace Registry Boundaries

* **Crate placement:** Keep `iatp-registry` and `iatp-registry-check` inside `crates/iatp-registry`; never create TLD folders inside `crates/iatp-registry/`.
* **Authorized TLDs:** Authorized top-level domains are `glam`, `gov`, `edu`, `org`, `hum`, and `corp` — do not add a separate `ai/` TLD.
* **`hum` human-only rule:** Keep `hum` strictly for human individuals and citizens rather than `ind`; route sovereign or autonomous agents to `org/` (for non-profit/open) or `corp/` (for commercial/corporate).
* **Node path & metadata mapping:** Store registry entries at `<sector>/<country>/<Node>.iaml` mapping to `iatp://<node>.<sector>.<country>` with matching metadata.
* **Pull Request lifecycle:** New PR registry submissions must use `Status="Testing"` rather than jumping directly to `Status="Active"`.
* **Cryptographic proof:** Never commit private keys or signing secrets; enforce Ed25519 challenge signatures via `<file>.sig` in CI[cite: 1, 2, 3, 5, 6].

## Ports, Verification & Gatekeeper

* **Network ports & sockets:** Default development port is **`57027`** (IANA target User Port is **`7027`**); always enable `SO_REUSEADDR` on listeners.
* **Workspace tests:** Run `cargo test` across workspace crates — including `cargo test -p iatp-registry` — before committing.
* **Zero-allocation benchmark:** Run `cargo run --release -p iatp-bench` to verify `0 allocs` parsing after changes to `iaml-core`.
* **Registry & CI checks:** Run `cargo run -p iatp-registry --bin iatp-registry-check -- <path/to/node.iaml>` and verify `.github/workflows/iatp-registry-gatekeeper.yml`[cite: 1, 6].verification (`<file>.sig`).