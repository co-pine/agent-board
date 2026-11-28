use serde::{Deserialize, Serialize};

/// One line of `events.jsonl`, written by `agent-board-hook`.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct RawEvent {
    #[serde(default)]
    pub ts: u64,
    #[serde(default)]
    pub tool: String,
    #[serde(default)]
    pub event: String,
    pub sid: Option<String>,
    pub cwd: Option<String>,
    pub prompt: Option<String>,
    pub message: Option<String>,
    pub notification_type: Option<String>,
    pub tool_name: Option<String>,
    pub status: Option<String>,
    pub reason: Option<String>,
    pub source: Option<String>,
    /// Whether the tool gave a transcript path; background jobs that keep no history don't.
    pub transcript: Option<bool>,
    /// Set when the event comes from a subagent inside the session (Claude Code).
    pub agent_id: Option<String>,
    pub agent_type: Option<String>,
    #[serde(default)]
    pub env: HostEnv,
}

/// What started a session, so the board can mark the ones you didn't start yourself.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    /// A conversation you started.
    #[default]
    Main,
    /// Spawned by another session (Codex subagents, approval reviewer).
    Subagent,
    /// Started by the tool on its own (Codex automations, suggestion jobs).
    Background,
    /// Started by a script or another agent (`codex exec`, Claude SDK).
    Scripted,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize)]
pub struct Origin {
    pub kind: Kind,
    /// Short name, e.g. the subagent's nickname or "自动化".
    pub label: Option<String>,
    /// Session id of the session that spawned this one.
    pub parent_sid: Option<String>,
}

/// Where the agent process runs, captured from the hook's environment.
#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq)]
pub struct HostEnv {
    /// macOS bundle id of the app that launched the agent (terminal, desktop app…).
    pub bundle: Option<String>,
    /// Claude desktop's own session id (`local_…`), used by its deep link.
    pub host_sid: Option<String>,
    pub entry: Option<String>,
    pub term: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Running,
    Waiting,
    Done,
    Idle,
}

/// What a tool's events mean, as decided by its adapter.
#[derive(Debug, Clone, PartialEq)]
pub enum Effect {
    Status(Status),
    /// Back to running, but only if the session was waiting (approval granted).
    ResumeIfWaiting,
    /// Proof of life: clears a guessed "waiting" and resets the inactivity clock.
    Activity,
    Prompt(String),
    Message(String),
    Ended,
}

/// How clicking a session brings it to front. Executed by the platform layer.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum JumpTarget {
    /// A deep link straight to the conversation.
    Url { url: String },
    /// Open a folder in an app (focuses its window if already open).
    OpenFolder { app: String, path: String },
    /// Bring an app to front (e.g. the terminal a CLI agent runs in).
    ActivateApp { bundle: String },
    None,
}

impl JumpTarget {
    /// How precise the jump is, shown in the UI.
    pub fn precision(&self) -> &'static str {
        match self {
            JumpTarget::Url { .. } => "session",
            JumpTarget::OpenFolder { .. } => "window",
            JumpTarget::ActivateApp { .. } => "app",
            JumpTarget::None => "none",
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct Session {
    pub key: String,
    pub tool: String,
    pub sid: String,
    pub status: Status,
    /// True when `Waiting` is inferred from silence rather than reported.
    pub guessed: bool,
    pub title: Option<String>,
    pub last_prompt: Option<String>,
    pub last_message: Option<String>,
    pub cwd: Option<String>,
    /// Project name, from the first `cwd` seen (resolved to its repository root).
    pub project: Option<String>,
    pub env: HostEnv,
    /// None until the adapter has decided (it may need a few events).
    pub origin: Option<Origin>,
    pub origin_tries: u32,
    /// Subagent type currently waiting for you inside this session, if the wait came from one.
    pub waiting_agent: Option<String>,
    pub started_at: u64,
    pub status_since: u64,
    pub last_activity: u64,
    pub dismissed: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Transition {
    pub key: String,
    pub from: Status,
    pub to: Status,
    pub guessed: bool,
}

/// Project name for a working directory: the enclosing git repository's folder name,
/// so `cd server` inside a repo keeps the repo's name. Linked worktrees
/// (`.git` file pointing at `<repo>/.git/worktrees/<name>`) resolve to the main repo.
/// Falls back to the directory's own name outside any repository.
pub fn project_name(cwd: &str) -> Option<String> {
    use std::path::Path;
    let dir = Path::new(cwd);
    let root = dir
        .ancestors()
        .find_map(|d| {
            let git = d.join(".git");
            if git.is_dir() {
                return Some(d.to_path_buf());
            }
            let text = std::fs::read_to_string(&git).ok()?;
            let gitdir = Path::new(text.trim().strip_prefix("gitdir:")?.trim());
            let gitdir = if gitdir.is_absolute() { gitdir.to_path_buf() } else { d.join(gitdir) };
            // <repo>/.git/worktrees/<name> → <repo>; otherwise (submodule etc.) this dir.
            match gitdir.parent().filter(|p| p.ends_with("worktrees")).and_then(|p| p.parent()) {
                Some(dot_git) if dot_git.ends_with(".git") => dot_git.parent().map(Path::to_path_buf),
                _ => Some(d.to_path_buf()),
            }
        })
        .unwrap_or_else(|| dir.to_path_buf());
    root.file_name().map(|n| n.to_string_lossy().into_owned())
}

/// Human name for the app that hosts an agent, from its bundle id.
pub fn host_label(bundle: &str) -> Option<&'static str> {
    Some(match bundle {
        "com.anthropic.claudefordesktop" => "Claude",
        "com.openai.codex" => "Codex",
        "com.todesktop.230313mzl4w4u92" => "Cursor",
        "com.deepseek.dsh" => "DSH",
        "com.apple.Terminal" => "终端",
        "com.googlecode.iterm2" => "iTerm",
        "dev.warp.Warp-Stable" => "Warp",
        "com.mitchellh.ghostty" => "Ghostty",
        "net.kovidgoyal.kitty" => "kitty",
        "com.github.wez.wezterm" => "WezTerm",
        "co.zeit.hyper" => "Hyper",
        "com.microsoft.VSCode" => "VS Code",
        "dev.zed.Zed" => "Zed",
        _ => return None,
    })
}
