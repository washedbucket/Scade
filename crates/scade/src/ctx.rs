//! The context tools: run a command without flooding the conversation, and keep what it printed searchable. Everything is stored under `.scade/` in the workspace (hidden folders are never read by the graph).
//!
//! ctx_execute:
//!
//! Arguments: `command` (a shell line) or `language` (`shell`, `python`, `javascript`) with `code`, an optional `cwd` inside the workspace and `timeout_seconds` (default 30, at most 300). The command runs with the workspace as its folder, no input, and proxy variables removed. Scripts are written to `.scade/exec/` and run with `python`/`python3` or `node`. Shell lines run through `cmd /C` on Windows and `sh -c` elsewhere.
//!
//! Output goes straight to `.scade/out/<id>.txt`. The process is killed at the timeout, or when the file passes 32 MiB. The reply holds the outcome (exit code, timeout or size stop), the id and path, and at most 2,000 bytes from the start and 2,000 from the end of the output. The full output is also indexed under the source `exec:<id>`.
//!
//! Network use is refused by a plain check of the text: any `://`, or a word such as `curl`, `wget`, `ssh`, `nc`, `invoke-webrequest`, `urllib`, `socket` or `requests`. This stops accidents and obvious requests; it is not a sandbox, and a program can still open a connection by a name the check does not know. `cwd` must resolve (after symlinks) inside the workspace, but a command itself can still touch paths outside it.
//!
//! ctx_index:
//!
//! Arguments: `text` or `path`, and an optional `source` name. A path must be a text file inside the workspace, at most 4 MiB, outside `.git`, `.ssh`, `.aws`, `.gnupg` and not an `.env`, key or certificate file. Text is cut into chunks of about 1,500 bytes on line boundaries. Indexing a source again replaces its earlier chunks. The index (`.scade/index.json`) holds at most 64 MiB; the oldest chunks go first.
//!
//! ctx_search:
//!
//! Arguments: `query`, `limit` (1 to 20, default 5) and an optional `source` prefix. Chunks are ranked with the BM25 ranker from `scade-graph` over the source name and text. Each result shows its source, score and up to 700 bytes of the chunk.

use anyhow::{Context, Result, bail, ensure};
use scade_graph::{clip, ranking};
use serde_json::{Value, json};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::time::{Duration, Instant};

const DEFAULT_SECONDS: u64 = 30;
const MAX_SECONDS: u64 = 300;
const MAX_STORED: u64 = 32 << 20;
const HEAD_BYTES: usize = 2000;
const TAIL_BYTES: usize = 2000;
const MAX_COMMAND: usize = 8192;
const MAX_SCRIPT: usize = 65_536;
const MAX_INDEX_INPUT: u64 = 4 << 20;
const MAX_INDEX_TOTAL: usize = 64 << 20;
const CHUNK_BYTES: usize = 1500;
const MAX_QUERY: usize = 512;
const RESULT_BYTES: usize = 700;
const NETWORK_WORDS: &[&str] = &[
    "curl",
    "wget",
    "nc",
    "ncat",
    "netcat",
    "ssh",
    "scp",
    "sftp",
    "ftp",
    "telnet",
    "invoke-webrequest",
    "invoke-restmethod",
    "iwr",
    "irm",
    "urllib",
    "socket",
    "requests",
    "httpx",
    "aiohttp",
];
const PRIVATE_PARTS: &[&str] = &[".git", ".ssh", ".aws", ".gnupg"];

static LOCK: Mutex<()> = Mutex::new(());

fn store(workspace: &Path) -> PathBuf {
    workspace.join(".scade")
}

fn inside(workspace: &Path, relative: &str) -> Result<PathBuf> {
    let root = workspace.canonicalize().context("the workspace folder is not readable")?;
    let target =
        root.join(relative).canonicalize().with_context(|| format!("{relative} does not exist in the workspace"))?;
    ensure!(target.starts_with(&root), "{relative} is outside the workspace");
    Ok(target)
}

fn reaches_network(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    lower.contains("://")
        || lower
            .split(|c: char| !(c.is_ascii_alphanumeric() || c == '-' || c == '_'))
            .any(|word| NETWORK_WORDS.contains(&word))
}

