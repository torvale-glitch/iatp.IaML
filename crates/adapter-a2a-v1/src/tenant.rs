use serde::{Deserialize, Serialize};

/// Multi-tenant & multi-hop delegation envelope for A2A v1.0.0 over IATP.
/// Mitigates multi-hop identity loss and cross-tenant context injection.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DelegationContext {
    pub tenant_id: String,
    pub context_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub task_id: Option<String>,
    #[serde(default)]
    pub delegation_depth: u8,
    #[serde(default = "default_max_depth")]
    pub max_delegation_depth: u8,
}

const fn default_max_depth() -> u8 {
    8
}

impl DelegationContext {
    pub fn validate(&self) -> Result<(), String> {
        if self.tenant_id.trim().is_empty() {
            return Err("Missing required tenant_id".to_string());
        }
        if self.delegation_depth > self.max_delegation_depth {
            return Err(format!(
                "Delegation depth {} exceeds limit {}",
                self.delegation_depth, self.max_delegation_depth
            ));
        }
        Ok(())
    }
}