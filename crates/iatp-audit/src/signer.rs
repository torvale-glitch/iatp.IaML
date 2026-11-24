use ed25519_dalek::{Signature, Signer, SigningKey, Verifier, VerifyingKey};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

pub const IATP_ROOT_PUBKEY_HEX: &str =
    "e3810fa052a297856b84eeb8df1b858fe128853d4f29e68e986366c4f950f15d";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProbeOutcome {
    pub probe_id: String,
    pub name: String,
    pub passed: bool,
    pub latency_ms: u128,
    pub evidence_sha256: String,
    pub notes: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuditPayload {
    pub standard: String,
    pub certification_mark: String,
    pub target_identifier: String,
    pub target_transport: String,
    pub audited_at_utc: String,
    pub overall_pass: bool,
    pub results: Vec<ProbeOutcome>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SignedConformanceReport {
    pub payload: AuditPayload,
    pub payload_sha256: String,
    pub issuer: String,
    pub public_key_hex: String,
    pub signature_hex: String,
}

pub fn sign_report(
    payload: AuditPayload,
    signing_key: &SigningKey,
    issuer: &str,
) -> Result<SignedConformanceReport, String> {
    let canonical = serde_json::to_string(&payload).map_err(|e| e.to_string())?;
    let hash_hex = hex::encode(Sha256::digest(canonical.as_bytes()));
    let sig: Signature = signing_key.sign(canonical.as_bytes());
    let vk: VerifyingKey = signing_key.verifying_key();

    Ok(SignedConformanceReport {
        payload,
        payload_sha256: hash_hex,
        issuer: issuer.to_string(),
        public_key_hex: hex::encode(vk.to_bytes()),
        signature_hex: hex::encode(sig.to_bytes()),
    })
}

pub fn verify_report_against_trusted_key(
    report: &SignedConformanceReport,
    trusted_pubkey_hex: &str,
) -> Result<bool, String> {
    let normalized_report_key = report.public_key_hex.trim().to_ascii_lowercase();
    let normalized_trusted_key = trusted_pubkey_hex.trim().to_ascii_lowercase();

    // Reject self-signed or untrusted third-party keys before checking signature math
    if normalized_report_key != normalized_trusted_key {
        return Err(format!(
            "UNTRUSTED_SIGNER: Report key '{}' does not match pinned IATP root key '{}'",
            normalized_report_key, normalized_trusted_key
        ));
    }

    let canonical = serde_json::to_string(&report.payload).map_err(|e| e.to_string())?;
    let expected_hash = hex::encode(Sha256::digest(canonical.as_bytes()));
    if expected_hash != report.payload_sha256 {
        return Ok(false);
    }

    let vk_bytes: [u8; 32] = hex::decode(&normalized_trusted_key)
        .map_err(|e| e.to_string())?
        .try_into()
        .map_err(|_| "Invalid 32-byte public key length".to_string())?;
    let vk = VerifyingKey::from_bytes(&vk_bytes).map_err(|e| e.to_string())?;

    let sig_bytes: [u8; 64] = hex::decode(report.signature_hex.trim())
        .map_err(|e| e.to_string())?
        .try_into()
        .map_err(|_| "Invalid 64-byte signature length".to_string())?;
    let sig = Signature::from_bytes(&sig_bytes);

    Ok(vk.verify(canonical.as_bytes(), &sig).is_ok())
}