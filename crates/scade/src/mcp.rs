//! The Model Context Protocol server behind `scade mcp`, and the tool list and dispatcher shared with `scade serve`.
//!
//! `tools()` lists nine tools with their JSON schemas.
//!
//! - `code_find`, `code_api`, `code_trace`, `code_grep`, `code_map`, `code_blast`: the graph queries. They are parsed into a `Query` and answered by `scade_graph::answer`.
//! - `ctx_execute`, `ctx_index`, `ctx_search`: the context tools in `ctx.rs`.
//!
//! `call(workspace, tool, arguments)` runs one tool and turns any error into the plain text the protocol reports as a failed call. `serve` hands the list and the dispatcher to the stdio server of `extras-mcp`, which reads one JSON message per line and answers `initialize`, `tools/list` and `tools/call`.

use anyhow::Result;
use extras_mcp::mcp::{Tool, serve_stdio};
use scade_graph::Query;
use serde_json::{Value, json};
use std::path::Path;

fn object(properties: Value, required: &[&str]) -> Value {
    json!({"type": "object", "properties": properties, "required": required, "additionalProperties": false})
}

pub fn tools() -> Vec<Tool> {
    let text = json!({"type": "string"});
    let number = |low: u64, high: u64| json!({"type": "integer", "minimum": low, "maximum": high});
    vec![
        Tool {
            name: "code_find",
            description: "Find the functions and types that answer a question about this workspace's code.",
            schema: object(json!({"question": text}), &["question"]),
        },
        Tool {
            name: "code_api",
            description: "List what a file defines, without bodies.",
            schema: object(json!({"path": text}), &["path"]),
        },
        Tool {
            name: "code_trace",
            description: "Follow the callers or callees of a symbol.",
            schema: object(
                json!({"symbol": text, "direction": {"type": "string", "enum": ["callers", "callees"]}, "depth": number(1, 4)}),
                &["symbol"],
            ),
        },
        Tool {
            name: "code_grep",
            description: "Find every match of a regular expression, grouped by enclosing function.",
            schema: object(json!({"pattern": text}), &["pattern"]),
        },
        Tool { name: "code_map", description: "Get a short tour of the repository.", schema: object(json!({}), &[]) },
        Tool {
            name: "code_blast",
            description: "List the functions changed since a branch or commit and the code that calls them.",
            schema: object(json!({"base": text, "depth": number(1, 6)}), &[]),
        },
        Tool {
            name: "ctx_execute",
            description: "Run a shell command, or a python or javascript script, inside the workspace with a timeout. Only the start and end of the output come back; the full output is stored and indexed for ctx_search. Network programs are refused.",
            schema: object(
                json!({
                    "command": text,
                    "language": {"type": "string", "enum": ["shell", "python", "javascript"]},
                    "code": text,
                    "cwd": text,
                    "timeout_seconds": number(1, 300)
                }),
                &[],
            ),
        },
        Tool {
            name: "ctx_index",
            description: "Index text, or a file inside the workspace, into the local keyword index under .scade so ctx_search can find it later.",
            schema: object(json!({"text": text, "path": text, "source": text}), &[]),
        },
        Tool {
            name: "ctx_search",
            description: "Ranked keyword search over everything indexed with ctx_index or stored by ctx_execute.",
            schema: object(json!({"query": text, "limit": number(1, 20), "source": text}), &["query"]),
        },
    ]
}

pub fn call(workspace: &Path, tool: &str, arguments: &Value) -> Result<String, String> {
    let outcome = match tool {
        "ctx_execute" => crate::ctx::execute(workspace, arguments),
        "ctx_index" => crate::ctx::index(workspace, arguments),
        "ctx_search" => crate::ctx::search(workspace, arguments),
        other => {
            let body = if arguments.is_null() { String::new() } else { arguments.to_string() };
            let query = Query::parse(other, &body)?;
            scade_graph::answer(workspace, &query)
        }
    };
    outcome.map_err(|error| format!("{error:#}"))
}

pub fn serve(workspace: &Path) -> Result<()> {
    let tools = tools();
    serve_stdio("scade", env!("CARGO_PKG_VERSION"), &tools, |tool, arguments| call(workspace, tool, arguments))?;
    Ok(())
}
