use std::path::Path;
use ed25519_dalek::{Signature, VerifyingKey};

/// Authorized Federated Top-Level Domains per IATP-CHARTER-001 (no .com)
pub const AUTHORIZED_TLDS: &[&str] = &["glam", "gov", "edu", "org", "hum", "corp"];

/// Approved cryptographic public key algorithms per registry_spec.dtd
pub const APPROVED_ALGORITHMS: &[&str] = &["ED25519", "RSA_4096"];

/// Allowed Status values per registry_spec.dtd
pub const ALLOWED_STATUSES: &[&str] = &["Active", "Suspended", "Testing"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegistryNodeRecord {
    pub namespace_path: String,
    pub status: String,
    pub identity: String,
    pub algorithm: String,
    pub public_key: String,
    pub network_route: String,
    pub country: String,
    pub contact: String,
    pub sector: String,
    pub supported_locales: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RegistryError {
    InvalidFileExtension,
    MissingNamespacePath,
    MalformedAuthority(String),
    PathHierarchyMismatch { expected: String, declared: String },
    UnauthorizedTld(String),
    InvalidStatus(String),
    PrematureActiveStatus(String),
    CountryMismatch { expected: String, declared: String },
    SectorMismatch { expected: String, declared: String },
    MissingStructuralBlock(&'static str),
    MissingOrInvalidAlgorithm(String),
    EmptyRequiredField(&'static str),
    UnsupportedChallengeAlgorithm(String),
    InvalidPublicKeyEncoding(String),
    InvalidSignatureEncoding(String),
    ChallengeSignatureInvalid,
}

/// Validates a `.iaml` node registration file against `IATP-CHARTER-001` and `registry_spec.dtd`.
/// Enforces host addressing: `iatp://<node>.<sector>.<country>` (e.g., `iatp://kununurra-museum.glam.au`
/// or `iatp://google.corp.us`), mapped to repo path `<sector>/<country>/<Node>.iaml`.
pub fn validate_registry_iaml(
    content: &str,
    repo_relative_path: Option<&Path>,
) -> Result<RegistryNodeRecord, RegistryError> {
    // 1. Extract & validate Namespace_Path and Status attributes
    let namespace_path = extract_attr(content, "Namespace_Path")
        .ok_or(RegistryError::MissingNamespacePath)?;
    let status = extract_attr(content, "Status").unwrap_or_else(|| "Testing".to_string());

    if !ALLOWED_STATUSES.contains(&status.as_str()) {
        return Err(RegistryError::InvalidStatus(status));
    }

    // In PR / file-path checks, new/unreviewed registrations should not jump straight to Active
    if repo_relative_path.is_some() && status == "Active" {
        return Err(RegistryError::PrematureActiveStatus(status));
    }

    let lower_uri = namespace_path.to_ascii_lowercase();
    let without_scheme = lower_uri
        .strip_prefix("iatp://")
        .ok_or_else(|| RegistryError::MalformedAuthority(namespace_path.clone()))?;

    // Authority is `<node>.<sector>.<country>` (strip optional `:port` or `/path`)
    let authority_with_port = without_scheme.split('/').next().unwrap_or("");
    let authority = authority_with_port.split(':').next().unwrap_or("");

    let labels: Vec<&str> = authority.split('.').collect();
    if labels.len() < 3 || labels.iter().any(|l| l.is_empty()) {
        return Err(RegistryError::MalformedAuthority(namespace_path));
    }

    let country_label = labels[labels.len() - 1];
    let sector_label = labels[labels.len() - 2];
    let node_label = labels[..labels.len() - 2].join(".");

    if node_label.is_empty() || country_label.len() != 2 {
        return Err(RegistryError::MalformedAuthority(namespace_path));
    }

    if !AUTHORIZED_TLDS.contains(&sector_label) {
        return Err(RegistryError::UnauthorizedTld(sector_label.to_string()));
    }

    // 2. Enforce GitHub repository folder hierarchy (<sector>/<country>/<Node>.iaml)
    if let Some(rel_path) = repo_relative_path {
        let ext_ok = rel_path
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.eq_ignore_ascii_case("iaml"))
            .unwrap_or(false);
        if !ext_ok {
            return Err(RegistryError::InvalidFileExtension);
        }

        let parts: Vec<&str> = rel_path.iter().filter_map(|os| os.to_str()).collect();
        if parts.len() >= 3 {
            let folder_sector = parts[parts.len() - 3].to_ascii_lowercase();
            let folder_country = parts[parts.len() - 2].to_ascii_lowercase();
            let stem = rel_path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();

            let expected_authority = format!("{}.{}.{}", stem, folder_sector, folder_country);
            if authority != expected_authority {
                return Err(RegistryError::PathHierarchyMismatch {
                    expected: format!("iatp://{}", expected_authority),
                    declared: format!("iatp://{}", authority),
                });
            }
        }
    }

    // 3. Enforce structural opening and closing :Tag. ... :eTag. boundaries
    // (supports multi-line blocks, inline `:Tag. value :eTag.`, and bracketed `:Tag.[value]`)
    let identity = extract_tag_value(content, ":Ia.Identity.", ":eIa.Identity.")
        .ok_or(RegistryError::MissingStructuralBlock(":Ia.Identity."))?;
    let public_key = extract_tag_value(content, ":Ia.Public_Key.", ":eIa.Public_Key.")
        .ok_or(RegistryError::MissingStructuralBlock(":Ia.Public_Key."))?;
    let network_route = extract_tag_value(content, ":Ia.Network_Route.", ":eIa.Network_Route.")
        .ok_or(RegistryError::MissingStructuralBlock(":Ia.Network_Route."))?;
    let metadata_raw = extract_tag_value(content, ":Ia.Metadata.", ":eIa.Metadata.")
        .ok_or(RegistryError::MissingStructuralBlock(":Ia.Metadata."))?;

    if !content.contains(":Ia.Registry.Node.") || !content.contains(":eIa.Registry.Node.") {
        return Err(RegistryError::MissingStructuralBlock(":Ia.Registry.Node."));
    }

    // 4. Validate cryptographic algorithm attribute on :Ia.Public_Key.
    let algorithm = extract_attr(content, "Algorithm")
        .ok_or_else(|| RegistryError::MissingOrInvalidAlgorithm("MISSING".to_string()))?;
    if !APPROVED_ALGORITHMS.contains(&algorithm.as_str()) {
        return Err(RegistryError::MissingOrInvalidAlgorithm(algorithm));
    }

    // 5. Extract inner :Meta.* fields and verify consistency with authority
    let country = extract_tag_value(&metadata_raw, ":Meta.Country.", ":eMeta.Country.")
        .ok_or(RegistryError::MissingStructuralBlock(":Meta.Country."))?;
    let contact = extract_tag_value(&metadata_raw, ":Meta.Contact.", ":eMeta.Contact.")
        .ok_or(RegistryError::MissingStructuralBlock(":Meta.Contact."))?;
    let sector = extract_tag_value(&metadata_raw, ":Meta.Sector.", ":eMeta.Sector.")
        .ok_or(RegistryError::MissingStructuralBlock(":Meta.Sector."))?;
    let supported_locales = extract_tag_value(
        &metadata_raw,
        ":Meta.Supported_Locales.",
        ":eMeta.Supported_Locales.",
    )
    .ok_or(RegistryError::MissingStructuralBlock(":Meta.Supported_Locales."))?;

    let sector_lower = sector.to_ascii_lowercase();
    if !AUTHORIZED_TLDS.contains(&sector_lower.as_str()) {
        return Err(RegistryError::UnauthorizedTld(sector));
    }
    if sector_lower != sector_label {
        return Err(RegistryError::SectorMismatch {
            expected: sector_label.to_string(),
            declared: sector,
        });
    }
    if !country.eq_ignore_ascii_case(country_label) {
        return Err(RegistryError::CountryMismatch {
            expected: country_label.to_ascii_uppercase(),
            declared: country,
        });
    }

    if identity.is_empty() {
        return Err(RegistryError::EmptyRequiredField(":Ia.Identity."));
    }
    if public_key.is_empty() {
        return Err(RegistryError::EmptyRequiredField(":Ia.Public_Key."));
    }
    if network_route.is_empty() {
        return Err(RegistryError::EmptyRequiredField(":Ia.Network_Route."));
    }
    if contact.is_empty() {
        return Err(RegistryError::EmptyRequiredField(":Meta.Contact."));
    }
    if supported_locales.is_empty() {
        return Err(RegistryError::EmptyRequiredField(":Meta.Supported_Locales."));
    }

    Ok(RegistryNodeRecord {
        namespace_path,
        status,
        identity,
        algorithm,
        public_key,
        network_route,
        country,
        contact,
        sector,
        supported_locales,
    })
}

fn extract_attr(text: &str, attr_name: &str) -> Option<String> {
    let needle = format!("{}=\"", attr_name);
    let start = text.find(&needle)? + needle.len();
    let end = text[start..].find('"')? + start;
    Some(text[start..end].trim().to_string())
}

/// Extracts tag values across three authoring styles:
/// 1. Multi-line block: `:Tag.\n  value\n:eTag.`
/// 2. Inline pair: `:Tag. value :eTag.`
/// 3. Inline bracketed: `:Tag.[value]` (with or without closing `:eTag.`)
fn extract_tag_value(text: &str, open_tag: &str, close_tag: &str) -> Option<String> {
    let open_pos = text.find(open_tag)?;
    let after_open = &text[open_pos + open_tag.len()..];

    // Check if there is a closing tag and whether content sits inline before a newline
    if let Some(close_pos) = after_open.find(close_tag) {
        let between = &after_open[..close_pos];
        if !between.contains('\n') {
            let trimmed = between.trim();
            if let Some(inner) = strip_optional_brackets(trimmed) {
                return Some(inner.to_string());
            }
            return Some(trimmed.to_string());
        }
        // Multi-line block: start after the first newline inside the block
        let body_start = between.find('\n').map(|i| i + 1).unwrap_or(0);
        let body = between[body_start..].trim();
        if let Some(inner) = strip_optional_brackets(body) {
            return Some(inner.to_string());
        }
        return Some(body.to_string());
    }

    // No explicit closing tag: support inline `:Tag.[value]` or single-line value
    let trimmed_start = after_open.trim_start();
    if let Some(inner) = strip_optional_brackets(trimmed_start) {
        return Some(inner.to_string());
    }

    let line = trimmed_start.lines().next()?.trim();
    if line.is_empty() {
        None
    } else {
        Some(line.to_string())
    }
}

/// [Added AB 26 XI 2026]
/// Verifies an Ed25519 challenge signature against the public key stored in a `RegistryNodeRecord`.
/// The `challenge` bytes should bind to the PR / nonce / commit and namespace path.
pub fn verify_ed25519_challenge(
    record: &RegistryNodeRecord,
    challenge: &[u8],
    signature_hex: &str,
) -> Result<(), RegistryError> {
    if !record.algorithm.eq_ignore_ascii_case("ED25519") {
        return Err(RegistryError::UnsupportedChallengeAlgorithm(
            record.algorithm.clone(),
        ));
    }

    let key_bytes = parse_ed25519_pubkey_bytes(&record.public_key)?;
    let verifying_key = VerifyingKey::from_bytes(&key_bytes)
        .map_err(|e| RegistryError::InvalidPublicKeyEncoding(e.to_string()))?;

    let sig_bytes = parse_ed25519_sig_bytes(signature_hex)?;
    let signature = Signature::from_bytes(&sig_bytes);

    verifying_key
        .verify_strict(challenge, &signature)
        .map_err(|_| RegistryError::ChallengeSignatureInvalid)
}

fn parse_ed25519_pubkey_bytes(raw: &str) -> Result<[u8; 32], RegistryError> {
    let trimmed = raw.trim();
    let payload = trimmed
        .strip_prefix("ed25519:")
        .or_else(|| trimmed.strip_prefix("ED25519:"))
        .unwrap_or(trimmed)
        .trim();

    let bytes = decode_hex_fixed::<32>(payload)
        .ok_or_else(|| RegistryError::InvalidPublicKeyEncoding(raw.to_string()))?;
    Ok(bytes)
}

fn parse_ed25519_sig_bytes(raw: &str) -> Result<[u8; 64], RegistryError> {
    let trimmed = raw.trim();
    let payload = trimmed
        .strip_prefix("sig:")
        .or_else(|| trimmed.strip_prefix("ed25519:"))
        .unwrap_or(trimmed)
        .trim();

    let bytes = decode_hex_fixed::<64>(payload)
        .ok_or_else(|| RegistryError::InvalidSignatureEncoding(raw.to_string()))?;
    Ok(bytes)
}

fn decode_hex_fixed<const N: usize>(hex_str: &str) -> Option<[u8; N]> {
    let clean = hex_str.trim();
    if clean.len() != N * 2 {
        return None;
    }
    let mut out = [0u8; N];
    let bytes = clean.as_bytes();
    for i in 0..N {
        let hi = hex_val(bytes[2 * i])?;
        let lo = hex_val(bytes[2 * i + 1])?;
        out[i] = (hi << 4) | lo;
    }
    Some(out)
}

fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

/// [Above added 26 XI 2026]

fn strip_optional_brackets(s: &str) -> Option<&str> {
    let s = s.trim();
    let rest = s.strip_prefix('[')?;
    let end = rest.find(']')?;
    Some(rest[..end].trim())
}

#[cfg(test)]
mod tests {
    use super::*;

    const TESTING_KHS_RECORD: &str = r#":Ia.Registry.Node. Namespace_Path="iatp://kununurra-museum.glam.au" Status="Testing"
  :Ia.Identity.
    [Kununurra Museum — Kununurra Historical Society Inc.]
  :eIa.Identity.
  :Ia.Public_Key. Algorithm="ED25519"
    ed25519:MCowBQYDK2VwAyEA7x9KununurraArchiveRootKey2026
  :eIa.Public_Key.
  :Ia.Network_Route. Transport_Type="IATP_Native"
    iatp://kununurra-museum.glam.au:7027
  :eIa.Network_Route.
  :Ia.Metadata.
    :Meta.Country.[AU]
    :Meta.Contact.[curator@kununurra.org.au]
    :Meta.Sector.[glam]
    :Meta.Supported_Locales.[en-AU]
  :eIa.Metadata.
:eIa.Registry.Node."#;

    #[test]
    fn validates_host_style_kununurra_museum_address() {
        let path = Path::new("glam/au/Kununurra-Museum.iaml");
        let rec = validate_registry_iaml(TESTING_KHS_RECORD, Some(path)).unwrap();
        assert_eq!(rec.namespace_path, "iatp://kununurra-museum.glam.au");
        assert_eq!(rec.algorithm, "ED25519");
        assert_eq!(rec.sector, "glam");
        assert_eq!(rec.country, "AU");
    }

/// [Below added AB 26 XI 2026]

#[test]
    fn verifies_real_ed25519_challenge_signature() {
        use ed25519_dalek::{Signer, SigningKey};

        let seed = [42u8; 32];
        let signing_key = SigningKey::from_bytes(&seed);
        let pub_hex: String = signing_key
            .verifying_key()
            .to_bytes()
            .iter()
            .map(|b| format!("{:02x}", b))
            .collect();

        let record_src = TESTING_KHS_RECORD.replace(
            "ed25519:MCowBQYDK2VwAyEA7x9KununurraArchiveRootKey2026",
            &format!("ed25519:{}", pub_hex),
        );
        let rec = validate_registry_iaml(&record_src, None).unwrap();

        let challenge = b"iatp-pr:12:abc123def456:iatp://kununurra-museum.glam.au";
        let sig = signing_key.sign(challenge);
        let sig_hex: String = sig.to_bytes().iter().map(|b| format!("{:02x}", b)).collect();

        assert!(verify_ed25519_challenge(&rec, challenge, &sig_hex).is_ok());

        let tampered_challenge = b"iatp-pr:12:TAMPERED:iatp://kununurra-museum.glam.au";
        assert_eq!(
            verify_ed25519_challenge(&rec, tampered_challenge, &sig_hex).unwrap_err(),
            RegistryError::ChallengeSignatureInvalid
        );
    }

/// [Above added AB 26 XI 2026]

    #[test]
    fn validates_inline_tags_and_hum_sector() {
        let inline_hum = r#":Ia.Registry.Node. Namespace_Path="iatp://alex-martin.hum.au" Status="Testing"
  :Ia.Identity. Alex Martin :eIa.Identity.
  :Ia.Public_Key. Algorithm="ED25519" ed25519:TestKey123456 :eIa.Public_Key.
  :Ia.Network_Route. Transport_Type="IATP_Native" iatp://alex-martin.hum.au:7027 :eIa.Network_Route.
  :Ia.Metadata.
    :Meta.Country.[AU]
    :Meta.Contact.[alex@example.org]
    :Meta.Sector.[hum]
    :Meta.Supported_Locales.[en-AU]
  :eIa.Metadata.
:eIa.Registry.Node."#;
        let path = Path::new("hum/au/Alex-Martin.iaml");
        let rec = validate_registry_iaml(inline_hum, Some(path)).unwrap();
        assert_eq!(rec.identity, "Alex Martin");
        assert_eq!(rec.sector, "hum");
    }

    #[test]
    fn rejects_premature_active_status_on_pr_check() {
        let active_record = TESTING_KHS_RECORD.replace("Status=\"Testing\"", "Status=\"Active\"");
        let path = Path::new("glam/au/Kununurra-Museum.iaml");
        let err = validate_registry_iaml(&active_record, Some(path)).unwrap_err();
        assert_eq!(
            err,
            RegistryError::PrematureActiveStatus("Active".to_string())
        );
    }

    #[test]
    fn rejects_country_mismatch() {
        let bad_country = TESTING_KHS_RECORD.replace(":Meta.Country.[AU]", ":Meta.Country.[NZ]");
        let err = validate_registry_iaml(&bad_country, None).unwrap_err();
        assert!(matches!(err, RegistryError::CountryMismatch { .. }));
    }

    #[test]
    fn rejects_unauthorized_dot_com_tld() {
        let bad = TESTING_KHS_RECORD.replace("iatp://kununurra-museum.glam.au", "iatp://evil.com.au");
        let err = validate_registry_iaml(&bad, None).unwrap_err();
        assert_eq!(err, RegistryError::UnauthorizedTld("com".to_string()));
    }

    #[test]
    fn rejects_path_spoofing_mismatch() {
        let wrong_path = Path::new("gov/au/Kununurra-Museum.iaml");
        let err = validate_registry_iaml(TESTING_KHS_RECORD, Some(wrong_path)).unwrap_err();
        assert!(matches!(err, RegistryError::PathHierarchyMismatch { .. }));
    }
}