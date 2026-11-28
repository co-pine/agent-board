//! Safe editing of a tool's JSON hooks file: back up, touch only our own
//! entries (recognised by the hook binary name), keep everything else as is.

use anyhow::{Context, Result};
use serde_json::{json, Map, Value};
use std::path::{Path, PathBuf};

pub const MARKER: &str = "agent-board-hook";

/// The two hook file layouts used by the supported tools.
#[derive(Debug, Clone, Copy)]
pub enum Layout {
    /// Claude Code / Codex: `hooks.Event = [{ matcher?, hooks: [{type, command, …}] }]`
    Nested,
    /// Cursor: `{ version: 1, hooks: { event: [{ command, … }] } }`
    Flat,
}

#[derive(Debug, Clone)]
pub struct HookSpec {
    pub event: &'static str,
    pub matcher: Option<&'static str>,
    /// Extra handler fields, e.g. `{"timeout": 5, "async": true}`.
    pub extra: Value,
}

pub fn read_json(path: &Path) -> Result<Value> {
    match std::fs::read_to_string(path) {
        Ok(s) if s.trim().is_empty() => Ok(json!({})),
        Ok(s) => serde_json::from_str(&s).with_context(|| format!("{} 不是有效的 JSON", path.display())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(json!({})),
        Err(e) => Err(e.into()),
    }
}

fn is_ours(handler: &Value) -> bool {
    handler
        .get("command")
        .and_then(|c| c.as_str())
        .is_some_and(|c| c.contains(MARKER))
}

/// Remove our handlers; drop groups/events left empty by that.
fn strip(doc: &mut Value, layout: Layout) {
    let Some(hooks) = doc.get_mut("hooks").and_then(|h| h.as_object_mut()) else { return };
    for list in hooks.values_mut() {
        let Some(arr) = list.as_array_mut() else { continue };
        match layout {
            Layout::Flat => arr.retain(|h| !is_ours(h)),
            Layout::Nested => {
                for group in arr.iter_mut() {
                    if let Some(inner) = group.get_mut("hooks").and_then(|h| h.as_array_mut()) {
                        inner.retain(|h| !is_ours(h));
                    }
                }
                arr.retain(|g| g.get("hooks").and_then(|h| h.as_array()).is_none_or(|h| !h.is_empty()));
            }
        }
    }
    hooks.retain(|_, v| v.as_array().is_none_or(|a| !a.is_empty()));
}

/// Where our handlers sit in a nested hooks file: (event, group index, handler index).
pub fn our_positions(path: &Path) -> Vec<(String, usize, usize)> {
    let Ok(doc) = read_json(path) else { return vec![] };
    let Some(hooks) = doc.get("hooks").and_then(|h| h.as_object()) else { return vec![] };
    let mut out = Vec::new();
    for (event, groups) in hooks {
        for (g, group) in groups.as_array().into_iter().flatten().enumerate() {
            for (h, handler) in group.get("hooks").and_then(|x| x.as_array()).into_iter().flatten().enumerate() {
                if is_ours(handler) {
                    out.push((event.clone(), g, h));
                }
            }
        }
    }
    out
}

pub fn has_ours(path: &Path) -> bool {
    let Ok(doc) = read_json(path) else { return false };
    serde_json::to_string(&doc.get("hooks").cloned().unwrap_or(Value::Null))
        .map(|s| s.contains(MARKER))
        .unwrap_or(false)
}

pub fn install(path: &Path, layout: Layout, command: &str, specs: &[HookSpec], backup_dir: &Path) -> Result<()> {
    let mut doc = read_json(path)?;
    backup(path, backup_dir)?;
    strip(&mut doc, layout);
    let root = doc.as_object_mut().context("hooks 文件的顶层不是对象")?;
    if matches!(layout, Layout::Flat) && !root.contains_key("version") {
        root.insert("version".into(), json!(1));
    }
    let hooks = root.entry("hooks").or_insert_with(|| json!({}));
    let hooks = hooks.as_object_mut().context("`hooks` 字段不是对象")?;
    for spec in specs {
        let mut handler = Map::new();
        if matches!(layout, Layout::Nested) {
            handler.insert("type".into(), json!("command"));
        }
        handler.insert("command".into(), json!(command));
        if let Some(extra) = spec.extra.as_object() {
            handler.extend(extra.clone());
        }
        let entry = match layout {
            Layout::Flat => {
                if let Some(m) = spec.matcher {
                    handler.insert("matcher".into(), json!(m));
                }
                Value::Object(handler)
            }
            Layout::Nested => {
                let mut group = Map::new();
                if let Some(m) = spec.matcher {
                    group.insert("matcher".into(), json!(m));
                }
                group.insert("hooks".into(), json!([Value::Object(handler)]));
                Value::Object(group)
            }
        };
        let list = hooks.entry(spec.event).or_insert_with(|| json!([]));
        list.as_array_mut().context("hooks 事件不是数组")?.push(entry);
    }
    write(path, &doc)
}

pub fn uninstall(path: &Path, layout: Layout, backup_dir: &Path) -> Result<()> {
    if !path.exists() {
        return Ok(());
    }
    let mut doc = read_json(path)?;
    backup(path, backup_dir)?;
    strip(&mut doc, layout);
    write(path, &doc)
}

pub(crate) fn backup(path: &Path, backup_dir: &Path) -> Result<Option<PathBuf>> {
    if !path.exists() {
        return Ok(None);
    }
    std::fs::create_dir_all(backup_dir)?;
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let name = path
        .to_string_lossy()
        .trim_start_matches('/')
        .replace(['/', '\\', ':'], "_");
    let dest = backup_dir.join(format!("{name}.{stamp}.bak"));
    std::fs::copy(path, &dest)?;
    Ok(Some(dest))
}

fn write(path: &Path, doc: &Value) -> Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let mut text = serde_json::to_string_pretty(doc)?;
    text.push('\n');
    // Write to a sibling then rename, so a crash never leaves a half-written config.
    let tmp = path.with_extension("agent-board.tmp");
    std::fs::write(&tmp, text)?;
    std::fs::rename(&tmp, path)?;
    Ok(())
}
