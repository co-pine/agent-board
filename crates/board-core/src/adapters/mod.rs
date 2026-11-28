//! One adapter per agent tool. Adding a tool = adding a file here and a line
//! in `all()`. Nothing else (engine, UI, notifications) needs to change.

use crate::hookfile::{self, HookSpec, Layout};
use crate::model::{Effect, JumpTarget, Origin, RawEvent, Session};
use anyhow::Result;
use serde::Serialize;
use std::path::{Path, PathBuf};

mod claude;
pub(crate) mod codex;
mod cursor;
mod dsh;

/// Paths the adapters work against. Injected so tests can use a temp dir.
#[derive(Debug, Clone)]
pub struct Ctx {
    pub home: PathBuf,
    /// Where our data lives (`~/.agent-board`).
    pub board_home: PathBuf,
}

impl Ctx {
    pub fn hook_bin(&self) -> PathBuf {
        let name = if cfg!(windows) { "agent-board-hook.exe" } else { "agent-board-hook" };
        self.board_home.join("bin").join(name)
    }
    pub fn hook_command(&self, tool: &str) -> String {
        format!("\"{}\" {tool}", self.hook_bin().display())
    }
    pub fn backup_dir(&self) -> PathBuf {
        self.board_home.join("backups")
    }
}

/// What a tool can tell us, so the UI can be honest about it.
#[derive(Debug, Clone, Serialize)]
pub struct Caps {
    /// "exact" when the tool reports waiting-for-you, "guess" when inferred.
    pub waiting: &'static str,
    /// Best jump precision: "session" | "window" | "app".
    pub jump: &'static str,
}

pub trait Adapter: Send + Sync {
    fn id(&self) -> &'static str;
    fn name(&self) -> &'static str;
    fn caps(&self) -> Caps;

    /// Is the tool present on this machine?
    fn detect(&self, ctx: &Ctx) -> bool;
    fn config_path(&self, ctx: &Ctx) -> PathBuf;
    fn layout(&self) -> Layout;
    fn hooks(&self) -> Vec<HookSpec>;
    /// A step the user must still do in the tool after connecting, if any.
    /// Return None once that step is done.
    fn setup_note(&self, _ctx: &Ctx) -> Option<&'static str> {
        None
    }

    fn map(&self, ev: &RawEvent) -> Vec<Effect>;
    fn jump(&self, s: &Session) -> JumpTarget;
    /// Display name for a session (e.g. Claude desktop vs Claude Code CLI).
    fn display_name(&self, _s: &Session) -> &'static str {
        self.name()
    }
    /// What started this session. Called on each event until it returns Some
    /// (at most `ORIGIN_TRIES` times); a tool with nothing to tell returns Main.
    fn origin(&self, _s: &Session, _ev: &RawEvent) -> Option<Origin> {
        Some(Origin::default())
    }
    /// Silence (ms) after which a running session is guessed to wait for you.
    fn guess_waiting_after_ms(&self) -> Option<u64> {
        None
    }

    /// Keep any adapter-owned helper files (e.g. DSH bridge plugin) in sync with this build.
    fn sync_assets(&self, _ctx: &Ctx) -> Result<()> {
        Ok(())
    }
    fn is_connected(&self, ctx: &Ctx) -> bool {
        hookfile::has_ours(&self.config_path(ctx))
    }
    fn connect(&self, ctx: &Ctx) -> Result<()> {
        hookfile::install(
            &self.config_path(ctx),
            self.layout(),
            &ctx.hook_command(self.id()),
            &self.hooks(),
            &ctx.backup_dir(),
        )
    }
    fn disconnect(&self, ctx: &Ctx) -> Result<()> {
        hookfile::uninstall(&self.config_path(ctx), self.layout(), &ctx.backup_dir())
    }
}

pub fn all() -> Vec<Box<dyn Adapter>> {
    vec![
        Box::new(claude::Claude),
        Box::new(codex::Codex::default()),
        Box::new(cursor::Cursor),
        Box::new(dsh::Dsh),
    ]
}

pub(crate) fn app_installed(name: &str) -> bool {
    if cfg!(target_os = "macos") {
        let home_apps = dirs::home_dir().map(|h| h.join("Applications").join(format!("{name}.app")));
        Path::new(&format!("/Applications/{name}.app")).exists() || home_apps.is_some_and(|p| p.exists())
    } else {
        false
    }
}

/// Fallback jump: bring the app hosting the agent (terminal, IDE…) to front.
pub(crate) fn activate_host(s: &Session) -> JumpTarget {
    match &s.env.bundle {
        Some(b) => JumpTarget::ActivateApp { bundle: b.clone() },
        None => JumpTarget::None,
    }
}
