use crate::adapters::{self, Ctx};
use crate::engine::Engine;
use crate::eventlog::EventLog;
use crate::hookfile;
use crate::model::{HostEnv, JumpTarget, RawEvent, Status};
use serde_json::json;

fn ev(tool: &str, event: &str, sid: &str, ts: u64) -> RawEvent {
    RawEvent { ts, tool: tool.into(), event: event.into(), sid: Some(sid.into()), ..Default::default() }
}

#[test]
fn claude_desktop_flow_and_deep_link() {
    let mut e = Engine::default();
    let mut start = ev("claude", "UserPromptSubmit", "s1", 1);
    start.prompt = Some("重构\n登录模块".into());
    start.cwd = Some("/Users/me/proj/web".into());
    start.env = HostEnv {
        entry: Some("claude-desktop".into()),
        host_sid: Some("local_abc".into()),
        bundle: Some("com.anthropic.claudefordesktop".into()),
        ..Default::default()
    };
    let t = e.apply(&start).unwrap();
    assert_eq!(t.to, Status::Running);

    let mut n = ev("claude", "Notification", "s1", 2);
    n.notification_type = Some("permission_prompt".into());
    assert_eq!(e.apply(&n).unwrap().to, Status::Waiting);
    // Duplicate signal for the same wait: no second transition.
    assert!(e.apply(&ev("claude", "PermissionRequest", "s1", 3)).is_none());
    assert_eq!(e.apply(&ev("claude", "PostToolUse", "s1", 4)).unwrap().to, Status::Running);
    // PostToolUse while running changes nothing.
    assert!(e.apply(&ev("claude", "PostToolUse", "s1", 5)).is_none());

    let mut stop = ev("claude", "Stop", "s1", 6);
    stop.message = Some("完成了".into());
    assert_eq!(e.apply(&stop).unwrap().to, Status::Done);
    let mut idle = ev("claude", "Notification", "s1", 7);
    idle.notification_type = Some("idle_prompt".into());
    assert!(e.apply(&idle).is_none());

    let snap = e.snapshot(10);
    assert_eq!(snap.len(), 1);
    assert_eq!(snap[0].title, "重构 登录模块");
    assert_eq!(snap[0].project.as_deref(), Some("web"));
    assert_eq!(snap[0].tool_name, "Claude");
    assert_eq!(snap[0].host, None);
    assert_eq!(snap[0].jump, "session");
    let s = e.session("claude:s1").unwrap();
    assert_eq!(
        e.adapter("claude").unwrap().jump(s),
        JumpTarget::Url { url: "claude://code/continue?session=local_abc".into() }
    );
}

#[test]
fn claude_cli_in_terminal_jumps_to_terminal() {
    let mut e = Engine::default();
    let mut a = ev("claude", "UserPromptSubmit", "s2", 1);
    a.env = HostEnv { entry: Some("cli".into()), bundle: Some("com.googlecode.iterm2".into()), ..Default::default() };
    e.apply(&a);
    let v = &e.snapshot(2)[0];
    assert_eq!(v.tool_name, "Claude Code");
    assert_eq!(v.host.as_deref(), Some("iTerm"));
    assert_eq!(v.jump, "app");
}

#[test]
fn codex_app_flow() {
    let mut e = Engine::default();
    let mut a = ev("codex", "UserPromptSubmit", "thr_1", 1);
    a.env.bundle = Some("com.openai.codex".into());
    e.apply(&a);
    assert_eq!(e.apply(&ev("codex", "PermissionRequest", "thr_1", 2)).unwrap().to, Status::Waiting);
    assert_eq!(e.apply(&ev("codex", "PostToolUse", "thr_1", 3)).unwrap().to, Status::Running);
    assert_eq!(e.apply(&ev("codex", "Stop", "thr_1", 4)).unwrap().to, Status::Done);
    let s = e.session("codex:thr_1").unwrap();
    assert_eq!(e.adapter("codex").unwrap().jump(s), JumpTarget::Url { url: "codex://threads/thr_1".into() });
}

