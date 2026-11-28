//! DeepSeek Harness (DSH) — ~/.dsh/cordis.patch.yml (home patch shared by Desktop, Web, and CLI).
//!
//! Instead of a shell hook per event, DSH loads a tiny zero-dependency ESM Cordis
//! plugin (`~/.agent-board/dsh-plugin/index.mjs`) via the home patch layer. Running
//! Desktop/Web instances hot-reload the patch automatically through `dsh-hmr`.

use super::{activate_host, app_installed, Adapter, Caps, Ctx};
use crate::hookfile::{self, HookSpec, Layout};
use crate::model::{Effect, JumpTarget, RawEvent, Session, Status};
use anyhow::{bail, Context, Result};
use std::path::{Path, PathBuf};

pub struct Dsh;

const DSH_APP_BUNDLE: &str = "com.deepseek.dsh";
const BRIDGE_SOURCE: &str = include_str!("dsh_bridge.mjs");
const BRIDGE_PKG_JSON: &str = "{\n  \"name\": \"@local/agent-board-dsh-bridge\",\n  \"version\": \"1.0.0\",\n  \"private\": true,\n  \"type\": \"module\"\n}\n";

const BLOCK_START: &str = "# >>> agent-board-hook";
const BLOCK_END: &str = "# <<< agent-board-hook";

fn dsh_home(ctx: &Ctx) -> PathBuf {
    if dirs::home_dir().as_deref() == Some(ctx.home.as_path()) {
        if let Some(p) = std::env::var_os("DSH_HOME").filter(|v| !v.is_empty()) {
            return PathBuf::from(p);
        }
    }
    ctx.home.join(".dsh")
}

fn plugin_dir(ctx: &Ctx) -> PathBuf {
    ctx.board_home.join("dsh-plugin")
}

fn plugin_entry(ctx: &Ctx) -> PathBuf {
    plugin_dir(ctx).join("index.mjs")
}

fn write_if_changed(path: &Path, content: &str) -> Result<()> {
    if std::fs::read_to_string(path).ok().as_deref() == Some(content) {
        return Ok(());
    }
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("agent-board.tmp");
    std::fs::write(&tmp, content)?;
    std::fs::rename(&tmp, path)?;
    Ok(())
}

fn strip_block(text: &str) -> String {
    let mut out = Vec::new();
    let mut inside = false;
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed == BLOCK_START {
            inside = true;
            continue;
        }
        if inside {
            if trimmed == BLOCK_END {
                inside = false;
            }
            continue;
        }
        out.push(line);
    }
    while out.last().is_some_and(|l| l.trim().is_empty()) {
        out.pop();
    }
    if out.is_empty() {
        String::new()
    } else {
        let mut s = out.join("\n");
        s.push('\n');
        s
    }
}

/// Remove a standalone empty YAML array (`[]`) line while keeping comments.
fn strip_empty_array(text: &str) -> (String, bool) {
    let mut kept = Vec::new();
    let mut has_data = false;
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            kept.push(line);
        } else if trimmed == "[]" {
            continue;
        } else {
            has_data = true;
            kept.push(line);
        }
    }
    while kept.last().is_some_and(|l| l.trim().is_empty()) {
        kept.pop();
    }
    let out = if kept.is_empty() {
        String::new()
    } else {
        let mut s = kept.join("\n");
        s.push('\n');
        s
    };
    (out, has_data)
}

fn render_block(entry_path: &Path, board_home: &Path) -> Result<String> {
    let name = serde_json::to_string(&entry_path.to_string_lossy())?;
    let home = serde_json::to_string(&board_home.to_string_lossy())?;
    Ok(format!(
        "{BLOCK_START}\n\
- insert:\n\
    - id: {}\n\
      name: {name}\n\
      config:\n\
        boardHome: {home}\n\
{BLOCK_END}\n",
        hookfile::MARKER
    ))
}

fn install_patch(path: &Path, entry_path: &Path, board_home: &Path, backup_dir: &Path) -> Result<()> {
    let existing = match std::fs::read_to_string(path) {
        Ok(s) => s,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(e).with_context(|| format!("读取 {} 失败", path.display())),
    };
    hookfile::backup(path, backup_dir)?;

    let cleaned = strip_block(&existing);
    let (base, has_data) = strip_empty_array(&cleaned);

    if has_data {
        let first_data = base
            .lines()
            .map(str::trim)
            .find(|l| !l.is_empty() && !l.starts_with('#'))
            .unwrap_or_default();
        if first_data.starts_with('[') {
            bail!("{} 使用了行内数组语法，暂不支持自动合并，请改写为多行 YAML 列表后重试", path.display());
        }
        if !first_data.starts_with('-') {
            bail!("{} 的顶层不是 YAML 列表", path.display());
        }
    }

    let block = render_block(entry_path, board_home)?;
    let next = if base.is_empty() {
        block
    } else if has_data {
        format!("{base}\n{block}")
    } else {
        format!("{base}{block}")
    };

    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("agent-board.tmp");
    std::fs::write(&tmp, next)?;
    std::fs::rename(&tmp, path)?;
    Ok(())
}

