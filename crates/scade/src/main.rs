//! The `scade` command line. The global option `--workspace` (default `.`) names the folder to read; every command works on it.
//!
//! - `build` refreshes the graph and prints the counters.
//! - `find <question> [--limit N]` prints the best matching functions and types as `path:line kind name  signature`.
//! - `api <path>` lists what a file defines.
//! - `trace <symbol> [--callees] [--depth N]` follows callers, or callees with `--callees`.
//! - `grep <pattern>` finds matches grouped by enclosing function.
//! - `map [--tokens N]` prints the repository tour.
//! - `impact <paths...>` lists the code that calls into the given files.
//! - `blast [--base REF] [--depth N] [--json]` lists the functions changed since `REF` (default `HEAD`, uncommitted work included) and their callers.
//! - `mcp` serves the tools over standard input and output (see `mcp.md`).
//! - `serve [--port N]` serves them over local HTTP (see `serve.md`).
//!
//! Errors print as `scade: <message>` and the exit code is 1.

mod ctx;
mod mcp;
mod serve;

use anyhow::Result;
use clap::{Parser, Subcommand};
use scade_graph::{Direction, Query};
use std::path::PathBuf;

#[derive(Parser, Debug)]
#[command(name = "scade", version, about = "Local code intelligence for AI agents")]
struct Cli {
    #[arg(long, global = true, default_value = ".")]
    workspace: PathBuf,
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand, Debug)]
enum Command {
    Build,
    Find {
        question: String,
        #[arg(long, default_value_t = 10)]
        limit: usize,
    },
    Api {
        path: String,
    },
    Trace {
        symbol: String,
        #[arg(long)]
        callees: bool,
        #[arg(long, default_value_t = 2)]
        depth: usize,
    },
    Grep {
        pattern: String,
    },
    Map {
        #[arg(long, default_value_t = 2000)]
        tokens: usize,
    },
    Impact {
        paths: Vec<String>,
    },
    Blast {
        #[arg(long, default_value = "HEAD")]
        base: String,
        #[arg(long, default_value_t = 3)]
        depth: usize,
        #[arg(long)]
        json: bool,
    },
    Mcp,
    Serve {
        #[arg(long, default_value_t = 7457)]
        port: u16,
    },
}

fn main() {
    if let Err(error) = run(Cli::parse()) {
        eprintln!("scade: {error:#}");
        std::process::exit(1);
    }
}

fn run(cli: Cli) -> Result<()> {
    let workspace = cli.workspace.as_path();
    let query = match cli.command {
        Command::Mcp => return mcp::serve(workspace),
        Command::Serve { port } => return serve::run(workspace, port),
        Command::Build => {
            let fresh = scade_graph::status(workspace)?;
            println!(
                "{} files, {} functions and types ({} added, {} changed, {} removed, {} skipped) in {} ms",
                fresh.files, fresh.symbols, fresh.added, fresh.changed, fresh.removed, fresh.skipped, fresh.millis
            );
            return Ok(());
        }
        Command::Find { question, limit } => {
            for hit in scade_graph::find(workspace, &question, limit)? {
                println!(
                    "{}:{} {} {}  {}",
                    hit.node.path, hit.node.line, hit.node.kind, hit.node.qualified, hit.node.signature
                );
            }
            return Ok(());
        }
        Command::Map { tokens } => {
            println!("{}", scade_graph::map(workspace, tokens)?);
            return Ok(());
        }
        Command::Impact { paths } => {
            let found = scade_graph::impact(workspace, &paths)?;
            println!(
                "{} definitions changed; {} callers in {} other files may be affected",
                found.changed_symbols,
                found.affected.len(),
                found.files.len()
            );
            for item in found.affected {
                println!("{}{} ({}:{})", "  ".repeat(item.depth), item.node.qualified, item.node.path, item.node.line);
            }
            return Ok(());
        }
        Command::Blast { base, depth, json } => {
            let found = scade_graph::blast(workspace, &base, depth)?;
            println!("{}", if json { serde_json::to_string_pretty(&found)? } else { found.markdown() });
            return Ok(());
        }
        Command::Api { path } => Query::Api { path },
        Command::Trace { symbol, callees, depth } => {
            Query::Trace { symbol, direction: if callees { Direction::Callees } else { Direction::Callers }, depth }
        }
        Command::Grep { pattern } => Query::Grep { pattern },
    };
    println!("{}", scade_graph::answer(workspace, &query)?);
    Ok(())
}