#[test]
fn cursor_guesses_waiting_from_silence() {
    let mut e = Engine::default();
    let mut a = ev("cursor", "beforeSubmitPrompt", "c1", 1_000);
    a.cwd = Some("/p/app".into());
    e.apply(&a);
    assert!(e.tick(20_000).is_empty());
    let t = e.tick(50_000);
    assert_eq!(t.len(), 1);
    assert!(t[0].guessed && t[0].to == Status::Waiting);
    // Any sign of life clears the guess.
    assert_eq!(e.apply(&ev("cursor", "afterShellExecution", "c1", 51_000)).unwrap().to, Status::Running);
    let mut stop = ev("cursor", "stop", "c1", 52_000);
    stop.status = Some("completed".into());
    assert_eq!(e.apply(&stop).unwrap().to, Status::Done);
    let s = e.session("cursor:c1").unwrap();
    assert_eq!(
        e.adapter("cursor").unwrap().jump(s),
        JumpTarget::OpenFolder { app: "Cursor".into(), path: "/p/app".into() }
    );
}

#[test]
fn ended_unfinished_session_disappears_finished_stays() {
    let mut e = Engine::default();
    e.apply(&ev("codex", "UserPromptSubmit", "a", 1));
    e.apply(&ev("codex", "SessionEnd", "a", 2));
    assert!(e.session("codex:a").is_none());
    e.apply(&ev("codex", "UserPromptSubmit", "b", 1));
    e.apply(&ev("codex", "Stop", "b", 2));
    e.apply(&ev("codex", "SessionEnd", "b", 3));
    assert_eq!(e.snapshot(4).len(), 1);
    e.clear_done();
    assert!(e.snapshot(4).is_empty());
}

#[test]
fn snapshot_orders_by_urgency() {
    let mut e = Engine::default();
    e.apply(&ev("codex", "UserPromptSubmit", "run", 1));
    e.apply(&ev("codex", "UserPromptSubmit", "done", 1));
    e.apply(&ev("codex", "Stop", "done", 2));
    e.apply(&ev("codex", "UserPromptSubmit", "wait", 1));
    e.apply(&ev("codex", "PermissionRequest", "wait", 3));
    let order: Vec<_> = e.snapshot(5).into_iter().map(|v| v.key).collect();
    assert_eq!(order, ["codex:wait", "codex:run", "codex:done"]);
}

#[test]
fn unknown_tool_or_missing_session_is_ignored() {
    let mut e = Engine::default();
    assert!(e.apply(&ev("vim", "Stop", "x", 1)).is_none());
    let mut no_sid = ev("claude", "Stop", "", 1);
    no_sid.sid = None;
    assert!(e.apply(&no_sid).is_none());
}

