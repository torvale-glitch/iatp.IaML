use iatp_registry::{validate_registry_iaml, verify_ed25519_challenge};
use std::env;
use std::fs;
use std::path::Path;
use std::process;

fn main() {
    let mut challenge: Option<String> = None;
    let mut signature: Option<String> = None;
    let mut files: Vec<String> = Vec::new();

    let mut args = env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--challenge" => challenge = args.next(),
            "--signature" => signature = args.next(),
            _ => files.push(arg),
        }
    }

    if files.is_empty() {
        eprintln!(
            "Usage: iatp-registry-check [--challenge <msg> --signature <hex>] <path/to/node.iaml> [...]"
        );
        process::exit(1);
    }

    if challenge.is_some() ^ signature.is_some() {
        eprintln!("[FATAL REJECTION] Both --challenge and --signature must be provided together.");
        process::exit(1);
    }

    let mut failed = false;
    for arg in &files {
        let path = Path::new(arg);
        if path.extension().and_then(|e| e.to_str()) != Some("iaml") {
            println!("[SKIP] Non-registry asset: {}", arg);
            continue;
        }

        println!("[DODO SCANNER] Verifying registry node: {}", arg);
        match fs::read_to_string(path) {
            Ok(content) => match validate_registry_iaml(&content, Some(path)) {
                Ok(rec) => {
                    let crypto_status = match (&challenge, &signature) {
                        (Some(ch), Some(sig)) => {
                            match verify_ed25519_challenge(&rec, ch.as_bytes(), sig) {
                                Ok(()) => "VERIFIED (Ed25519 challenge valid)",
                                Err(err) => {
                                    eprintln!(
                                        "[FATAL REJECTION] Challenge failed for {}: {:?}\n",
                                        arg, err
                                    );
                                    failed = true;
                                    continue;
                                }
                            }
                        }
                        _ => "UNCHECKED (no --challenge/--signature supplied)",
                    };

                    println!("  [NODE ID]     : {}", rec.identity);
                    println!("  [NAMESPACE]   : {}", rec.namespace_path);
                    println!("  [CRYPTO ALGO] : {} ({})", rec.algorithm, crypto_status);
                    println!("  [SECTOR/LOC]  : {} / {}", rec.sector, rec.supported_locales);
                    println!("[SUCCESS] PR entry complies with IATP-CHARTER-001.\n");
                }
                Err(err) => {
                    eprintln!("[FATAL REJECTION] {} -> {:?}\n", arg, err);
                    failed = true;
                }
            },
            Err(e) => {
                eprintln!("[FATAL REJECTION] Could not read {}: {}\n", arg, e);
                failed = true;
            }
        }
    }

    if failed {
        process::exit(1);
    }
}