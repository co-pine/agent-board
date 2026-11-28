mod diagnostics;
mod platform;
mod settings;

use board_core::adapters::Ctx;
use board_core::engine::{Engine, SessionView};
use board_core::eventlog::EventLog;
use board_core::model::{JumpTarget, Status, Transition};
use diagnostics::{Diagnostics, Event as DiagnosticEvent};
use board_core::{board_home, now_ms};
use serde::Serialize;
use settings::Settings;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tauri::image::Image;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder, WindowEvent};
use tauri_plugin_notification::NotificationExt;
use tauri_plugin_positioner::{Position, WindowExt};

const EVENTS_FILE: &str = "events.jsonl";

struct Core {
    engine: Engine,
    log: EventLog,
    diagnostics: Arc<Diagnostics>,
    cursor_waits: HashMap<String, Instant>,
    settings: Settings,
    ctx: Ctx,
    tools: Vec<ToolView>,
    panel_hidden_at: Option<Instant>,
    /// Notification id → session key, so a click on a notification can jump to its session.
    notified: std::collections::HashMap<i32, String>,
    next_notification_id: i32,
}

type Shared = Arc<Mutex<Core>>;

#[derive(Clone, Serialize)]
struct ToolView {
    id: &'static str,
    name: &'static str,
    detected: bool,
    connected: bool,
    caps: board_core::adapters::Caps,
    setup_note: Option<&'static str>,
    config_path: String,
    /// data: URL of the tool's real app icon, when the app is installed.
    icon: Option<String>,
}

#[derive(Serialize)]
struct Snapshot {
    now: u64,
    sessions: Vec<SessionView>,
    /// Sessions left out because their kind is hidden in settings.
    hidden: usize,
    tools: Vec<ToolView>,
    settings: Settings,
}

impl Core {
    fn refresh_tools(&mut self) {
        self.tools = self
            .engine
            .adapters()
            .iter()
            .map(|a| ToolView {
                id: a.id(),
                name: a.name(),
                detected: a.detect(&self.ctx),
                connected: a.is_connected(&self.ctx),
                caps: a.caps(),
                setup_note: a.setup_note(&self.ctx),
                config_path: a.config_path(&self.ctx).display().to_string(),
                icon: tool_icon(a.id(), &self.ctx.board_home),
            })
            .collect();
    }

    fn snapshot(&self) -> Snapshot {
        let now = now_ms();
        let (sessions, hidden): (Vec<_>, Vec<_>) = self
            .engine
            .snapshot(now)
            .into_iter()
            .partition(|v| !self.settings.hidden_kinds.contains(&v.kind));
        Snapshot {
            now,
            sessions,
            hidden: hidden.len(),
            tools: self.tools.clone(),
            settings: self.settings.clone(),
        }
    }

    /// Read new hook events. Returns status changes for notifications.
    fn pump(&mut self, live: bool) -> Vec<Transition> {
        let mut transitions = Vec::new();
        for event in self.log.read_new() {
            let cursor_key = event.sid.as_deref()
                .filter(|sid| live && event.tool == "cursor" && !sid.is_empty())
                .map(|sid| format!("cursor:{sid}"));
            transitions.extend(self.engine.apply(&event));
            if let Some(key) = cursor_key.filter(|key| self.cursor_waits.contains_key(key)) {
                let outcome = match self.engine.session(&key).map(|s| (s.status, s.guessed)) {
                    Some((Status::Waiting, true)) => continue,
                    Some((Status::Running, _)) if event.event == "beforeSubmitPrompt" => "new_prompt",
                    Some((Status::Running, _)) => "activity",
                    Some((Status::Done, _)) => "finished",
                    None => "closed",
                    _ => "other_status",
                };
                self.resolve_cursor_wait(&key, outcome);
            }
        }
        transitions.extend(self.tick(live));
        transitions
    }

