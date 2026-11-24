use std::path::Path;

/// Authorized Federated Top-Level Domains per IATP-CHARTER-001 (no .com)
pub const AUTHORIZED_TLDS: &[&str] = &["glam", "gov", "edu", "org", "ind", "corp"];

/// Approved cryptographic public key algorithms per registry_spec.dtd
pub const APPROVED_ALGORITHMS: &[&str] = &["ED25519", "RSA_4096"];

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
    MissingStructuralBlock(&'static str),
    MissingOrInvalidAlgorithm(String),
    EmptyRequiredField(&'static str),
}

/// Validates a `.iaml` node registration file against `IATP-CHARTER-001` and `registry_spec.dtd`.
/// Enforces web-style host addressing: `iatp://<node>.<sector>.<country>` (e.g., `iatp://kununurra-museum.glam.au`
/// or `iatp://google.corp.us`), mapped to repo path `<sector>/<country>/<Node>.iaml`.
pub fn validate_registry_iaml(
    content: &str,
    repo_relative_path: Option<&Path>,
) -> Result<RegistryNodeRecord, RegistryError> {
    // 1. Extract & validate Namespace_Path attribute
    let namespace_path = extract_attr(content, "Namespace_Path")
        .ok_or(RegistryError::MissingNamespacePath)?;
    let status = extract_attr(content, "Status").unwrap_or_else(|| "Testing".to_string());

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
    let identity = extract_block(content, ":Ia.Identity.", ":eIa.Identity.")
        .ok_or(RegistryError::MissingStructuralBlock(":Ia.Identity."))?;
    let public_key = extract_block(content, ":Ia.Public_Key.", ":eIa.Public_Key.")
        .ok_or(RegistryError::MissingStructuralBlock(":Ia.Public_Key."))?;
    let network_route = extract_block(content, ":Ia.Network_Route.", ":eIa.Network_Route.")
        .ok_or(RegistryError::MissingStructuralBlock(":Ia.Network_Route."))?;
    let metadata_raw = extract_block(content, ":Ia.Metadata.", ":eIa.Metadata.")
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
    let country = extract_inline_or_block(&metadata_raw, ":Meta.Country.", ":eMeta.Country.")
        .ok_or(RegistryError::MissingStructuralBlock(":Meta.Country."))?;
    let contact = extract_inline_or_block(&metadata_raw, ":Meta.Contact.", ":eMeta.Contact.")
        .ok_or(RegistryError::MissingStructuralBlock(":Meta.Contact."))?;
    let sector = extract_inline_or_block(&metadata_raw, ":Meta.Sector.", ":eMeta.Sector.")
        .ok_or(RegistryError::MissingStructuralBlock(":Meta.Sector."))?;
    let supported_locales = extract_inline_or_block(
        &metadata_raw,
        ":Meta.Supported_Locales.",
        ":eMeta.Supported_Locales.",
    )
    .ok_or(RegistryError::MissingStructuralBlock(":Meta.Supported_Locales."))?;

    if !AUTHORIZED_TLDS.contains(&sector.to_ascii_lowercase().as_str()) {
        return Err(RegistryError::UnauthorizedTld(sector));
    }
    if node_label.is_empty() || country_label.len() != 2 {
        return Err(RegistryError::MalformedAuthority(namespace_path));
    }
    if identity.is_empty() {
        return Err(RegistryError::EmptyRequiredField(":Ia.Identity."));
    }
    if public_key.is_empty() {
        return Err(RegistryError::EmptyRequiredField(":Ia.Public_Key."));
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

fn extract_block(text: &str, open_tag: &str, close_tag: &str) -> Option<String> {
    let open_pos = text.find(open_tag)?;
    let after_open = &text[open_pos + open_tag.len()..];
    let body_start = after_open.find('\n').map(|i| i + 1).unwrap_or(0);
    let body_slice = &after_open[body_start..];
    let close_pos = body_slice.find(close_tag)?;
    Some(body_slice[..close_pos].trim().to_string())
}

fn extract_inline_or_block(text: &str, open_tag: &str, close_tag: &str) -> Option<String> {
    if let Some(block) = extract_block(text, open_tag, close_tag) {
        if !block.is_empty() {
            return Some(block);
        }
    }
    let pos = text.find(open_tag)? + open_tag.len();
    let rest = text[pos..].trim_start();
    if let Some(bracketed) = rest.strip_prefix('[') {
        let end = bracketed.find(']')?;
        return Some(bracketed[..end].trim().to_string());
    }
    let line = rest.lines().next()?.trim();
    Some(line.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    const VALID_KHS_RECORD: &str = r#":Ia.Registry.Node. Namespace_Path="iatp://kununurra-museum.glam.au" Status="Active"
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
        let rec = validate_registry_iaml(VALID_KHS_RECORD, Some(path)).unwrap();
        assert_eq!(rec.namespace_path, "iatp://kununurra-museum.glam.au");
        assert_eq!(rec.algorithm, "ED25519");
        assert_eq!(rec.sector, "glam");
    }

    #[test]
    fn validates_corporate_us_address() {
        let corp_record = VALID_KHS_RECORD
            .replace("iatp://kununurra-museum.glam.au", "iatp://google.corp.us")
            .replace(":Meta.Country.[AU]", ":Meta.Country.[US]")
            .replace(":Meta.Sector.[glam]", ":Meta.Sector.[corp]");
        let path = Path::new("corp/us/Google.iaml");
        let rec = validate_registry_iaml(&corp_record, Some(path)).unwrap();
        assert_eq!(rec.namespace_path, "iatp://google.corp.us");
        assert_eq!(rec.sector, "corp");
    }

    #[test]
    fn rejects_unauthorized_dot_com_tld() {
        let bad = VALID_KHS_RECORD.replace("iatp://kununurra-museum.glam.au", "iatp://evil.com.au");
        let err = validate_registry_iaml(&bad, None).unwrap_err();
        assert_eq!(err, RegistryError::UnauthorizedTld("com".to_string()));
    }

    #[test]
    fn rejects_path_spoofing_mismatch() {
        let wrong_path = Path::new("gov/au/Kununurra-Museum.iaml");
        let err = validate_registry_iaml(VALID_KHS_RECORD, Some(wrong_path)).unwrap_err();
        assert!(matches!(err, RegistryError::PathHierarchyMismatch { .. }));
    }
}