fn private(path: &Path) -> bool {
    let name = path.file_name().map(|n| n.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
    path.components().any(|c| PRIVATE_PARTS.contains(&c.as_os_str().to_string_lossy().to_ascii_lowercase().as_str()))
        || name.starts_with(".env")
        || name.starts_with("id_rsa")
        || name.starts_with("id_ed25519")
        || [".pem", ".key", ".p12", ".pfx"].iter().any(|e| name.ends_with(e))
}

fn stamp() -> String {
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    format!("{nanos:x}")
}

fn head_and_tail(text: &str) -> String {
    if text.len() <= HEAD_BYTES + TAIL_BYTES {
        return text.to_string();
    }
    let mut head = HEAD_BYTES;
    while !text.is_char_boundary(head) {
        head -= 1;
    }
    let mut tail = text.len() - TAIL_BYTES;
    while !text.is_char_boundary(tail) {
        tail += 1;
    }
    format!("{}\n... {} bytes left out; the whole output is stored ...\n{}", &text[..head], tail - head, &text[tail..])
}

fn text_of(arguments: &Value, key: &str) -> Option<String> {
    arguments.get(key).and_then(Value::as_str).map(str::to_string)
}

pub fn execute(workspace: &Path, arguments: &Value) -> Result<String> {
    let seconds =
        arguments.get("timeout_seconds").and_then(Value::as_u64).unwrap_or(DEFAULT_SECONDS).clamp(1, MAX_SECONDS);
    let language = text_of(arguments, "language").unwrap_or_else(|| "shell".into());
    let code = text_of(arguments, "code")
        .or_else(|| text_of(arguments, "command"))
        .context("a command or a script is needed")?;
    let limit = if language == "shell" { MAX_COMMAND } else { MAX_SCRIPT };
    ensure!(!code.trim().is_empty() && code.len() <= limit, "the command must be 1 to {limit} bytes");
    ensure!(!reaches_network(&code), "network access is not allowed here");
    let folder = match text_of(arguments, "cwd").filter(|c| !c.trim().is_empty()) {
        Some(cwd) => {
            let target = inside(workspace, &cwd)?;
            ensure!(target.is_dir(), "{cwd} is not a folder");
            target
        }
        None => workspace.canonicalize().context("the workspace folder is not readable")?,
    };
    let id = stamp();
    let base = store(workspace);
    std::fs::create_dir_all(base.join("out"))?;
    let output_path = base.join("out").join(format!("{id}.txt"));
    let output = std::fs::File::create(&output_path)?;
    let mut command = match language.as_str() {
        "shell" => shell(&code),
        "python" | "javascript" => {
            std::fs::create_dir_all(base.join("exec"))?;
            let (program, extension) = if language == "python" {
                (if cfg!(windows) { "python" } else { "python3" }, "py")
            } else {
                ("node", "js")
            };
            let script = base.join("exec").join(format!("{id}.{extension}"));
            std::fs::write(&script, &code)?;
            let mut command = Command::new(program);
            command.arg(script);
            command
        }
        other => bail!("language must be shell, python or javascript, not {other}"),
    };
    for name in ["HTTP_PROXY", "HTTPS_PROXY", "ALL_PROXY", "http_proxy", "https_proxy", "all_proxy"] {
        command.env_remove(name);
    }
    command
        .current_dir(&folder)
        .stdin(Stdio::null())
        .stdout(Stdio::from(output.try_clone()?))
        .stderr(Stdio::from(output));
    let mut child = command.spawn().context("the command could not be started")?;
    let started = Instant::now();
    let outcome = loop {
        if let Some(status) = child.try_wait()? {
            break match status.code() {
                Some(code) => format!("exit code {code}"),
                None => "ended by a signal".to_string(),
            };
        }
        if started.elapsed() >= Duration::from_secs(seconds) {
            let _ = child.kill();
            let _ = child.wait();
            break format!("stopped after {seconds} s");
        }
        if std::fs::metadata(&output_path).map(|m| m.len()).unwrap_or(0) > MAX_STORED {
            let _ = child.kill();
            let _ = child.wait();
            break format!("stopped: output passed {} MB", MAX_STORED >> 20);
        }
        std::thread::sleep(Duration::from_millis(25));
    };
    let mut bytes = Vec::new();
    std::fs::File::open(&output_path)?.take(MAX_STORED).read_to_end(&mut bytes)?;
    let text = String::from_utf8_lossy(&bytes).into_owned();
    let _ = add(workspace, &format!("exec:{id}"), &text);
    Ok(format!(
        "{outcome} in {} ms\noutput {id}: {} bytes stored at .scade/out/{id}.txt and indexed as exec:{id}\n{}",
        started.elapsed().as_millis(),
        bytes.len(),
        head_and_tail(&text)
    ))
}

#[cfg(windows)]
fn shell(code: &str) -> Command {
    use std::os::windows::process::CommandExt;
    let mut command = Command::new("cmd");
    command.arg("/C").raw_arg(code);
    command
}

#[cfg(not(windows))]
fn shell(code: &str) -> Command {
    let mut command = Command::new("sh");
    command.arg("-c").arg(code);
    command
}

fn load(workspace: &Path) -> Vec<(String, String)> {
    let Ok(bytes) = std::fs::read(store(workspace).join("index.json")) else { return Vec::new() };
    let Ok(Value::Array(items)) = serde_json::from_slice::<Value>(&bytes) else { return Vec::new() };
    items
        .iter()
        .filter_map(|item| Some((item.get("source")?.as_str()?.to_string(), item.get("text")?.as_str()?.to_string())))
        .collect()
}

fn save(workspace: &Path, chunks: &[(String, String)]) -> Result<()> {
    let base = store(workspace);
    std::fs::create_dir_all(&base)?;
    let items: Vec<Value> = chunks.iter().map(|(source, text)| json!({"source": source, "text": text})).collect();
    let temporary = base.join("index.tmp");
    std::fs::write(&temporary, serde_json::to_vec(&items)?)?;
    std::fs::rename(&temporary, base.join("index.json"))?;
    Ok(())
}

fn split(text: &str) -> Vec<String> {
    let mut chunks = Vec::new();
    let mut current = String::new();
    for line in text.lines() {
        let mut rest = line;
        while !rest.is_empty() {
            let mut cut = rest.len().min(CHUNK_BYTES);
            while !rest.is_char_boundary(cut) {
                cut -= 1;
            }
            let (piece, after) = rest.split_at(cut);
            if !current.is_empty() && current.len() + piece.len() + 1 > CHUNK_BYTES {
                chunks.push(std::mem::take(&mut current));
            }
            current.push_str(piece);
            current.push('\n');
            rest = after;
        }
    }
    if !current.trim().is_empty() {
        chunks.push(current);
    }
    chunks
}

fn add(workspace: &Path, source: &str, text: &str) -> Result<usize> {
    let _held = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let pieces = split(text);
    let mut chunks = load(workspace);
    chunks.retain(|(existing, _)| existing != source);
    let count = pieces.len();
    chunks.extend(pieces.into_iter().map(|piece| (source.to_string(), piece)));
    let mut total: usize = chunks.iter().map(|(s, t)| s.len() + t.len()).sum();
    let mut drop = 0;
    while total > MAX_INDEX_TOTAL && drop < chunks.len() {
        total -= chunks[drop].0.len() + chunks[drop].1.len();
        drop += 1;
    }
    chunks.drain(..drop);
    save(workspace, &chunks)?;
    Ok(count)
}

pub fn index(workspace: &Path, arguments: &Value) -> Result<String> {
    let (source, text) = match (text_of(arguments, "text"), text_of(arguments, "path")) {
        (Some(text), None) => (text_of(arguments, "source").unwrap_or_else(|| format!("note:{}", stamp())), text),
        (None, Some(path)) => {
            let target = inside(workspace, &path)?;
            ensure!(target.is_file() && !private(&target), "{path} cannot be indexed");
            ensure!(target.metadata()?.len() <= MAX_INDEX_INPUT, "{path} is larger than {} MB", MAX_INDEX_INPUT >> 20);
            let bytes = std::fs::read(&target)?;
            ensure!(!bytes.iter().take(8192).any(|b| *b == 0), "{path} is not a text file");
            (
                text_of(arguments, "source").unwrap_or_else(|| path.replace('\\', "/")),
                String::from_utf8_lossy(&bytes).into_owned(),
            )
        }
        _ => bail!("give either text or path"),
    };
    ensure!(text.len() as u64 <= MAX_INDEX_INPUT, "the text is larger than {} MB", MAX_INDEX_INPUT >> 20);
    ensure!(!source.trim().is_empty() && source.len() <= 256, "the source name must be 1 to 256 bytes");
    let count = add(workspace, &source, &text)?;
    Ok(format!("indexed {source} as {count} chunks"))
}

pub fn search(workspace: &Path, arguments: &Value) -> Result<String> {
    let query = text_of(arguments, "query").context("a query is needed")?;
    ensure!(!query.trim().is_empty() && query.len() <= MAX_QUERY, "the query must be 1 to {MAX_QUERY} bytes");
    let limit = arguments.get("limit").and_then(Value::as_u64).unwrap_or(5).clamp(1, 20) as usize;
    let filter = text_of(arguments, "source");
    let chunks: Vec<(String, String)> = load(workspace)
        .into_iter()
        .filter(|(source, _)| filter.as_deref().is_none_or(|f| source.starts_with(f)))
        .collect();
    let documents: Vec<Vec<String>> =
        chunks.iter().map(|(source, text)| ranking::words(&format!("{source} {text}"))).collect();
    let ranked = ranking::rank(&documents, &query);
    if ranked.is_empty() {
        return Ok("nothing indexed matches; try other words or index more material first".into());
    }
    let mut out = String::new();
    for (position, (score, index)) in ranked.into_iter().take(limit).enumerate() {
        let (source, text) = &chunks[index];
        out.push_str(&format!(
            "[{}] {source} (score {:.2})\n{}\n\n",
            position + 1,
            score,
            clip(text.trim(), RESULT_BYTES)
        ));
    }
    Ok(out)
}