    fn tick(&mut self, live: bool) -> Vec<Transition> {
        let now = now_ms();
        let transitions = self.engine.tick(now);
        if live {
            for transition in &transitions {
                if !transition.key.starts_with("cursor:") {
                    continue;
                }
                if transition.guessed && transition.to == Status::Waiting {
                    if let Some(session) = self.engine.session(&transition.key) {
                        self.cursor_waits.insert(transition.key.clone(), Instant::now());
                        self.diagnostics.record(DiagnosticEvent::CursorWaitInferred {
                            quiet_ms: now.saturating_sub(session.last_activity),
                        });
                    }
                } else if transition.from == Status::Waiting && transition.to == Status::Idle {
                    self.resolve_cursor_wait(&transition.key, "stale");
                }
            }
        }
        transitions
    }

    fn resolve_cursor_wait(&mut self, key: &str, outcome: &'static str) {
        if let Some(started) = self.cursor_waits.remove(key) {
            self.diagnostics.record(DiagnosticEvent::CursorWaitResolved {
                outcome,
                waited_ms: elapsed_ms(started),
            });
        }
    }

    fn jump_target(&self, key: &str) -> Result<(&'static str, JumpTarget), &'static str> {
        let session = self.engine.session(key).ok_or("会话已结束")?;
        let adapter = self.engine.adapter(&session.tool).ok_or("未知工具")?;
        Ok((adapter.id(), adapter.jump(session)))
    }
}

fn shared(app: &AppHandle) -> Shared {
    app.state::<Shared>().inner().clone()
}

/// After any state change: notify, push the new snapshot to windows, update the tray.
fn publish(app: &AppHandle, core: &mut Core, transitions: &[Transition]) {
    for t in transitions {
        notify(app, core, t);
    }
    let snap = core.snapshot();
    let waiting = snap.sessions.iter().filter(|s| s.status == Status::Waiting && !s.guessed).count();
    if let Some(tray) = app.tray_by_id("main") {
        let _ = tray.set_title(if waiting > 0 { Some(format!("{waiting}")) } else { None::<String> });
        let _ = tray.set_tooltip(Some(if waiting > 0 {
            format!("Agent Board · {waiting} 个在等你")
        } else {
            "Agent Board".to_string()
        }));
    }
    let _ = app.emit("snapshot", &snap);
}

fn notify(app: &AppHandle, core: &mut Core, t: &Transition) {
    let kind = match t.to {
        Status::Waiting => "waiting",
        Status::Done if matches!(t.from, Status::Running | Status::Waiting) => "done",
        _ => return,
    };
    let s = &core.settings;
    let Some(session) = core.engine.session(&t.key) else { return };
    let tool = core.engine.adapter(&session.tool).map(|adapter| adapter.id());
    let diagnostics = Arc::clone(&core.diagnostics);
    let record = |outcome| diagnostics.record(DiagnosticEvent::NotificationDecision {
        kind, tool, guessed: t.guessed, outcome,
    });
    let hidden_kind = s.hidden_kinds.contains(&session.origin.clone().unwrap_or_default().kind);
    let suppressed = if s.do_not_disturb {
        Some("do_not_disturb")
    } else if hidden_kind {
        Some("hidden_kind")
    } else if s.muted_tools.contains(&session.tool) {
        Some("muted_tool")
    } else if (t.to == Status::Waiting && !s.notify_waiting) || (t.to == Status::Done && !s.notify_done) {
        Some("disabled")
    } else if t.guessed && !s.notify_guess {
        Some("inferred_disabled")
    } else if s.quiet_when_focused
        && session.env.bundle.is_some()
        && platform::frontmost_bundle().as_deref() == session.env.bundle.as_deref()
    {
        Some("already_focused")
    } else {
        None
    };
    if let Some(reason) = suppressed {
        record(reason);
        return;
    }
    let v = core.engine.view(session);
    let title = match (t.to, t.guessed) {
        (Status::Waiting, false) => format!("{} 在等你", v.tool_name),
        (Status::Waiting, true) => format!("{} 可能在等你", v.tool_name),
        _ => format!("{} 完成了", v.tool_name),
    };
    // Lead with what the agent needs from you; then which session it is.
    let context = match &v.project {
        Some(p) => format!("{} · {p}", v.title),
        None => v.title.clone(),
    };
    let ask = v.message.as_deref().map(str::trim).filter(|m| !m.is_empty() && t.to == Status::Waiting);
    let body = match ask {
        Some(m) => format!("{}\n{context}", m.lines().next().unwrap_or(m)),
        None => context,
    };
    let sound = s.notify_sound;
    let id = core.next_notification_id;
    core.next_notification_id = id.wrapping_add(1).max(1);
    if core.notified.len() > 200 {
        core.notified.clear();
    }
    core.notified.insert(id, t.key.clone());
    record(show_notification(app, id, title, body, sound));
}

fn show_notification(app: &AppHandle, id: i32, title: String, body: String, sound: bool) -> &'static str {
    let mut n = app.notification().builder().id(id).title(title).body(body);
    if sound {
        n = n.sound("NSUserNotificationDefaultSoundName");
    }
    if n.show().is_ok() { "show_accepted" } else { "show_failed" }
}

