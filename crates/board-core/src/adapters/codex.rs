//! Codex app and CLI — ~/.codex/hooks.json. User hooks must be trusted once in Codex.

use super::{activate_host, app_installed, Adapter, Caps, Ctx};
use crate::hookfile::{HookSpec, Layout};
use crate::model::{Effect, JumpTarget, Kind, Origin, RawEvent, Session, Status};
use serde_json::{json, Value};
use std::path::PathBuf;

#[derive(Default)]
pub struct Codex {
    /// Codex's thread database. None = find it under CODEX_HOME / ~/.codex.
    pub state_db: Option<PathBuf>,
}

/// A thread younger than this that isn't in Codex's database may simply not be saved yet.
const UNSAVED_GRACE_MS: u64 = 20_000;

/// Codex's newest `state_<n>.sqlite`.
fn find_state_db() -> Option<PathBuf> {
    let base = base_dir();
    std::fs::read_dir(&base)
        .ok()?
        .filter_map(|e| {
            let name = e.ok()?.file_name().into_string().ok()?;
            let n: u32 = name.strip_prefix("state_")?.strip_suffix(".sqlite")?.parse().ok()?;
            Some((n, name))
        })
        .max()
        .map(|(_, name)| base.join(name))
}

fn base_dir() -> PathBuf {
    std::env::var_os("CODEX_HOME").map(PathBuf::from).unwrap_or_else(|| dirs::home_dir().unwrap_or_default().join(".codex"))
}

/// One thread's row as JSON, via the system sqlite3 (read-only). Outer None = couldn't look.
fn thread_row(db: &std::path::Path, id: &str) -> Option<Option<Value>> {
    if !id.chars().all(|c| c.is_ascii_hexdigit() || c == '-') || !db.exists() {
        return None;
    }
    let sql = format!(
        "select source, thread_source, agent_nickname, agent_role from threads where id = '{id}'"
    );
    // `mode=ro` URI rather than -readonly, which can't open Codex's WAL database.
    let out = std::process::Command::new("sqlite3")
        .args(["-json", "-cmd", ".timeout 200"])
        .arg(format!("file:{}?mode=ro", db.display()))
        .arg(sql)
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let rows: Vec<Value> = serde_json::from_slice(&out.stdout).unwrap_or_default();
    Some(rows.into_iter().next())
}

/// Classify a thread row: `source` is "exec", "vscode", "cli"… or a JSON object for subagents.
pub(crate) fn classify(row: &Value) -> Origin {
    let text = |k: &str| row.get(k).and_then(Value::as_str).filter(|s| !s.is_empty()).map(String::from);
    let source = text("source").unwrap_or_default();
    if let Ok(src) = serde_json::from_str::<Value>(&source) {
        if let Some(sub) = src.get("subagent") {
            if let Some(spawn) = sub.get("thread_spawn") {
                let nick = spawn.get("agent_nickname").and_then(Value::as_str).map(String::from);
                return Origin {
                    kind: Kind::Subagent,
                    label: nick.or_else(|| text("agent_nickname")).or_else(|| text("agent_role")),
                    parent_sid: spawn.get("parent_thread_id").and_then(Value::as_str).map(String::from),
                };
            }
            let label = match sub.get("other").and_then(Value::as_str) {
                Some("guardian") => "审批审核".to_string(),
                Some(o) => o.to_string(),
                None => sub.as_str().unwrap_or("").to_string(),
            };
            return Origin { kind: Kind::Subagent, label: Some(label).filter(|l| !l.is_empty()), parent_sid: None };
        }
    }
    if source == "exec" {
        return Origin { kind: Kind::Scripted, label: Some("codex exec".into()), parent_sid: None };
    }
    if text("thread_source").as_deref() == Some("automation") {
        return Origin { kind: Kind::Background, label: Some("自动化".into()), parent_sid: None };
    }
    Origin::default()
}

const CODEX_APP_BUNDLE: &str = "com.openai.codex";

const EVENTS: &[&str] = &[
    "SessionStart",
    "UserPromptSubmit",
    "PermissionRequest",
    "PostToolUse",
    "Stop",
    "Interrupt",
    "SessionEnd",
];

