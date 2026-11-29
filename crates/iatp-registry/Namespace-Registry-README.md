# Intelligent Architecture Transfer Protocol (IaTP) Namespace Registry

The global namespace registry ledger for `iatp://` nodes operating in the **Global Trusted Zone** under **IATP-CHARTER-001**.

> **Sovereign Air-Gapped Zone:** Local or air-gapped nodes (such as `iatp://internal-node/` or `iatp://dh0.archive/`) do not require global registry entries and operate independently on local or private networks.

## Authorized Global TLDs

Global registry entries use six authorized top-level domains (`glam`, `gov`, `edu`, `org`, `hum`, and `corp`) rather than legacy web TLDs such as `.com`:

- `glam` — Galleries, Libraries, Archives, and Museums
- `gov` — Verified sovereign, regional, and municipal state entities
- `edu` — Universities, scientific repositories, and research labs
- `org` — Certified open-source utilities and cross-border tech consortia
- `hum` — Individuals, citizens, and independent sovereign agents (canonicalized as `hum` rather than `ind` to avoid ambiguity with India)
- `corp` — Corporations under applicable corporate licensing

## Namespace & Repository Path Mapping

Entries live in the repository at:

```text
<sector>/<country>/<Node>.iaml

They map to iatp:// host addresses in the form:

iatp://<node>.<sector>.<country>

Examples:

*    glam/au/Kununurra-Museum.iaml -> iatp://kununurra-museum.glam.au

*    hum/au/Alex-Martin.iaml -> iatp://alex-martin.hum.au

*    corp/us/Google.iaml -> iatp://google.corp.us

## .iaml Node Structure & Supported Tag Formats

Each .iaml node file defines :Ia.Registry.Node. with required Namespace_Path and Status (Testing, Active, or Suspended, defaulting to Testing), along with:

*    :Ia.Identity. / :eIa.Identity.

*    :Ia.Public_Key. (with Algorithm, e.g., ED25519 or RSA_4096) / :eIa.Public_Key.

*    :Ia.Network_Route. (with Transport_Type, e.g., IATP_Native) / :eIa.Network_Route.

*    :Ia.Metadata. containing :Meta.Country., :Meta.Contact., :Meta.Sector., and :Meta.Supported_Locales. / :eIa.Metadata.

The iatp-registry parser supports three authoring styles for tags:

    Multi-line blocks:
    Plaintext

    :Ia.Identity.
      [Kununurra Museum — Kununurra Historical Society Inc.]
    :eIa.Identity.

    Inline pairs: :Ia.Identity. Alex Martin :eIa.Identity.

    Inline bracketed values: :Meta.Sector.[hum]

## Validation & Cryptographic Challenge Enforcement

Pull requests modifying .iaml files under the authorized TLD folders are validated by iatp-registry-check and the IATP Registry PR Gatekeeper workflow:

*    Path, TLD, & Metadata Consistency: Verifies the <sector>/<country>/<Node>.iaml path matches iatp://<node>.<sector>.<country>, uses an authorized TLD, and matches :Meta.Sector. and :Meta.Country..

*    Lifecycle Status Check: Prevents new/PR submissions from jumping straight to Status="Active" without review (Status="Testing" is expected during submission).

*    Mandatory Challenge Signature: Every changed .iaml file in a PR requires a companion <file>.sig file containing the hex-encoded Ed25519 signature over the PR challenge string iatp-pr:<PR_NUMBER>:<HEAD_SHA>:<file>, verified against :Ia.Public_Key..