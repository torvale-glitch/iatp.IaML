mod probes;
mod signer;

use chrono::Utc;
use clap::{Parser, Subcommand};
use ed25519_dalek::SigningKey;
use signer::{sign_report, verify_report_against_trusted_key, AuditPayload, SignedConformanceReport, IATP_ROOT_PUBKEY_HEX};
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::Instant;

#[derive(Parser)]
#[command(name = "iatp-audit", about = "IATP/1.0 & IaML Conformance Test Suite")]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Generate an Ed25519 signing keypair for issuing IATP-Verified reports
    Keygen {
        #[arg(long, default_value = "iatp_auditor.key")]
        secret_out: PathBuf,
        #[arg(long, default_value = "iatp_auditor.pub")]
        public_out: PathBuf,
    },
    /// Audit a Scale-to-Zero stdio MCP binary (e.g., ./tools/mcp_echo.exe)
    AuditMcp {
        #[arg(long)]
        binary: PathBuf,
        #[arg(long, default_value = "iatp_auditor.key")]
        key: PathBuf,
        #[arg(long, default_value = "conformance-report.json")]
        out: PathBuf,
    },
    /// Audit a remote HTTP IATP/1.0 endpoint
    AuditHttp {
        #[arg(long)]
        url: String,
        #[arg(long, default_value = "iatp_auditor.key")]
        key: PathBuf,
        #[arg(long, default_value = "conformance-report.json")]
        out: PathBuf,
    },
    /// Verify the cryptographic signature of an existing conformance report
    Verify {
        #[arg(long)]
        report: PathBuf,
        #[arg(long, default_value = IATP_ROOT_PUBKEY_HEX)]
        trusted_pubkey: String,
    },
}

fn load_signing_key(path: &PathBuf) -> Result<SigningKey, String> {
    let hex_str = fs::read_to_string(path).map_err(|e| format!("Failed reading key: {}", e))?;
    let bytes: [u8; 32] = hex::decode(hex_str.trim())
        .map_err(|e| e.to_string())?
        .try_into()
        .map_err(|_| "Signing key must be 32 hex-encoded bytes".to_string())?;
    Ok(SigningKey::from_bytes(&bytes))
}

fn main() -> Result<(), String> {
    let cli = Cli::parse();

    match cli.command {
        Commands::Keygen { secret_out, public_out } => {
            let mut seed = [0u8; 32];
            getrandom::fill(&mut seed).map_err(|e| format!("OS CSPRNG error: {}", e))?;
            let sk = SigningKey::from_bytes(&seed);
            let vk = sk.verifying_key();
            fs::write(&secret_out, hex::encode(sk.to_bytes())).map_err(|e| e.to_string())?;
            fs::write(&public_out, hex::encode(vk.to_bytes())).map_err(|e| e.to_string())?;
            println!("Generated Ed25519 auditor keypair:");
            println!("  Secret key: {}", secret_out.display());
            println!("  Public key: {} ({})", public_out.display(), hex::encode(vk.to_bytes()));
        }

        Commands::AuditMcp { binary, key, out } => {
            let sk = load_signing_key(&key)?;
            let mut results = Vec::new();

            for probe in probes::canonical_probes() {
                let start = Instant::now();
                let mut child = Command::new(&binary)
                    .stdin(Stdio::piped())
                    .stdout(Stdio::piped())
                    .stderr(Stdio::null())
                    .spawn()
                    .map_err(|e| format!("Failed to spawn {}: {}", binary.display(), e))?;

                if let Some(mut stdin) = child.stdin.take() {
                    let _ = writeln!(stdin, "{}", probe.mcp_jsonrpc);
                }

                let mut response_line = String::new();
                if let Some(stdout) = child.stdout.take() {
                    let mut reader = BufReader::new(stdout);
                    let _ = reader.read_line(&mut response_line);
                }
                let _ = child.wait();

                results.push(probes::evaluate_response(&probe, &response_line, start));
            }

            let overall_pass = results.iter().all(|r| r.passed);
            let payload = AuditPayload {
                standard: "IATP/1.0 + IaML".to_string(),
                certification_mark: if overall_pass { "IATP-Verified™".into() } else { "NON-CONFORMANT".into() },
                target_identifier: binary.display().to_string(),
                target_transport: "stdio-mcp-ephemeral".to_string(),
                audited_at_utc: Utc::now().to_rfc3339(),
                overall_pass,
                results,
            };

            let signed = sign_report(payload, &sk, "Andrew Barker (iatp-iaml)")?;
            let json = serde_json::to_string_pretty(&signed).map_err(|e| e.to_string())?;
            fs::write(&out, &json).map_err(|e| e.to_string())?;
            println!("Audit complete (overall_pass={}): wrote signed report to {}", overall_pass, out.display());
        }

        Commands::AuditHttp { url, key, out } => {
            let sk = load_signing_key(&key)?;
            let mut results = Vec::new();

            for probe in probes::canonical_probes() {
                let start = Instant::now();
                let body = match ureq::post(&url)
                    .set("Content-Type", "application/iaml")
                    .set("X-IATP-Protocol", "IATP/1.0")
                    .send_string(probe.iaml_packet)
                {
                    Ok(resp) => resp.into_string().unwrap_or_default(),
                    Err(e) => format!("HTTP_ERROR: {}", e),
                };
                results.push(probes::evaluate_response(&probe, &body, start));
            }

            let overall_pass = results.iter().all(|r| r.passed);
            let payload = AuditPayload {
                standard: "IATP/1.0 + IaML".to_string(),
                certification_mark: if overall_pass { "IATP-Verified™".into() } else { "NON-CONFORMANT".into() },
                target_identifier: url,
                target_transport: "http-application-iaml".to_string(),
                audited_at_utc: Utc::now().to_rfc3339(),
                overall_pass,
                results,
            };

            let signed = sign_report(payload, &sk, "Andrew Barker (iatp-iaml)")?;
            let json = serde_json::to_string_pretty(&signed).map_err(|e| e.to_string())?;
            fs::write(&out, &json).map_err(|e| e.to_string())?;
            println!("Audit complete (overall_pass={}): wrote signed report to {}", overall_pass, out.display());
        }

        Commands::Verify { report, trusted_pubkey } => {
            let raw = fs::read_to_string(&report).map_err(|e| e.to_string())?;
            let parsed: SignedConformanceReport = serde_json::from_str(&raw).map_err(|e| e.to_string())?;
            let valid = verify_report_against_trusted_key(&parsed, &trusted_pubkey)?;
            println!(
                "Signature valid: {} | Pinned Root Verified: true | Mark: {} | Target: {} | Overall Pass: {}",
                valid, parsed.payload.certification_mark, parsed.payload.target_identifier, parsed.payload.overall_pass
            );
            if !valid {
                return Err("Cryptographic verification FAILED.".to_string());
            }
        }
    }

    Ok(())
}