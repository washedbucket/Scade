//! Reads the logs that the MCP servers write with `extras_mcp::activity` and answers the window. Also used inside the Cascade desktop app through `mount`.
//!
//! - `sessions`: one entry per server process: agent name and version, server, working folder, call and failure counts, last activity, whether it still runs. Running ones come first, then the newest.
//! - `calls`: the tool calls of one session. The id is matched against file names, so it can not name a path.
//! - `forget`: removes the logs of ended sessions.
//! - `mount`: registers `scade_sessions`, `scade_calls` and `scade_forget`.
//!
//! The `app` feature (on by default) adds `mount` and the `scade-gui` program. Without it only the readers `sessions`, `calls` and `forget` are built, which is what the mobile app uses.

use extras_mcp::activity;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

fn logs(folder: &Path) -> Vec<PathBuf> {
    let found = std::fs::read_dir(folder).into_iter().flatten().flatten().map(|e| e.path());
    found.filter(|p| p.extension().is_some_and(|e| e == "jsonl")).collect()
}

fn lines(path: &Path) -> Vec<Value> {
    std::fs::read_to_string(path).unwrap_or_default().lines().filter_map(|l| serde_json::from_str(l).ok()).collect()
}

pub fn sessions(folder: &Path) -> Value {
    let mut all: Vec<Value> = logs(folder)
        .iter()
        .filter_map(|path| {
            let lines = lines(path);
            let start = lines.iter().find(|l| l["event"] == "start")?;
            let agent = lines.iter().rev().find(|l| l["event"] == "agent");
            let calls = lines.iter().filter(|l| l["event"] == "call");
            Some(json!({
                "id": path.file_stem()?.to_str()?,
                "server": start["server"],
                "cwd": start["cwd"],
                "started": start["at"],
                "agent": agent.map_or(&Value::Null, |a| &a["name"]),
                "agentVersion": agent.map_or(&Value::Null, |a| &a["version"]),
                "calls": calls.clone().count(),
                "failed": calls.filter(|c| c["ok"] == false).count(),
                "last": lines.last().map_or(&Value::Null, |l| &l["at"]),
                "running": activity::running(path),
            }))
        })
        .collect();
    all.sort_by_key(|s| std::cmp::Reverse((s["running"] == true, s["last"].as_u64())));
    all.into()
}

pub fn calls(folder: &Path, id: &str) -> Value {
    let path = logs(folder).into_iter().find(|p| p.file_stem().is_some_and(|s| s == id));
    path.map_or_else(Vec::new, |p| lines(&p)).into_iter().filter(|l| l["event"] == "call").collect::<Vec<_>>().into()
}

pub fn forget(folder: &Path) {
    for path in logs(folder).iter().filter(|p| !activity::running(p)) {
        let _ = std::fs::remove_file(path);
        let _ = std::fs::remove_file(path.with_extension("lock"));
    }
}

#[cfg(feature = "app")]
fn folder() -> Result<PathBuf, String> {
    activity::folder().ok_or_else(|| "Activity recording is turned off".to_string())
}

#[cfg(feature = "app")]
pub fn mount(builder: lwlaf::Builder) -> lwlaf::Builder {
    builder
        .command("scade_sessions", |_, _| Ok(sessions(&folder()?)))
        .command("scade_calls", |args, _| Ok(calls(&folder()?, args["id"].as_str().unwrap_or(""))))
        .command("scade_forget", |_, _| {
            forget(&folder()?);
            Ok(Value::Null)
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shows_what_an_agent_did() {
        let folder = std::env::temp_dir().join(format!("scade-app-{}", std::process::id()));
        {
            let mut log = activity::Activity::open_in(&folder, "scade", "1").unwrap();
            log.agent(&json!({ "name": "agent", "version": "2" }));
            log.call("search", "{}", false, std::time::Duration::ZERO);
            let open = &sessions(&folder)[0];
            assert_eq!(
                (open["agent"].as_str(), open["failed"].as_u64(), open["running"].as_bool()),
                (Some("agent"), Some(1), Some(true))
            );
            assert_eq!(calls(&folder, open["id"].as_str().unwrap())[0]["tool"], "search");
        }
        forget(&folder);
        assert_eq!(sessions(&folder), json!([]));
        std::fs::remove_dir_all(folder).unwrap();
    }
}