#[test]
fn hook_install_keeps_user_hooks_and_uninstalls_cleanly() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = Ctx { home: dir.path().into(), board_home: dir.path().join(".agent-board") };
    let claude_cfg = dir.path().join(".claude/settings.json");
    std::fs::create_dir_all(claude_cfg.parent().unwrap()).unwrap();
    let original = json!({
        "model": "opus",
        "hooks": { "Stop": [ { "hooks": [ { "type": "command", "command": "say done" } ] } ] }
    });
    std::fs::write(&claude_cfg, serde_json::to_string_pretty(&original).unwrap()).unwrap();

    for a in adapters::all() {
        a.connect(&ctx).unwrap();
        a.connect(&ctx).unwrap(); // idempotent
        assert!(a.is_connected(&ctx), "{} not connected", a.id());
    }
    let doc = hookfile::read_json(&claude_cfg).unwrap();
    assert_eq!(doc["model"], "opus");
    let stop = doc["hooks"]["Stop"].as_array().unwrap();
    assert_eq!(stop.len(), 2, "user hook kept, ours added once");
    assert_eq!(doc["hooks"]["PreToolUse"][0]["matcher"], "AskUserQuestion|ExitPlanMode");

    let cursor = hookfile::read_json(&dir.path().join(".cursor/hooks.json")).unwrap();
    assert_eq!(cursor["version"], 1);
    assert!(cursor["hooks"]["stop"][0]["command"].as_str().unwrap().ends_with("agent-board-hook\" cursor"));
    assert!(cursor["hooks"].get("beforeShellExecution").is_none(), "never register permission hooks");

    let codex = hookfile::read_json(&dir.path().join(".codex/hooks.json")).unwrap();
    assert_eq!(codex["hooks"]["Stop"][0]["hooks"][0]["async"], true);

    for a in adapters::all() {
        a.disconnect(&ctx).unwrap();
        assert!(!a.is_connected(&ctx));
    }
    assert_eq!(hookfile::read_json(&claude_cfg).unwrap(), original);
    assert!(ctx.backup_dir().read_dir().unwrap().count() >= 3);
}

#[test]
fn event_log_reads_incrementally_and_waits_for_full_lines() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("events.jsonl");
    std::fs::write(&p, "{\"ts\":1,\"tool\":\"codex\",\"event\":\"Stop\",\"sid\":\"a\"}\n{\"ts\":2,").unwrap();
    let mut log = EventLog::new(p.clone());
    assert_eq!(log.read_new().len(), 1);
    use std::io::Write;
    let mut f = std::fs::OpenOptions::new().append(true).open(&p).unwrap();
    f.write_all(b"\"tool\":\"codex\",\"event\":\"Stop\",\"sid\":\"b\"}\nnot json\n").unwrap();
    let evs = log.read_new();
    assert_eq!(evs.len(), 1);
    assert_eq!(evs[0].sid.as_deref(), Some("b"));
    assert!(log.read_new().is_empty());
}

#[test]
fn dsh_desktop_flow_waiting_and_jump() {
    let mut e = Engine::default();
    let mut prompt = ev("dsh", "UserPromptSubmit", "session-1", 10);
    prompt.prompt = Some("把 dsh 接入看板".into());
    prompt.cwd = Some("/Users/me/proj/multi-agent-board".into());
    prompt.env = HostEnv {
        bundle: Some("com.deepseek.dsh".into()),
        entry: Some("desktop".into()),
        ..Default::default()
    };
    assert_eq!(e.apply(&prompt).unwrap().to, Status::Running);

    let mut ask = ev("dsh", "ApprovalRequest", "session-1", 20);
    ask.tool_name = Some("bash".into());
    ask.message = Some("需要批准运行 bash".into());
    let t = e.apply(&ask).unwrap();
    assert_eq!(t.to, Status::Waiting);
    assert!(!t.guessed);

    assert_eq!(e.apply(&ev("dsh", "WaitResolved", "session-1", 30)).unwrap().to, Status::Running);
    // WaitResolved while already running does nothing.
    assert!(e.apply(&ev("dsh", "WaitResolved", "session-1", 31)).is_none());

    let mut q = ev("dsh", "UserQuestion", "session-1", 40);
    q.message = Some("请选择部署方式".into());
    assert_eq!(e.apply(&q).unwrap().to, Status::Waiting);
    assert_eq!(e.apply(&ev("dsh", "WaitResolved", "session-1", 50)).unwrap().to, Status::Running);

    let mut stop = ev("dsh", "Stop", "session-1", 60);
    stop.status = Some("completed".into());
    stop.message = Some("接入完成".into());
    assert_eq!(e.apply(&stop).unwrap().to, Status::Done);

    let snap = e.snapshot(70);
    assert_eq!(snap.len(), 1);
    assert_eq!(snap[0].tool_name, "DSH");
    assert_eq!(snap[0].host, None);
    assert_eq!(snap[0].project.as_deref(), Some("multi-agent-board"));
    assert_eq!(snap[0].title, "把 dsh 接入看板");
    assert_eq!(snap[0].message.as_deref(), Some("接入完成"));
    assert_eq!(snap[0].jump, "app");

    let s = e.session("dsh:session-1").unwrap();
    assert_eq!(
        e.adapter("dsh").unwrap().jump(s),
        JumpTarget::ActivateApp { bundle: "com.deepseek.dsh".into() }
    );
}

