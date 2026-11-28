//! Claude desktop (Code tab) and Claude Code CLI — both read ~/.claude/settings.json hooks.

use super::{activate_host, app_installed, Adapter, Caps, Ctx};
use crate::hookfile::{HookSpec, Layout};
use crate::model::{Effect, JumpTarget, Kind, Origin, RawEvent, Session, Status};
use serde_json::json;
use std::path::PathBuf;

pub struct Claude;

const EVENTS: &[(&str, Option<&str>)] = &[
    ("SessionStart", None),
    ("UserPromptSubmit", None),
    // Questions and plan approval are tool calls that wait for the user.
    ("PreToolUse", Some("AskUserQuestion|ExitPlanMode")),
    ("PermissionRequest", None),
    ("Notification", None),
    ("PostToolUse", None),
    ("Stop", None),
    ("SessionEnd", None),
];

impl Adapter for Claude {
    fn id(&self) -> &'static str {
        "claude"
    }
    fn name(&self) -> &'static str {
        "Claude"
    }
    fn caps(&self) -> Caps {
        Caps { waiting: "exact", jump: "session" }
    }
    fn detect(&self, ctx: &Ctx) -> bool {
        app_installed("Claude") || ctx.home.join(".claude").exists()
    }
    fn config_path(&self, ctx: &Ctx) -> PathBuf {
        ctx.home.join(".claude").join("settings.json")
    }
    fn layout(&self) -> Layout {
        Layout::Nested
    }
    fn hooks(&self) -> Vec<HookSpec> {
        EVENTS
            .iter()
            .map(|(event, matcher)| HookSpec { event, matcher: *matcher, extra: json!({ "timeout": 5 }) })
            .collect()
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
            "PreToolUse" | "PermissionRequest" => out.push(Effect::Status(Status::Waiting)),
            "Notification" => match ev.notification_type.as_deref() {
                // Reminder that a finished turn is still idle — not a new request.
                Some("idle_prompt") | Some("auth_success") => {}
                _ => {
                    out.push(Effect::Status(Status::Waiting));
                    if let Some(m) = &ev.message {
                        out.push(Effect::Message(m.clone()));
                    }
                }
            },
            "PostToolUse" => out.push(Effect::ResumeIfWaiting),
            "Stop" => {
                out.push(Effect::Status(Status::Done));
                if let Some(m) = &ev.message {
                    out.push(Effect::Message(m.clone()));
                }
            }
            "SessionEnd" => out.push(Effect::Ended),
            _ => {}
        }
        out
    }

    fn jump(&self, s: &Session) -> JumpTarget {
        match (&s.env.entry, &s.env.host_sid) {
            (Some(entry), Some(id)) if entry == "claude-desktop" && id.starts_with("local_") => JumpTarget::Url {
                url: format!("claude://code/continue?session={id}"),
            },
            _ => activate_host(s),
        }
    }

    /// Subagents share the parent's session id, so they never show as a session of their own.
    /// Sessions run through the Agent SDK (`claude -p`, sdk-ts, sdk-py) are scripted.
    fn origin(&self, s: &Session, _ev: &RawEvent) -> Option<Origin> {
        let scripted = s.env.entry.as_deref().is_some_and(|e| e.starts_with("sdk"));
        Some(if scripted { Origin { kind: Kind::Scripted, label: Some("SDK".into()), parent_sid: None } } else { Origin::default() })
    }

    fn display_name(&self, s: &Session) -> &'static str {
        if s.env.entry.as_deref() == Some("claude-desktop") {
            "Claude"
        } else {
            "Claude Code"
        }
    }
}