/// Id reserved for the test notification: clicking it opens the panel.
const TEST_NOTIFICATION_ID: i32 = 0;

fn on_notification_click(app: &AppHandle, id: i32) {
    if id == TEST_NOTIFICATION_ID {
        let shown = app.get_webview_window("panel").is_some_and(|p| p.is_visible().unwrap_or(false));
        if !shown {
            toggle_panel(app, "test_notification");
        }
        return;
    }
    let started = Instant::now();
    let (diagnostics, target) = {
        let core = shared(app);
        let core = core.lock().unwrap();
        let target = core.notified.get(&id)
            .ok_or("会话已结束")
            .and_then(|key| core.jump_target(key));
        (Arc::clone(&core.diagnostics), target)
    };
    let _ = jump_with_diagnostics(&diagnostics, "notification", target, started);
}

fn jump_with_diagnostics(
    diagnostics: &Diagnostics,
    source: &'static str,
    target: Result<(&'static str, JumpTarget), &'static str>,
    started: Instant,
) -> Result<(), String> {
    let (tool, target, outcome, result) = match target {
        Ok((tool, target)) => {
            let result = platform::jump(&target);
            let outcome = if result.is_ok() { "open_accepted" } else { "open_failed" };
            (Some(tool), Some(target.precision()), outcome, result)
        }
        Err(err) => (None, None, "unavailable", Err(err.into())),
    };
    diagnostics.record(DiagnosticEvent::SessionJump {
        source, tool, target, outcome, elapsed_ms: elapsed_ms(started),
    });
    result
}

fn elapsed_ms(started: Instant) -> u64 {
    started.elapsed().as_millis() as u64
}

#[tauri::command]
fn test_notification(state: tauri::State<Shared>, app: AppHandle) {
    let sound = state.lock().unwrap().settings.notify_sound;
    let outcome = show_notification(&app, TEST_NOTIFICATION_ID, "Agent Board 通知正常".into(), "之后 agent 等你或完成时会这样提醒你。点这条会打开面板。".into(), sound);
    state.lock().unwrap().diagnostics.record(DiagnosticEvent::NotificationDecision {
        kind: "test", tool: None, guessed: false, outcome,
    });
}

fn hide_panel_window(app: &AppHandle) {
    if let Some(p) = app.get_webview_window("panel") {
        let _ = p.hide();
        // Lets the page pause animations: a hidden webview should cost nothing.
        let _ = p.emit("panel-hidden", ());
    }
}

fn toggle_panel(app: &AppHandle, source: &'static str) {
    let started = Instant::now();
    let core = shared(app);
    let record = |outcome, used_fallback_position| {
        core.lock().unwrap().diagnostics.record(DiagnosticEvent::PanelOpen {
            source, outcome, used_fallback_position, elapsed_ms: elapsed_ms(started),
        });
    };
    let Some(panel) = app.get_webview_window("panel") else {
        record("window_missing", false);
        return;
    };
    if panel.is_visible().unwrap_or(false) {
        hide_panel_window(app);
        return;
    }
    // A tray click first blurs (and hides) the open panel; don't reopen it right away.
    if core.lock().unwrap().panel_hidden_at.is_some_and(|t| t.elapsed() < Duration::from_millis(250)) {
        record("recently_hidden", false);
        return;
    }
    let used_fallback_position = panel.move_window(Position::TrayBottomCenter).is_err();
    if used_fallback_position {
        // Opened by the hotkey before the tray was ever clicked: the positioner
        // doesn't know where the tray is yet, so place it under the icon ourselves.
        place_under_tray(app, &panel);
    }
    let shown = panel.show().is_ok();
    let focused = panel.set_focus().is_ok();
    let emitted = panel.emit("panel-shown", ()).is_ok();
    let outcome = match (shown, focused, emitted) {
        (false, _, _) => "show_failed",
        (_, false, _) => "focus_failed",
        (_, _, false) => "event_failed",
        _ => "shown",
    };
    record(outcome, used_fallback_position);
}

fn open_board_window(app: &AppHandle) {
    #[cfg(target_os = "macos")]
    let _ = app.set_activation_policy(tauri::ActivationPolicy::Regular);
    if let Some(w) = app.get_webview_window("board") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
        return;
    }
    // The page picks the board view from the window label; a `#board` in this path
    // would be escaped into the file name and load the wrong page (or none).
    let builder = WebviewWindowBuilder::new(app, "board", WebviewUrl::App("index.html".into()))
        .title("Agent Board")
        .inner_size(1120.0, 720.0)
        .min_inner_size(760.0, 480.0);
    #[cfg(target_os = "macos")]
    let builder = builder.title_bar_style(tauri::TitleBarStyle::Overlay).hidden_title(true);
    if let Ok(w) = builder.build() {
        let handle = app.clone();
        w.on_window_event(move |e| {
            if let WindowEvent::Destroyed = e {
                // Back to a menu-bar-only app once the board closes.
                #[cfg(target_os = "macos")]
                let _ = handle.set_activation_policy(tauri::ActivationPolicy::Accessory);
                #[cfg(not(target_os = "macos"))]
                let _ = &handle;
            }
        });
    }
}

