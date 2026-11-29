###  `crates/iatp-registry/README.md`

```markdown
# `iatp-registry`

Rust crate providing namespace validation, Ed25519 challenge verification, and PR gatekeeper checks (`iatp-registry-check`) for `iatp://` registry nodes.

## Documentation

- **Namespace Registry Guide:** [Namespace Registry README](../../docs/Namespace-Registry-README.md) — authorized TLDs (`glam`, `gov`, `edu`, `org`, `hum`, `corp`), `iatp://` addressing, `.iaml` tag formats, and PR verification rules.
- **Contributor Workflow:** [Namespace Registry Contributing Guide](../../docs/Namespace-Registry-CONTRIBUTING.md) — creating `<sector>/<country>/<Node>.iaml` entries, generating `<file>.sig` challenge signatures, running local checks, and opening Pull Requests.

## Quick Local Commands

From the workspace root:

```bash
cargo test -p iatp-registry
cargo run -p iatp-registry --bin iatp-registry-check -- glam/au/Kununurra-Museum.iaml
