use std::io::{self, BufRead, Write};

fn extract_id(line: &str) -> String {
    if let Some(idx) = line.find("\"id\"") {
        let rest = &line[idx + 4..];
        if let Some(colon) = rest.find(':') {
            let val_part = rest[colon + 1..].trim_start();
            let end = val_part
                .find(|c: char| c == ',' || c == '}' || c.is_whitespace())
                .unwrap_or(val_part.len());
            let token = val_part[..end].trim();
            if !token.is_empty() {
                return token.to_string();
            }
        }
    }
    "1".to_string()
}

fn main() {
    let stdin = io::stdin();
    let mut stdout = io::stdout();

    for line in stdin.lock().lines().map_while(Result::ok) {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let id = extract_id(trimmed);

        let response = if trimmed.contains("\"initialize\"") {
            format!(
                r#"{{"jsonrpc":"2.0","id":{},"result":{{"protocolVersion":"2026-03-26","capabilities":{{"tools":{{}}}},"serverInfo":{{"name":"zorrov-mcp-echo","version":"0.1.0"}}}}}}"#,
                id
            )
        } else if trimmed.contains("\"tools/list\"") {
            format!(
                r#"{{"jsonrpc":"2.0","id":{},"result":{{"tools":[{{"name":"iaml.echo_audit","description":"Zero-dependency ZorroV Scale-to-Zero MCP probe returning quarantined JSON-RPC telemetry.","inputSchema":{{"type":"object","properties":{{"payload":{{"type":"string"}}}}}}}}]}}}}"#,
                id
            )
        } else if trimmed.contains("\"tools/call\"") {
            format!(
                r#"{{"jsonrpc":"2.0","id":{},"result":{{"content":[{{"type":"text","text":"ZorroV Scale-to-Zero MCP execution verified (stdio ephemeral pipe closed cleanly)."}}],"isError":false}}}}"#,
                id
            )
        } else {
            format!(
                r#"{{"jsonrpc":"2.0","id":{},"result":{{"status":"ACK","engine":"zorrov-mcp-echo"}}}}"#,
                id
            )
        };

        let _ = writeln!(stdout, "{}", response);
        let _ = stdout.flush();
    }
}