// ---- commands ---------------------------------------------------------------

#[tauri::command]
fn get_snapshot(state: tauri::State<Shared>) -> Snapshot {
    let started = Instant::now();
    let mut core = state.lock().unwrap();
    let lock_wait_ms = elapsed_ms(started);
    let refresh_started = Instant::now();
    core.refresh_tools();
    let tool_refresh_ms = elapsed_ms(refresh_started);
    let snapshot_started = Instant::now();
    let snapshot = core.snapshot();
    core.diagnostics.record(DiagnosticEvent::SnapshotRead {
        lock_wait_ms,
        tool_refresh_ms,
        snapshot_ms: elapsed_ms(snapshot_started),
        sessions: snapshot.sessions.len(),
    });
    snapshot
}

#[tauri::command]
fn jump(app: AppHandle, state: tauri::State<Shared>, key: String) -> Result<(), String> {
    let started = Instant::now();
    let (diagnostics, target) = {
        let core = state.lock().unwrap();
        (Arc::clone(&core.diagnostics), core.jump_target(&key))
    };
    jump_with_diagnostics(&diagnostics, "board", target, started)?;
    hide_panel_window(&app);
    Ok(())
}

#[tauri::command]
fn dismiss(app: AppHandle, state: tauri::State<Shared>, key: String) {
    let mut core = state.lock().unwrap();
    core.engine.dismiss(&key);
    publish(&app, &mut core, &[]);
}

#[tauri::command]
fn clear_done(app: AppHandle, state: tauri::State<Shared>) {
    let mut core = state.lock().unwrap();
    core.engine.clear_done();
    publish(&app, &mut core, &[]);
}

#[tauri::command]
fn connect_tool(app: AppHandle, state: tauri::State<Shared>, id: String) -> Result<(), String> {
    change_tool_connection(&app, &state, &id, true)
}