#[test]
fn dsh_cli_in_terminal_and_aborted_turn() {
    let mut e = Engine::default();
    let mut start = ev("dsh", "TurnStart", "session-2", 1);
    start.env = HostEnv {
        bundle: Some("com.googlecode.iterm2".into()),
        entry: Some("headless".into()),
        ..Default::default()
    };
    assert_eq!(e.apply(&start).unwrap().to, Status::Running);

    let mut title = ev("dsh", "SessionTitle", "session-2", 2);
    title.prompt = Some("检查测试日志".into());
    assert!(e.apply(&title).is_none());

    let v = &e.snapshot(3)[0];
    assert_eq!(v.tool_name, "DSH");
    assert_eq!(v.host.as_deref(), Some("iTerm"));
    assert_eq!(v.title, "检查测试日志");
    assert_eq!(v.jump, "app");

    let mut abort = ev("dsh", "Stop", "session-2", 4);
    abort.status = Some("aborted".into());
    assert_eq!(e.apply(&abort).unwrap().to, Status::Idle);
    assert!(e.snapshot(5).is_empty());
}

#[test]
fn dsh_patch_install_preserves_user_yaml_and_uninstalls_cleanly() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = Ctx { home: dir.path().into(), board_home: dir.path().join(".agent-board") };
    let engine = Engine::default();
    let dsh = engine.adapter("dsh").unwrap();
    let patch_path = dsh.config_path(&ctx);
    std::fs::create_dir_all(patch_path.parent().unwrap()).unwrap();

    // Case 1: existing YAML entries with comments and !!js tags are preserved verbatim.
    let user_yaml = "# Custom user patch\n- id: my-plugin\n  config:\n    dir: !!js dshHomePath('custom')\n";
    std::fs::write(&patch_path, user_yaml).unwrap();

    dsh.connect(&ctx).unwrap();
    dsh.connect(&ctx).unwrap(); // idempotent
    assert!(dsh.is_connected(&ctx));
    assert!(ctx.board_home.join("dsh-plugin/index.mjs").exists());
    assert!(ctx.board_home.join("dsh-plugin/package.json").exists());

    let installed = std::fs::read_to_string(&patch_path).unwrap();
    assert!(installed.contains("!!js dshHomePath('custom')"));
    assert_eq!(installed.matches("# >>> agent-board-hook").count(), 1);

    dsh.disconnect(&ctx).unwrap();
    assert!(!dsh.is_connected(&ctx));
    assert_eq!(std::fs::read_to_string(&patch_path).unwrap(), user_yaml);

    // Case 2: empty [] template with comments round-trips cleanly.
    let empty_template = "# Your patch layer\n[]\n";
    std::fs::write(&patch_path, empty_template).unwrap();
    dsh.connect(&ctx).unwrap();
    let after_empty = std::fs::read_to_string(&patch_path).unwrap();
    assert!(!after_empty.contains("[]"));
    assert!(after_empty.contains("# Your patch layer"));
    assert!(after_empty.contains("- insert:"));

    dsh.disconnect(&ctx).unwrap();
    assert_eq!(std::fs::read_to_string(&patch_path).unwrap(), empty_template);
}

