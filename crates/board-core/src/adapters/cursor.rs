//! Cursor — ~/.cursor/hooks.json.
//!
//! Only observational events are used. Cursor's permission hooks (before*,
//! preToolUse) treat empty output as a block, so we never register them.
//! That leaves no "waiting for you" event: it is guessed from silence.

use super::{app_installed, Adapter, Caps, Ctx};
use crate::hookfile::{HookSpec, Layout};
use crate::model::{Effect, JumpTarget, RawEvent, Session, Status};
use serde_json::json;
use std::path::PathBuf;

pub struct Cursor;

const EVENTS: &[&str] = &[
    "sessionStart",
    // Not a permission hook; the hook binary answers {"continue":true}.
    "beforeSubmitPrompt",
    "postToolUse",
    "postToolUseFailure",
    "afterShellExecution",
    "afterMCPExecution",
    "afterAgentThought",
    "afterAgentResponse",
    "stop",
    "sessionEnd",
];

impl Adapter for Cursor {
    fn id(&self) -> &'static str {
        "cursor"
    }
    fn name(&self) -> &'static str {
        "Cursor"
    }
    fn caps(&self) -> Caps {
        Caps { waiting: "guess", jump: "window" }
    }
    fn detect(&self, ctx: &Ctx) -> bool {
        app_installed("Cursor") || ctx.home.join(".cursor").exists()
    }
    fn config_path(&self, ctx: &Ctx) -> PathBuf {
        ctx.home.join(".cursor").join("hooks.json")
    }
    fn layout(&self) -> Layout {
        Layout::Flat
    }
    fn hooks(&self) -> Vec<HookSpec> {
        EVENTS
            .iter()
            .map(|event| HookSpec { event, matcher: None, extra: json!({ "timeout": 5 }) })
            .collect()
    }

    fn map(&self, ev: &RawEvent) -> Vec<Effect> {
        let mut out = Vec::new();
        match ev.event.as_str() {
            "sessionStart" => out.push(Effect::Activity),
            "beforeSubmitPrompt" => {
                out.push(Effect::Status(Status::Running));
                if let Some(p) = &ev.prompt {
                    out.push(Effect::Prompt(p.clone()));
                }
            }
            "postToolUse" | "postToolUseFailure" | "afterShellExecution" | "afterMCPExecution"
            | "afterAgentThought" => out.push(Effect::Activity),
            "afterAgentResponse" => {
                out.push(Effect::Activity);
                if let Some(m) = &ev.message {
                    out.push(Effect::Message(m.clone()));
                }
            }
            "stop" => match ev.status.as_deref() {
                Some("aborted") => out.push(Effect::Status(Status::Idle)),
                _ => out.push(Effect::Status(Status::Done)),
            },
            "sessionEnd" => out.push(Effect::Ended),
            _ => {}
        }
        out
    }

    fn jump(&self, s: &Session) -> JumpTarget {
        match &s.cwd {
            Some(path) => JumpTarget::OpenFolder { app: "Cursor".into(), path: path.clone() },
            None => JumpTarget::ActivateApp { bundle: "com.todesktop.230313mzl4w4u92".into() },
        }
    }

    fn guess_waiting_after_ms(&self) -> Option<u64> {
        Some(45_000)
    }
}