#[tauri::command]
fn disconnect_tool(app: AppHandle, state: tauri::State<Shared>, id: String) -> Result<(), String> {
    change_tool_connection(&app, &state, &id, false)
}

fn change_tool_connection(app: &AppHandle, state: &Shared, id: &str, connect: bool) -> Result<(), String> {
    let started = Instant::now();
    let mut core = state.lock().unwrap();
    let adapter = core.engine.adapter(id);
    let tool = adapter.map(|adapter| adapter.id());
    let result = (|| {
        if connect {
            platform::install_hook_binary(&core.ctx.hook_bin()).map_err(|err| ("hook_install_failed", err))?;
        }
        let adapter = adapter.ok_or_else(|| ("unknown_tool", "未知工具".to_string()))?;
        if connect {
            adapter.connect(&core.ctx).map_err(|err| ("config_failed", format!("写入配置失败：{err}")))?;
        } else {
            adapter.disconnect(&core.ctx).map_err(|err| ("config_failed", format!("修改配置失败：{err}")))?;
        }
        Ok(())
    })();
    if result.is_ok() {
        core.refresh_tools();
        publish(app, &mut core, &[]);
    }
    core.diagnostics.record(DiagnosticEvent::ToolConnection {
        operation: if connect { "connect" } else { "disconnect" },
        tool,
        outcome: result.as_ref().map_or_else(|(outcome, _)| *outcome, |_| "ok"),
        elapsed_ms: elapsed_ms(started),
    });
    result.map_err(|(_, err)| err)
}

#[tauri::command]
fn reveal_config(state: tauri::State<Shared>, id: String) {
    let core = state.lock().unwrap();
    if let Some(a) = core.engine.adapter(&id) {
        platform::reveal(&a.config_path(&core.ctx));
    }
}

fn place_under_tray(app: &AppHandle, panel: &tauri::WebviewWindow) {
    let Some(rect) = app.tray_by_id("main").and_then(|t| t.rect().ok().flatten()) else { return };
    let scale = panel.scale_factor().unwrap_or(1.0);
    let pos = rect.position.to_physical::<i32>(scale);
    let size = rect.size.to_physical::<i32>(scale);
    let width = panel.outer_size().map(|s| s.width as i32).unwrap_or(0);
    let _ = panel.set_position(tauri::PhysicalPosition::new(pos.x + size.width / 2 - width / 2, pos.y + size.height));
}

/// (Re)register the panel hotkey. Empty string = no hotkey.
fn apply_shortcut(app: &AppHandle, accel: &str) -> Result<(), String> {
    use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut};
    let gs = app.global_shortcut();
    let _ = gs.unregister_all();
    if accel.trim().is_empty() {
        return Ok(());
    }
    let shortcut: Shortcut = accel.parse().map_err(|e| format!("快捷键格式不对：{e}"))?;
    gs.register(shortcut).map_err(|_| format!("{accel} 注册失败，可能已被其它 app 占用"))
}

/// Pause the hotkey while the settings page records a new one, so pressing the
/// current combo reaches the recorder instead of toggling the panel.
#[tauri::command]
fn set_shortcut_paused(app: AppHandle, state: tauri::State<Shared>, paused: bool) -> Result<(), String> {
    if paused {
        use tauri_plugin_global_shortcut::GlobalShortcutExt;
        let _ = app.global_shortcut().unregister_all();
        Ok(())
    } else {
        let accel = state.lock().unwrap().settings.shortcut.clone();
        apply_shortcut(&app, &accel)
    }
}

#[tauri::command]
fn update_settings(app: AppHandle, state: tauri::State<Shared>, settings: Settings) -> Result<(), String> {
    let mut core = state.lock().unwrap();
    if settings.shortcut != core.settings.shortcut {
        if let Err(e) = apply_shortcut(&app, &settings.shortcut) {
            let _ = apply_shortcut(&app, &core.settings.shortcut);
            return Err(e);
        }
    }
    settings.save().map_err(|e| e.to_string())?;
    core.settings = settings;
    publish(&app, &mut core, &[]);
    Ok(())
}

