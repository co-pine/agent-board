//! Turns raw hook events into per-session state, independent of any tool.

use crate::adapters::{self, Adapter};
use crate::model::{Effect, Kind, RawEvent, Session, Status, Transition};
use serde::Serialize;
use std::collections::HashMap;

const HOUR: u64 = 3_600_000;
/// Running/waiting with no sign of life for this long → treat as idle (agent gone).
const STALE_AFTER: u64 = 6 * HOUR;
/// Finished sessions stay on the board this long.
pub const DONE_VISIBLE_FOR: u64 = 24 * HOUR;
const FORGET_AFTER: u64 = 48 * HOUR;
/// Give up deciding a session's origin after this many events (it stays Main).
const ORIGIN_TRIES: u32 = 12;

#[derive(Debug, Clone, Serialize)]
pub struct SessionView {
    pub key: String,
    pub tool: String,
    pub tool_name: String,
    /// App hosting a CLI agent, e.g. "iTerm" — only when it adds information.
    pub host: Option<String>,
    pub status: Status,
    pub guessed: bool,
    pub title: String,
    pub message: Option<String>,
    pub project: Option<String>,
    pub cwd: Option<String>,
    pub started_at: u64,
    pub status_since: u64,
    pub last_activity: u64,
    pub jump: &'static str,
    /// main | subagent | background | scripted
    pub kind: Kind,
    pub kind_label: Option<String>,
    /// Title of the session that spawned this one, when it's on the board.
    pub parent_title: Option<String>,
    /// A subagent inside this session is what's waiting for you (e.g. "Explore").
    pub waiting_agent: Option<String>,
}

pub struct Engine {
    adapters: Vec<Box<dyn Adapter>>,
    sessions: HashMap<String, Session>,
}

impl Default for Engine {
    fn default() -> Self {
        Self::new(adapters::all())
    }
}

impl Engine {
    pub fn new(adapters: Vec<Box<dyn Adapter>>) -> Self {
        Self { adapters, sessions: HashMap::new() }
    }

    pub fn adapters(&self) -> &[Box<dyn Adapter>] {
        &self.adapters
    }

    pub fn adapter(&self, id: &str) -> Option<&dyn Adapter> {
        self.adapters.iter().find(|a| a.id() == id).map(|a| a.as_ref())
    }

    pub fn session(&self, key: &str) -> Option<&Session> {
        self.sessions.get(key)
    }

    /// Apply one event. Returns the status change it caused, if any.
    pub fn apply(&mut self, ev: &RawEvent) -> Option<Transition> {
        let sid = ev.sid.as_deref().filter(|s| !s.is_empty())?;
        let adapter = self.adapters.iter().find(|a| a.id() == ev.tool)?;
        let effects = adapter.map(ev);
        if effects.is_empty() {
            return None;
        }
        let key = format!("{}:{}", ev.tool, sid);
        let s = self.sessions.entry(key.clone()).or_insert_with(|| Session {
            key: key.clone(),
            tool: ev.tool.clone(),
            sid: sid.to_string(),
            status: Status::Idle,
            guessed: false,
            title: None,
            last_prompt: None,
            last_message: None,
            cwd: None,
            project: None,
            env: Default::default(),
            origin: None,
            origin_tries: 0,
            waiting_agent: None,
            started_at: ev.ts,
            status_since: ev.ts,
            last_activity: ev.ts,
            dismissed: false,
        });

        if ev.cwd.is_some() {
            // The project is where the session started: agents `cd` into subfolders
            // mid-session, and that shouldn't rename it.
            if s.project.is_none() {
                s.project = ev.cwd.as_deref().and_then(crate::model::project_name);
            }
            s.cwd = ev.cwd.clone();
        }
        merge_env(&mut s.env, &ev.env);
        if s.origin.is_none() {
            s.origin_tries += 1;
            s.origin = adapter.origin(s, ev);
            if s.origin.is_none() && s.origin_tries >= ORIGIN_TRIES {
                s.origin = Some(Default::default());
            }
        }
        s.last_activity = s.last_activity.max(ev.ts);

        let before = (s.status, s.guessed);
        let mut ended = false;
        for e in effects {
            match e {
                Effect::Status(st) => set_status(s, st, false, ev.ts),
                Effect::ResumeIfWaiting => {
                    if s.status == Status::Waiting {
                        set_status(s, Status::Running, false, ev.ts);
                    }
                }
                Effect::Activity => {
                    if s.status == Status::Waiting && s.guessed {
                        set_status(s, Status::Running, false, ev.ts);
                    }
                }
                Effect::Prompt(p) => {
                    let p = one_line(&p);
                    if s.title.is_none() {
                        s.title = Some(p.clone());
                    }
                    s.last_prompt = Some(p);
                }
                Effect::Message(m) => s.last_message = Some(m),
                Effect::Ended => ended = true,
            }
        }
        if matches!(s.status, Status::Running | Status::Waiting) {
            s.dismissed = false;
        }
        if s.status != Status::Waiting {
            s.waiting_agent = None;
        } else if before.0 != Status::Waiting || before.1 {
            // This event started the wait: remember whether a subagent asked.
            s.waiting_agent = ev.agent_id.as_ref().and(ev.agent_type.clone());
        }

        let transition = (before != (s.status, s.guessed) && before.0 != s.status).then(|| Transition {
            key: key.clone(),
            from: before.0,
            to: s.status,
            guessed: s.guessed,
        });

        // A closed session that didn't finish has nothing left to show.
        if ended && s.status != Status::Done {
            self.sessions.remove(&key);
        }
        transition
    }

