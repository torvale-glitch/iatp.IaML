use crate::codec::append_segment;
use serde::{Deserialize, Serialize};

/// Stateless Multi Round-Trip Request (MRTR) outcome per MCP 2026-07-28 (SEP-2322)
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum Mcp2026Outcome {
    Complete {
        result: serde_json::Value,
        #[serde(rename = "ttlMs", skip_serializing_if = "Option::is_none")]
        ttl_ms: Option<u64>,
        #[serde(rename = "cachePrivate", default)]
        cache_private: bool,
    },
    InputRequired {
        #[serde(rename = "inputRequests")]
        input_requests: serde_json::Value,
        #[serde(rename = "sealedRequestState")]
        sealed_request_state: String,
    },
}

impl Mcp2026Outcome {
    /// Encodes the outcome into IaML wire segments.
    /// Tool results are placed in `:Ia.eHum.mcp.result` so external tool outputs
    /// remain quarantined from `:Ia.eCon.` execution directives.
    pub fn to_iaml_bytes(&self) -> Result<Vec<u8>, serde_json::Error> {
        let mut out = Vec::with_capacity(256);
        match self {
            Mcp2026Outcome::Complete {
                result,
                ttl_ms,
                cache_private,
            } => {
                let result_bytes = serde_json::to_vec(result)?;
                // Quarantined human/external data lane
                append_segment(&mut out, b":Ia.eHum.mcp.result", &result_bytes);

                let cache_meta = serde_json::json!({
                    "ttlMs": ttl_ms,
                    "cachePrivate": cache_private,
                });
                append_segment(
                    &mut out,
                    b":Ia.eCon.mcp.cache",
                    &serde_json::to_vec(&cache_meta)?,
                );
            }
            Mcp2026Outcome::InputRequired {
                input_requests,
                sealed_request_state,
            } => {
                let req_bytes = serde_json::to_vec(input_requests)?;
                append_segment(&mut out, b":Ia.eHum.mcp.input_required", &req_bytes);
                append_segment(
                    &mut out,
                    b":Ia.eCon.mcp.sealed_state",
                    sealed_request_state.as_bytes(),
                );
            }
        }
        Ok(out)
    }
}