#[test]
fn codex_note_disappears_once_hooks_are_trusted() {
    let dir = tempfile::tempdir().unwrap();
    let codex = dir.path().join(".codex");
    std::fs::create_dir_all(&codex).unwrap();
    let ctx = Ctx { home: dir.path().into(), board_home: dir.path().join(".agent-board") };
    let all = adapters::all();
    let a = all.iter().find(|a| a.id() == "codex").unwrap();
    a.connect(&ctx).unwrap();
    assert!(a.setup_note(&ctx).is_some(), "untrusted right after connecting");

    let hooks = a.config_path(&ctx);
    let mut toml = String::from("model = \"x\"\n\n");
    for (ev, g, h) in crate::hookfile::our_positions(&hooks) {
        let snake: String = ev.chars().enumerate().flat_map(|(i, c)| {
            let lower = c.to_ascii_lowercase();
            if c.is_ascii_uppercase() && i > 0 { vec!['_', lower] } else { vec![lower] }
        }).collect();
        toml += &format!("[hooks.state.\"{}:{snake}:{g}:{h}\"]\ntrusted_hash = \"sha256:00\"\n\n", hooks.display());
    }
    // One hook still untrusted: the note stays.
    let partial = toml.replacen("[hooks.state.", "[other.", 1);
    std::fs::write(codex.join("config.toml"), &partial).unwrap();
    assert!(a.setup_note(&ctx).is_some());

    std::fs::write(codex.join("config.toml"), &toml).unwrap();
    assert!(a.setup_note(&ctx).is_none(), "all hooks trusted");
}

#[test]
fn project_name_resolves_repo_root() {
    use crate::model::project_name;
    let tmp = tempfile::tempdir().unwrap();
    let repo = tmp.path().join("shop-app");
    std::fs::create_dir_all(repo.join(".git/worktrees/feat")).unwrap();
    std::fs::create_dir_all(repo.join("server/src")).unwrap();
    let wt = tmp.path().join("wt-feat");
    std::fs::create_dir_all(wt.join("pkg")).unwrap();
    std::fs::write(wt.join(".git"), format!("gitdir: {}\n", repo.join(".git/worktrees/feat").display())).unwrap();
    let plain = tmp.path().join("scratch/notes");
    std::fs::create_dir_all(&plain).unwrap();

    let s = |p: &std::path::Path| p.to_string_lossy().into_owned();
    assert_eq!(project_name(&s(&repo)).as_deref(), Some("shop-app"));
    assert_eq!(project_name(&s(&repo.join("server/src"))).as_deref(), Some("shop-app"));
    assert_eq!(project_name(&s(&wt.join("pkg"))).as_deref(), Some("shop-app"));
    assert_eq!(project_name(&s(&plain)).as_deref(), Some("notes"));
}

#[test]
fn project_stays_on_repo_when_agent_cds_into_subdir() {
    let tmp = tempfile::tempdir().unwrap();
    // No `.git` at all (e.g. a plain pnpm monorepo): the start dir still wins.
    let repo = tmp.path().join("shop-app");
    std::fs::create_dir_all(repo.join("server")).unwrap();
    let mut e = Engine::default();
    let mut a = ev("claude", "UserPromptSubmit", "s1", 1);
    a.cwd = Some(repo.to_string_lossy().into_owned());
    e.apply(&a);
    let mut b = ev("claude", "PreToolUse", "s1", 2);
    b.cwd = Some(repo.join("server").to_string_lossy().into_owned());
    e.apply(&b);
    assert_eq!(e.snapshot(3)[0].project.as_deref(), Some("shop-app"));
}