#[tauri::command]
fn set_autostart(app: AppHandle, enabled: bool) -> Result<bool, String> {
    use tauri_plugin_autostart::ManagerExt;
    let m = app.autolaunch();
    if enabled { m.enable() } else { m.disable() }.map_err(|e| e.to_string())?;
    m.is_enabled().map_err(|e| e.to_string())
}

#[tauri::command]
fn get_autostart(app: AppHandle) -> bool {
    use tauri_plugin_autostart::ManagerExt;
    app.autolaunch().is_enabled().unwrap_or(false)
}

#[tauri::command]
fn open_board(app: AppHandle) {
    hide_panel_window(&app);
    open_board_window(&app);
}

#[tauri::command]
fn hide_panel(app: AppHandle) {
    hide_panel_window(&app);
}

#[tauri::command]
fn quit(app: AppHandle) {
    app.exit(0);
}

// ---- startup ----------------------------------------------------------------

fn start_watching(app: &AppHandle, core: Shared, dir: std::path::PathBuf) -> notify::Result<notify::RecommendedWatcher> {
    use notify::{RecursiveMode, Watcher};
    let handle = app.clone();
    let mut watcher = notify::recommended_watcher(move |res: notify::Result<notify::Event>| {
        let Ok(ev) = res else { return };
        if !ev.paths.iter().any(|p| p.file_name().is_some_and(|n| n == EVENTS_FILE)) {
            return;
        }
        let mut c = core.lock().unwrap();
        let transitions = c.pump(true);
        publish(&handle, &mut c, &transitions);
    })?;
    watcher.watch(&dir, RecursiveMode::NonRecursive)?;
    Ok(watcher)
}

/// Time-based rules (guessed waiting, stale sessions). Cheap: idles unless something runs.
fn start_ticker(app: &AppHandle, core: Shared) {
    let handle = app.clone();
    std::thread::spawn(move || loop {
        std::thread::sleep(Duration::from_secs(5));
        let mut c = core.lock().unwrap();
        if !c.engine.needs_tick() {
            continue;
        }
        let transitions = c.tick(true);
        if !transitions.is_empty() {
            publish(&handle, &mut c, &transitions);
        }
    });
}

