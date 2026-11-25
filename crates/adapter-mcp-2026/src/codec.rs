use iaml_core::{EdgeParser, Lane};
use serde::{Deserialize, Serialize};

/// Stateless MCP 2026-07-28 request envelope (no session IDs, no initialize handshake)
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mcp2026Request<'a> {
    pub method: &'a str,          // e.g., "server/discover", "tools/call", "resources/read"
    pub name: Option<&'a str>,    // SEP-2243 target tool/resource name for zero-body-parse routing
    pub meta_json: &'a [u8],      // Per-request protocolVersion ("2026-07-28"), clientInfo, trace context
    pub params_json: &'a [u8],    // Raw JSON tool arguments or sealed MRTR continuation handle
}

/// Cacheable tool/capability metadata per MCP 2026-07-28 (SEP-2549)
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ServerCapabilities {
    #[serde(rename = "protocolVersion")]
    pub protocol_version: String,
    #[serde(rename = "serverInfo")]
    pub server_info: String,
    #[serde(rename = "ttlMs", skip_serializing_if = "Option::is_none")]
    pub ttl_ms: Option<u64>,
    #[serde(rename = "cacheScope", skip_serializing_if = "Option::is_none")]
    pub cache_scope: Option<String>,
    pub tools: Vec<String>,
}

/// Encodes a stateless MCP 2026-07-28 request into IaML wire segments:
/// 1. `:Ia.auto.mcp.<method>[.<name>]` -> empty routing header (zero-body-parse routing)
/// 2. `:Ia.eCon.mcp._meta`            -> per-request metadata JSON
/// 3. `:Ia.eCon.mcp.params`           -> raw JSON arguments
pub fn encode_mcp_request(req: &Mcp2026Request<'_>) -> Vec<u8> {
    let auto_tag = match req.name {
        Some(n) if !n.is_empty() => format!(":Ia.auto.mcp.{}.{}", req.method, n),
        _ => format!(":Ia.auto.mcp.{}", req.method),
    };

    let mut out = Vec::with_capacity(auto_tag.len() + req.meta_json.len() + req.params_json.len() + 64);
    append_segment(&mut out, auto_tag.as_bytes(), &[]);
    if !req.meta_json.is_empty() {
        append_segment(&mut out, b":Ia.eCon.mcp._meta", req.meta_json);
    }
    if !req.params_json.is_empty() {
        append_segment(&mut out, b":Ia.eCon.mcp.params", req.params_json);
    }
    out
}

/// Decodes incoming IaML `LaneSpan`s back into a zero-copy `Mcp2026Request`
pub fn decode_mcp_request(wire_bytes: &[u8]) -> Result<Mcp2026Request<'_>, String> {
    let parser = EdgeParser::new(true);
    let mut method_and_name: Option<&str> = None;
    let mut meta_json: &[u8] = b"{}";
    let mut params_json: &[u8] = b"{}";

    for item in parser.scan(wire_bytes) {
        let span = item.map_err(|e| format!("IaML scan error: {:?}", e))?;
        match span.lane {
            Lane::Auto => {
                let key_str = std::str::from_utf8(span.tag_key)
                    .map_err(|_| "Invalid UTF-8 in :Ia.auto. key".to_string())?;
                method_and_name = key_str.strip_prefix("mcp.");
            }
            Lane::Control => match span.tag_key {
                b"mcp._meta" => meta_json = span.payload,
                b"mcp.params" => params_json = span.payload,
                _ => {}
            },
            _ => {}
        }
    }

    let route = method_and_name.ok_or_else(|| "Missing :Ia.auto.mcp.<method> tag".to_string())?;
    let (method, name) = match route.split_once('.') {
        Some((m, n)) => (m, Some(n)),
        None => (route, None),
    };

    Ok(Mcp2026Request {
        method,
        name,
        meta_json,
        params_json,
    })
}

/// Normalizes single-quoted `.mcfg` JSON-RPC payloads into standard JSON
/// and ensures it is valid JSON before sending over `stdio`.
pub fn normalize_jsonrpc_payload(raw_payload: &str) -> Result<String, String> {
    let trimmed = raw_payload.trim();
    if trimmed.is_empty() {
        return Err("Empty JSON-RPC payload".to_string());
    }

    let candidate = if serde_json::from_str::<serde_json::Value>(trimmed).is_ok() {
        trimmed.to_string()
    } else {
        trimmed.replace('\'', "\"")
    };

    let parsed: serde_json::Value = serde_json::from_str(&candidate)
        .map_err(|e| format!("Invalid JSON-RPC payload after quote normalization: {}", e))?;

    serde_json::to_string(&parsed).map_err(|e| format!("Failed to serialize JSON-RPC payload: {}", e))
}

#[inline]
pub(crate) fn append_segment(buf: &mut Vec<u8>, tag: &[u8], payload: &[u8]) {
    buf.extend_from_slice(&(tag.len() as u16).to_be_bytes());
    buf.extend_from_slice(&(payload.len() as u32).to_be_bytes());
    buf.extend_from_slice(tag);
    buf.extend_from_slice(payload);
}