fn uninstall_patch(path: &Path, backup_dir: &Path) -> Result<()> {
    if !path.exists() {
        return Ok(());
    }
    let existing = std::fs::read_to_string(path)
        .with_context(|| format!("读取 {} 失败", path.display()))?;
    hookfile::backup(path, backup_dir)?;

    let cleaned = strip_block(&existing);
    let (base, has_data) = strip_empty_array(&cleaned);
    let next = if has_data {
        cleaned
    } else if base.is_empty() {
        "[]\n".to_string()
    } else {
        // Keep user comments above an explicit empty array so DSH still sees a valid YAML array.
        format!("{base}[]\n")
    };

    let tmp = path.with_extension("agent-board.tmp");
    std::fs::write(&tmp, next)?;
    std::fs::rename(&tmp, path)?;
    Ok(())
}

impl Adapter for Dsh {
    fn id(&self) -> &'static str {
        "dsh"
    }
    fn name(&self) -> &'static str {
        "DSH"
    }
    fn caps(&self) -> Caps {
        Caps { waiting: "exact", jump: "app" }
    }
    fn detect(&self, ctx: &Ctx) -> bool {
        app_installed("DeepSeek Harness") || dsh_home(ctx).exists()
    }
    fn config_path(&self, ctx: &Ctx) -> PathBuf {
        dsh_home(ctx).join("cordis.patch.yml")
    }
    fn layout(&self) -> Layout {
        Layout::Flat
    }
    fn hooks(&self) -> Vec<HookSpec> {
        vec![]
    }

    fn sync_assets(&self, ctx: &Ctx) -> Result<()> {
        let dir = plugin_dir(ctx);
        write_if_changed(&dir.join("package.json"), BRIDGE_PKG_JSON)?;
        write_if_changed(&plugin_entry(ctx), BRIDGE_SOURCE)?;
        Ok(())
    }

    fn is_connected(&self, ctx: &Ctx) -> bool {
        let Ok(text) = std::fs::read_to_string(self.config_path(ctx)) else {
            return false;
        };
        text.contains(BLOCK_START) && text.contains(hookfile::MARKER)
    }

    fn connect(&self, ctx: &Ctx) -> Result<()> {
        self.sync_assets(ctx)?;
        install_patch(&self.config_path(ctx), &plugin_entry(ctx), &ctx.board_home, &ctx.backup_dir())
    }

    fn disconnect(&self, ctx: &Ctx) -> Result<()> {
        uninstall_patch(&self.config_path(ctx), &ctx.backup_dir())
    }

    fn map(&self, ev: &RawEvent) -> Vec<Effect> {
        let mut out = Vec::new();
        match ev.event.as_str() {
            "SessionStart" => out.push(Effect::Activity),
            "TurnStart" | "UserPromptSubmit" => {
                out.push(Effect::Status(Status::Running));
                if let Some(p) = &ev.prompt {
                    out.push(Effect::Prompt(p.clone()));
                }
            }
            "SessionTitle" => {
                if let Some(p) = &ev.prompt {
                    out.push(Effect::Prompt(p.clone()));
                }
            }
            "ApprovalRequest" | "UserQuestion" => {
                out.push(Effect::Status(Status::Waiting));
                if let Some(m) = &ev.message {
                    out.push(Effect::Message(m.clone()));
                }
            }
            "WaitResolved" => out.push(Effect::ResumeIfWaiting),
            "Stop" => match ev.status.as_deref() {
                Some("aborted") => out.push(Effect::Status(Status::Idle)),
                _ => {
                    out.push(Effect::Status(Status::Done));
                    if let Some(m) = &ev.message {
                        out.push(Effect::Message(m.clone()));
                    }
                }
            },
            "SessionEnd" => out.push(Effect::Ended),
            _ => {}
        }
        out
    }

    fn jump(&self, s: &Session) -> JumpTarget {
        if s.env.bundle.is_some() {
            return activate_host(s);
        }
        if s.env.entry.as_deref() == Some("desktop") {
            return JumpTarget::ActivateApp { bundle: DSH_APP_BUNDLE.into() };
        }
        JumpTarget::None
    }
}