pub fn run() {
    let started = Instant::now();
    let home = board_home();
    let _ = std::fs::create_dir_all(&home);
    let events_path = home.join(EVENTS_FILE);
    if !events_path.exists() {
        let _ = std::fs::write(&events_path, "");
    }

    let ctx = Ctx { home: dirs_home(), board_home: home.clone() };
    let mut log = EventLog::new(events_path);
    let _ = log.compact(now_ms().saturating_sub(48 * 3_600_000), 5 * 1024 * 1024);
    let mut core = Core {
        engine: Engine::default(),
        log,
        diagnostics: Arc::new(Diagnostics::new(&home)),
        cursor_waits: HashMap::new(),
        settings: Settings::load(),
        ctx,
        tools: vec![],
        panel_hidden_at: None,
        notified: Default::default(),
        next_notification_id: 1,
    };
    // Replay history silently: no notifications for things that happened while we were closed.
    core.pump(false);
    core.refresh_tools();
    if core.tools.iter().any(|t| t.connected) {
        // Keep the installed hook and adapter assets in sync with this app version.
        let _ = platform::install_hook_binary(&core.ctx.hook_bin());
        for a in core.engine.adapters() {
            if a.is_connected(&core.ctx) {
                let _ = a.sync_assets(&core.ctx);
            }
        }
    }
    let core: Shared = Arc::new(Mutex::new(core));

    tauri::Builder::default()
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_positioner::init())
        .plugin(tauri_plugin_autostart::init(tauri_plugin_autostart::MacosLauncher::LaunchAgent, None))
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, _shortcut, event| {
                    if event.state() == tauri_plugin_global_shortcut::ShortcutState::Pressed {
                        toggle_panel(app, "shortcut");
                    }
                })
                .build(),
        )
        .manage(core.clone())
        .invoke_handler(tauri::generate_handler![
            get_snapshot,
            jump,
            dismiss,
            clear_done,
            connect_tool,
            disconnect_tool,
            reveal_config,
            update_settings,
            set_shortcut_paused,
            test_notification,
            set_autostart,
            get_autostart,
            open_board,
            hide_panel,
            quit
        ])
        .setup(move |app| {
            #[cfg(target_os = "macos")]
            app.set_activation_policy(tauri::ActivationPolicy::Accessory);

            let handle = app.handle().clone();
            let open_item = MenuItem::with_id(app, "board", "打开看板", true, None::<&str>)?;
            let quit_item = MenuItem::with_id(app, "quit", "退出 Agent Board", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&open_item, &PredefinedMenuItem::separator(app)?, &quit_item])?;
            TrayIconBuilder::with_id("main")
                .icon(Image::from_bytes(include_bytes!("../icons/tray@2x.png"))?)
                .icon_as_template(true)
                .tooltip("Agent Board")
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, e| match e.id().as_ref() {
                    "board" => open_board_window(app),
                    "quit" => app.exit(0),
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    tauri_plugin_positioner::on_tray_event(tray.app_handle(), &event);
                    if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } =
                        event
                    {
                        toggle_panel(tray.app_handle(), "tray");
                    }
                })
                .build(app)?;

            if let Some(panel) = app.get_webview_window("panel") {
                let h = handle.clone();
                panel.on_window_event(move |e| {
                    if let WindowEvent::Focused(false) = e {
                        hide_panel_window(&h);
                        shared(&h).lock().unwrap().panel_hidden_at = Some(Instant::now());
                    }
                });
            }

            let watcher = start_watching(&handle, core.clone(), home.clone())?;
            app.manage(Mutex::new(watcher));
            start_ticker(&handle, core.clone());
            {
                let h = handle.clone();
                let _ = app.notification().on_action(move |performed| {
                    if let Some(n) = performed.notification() {
                        on_notification_click(&h, n.id());
                    }
                });
            }
            let accel = core.lock().unwrap().settings.shortcut.clone();
            let shortcut = match apply_shortcut(&handle, &accel) {
                Ok(()) if accel.trim().is_empty() => "disabled",
                Ok(()) => "registered",
                Err(err) => {
                    eprintln!("[agent-board] {err}");
                    "registration_failed"
                }
            };
            let mut core = core.lock().unwrap();
            publish(&handle, &mut core, &[]);
            core.diagnostics.record(DiagnosticEvent::AppStarted {
                app_version: env!("CARGO_PKG_VERSION"),
                elapsed_ms: elapsed_ms(started),
                connected_tools: core.tools.iter().filter(|tool| tool.connected).count(),
                shortcut,
            });
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("failed to run Agent Board");
}

fn dirs_home() -> std::path::PathBuf {
    std::env::var_os("HOME").map(Into::into).unwrap_or_default()
}

/// App bundle whose icon represents each tool in the UI.
fn tool_bundle(id: &str) -> Option<&'static str> {
    Some(match id {
        "claude" => "com.anthropic.claudefordesktop",
        "codex" => "com.openai.codex",
        "cursor" => "com.todesktop.230313mzl4w4u92",
        "dsh" => "com.deepseek.dsh",
        _ => return None,
    })
}

fn tool_icon(id: &str, board_home: &std::path::Path) -> Option<String> {
    use std::collections::HashMap;
    use std::sync::OnceLock;
    static CACHE: OnceLock<Mutex<HashMap<String, Option<String>>>> = OnceLock::new();
    let cache = CACHE.get_or_init(Default::default);
    if let Some(hit) = cache.lock().unwrap().get(id) {
        return hit.clone();
    }
    let url = tool_bundle(id)
        .and_then(|b| platform::app_icon_png(b, &board_home.join("icons")))
        .map(|png| format!("data:image/png;base64,{}", base64(&png)));
    cache.lock().unwrap().insert(id.to_string(), url.clone());
    url
}

fn base64(bytes: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for c in bytes.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..4 {
            if i <= c.len() {
                out.push(T[(n >> (18 - 6 * i) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}
