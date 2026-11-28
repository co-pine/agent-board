//! agent-board-hook — the tiny program each agent tool runs from its hooks.
//!
//! Contract (must never be broken, it runs inside other people's agents):
//! - Never block or alter the agent: always exit 0, print nothing, except
//!   where a tool *requires* a pass-through answer (Cursor `beforeSubmitPrompt`).
//! - Be fast: read stdin, append one line to the local event log, exit.
//! - Store only what the board needs (ids, folder, short previews), never
//!   tool outputs or credentials.
//!
//! Usage: agent-board-hook <tool> [event]

use serde_json::{json, Map, Value};
use std::io::{Read, Write};
use std::time::{SystemTime, UNIX_EPOCH};

const MAX_STDIN: u64 = 8 * 1024 * 1024;
const PREVIEW: usize = 400;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let tool = args.get(1).cloned().unwrap_or_default();
    let arg_event = args.get(2).cloned();

    let mut buf = String::new();
    let _ = std::io::stdin().take(MAX_STDIN).read_to_string(&mut buf);
    let input: Value = serde_json::from_str(&buf).unwrap_or(Value::Null);

    let event = str_field(&input, &["hook_event_name"]).or(arg_event).unwrap_or_default();

    // Pass-through answers some tools require. Must be printed even if logging fails.
    if tool == "cursor" && event == "beforeSubmitPrompt" {
        print!("{{\"continue\":true}}");
        let _ = std::io::stdout().flush();
    }

    // Cursor also runs Claude Code hooks from ~/.claude/settings.json ("third-party hooks").
    // Those calls belong to Cursor; Cursor's own hooks already report them.
    if tool == "claude" && std::env::var_os("CURSOR_VERSION").is_some() {
        return;
    }

    if tool.is_empty() || event.is_empty() {
        return;
    }
    let _ = append(build_record(&tool, &event, &input));
}

fn build_record(tool: &str, event: &str, input: &Value) -> Value {
    let mut rec = Map::new();
    rec.insert("v".into(), json!(1));
    rec.insert("ts".into(), json!(now_ms()));
    rec.insert("tool".into(), json!(tool));
    rec.insert("event".into(), json!(event));

    let sid = str_field(input, &["session_id", "conversation_id", "thread_id", "thread-id"]);
    put(&mut rec, "sid", sid);

    let cwd = str_field(input, &["cwd"])
        .or_else(|| {
            input
                .get("workspace_roots")
                .and_then(|v| v.as_array())
                .and_then(|a| a.first())
                .and_then(|v| v.as_str())
                .map(String::from)
        })
        .or_else(|| std::env::var("CURSOR_PROJECT_DIR").ok());
    put(&mut rec, "cwd", cwd);

    put(&mut rec, "prompt", str_field(input, &["prompt"]).map(|s| clip(&s)));
    let message = str_field(input, &["last_assistant_message", "message"]).or_else(|| {
        // Cursor afterAgentResponse carries the reply in `text`.
        if event == "afterAgentResponse" {
            str_field(input, &["text"])
        } else {
            None
        }
    });
    put(&mut rec, "message", message.map(|s| clip(&s)));
    for k in ["notification_type", "tool_name", "status", "reason", "source", "agent_id", "agent_type"] {
        put(&mut rec, k, str_field(input, &[k]));
    }
    // Only whether there is one: background jobs that keep no history have none.
    if let Some(obj) = input.as_object() {
        if obj.contains_key("transcript_path") {
            rec.insert("transcript".into(), json!(str_field(input, &["transcript_path"]).is_some()));
        }
    }

    // Where the agent runs, so the board can bring the right place to front.
    let mut env = Map::new();
    for (k, var) in [
        ("bundle", "__CFBundleIdentifier"),
        ("host_sid", "CLAUDE_CODE_HOST_SESSION_ID"),
        ("entry", "CLAUDE_CODE_ENTRYPOINT"),
        ("term", "TERM_PROGRAM"),
    ] {
        // Claude's ids describe the Claude session; another tool started inside it must not inherit them.
        if var.starts_with("CLAUDE_CODE_") && tool != "claude" {
            continue;
        }
        if let Ok(v) = std::env::var(var) {
            if !v.is_empty() {
                env.insert(k.into(), json!(v));
            }
        }
    }
    if !env.is_empty() {
        rec.insert("env".into(), Value::Object(env));
    }
    Value::Object(rec)
}

fn str_field(v: &Value, keys: &[&str]) -> Option<String> {
    keys.iter()
        .find_map(|k| v.get(*k).and_then(|x| x.as_str()))
        .filter(|s| !s.is_empty())
        .map(String::from)
}

fn put(rec: &mut Map<String, Value>, k: &str, v: Option<String>) {
    if let Some(v) = v {
        rec.insert(k.into(), json!(v));
    }
}

fn clip(s: &str) -> String {
    let t = s.trim();
    if t.chars().count() <= PREVIEW {
        return t.to_string();
    }
    let mut out: String = t.chars().take(PREVIEW).collect();
    out.push('…');
    out
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn append(rec: Value) -> std::io::Result<()> {
    let dir = match std::env::var_os("AGENT_BOARD_HOME") {
        Some(p) => std::path::PathBuf::from(p),
        None => dirs::home_dir().unwrap_or_default().join(".agent-board"),
    };
    std::fs::create_dir_all(&dir)?;
    let mut line = serde_json::to_string(&rec)?;
    line.push('\n');
    // One write() with O_APPEND keeps concurrent hook lines from interleaving.
    let mut f = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(dir.join("events.jsonl"))?;
    f.write_all(line.as_bytes())
}