    /// Time-based rules: guessed waiting, stale sessions, forgetting old ones.
    pub fn tick(&mut self, now: u64) -> Vec<Transition> {
        let mut out = Vec::new();
        for s in self.sessions.values_mut() {
            let quiet = now.saturating_sub(s.last_activity);
            let guess_after = self
                .adapters
                .iter()
                .find(|a| a.id() == s.tool)
                .and_then(|a| a.guess_waiting_after_ms());
            if s.status == Status::Running && guess_after.is_some_and(|g| quiet >= g) {
                set_status(s, Status::Waiting, true, now);
                out.push(Transition { key: s.key.clone(), from: Status::Running, to: Status::Waiting, guessed: true });
            } else if matches!(s.status, Status::Running | Status::Waiting) && quiet >= STALE_AFTER {
                let from = s.status;
                set_status(s, Status::Idle, false, now);
                out.push(Transition { key: s.key.clone(), from, to: Status::Idle, guessed: false });
            }
        }
        self.sessions.retain(|_, s| now.saturating_sub(s.last_activity) < FORGET_AFTER);
        out
    }

    /// True while some session needs the clock (a guess may become due).
    pub fn needs_tick(&self) -> bool {
        self.sessions.values().any(|s| matches!(s.status, Status::Running | Status::Waiting))
    }

    pub fn dismiss(&mut self, key: &str) {
        if let Some(s) = self.sessions.get_mut(key) {
            s.dismissed = true;
        }
    }

    pub fn clear_done(&mut self) {
        for s in self.sessions.values_mut() {
            if s.status == Status::Done {
                s.dismissed = true;
            }
        }
    }

    pub fn view(&self, s: &Session) -> SessionView {
        let adapter = self.adapter(&s.tool);
        let tool_name = adapter.map(|a| a.display_name(s)).unwrap_or("Agent").to_string();
        let host = s
            .env
            .bundle
            .as_deref()
            .and_then(crate::model::host_label)
            .filter(|h| !tool_name.starts_with(h))
            .map(String::from);
        let project = s.project.clone();
        let origin = s.origin.clone().unwrap_or_default();
        let title = s
            .title
            .clone()
            .or_else(|| project.as_ref().map(|p| format!("{p} 中的会话")))
            .unwrap_or_else(|| "新会话".into());
        SessionView {
            key: s.key.clone(),
            tool: s.tool.clone(),
            tool_name,
            host,
            status: s.status,
            guessed: s.guessed,
            title,
            message: s.last_message.as_deref().map(one_line),
            project,
            cwd: s.cwd.clone(),
            started_at: s.started_at,
            status_since: s.status_since,
            last_activity: s.last_activity,
            jump: adapter.map(|a| a.jump(s).precision()).unwrap_or("none"),
            kind: origin.kind,
            kind_label: origin.label.clone(),
            parent_title: origin
                .parent_sid
                .as_ref()
                .and_then(|p| self.sessions.get(&format!("{}:{p}", s.tool)))
                .map(|p| p.title.clone().unwrap_or_else(|| p.project.clone().unwrap_or_default()))
                .filter(|t| !t.is_empty()),
            waiting_agent: s.waiting_agent.clone(),
        }
    }

    /// Sessions worth showing, most urgent first.
    pub fn snapshot(&self, now: u64) -> Vec<SessionView> {
        let mut v: Vec<&Session> = self
            .sessions
            .values()
            .filter(|s| !s.dismissed)
            .filter(|s| match s.status {
                Status::Running | Status::Waiting => true,
                Status::Done => now.saturating_sub(s.status_since) < DONE_VISIBLE_FOR,
                Status::Idle => false,
            })
            .collect();
        let rank = |s: &Session| match s.status {
            Status::Waiting if !s.guessed => 0,
            Status::Waiting => 1,
            Status::Running => 2,
            Status::Done => 3,
            Status::Idle => 4,
        };
        v.sort_by(|a, b| {
            rank(a).cmp(&rank(b)).then_with(|| match a.status {
                // Longest-waiting first; newest finished first.
                Status::Waiting => a.status_since.cmp(&b.status_since),
                _ => b.status_since.cmp(&a.status_since),
            })
        });
        v.into_iter().map(|s| self.view(s)).collect()
    }
}

fn set_status(s: &mut Session, st: Status, guessed: bool, ts: u64) {
    if s.status != st {
        s.status_since = ts;
    }
    s.status = st;
    s.guessed = guessed;
}

fn merge_env(into: &mut crate::model::HostEnv, from: &crate::model::HostEnv) {
    if from.bundle.is_some() {
        into.bundle = from.bundle.clone();
    }
    if from.host_sid.is_some() {
        into.host_sid = from.host_sid.clone();
    }
    if from.entry.is_some() {
        into.entry = from.entry.clone();
    }
    if from.term.is_some() {
        into.term = from.term.clone();
    }
}

fn one_line(s: &str) -> String {
    let joined = s.split_whitespace().collect::<Vec<_>>().join(" ");
    if joined.chars().count() > 160 {
        let mut t: String = joined.chars().take(160).collect();
        t.push('…');
        t
    } else {
        joined
    }
}
