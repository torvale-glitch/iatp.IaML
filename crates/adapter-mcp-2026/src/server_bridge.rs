use crate::codec::{decode_mcp_request, Mcp2026Request, ServerCapabilities};
use crate::mrtr::Mcp2026Outcome;
use iaml_core::LaneSpan;
use iatp_transport::{AutoHandler, AutoRouter, BoxFuture};
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::Arc;

/// Executes a line-oriented JSON-RPC 2.0 `stdio` MCP binary (such as `mcp_echo.exe`)
/// with a `.mcfg` payload and returns the trimmed `stdout` response.
pub fn run_stdio_jsonrpc(executable: &Path, raw_payload: &str) -> Result<String, String> {
    let json_line = crate::codec::normalize_jsonrpc_payload(raw_payload)?;

    let mut child = Command::new(executable)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("Failed to spawn [{}]: {}", executable.display(), e))?;

    if let Some(mut stdin) = child.stdin.take() {
        writeln!(stdin, "{}", json_line)
            .map_err(|e| format!("Failed writing JSON-RPC line to stdin: {}", e))?;
    }

    let output = child
        .wait_with_output()
        .map_err(|e| format!("Failed waiting on [{}]: {}", executable.display(), e))?;

    let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();

    if !output.status.success() {
        return Err(format!(
            "[{}] exited with status {}. stderr: {}",
            executable.display(),
            output.status,
            stderr
        ));
    }

    if stderr.is_empty() {
        Ok(stdout)
    } else {
        Ok(format!("{}\n[STDERR]: {}", stdout, stderr))
    }
}

/// Trait implemented by any MCP 2026-07-28 tool/resource provider
pub trait Mcp2026Provider: Send + Sync + 'static {
    fn discover<'a>(&'a self) -> BoxFuture<'a, Result<ServerCapabilities, String>>;
    fn call_tool<'a>(&'a self, req: Mcp2026Request<'a>) -> BoxFuture<'a, Result<Mcp2026Outcome, String>>;
}

/// Bridges an `Mcp2026Provider` onto `iatp-transport`'s `AutoRouter`
pub struct Mcp2026RouterBridge<P: Mcp2026Provider> {
    provider: Arc<P>,
}

impl<P: Mcp2026Provider> Mcp2026RouterBridge<P> {
    pub fn new(provider: P) -> Self {
        Self {
            provider: Arc::new(provider),
        }
    }

    /// Registers `server/discover` and named `tools/call.<tool>` routes on an `AutoRouter`
    pub fn mount_onto(&self, router: &mut AutoRouter, tool_names: &[&str]) {
        router.register(
            b"mcp.server/discover",
            DiscoverRoute {
                provider: Arc::clone(&self.provider),
            },
        );

        for &tool in tool_names {
            let route_key = format!("mcp.tools/call.{}", tool);
            router.register(
                route_key.as_bytes(),
                ToolCallRoute {
                    provider: Arc::clone(&self.provider),
                },
            );
        }
    }
}

struct DiscoverRoute<P: Mcp2026Provider> {
    provider: Arc<P>,
}

impl<P: Mcp2026Provider> AutoHandler for DiscoverRoute<P> {
    fn handle<'a>(&'a self, _spans: &'a [LaneSpan<'a>]) -> BoxFuture<'a, Result<Vec<u8>, String>> {
        Box::pin(async move {
            let caps = self.provider.discover().await?;
            let json_bytes = serde_json::to_vec(&caps).map_err(|e| e.to_string())?;
            let mut out = Vec::with_capacity(json_bytes.len() + 32);
            crate::codec::append_segment(&mut out, b":Ia.eCon.mcp.capabilities", &json_bytes);
            Ok(out)
        })
    }
}

struct ToolCallRoute<P: Mcp2026Provider> {
    provider: Arc<P>,
}

impl<P: Mcp2026Provider> AutoHandler for ToolCallRoute<P> {
    fn handle<'a>(&'a self, spans: &'a [LaneSpan<'a>]) -> BoxFuture<'a, Result<Vec<u8>, String>> {
        Box::pin(async move {
            // Reconstruct zero-copy view from scanned spans
            let mut method_and_name = "";
            let mut meta_json: &[u8] = b"{}";
            let mut params_json: &[u8] = b"{}";

            for span in spans {
                match span.lane {
                    iaml_core::Lane::Auto => {
                        if let Ok(s) = std::str::from_utf8(span.tag_key) {
                            method_and_name = s.strip_prefix("mcp.").unwrap_or(s);
                        }
                    }
                    iaml_core::Lane::Control => match span.tag_key {
                        b"mcp._meta" => meta_json = span.payload,
                        b"mcp.params" => params_json = span.payload,
                        _ => {}
                    },
                    _ => {}
                }
            }

            let (method, name) = match method_and_name.split_once('.') {
                Some((m, n)) => (m, Some(n)),
                None => (method_and_name, None),
            };

            let req = Mcp2026Request {
                method,
                name,
                meta_json,
                params_json,
            };

            let outcome = self.provider.call_tool(req).await?;
            outcome.to_iaml_bytes().map_err(|e| e.to_string())
        })
    }
}

/// Helper to round-trip raw wire bytes in unit tests and proxies
pub fn inspect_raw_request(wire_bytes: &[u8]) -> Result<Mcp2026Request<'_>, String> {
    decode_mcp_request(wire_bytes)
}