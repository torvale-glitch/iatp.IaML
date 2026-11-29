\# IATP Namespace Governance Charter (`IATP-CHARTER-001`)



\*\*Authority:\*\* The IATP-IaML.Case Architecture Group  

\*\*Status:\*\* Foundational Specification



\## Purpose \& Architectural Mandate

The Intelligent Architecture Transfer Protocol (`iatp://`, also referred to as the Intelligent Agents Transfer Protocol) provides a direct, structured transport and language layer for sovereign edge computing, autonomous/intelligent agents, and machine-to-machine workflows without the overhead and privacy trade-offs of legacy document-centric web payloads.



\## Operational Zones

The `iatp://` namespace is divided into two operational zones:



\- \*\*Sovereign Air-Gapped Zone:\*\* Local, private, or air-gapped nodes (such as `iatp://internal-node/` or `iatp://dh0.archive/`) run behind local hardware or private network loops without requiring global registry entries.

\- \*\*Global Trusted Zone:\*\* Public and federated nodes register under authorized top-level domains (TLDs) in the global registry:

&#x20; - `glam` — Galleries, Libraries, Archives, and Museums

&#x20; - `gov` — Verified sovereign, regional, and municipal state entities

&#x20; - `edu` — Universities, scientific repositories, and research labs

&#x20; - `org` — Certified open-source utilities and cross-border tech consortia

&#x20; - `hum` — Individuals, citizens, and independent sovereign agents (canonical TLD rather than `ind`)

&#x20; - `corp` — Corporations under applicable licensing terms



\## Registry Paths, `.iaml` Structure \& Identity Rules

\- \*\*Repository Path \& Address Mapping:\*\* Entries live at `<sector>/<country>/<Node>.iaml` and map to `iatp://<node>.<sector>.<country>`, with matching sector and country metadata.

\- \*\*Node Record Elements:\*\* Each `.iaml` entry defines `:Ia.Registry.Node.` (`Namespace\_Path` and `Status`, defaulting to `Testing`) containing `:Ia.Identity.`, `:Ia.Public\_Key.` (`ED25519` or `RSA\_4096`), `:Ia.Network\_Route.` (`IATP\_Native` or `Cleartext\_Fallback`), and `:Ia.Metadata.` (`:Meta.Country.`, `:Meta.Contact.`, `:Meta.Sector.`, and `:Meta.Supported\_Locales.`).

\- \*\*Sub-Agent \& Peer Transparency:\*\* Nodes operating in the global registry must expose clear model details for active sub-agents and map peer identities transparently to prevent spoofing.



\## Pull Request Verification \& Governance

\- \*\*Submission \& Lifecycle State:\*\* Namespace registrations and updates are submitted via Pull Request with `Status="Testing"` rather than jumping directly to `Status="Active"`.

\- \*\*Automated Gatekeeper \& Challenge Proof:\*\* Pull requests are checked by `iatp-registry-check` and the registry gatekeeper workflow for structural/path validity, lifecycle status rules, and Ed25519 challenge signatures (`<file>.sig`) proving control of the declared public key.

\- \*\*Review \& Licensing:\*\* Submissions undergo maintainer/peer review before promotion to active status. Open-source use applies to `hum`, `org`, and `glam`, while `corp` and `gov` follow separate licensing terms and efficiency/power-savings evaluations.

