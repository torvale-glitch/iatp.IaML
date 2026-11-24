use iatp_registry::validate_registry_iaml;
use std::env;
use std::fs;
use std::path::Path;
use std::process;

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.is_empty() {
        eprintln!("Usage: iatp-registry-check <path/to/node.iaml> [...]");
        process::exit(1);
    }

    let mut failed = false;
    for arg in &args {
        let path = Path::new(arg);
        if path.extension().and_then(|e| e.to_str()) != Some("iaml") {
            println!("[SKIP] Non-registry asset: {}", arg);
            continue;
        }

        println!("[DODO SCANNER] Verifying registry node: {}", arg);
        match fs::read_to_string(path) {
            Ok(content) => match validate_registry_iaml(&content, Some(path)) {
                Ok(rec) => {
                    println!("  [NODE ID]     : {}", rec.identity);
                    println!("  [NAMESPACE]   : {}", rec.namespace_path);
                    println!("  [CRYPTO ALGO] : {} (VERIFIED)", rec.algorithm);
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