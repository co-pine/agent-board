use board_core::model::Kind;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub notify_waiting: bool,
    pub notify_done: bool,
    /// Also notify when "waiting" is only inferred (Cursor).
    pub notify_guess: bool,
    pub do_not_disturb: bool,
    /// Play the system sound with each notification.
    pub notify_sound: bool,
    /// Skip a notification when the app the agent runs in is already frontmost.
    pub quiet_when_focused: bool,
    /// Tool ids whose notifications are muted.
    pub muted_tools: Vec<String>,
    /// Global shortcut that toggles the panel, e.g. "Cmd+L". Empty = off.
    pub shortcut: String,
    /// Sessions you didn't start yourself (subagents, background jobs, scripted runs)
    /// that are kept off the board and never notify.
    pub hidden_kinds: Vec<Kind>,
}

pub const DEFAULT_SHORTCUT: &str = "Cmd+L";

impl Default for Settings {
    fn default() -> Self {
        Self {
            notify_waiting: true,
            notify_done: true,
            notify_guess: false,
            do_not_disturb: false,
            notify_sound: true,
            quiet_when_focused: true,
            muted_tools: vec![],
            shortcut: DEFAULT_SHORTCUT.into(),
            hidden_kinds: vec![Kind::Subagent, Kind::Background, Kind::Scripted],
        }
    }
}

fn path() -> PathBuf {
    board_core::board_home().join("settings.json")
}

impl Settings {
    pub fn load() -> Self {
        std::fs::read_to_string(path())
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn save(&self) -> std::io::Result<()> {
        let p = path();
        if let Some(d) = p.parent() {
            std::fs::create_dir_all(d)?;
        }
        std::fs::write(p, serde_json::to_string_pretty(self)?)
    }
}
