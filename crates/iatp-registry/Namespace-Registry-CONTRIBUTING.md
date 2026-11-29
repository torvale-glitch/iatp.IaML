### 2. `docs/Namespace-Registry-CONTRIBUTING.md`

```markdown
# Contributing to the IaTP Namespace Registry

This guide explains how to add or update a `.iaml` namespace entry, sign the PR challenge, validate locally, and open a Pull Request.

## Prerequisites

- Rust toolchain (`cargo` and `rustc`) installed locally.
- Your namespace entry placed at `<sector>/<country>/<Node>.iaml` using one of the authorized TLDs (`glam`, `gov`, `edu`, `org`, `hum`, `corp`).
- An Ed25519 keypair (a test/development keypair works for initial `Status="Testing"` submissions).

## 1. Create Your `.iaml` Entry

Ensure your file path, `Namespace_Path`, `Status`, and `:Meta.*` fields agree:

- File path: `<sector>/<country>/<Node>.iaml`
- `Namespace_Path`: `iatp://<node>.<sector>.<country>`
- `Status`: `"Testing"` for new PR submissions
- `:Meta.Sector.` and `:Meta.Country.`: Match the `<sector>` and two-letter `<country>` code in your path and namespace

Example (`hum/au/Alex-Martin.iaml`):

```text
:Ia.Registry.Node. Namespace_Path="iatp://alex-martin.hum.au" Status="Testing"
  :Ia.Identity.
    [Alex Martin]
  :eIa.Identity.
  :Ia.Public_Key. Algorithm="ED25519"
    ed25519:<64-char-hex-public-key>
  :eIa.Public_Key.
  :Ia.Network_Route. Transport_Type="IATP_Native"
    iatp://alex-martin.hum.au:7027
  :eIa.Network_Route.
  :Ia.Metadata.
    :Meta.Country.[AU]
    :Meta.Contact.[alex@example.org]
    :Meta.Sector.[hum]
    :Meta.Supported_Locales.[en-AU]
  :eIa.Metadata.
:eIa.Registry.Node.

2. Generate the Companion Challenge Signature (<file>.sig)

The PR gatekeeper expects a companion <file>.sig file (for example, hum/au/Alex-Martin.iaml.sig) containing the hex-encoded Ed25519 signature of:

Plaintext
iatp-pr:<PR_NUMBER>:<HEAD_SHA>:<file>

Keep these details in mind:

*    Use <file> exactly as it appears in the repo path (for example, hum/au/Alex-Martin.iaml).

*    Every time you push a new commit to your PR branch, <HEAD_SHA> changes—regenerate <file>.sig for the latest commit SHA before pushing.

3. Run Local Validation & Tests

Run the unit test suite:
Bash

cargo test -p iatp-registry

Run structural/path/metadata validation on a .iaml file locally:
Bash

cargo run -p iatp-registry --bin iatp-registry-check -- hum/au/Alex-Martin.iaml

Run full Ed25519 challenge verification locally once you have a <PR_NUMBER>, <HEAD_SHA>, and hex signature:
Bash

cargo run -p iatp-registry --bin iatp-registry-check -- \
  --challenge "iatp-pr:1:abcdef0123456789:hum/au/Alex-Martin.iaml" \
  --signature "<128-char-hex-signature>" \
  hum/au/Alex-Martin.iaml

4. Open a Pull Request

*    Commit both <sector>/<country>/<Node>.iaml and <sector>/<country>/<Node>.iaml.sig on your PR branch.

*    Push your branch and open the Pull Request.

*    Confirm the IATP Registry PR Gatekeeper GitHub Actions workflow passes before requesting review.
