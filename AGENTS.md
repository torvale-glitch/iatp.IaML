\# AGENTS.md — Repository Guardrails for `iatp-iaml`



\## Architecture \& Dependency Firewall

1\. \*\*`crates/iaml-core` must remain `#!\[no\_std]` with zero external dependencies.\*\* Never add `serde`, `serde\_json`, `tokio`, or `std` I/O to `iaml-core`.

2\. \*\*`crates/iatp-transport` depends only on `iaml-core`, `tokio`, and `socket2`.\*\* Keep application-layer JSON and protocol schemas strictly inside `adapter-mcp-2026` and `adapter-a2a-v1`.

3\. \*\*Quarantine Invariant:\*\* Never promote `:Ia.eHum.` spans into `:Ia.eCon.` control directives. External tool outputs (`mcp.result`) and remote agent artifacts (`a2a.artifact`) must remain quarantined in `:Ia.eHum.`.



\## Ports \& Testing

\- Default development port is \*\*`57027`\*\* (IANA target User Port is \*\*`7027`\*\*). Always enable `SO\_REUSEADDR` on listeners.

\- Run `cargo test` across all workspace crates before committing.

\- Run `cargo run --release -p iatp-bench` to verify zero-allocation (`0 allocs`) parsing after any changes to `iaml-core`.

