//! A small HTTP front end for the same tools, for editors and scripts that do not speak the Model Context Protocol. It listens on `127.0.0.1` only and handles one connection at a time.
//!
//! Routes: `GET /health` returns `{"ok":true}`; `GET /tools` returns the tool names; `POST /call` takes `{"tool": "code_find", "arguments": {...}}` and returns `{"ok":true,"text":...}` or `{"ok":false,"error":...}`.
//!
//! Requests are refused with 403 unless the `Host` header is `127.0.0.1:<port>` or `localhost:<port>` and no `Origin` header is present, which blocks pages in a browser (including DNS rebinding) from calling a tool such as `ctx_execute`. Header lines are capped at 8 KiB, headers at 64, the body at 1 MiB, and each connection has 10 second read and write timeouts.

use anyhow::Result;
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::Path;
use std::time::Duration;

const MAX_BODY: usize = 1 << 20;
const MAX_LINE: u64 = 8192;
const MAX_HEADERS: usize = 64;

pub fn run(workspace: &Path, port: u16) -> Result<()> {
    let listener = TcpListener::bind(("127.0.0.1", port))?;
    println!("scade listening on http://127.0.0.1:{port}");
    for stream in listener.incoming() {
        let Ok(stream) = stream else { continue };
        let _ = handle(workspace, stream, port);
    }
    Ok(())
}

fn handle(workspace: &Path, stream: TcpStream, port: u16) -> Result<()> {
    stream.set_read_timeout(Some(Duration::from_secs(10)))?;
    stream.set_write_timeout(Some(Duration::from_secs(10)))?;
    let mut reader = BufReader::new(stream.try_clone()?);
    let mut request = String::new();
    reader.by_ref().take(MAX_LINE).read_line(&mut request)?;
    let mut parts = request.split_whitespace();
    let (method, path) = (parts.next().unwrap_or("").to_string(), parts.next().unwrap_or("").to_string());
    let mut length = 0usize;
    let mut host = String::new();
    let mut foreign = false;
    for _ in 0..MAX_HEADERS {
        let mut line = String::new();
        reader.by_ref().take(MAX_LINE).read_line(&mut line)?;
        let line = line.trim_end();
        if line.is_empty() {
            break;
        }
        let Some((name, value)) = line.split_once(':') else { continue };
        let value = value.trim();
        match name.to_ascii_lowercase().as_str() {
            "content-length" => length = value.parse().unwrap_or(usize::MAX),
            "host" => host = value.to_ascii_lowercase(),
            "origin" => foreign = true,
            _ => {}
        }
    }
    let local = host == format!("127.0.0.1:{port}") || host == format!("localhost:{port}");
    if !local || foreign {
        return respond(
            stream,
            403,
            &json!({"ok": false, "error": "requests must come from this computer without a browser origin"}),
        );
    }
    if length > MAX_BODY {
        return respond(stream, 413, &json!({"ok": false, "error": "the request body is too large"}));
    }
    let mut body = vec![0u8; length];
    reader.read_exact(&mut body)?;
    match (method.as_str(), path.as_str()) {
        ("GET", "/health") => respond(stream, 200, &json!({"ok": true})),
        ("GET", "/tools") => {
            let names: Vec<&str> = crate::mcp::tools().iter().map(|t| t.name).collect();
            respond(stream, 200, &json!({"ok": true, "tools": names}))
        }
        ("POST", "/call") => {
            let Ok(message) = serde_json::from_slice::<Value>(&body) else {
                return respond(stream, 400, &json!({"ok": false, "error": "the body must be JSON"}));
            };
            let Some(tool) = message.get("tool").and_then(Value::as_str) else {
                return respond(stream, 400, &json!({"ok": false, "error": "a tool name is needed"}));
            };
            let arguments = message.get("arguments").cloned().unwrap_or(Value::Null);
            match crate::mcp::call(workspace, tool, &arguments) {
                Ok(text) => respond(stream, 200, &json!({"ok": true, "text": text})),
                Err(error) => respond(stream, 200, &json!({"ok": false, "error": error})),
            }
        }
        _ => respond(stream, 404, &json!({"ok": false, "error": "unknown route"})),
    }
}

fn respond(mut stream: TcpStream, status: u16, body: &Value) -> Result<()> {
    let reason = match status {
        200 => "OK",
        400 => "Bad Request",
        403 => "Forbidden",
        404 => "Not Found",
        _ => "Payload Too Large",
    };
    let text = body.to_string();
    write!(
        stream,
        "HTTP/1.1 {status} {reason}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{text}",
        text.len()
    )?;
    Ok(())
}