#[test]
fn codex_thread_origins() {
    use crate::adapters::codex::{classify, Codex};
    use crate::model::Kind;
    let spawn = json!({"source": r#"{"subagent":{"thread_spawn":{"parent_thread_id":"p1","depth":1,"agent_nickname":"Cicero"}}}"#});
    let o = classify(&spawn);
    assert_eq!((o.kind, o.label.as_deref(), o.parent_sid.as_deref()), (Kind::Subagent, Some("Cicero"), Some("p1")));
    let guardian = classify(&json!({"source": r#"{"subagent":{"other":"guardian"}}"#}));
    assert_eq!((guardian.kind, guardian.label.as_deref()), (Kind::Subagent, Some("审批审核")));
    assert_eq!(classify(&json!({"source": "exec", "thread_source": "user"})).kind, Kind::Scripted);
    assert_eq!(classify(&json!({"source": "vscode", "thread_source": "automation"})).kind, Kind::Background);
    assert_eq!(classify(&json!({"source": "vscode", "thread_source": "user"})).kind, Kind::Main);

    // Against a real database file, through the engine.
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("state_5.sqlite");
    let ok = std::process::Command::new("sqlite3")
        .arg(&db)
        .arg(
            "create table threads (id text primary key, source text, thread_source text, agent_nickname text, agent_role text);
             insert into threads values ('aa-01', 'vscode', 'user', null, null);
             insert into threads values ('aa-02', '{\"subagent\":{\"thread_spawn\":{\"parent_thread_id\":\"aa-01\",\"agent_nickname\":\"Gibbs\"}}}', null, 'Gibbs', null);",
        )
        .status()
        .unwrap();
    assert!(ok.success());
    let mut e = Engine::new(vec![Box::new(Codex { state_db: Some(db) })]);
    let mut p = ev("codex", "UserPromptSubmit", "aa-01", 1);
    p.prompt = Some("修复登录".into());
    e.apply(&p);
    e.apply(&ev("codex", "UserPromptSubmit", "aa-02", 2));
    // Not saved and no transcript: a background job.
    let mut bg = ev("codex", "UserPromptSubmit", "bb-03", 3);
    bg.transcript = Some(false);
    e.apply(&bg);
    // Not saved yet, has a transcript: undecided until the grace period passes.
    let mut young = ev("codex", "UserPromptSubmit", "cc-04", 4);
    young.transcript = Some(true);
    e.apply(&young);
    assert!(e.session("codex:cc-04").unwrap().origin.is_none());
    e.apply(&ev("codex", "PostToolUse", "cc-04", 30_000));

    let snap = e.snapshot(30_001);
    let by = |sid: &str| snap.iter().find(|v| v.key == format!("codex:{sid}")).unwrap();
    assert_eq!(by("aa-01").kind, Kind::Main);
    assert_eq!(by("aa-02").kind, Kind::Subagent);
    assert_eq!(by("aa-02").kind_label.as_deref(), Some("Gibbs"));
    assert_eq!(by("aa-02").parent_title.as_deref(), Some("修复登录"));
    assert_eq!(by("bb-03").kind, Kind::Background);
    assert_eq!(by("cc-04").kind, Kind::Background);
}

#[test]
fn claude_sdk_is_scripted_and_subagent_waits_are_named() {
    use crate::model::Kind;
    let mut e = Engine::default();
    let mut a = ev("claude", "UserPromptSubmit", "sdk1", 1);
    a.env.entry = Some("sdk-ts".into());
    e.apply(&a);
    let mut b = ev("claude", "UserPromptSubmit", "s9", 1);
    b.env.entry = Some("cli".into());
    e.apply(&b);
    let mut ask = ev("claude", "PermissionRequest", "s9", 2);
    ask.agent_id = Some("a1".into());
    ask.agent_type = Some("Explore".into());
    e.apply(&ask);
    let snap = e.snapshot(3);
    let by = |k: &str| snap.iter().find(|v| v.key == k).unwrap();
    assert_eq!(by("claude:sdk1").kind, Kind::Scripted);
    assert_eq!(by("claude:s9").kind, Kind::Main);
    assert_eq!(by("claude:s9").waiting_agent.as_deref(), Some("Explore"));
    e.apply(&ev("claude", "PostToolUse", "s9", 4));
    assert_eq!(e.snapshot(5).iter().find(|v| v.key == "claude:s9").unwrap().waiting_agent, None);
}