/// Codex records each trusted hook in config.toml as
/// `[hooks.state."<hooks.json path>:<snake_event>:<group>:<index>"]` with a `trusted_hash`.
/// We can't recompute that hash, so a present entry counts as trusted.
fn is_trusted(config: &str, hooks: &std::path::Path, event: &str, group: usize, index: usize) -> bool {
    let key = format!("{}:{}:{group}:{index}", hooks.display(), snake(event));
    config.contains(&format!("[hooks.state.\"{key}\"]")) || config.contains(&format!("[hooks.state.'{key}']"))
}

fn snake(event: &str) -> String {
    let mut out = String::new();
    for (i, c) in event.chars().enumerate() {
        if c.is_ascii_uppercase() {
            if i > 0 {
                out.push('_');
            }
            out.push(c.to_ascii_lowercase());
        } else {
            out.push(c);
        }
    }
    out
}

impl Adapter for Codex {
    fn id(&self) -> &'static str {
        "codex"
    }
    fn name(&self) -> &'static str {
        "Codex"
    }
    fn caps(&self) -> Caps {
        Caps { waiting: "exact", jump: "session" }
    }
    fn detect(&self, ctx: &Ctx) -> bool {
        app_installed("ChatGPT") || app_installed("Codex") || ctx.home.join(".codex").exists()
    }
    fn config_path(&self, ctx: &Ctx) -> PathBuf {
        let base = std::env::var_os("CODEX_HOME").map(PathBuf::from).unwrap_or_else(|| ctx.home.join(".codex"));
        base.join("hooks.json")
    }
    fn layout(&self) -> Layout {
        Layout::Nested
    }
    fn hooks(&self) -> Vec<HookSpec> {
        EVENTS
            .iter()
            .map(|event| {
                // Background hooks can never block Codex. SessionEnd/Interrupt always run sync, briefly.
                let extra = match *event {
                    "SessionEnd" | "Interrupt" => json!({ "timeout": 1 }),
                    _ => json!({ "timeout": 5, "async": true }),
                };
                HookSpec { event, matcher: None, extra }
            })
            .collect()
    }
    fn setup_note(&self, ctx: &Ctx) -> Option<&'static str> {
        let hooks = self.config_path(ctx);
        let config = std::fs::read_to_string(hooks.with_file_name("config.toml")).unwrap_or_default();
        let ours = crate::hookfile::our_positions(&hooks);
        (ours.is_empty() || !ours.iter().all(|(ev, g, h)| is_trusted(&config, &hooks, ev, *g, *h)))
            .then_some("还需在 Codex 里信任一次：命令行输入 /hooks，或在 Codex app 的 设置 › Hooks 中信任")
    }

    fn map(&self, ev: &RawEvent) -> Vec<Effect> {
        let mut out = Vec::new();
        match ev.event.as_str() {
            "SessionStart" => out.push(Effect::Activity),
            "UserPromptSubmit" => {
                out.push(Effect::Status(Status::Running));
                if let Some(p) = &ev.prompt {
                    out.push(Effect::Prompt(p.clone()));
                }
            }
            "PermissionRequest" => out.push(Effect::Status(Status::Waiting)),
            "PostToolUse" => out.push(Effect::ResumeIfWaiting),
            "Stop" => {
                out.push(Effect::Status(Status::Done));
                if let Some(m) = &ev.message {
                    out.push(Effect::Message(m.clone()));
                }
            }
            "Interrupt" => out.push(Effect::Status(Status::Idle)),
            "SessionEnd" => out.push(Effect::Ended),
            _ => {}
        }
        out
    }

    /// Codex keeps every saved thread in its database with where it came from.
    /// Threads it never saves (and that get no transcript) are its own background jobs.
    fn origin(&self, s: &Session, ev: &RawEvent) -> Option<Origin> {
        let background = || Origin { kind: Kind::Background, label: Some("后台".into()), parent_sid: None };
        let db = self.state_db.clone().or_else(find_state_db);
        match db.and_then(|db| thread_row(&db, &s.sid)) {
            Some(Some(row)) => Some(classify(&row)),
            Some(None) if ev.transcript == Some(false) => Some(background()),
            Some(None) if ev.ts.saturating_sub(s.started_at) >= UNSAVED_GRACE_MS => Some(background()),
            Some(None) => None,
            // No database to ask: say nothing rather than guess.
            None => Some(Origin::default()),
        }
    }

    fn jump(&self, s: &Session) -> JumpTarget {
        if s.env.bundle.as_deref() == Some(CODEX_APP_BUNDLE) {
            return JumpTarget::Url { url: format!("codex://threads/{}", s.sid) };
        }
        activate_host(s)
    }
}
