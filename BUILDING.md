Building and Unpacking IaOS Workbench

Windows users can download IaOS.Workbench.exe from the GitHub Releases page, while Linux and macOS users can clone the repository and build from source using the Cargo workspace.   
Cargo.toml
1. Clone and Unpack the Repository

    Linux & macOS:
    Bash

    git clone https://github.com/torvale-glitch/iatp.IaML.git
    cd iatp.IaML

    Windows (PowerShell):
    PowerShell

    git clone https://github.com/torvale-glitch/iatp.IaML.git
    Set-Location .\iatp.IaML

2. Build From Source (Cargo Workspace)

The root Cargo.toml defines a workspace (resolver = "2") containing src-tauri (IaOS.Workbench / IaOS_Workbench), bench, and the local protocol and adapter crates (iaml-core, iatp-audit, iatp-transport, iatp-registry, adapter-mcp-2026, adapter-a2a-v1).   
Cargo.toml

    Build the iaos-workbench release binary on Linux or macOS:
    Bash

    cargo build --release -p iaos-workbench

    Or run/build src-tauri directly:
    Bash

    cd src-tauri
    cargo build --release

    Optional: Build Tauri v2 (TauriV2/) frontend and app:
    Bash

    cd TauriV2
    npm install
    npm run build
    npm run tauri build

3. Platform Notes Before You Build

    Tauri v1 asset path (src-tauri/tauri.conf.json): distDir points to ../src with productName set to IaOS.Workbench, so keep the ../src directory intact when building src-tauri.   
    Cargo.toml

    Linux & macOS system dependencies: Ensure a current Rust toolchain (cargo / rustc) and your platform's Tauri system dependencies (such as WebKitGTK / build tools on Linux, or Xcode Command Line Tools on macOS) are installed before compiling.

    Interim testing port: Use TCP port 57027 for local/interim testing while port 7027 is tracked for IANA registration.

