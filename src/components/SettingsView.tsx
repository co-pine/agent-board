import { ChevronLeft, FileCog, Loader2, LogOut, ShieldCheck, X } from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { api } from "../lib/api";
import type { SessionKind, Settings, Snapshot, ToolView } from "../lib/types";
import { Toggle } from "./Controls";
import { ShortcutRecorder } from "./ShortcutRecorder";
import { ToolAvatar } from "./ToolAvatar";

function capsLine(t: ToolView) {
  const waiting = t.caps.waiting === "exact" ? "准确提醒等你处理" : "等你处理靠推断";
  const jump = t.caps.jump === "session" ? "可跳到会话" : t.caps.jump === "window" ? "可跳到项目窗口" : "可切到所在 app";
  return `${waiting} · ${jump}`;
}

const SIDE_KINDS: { kind: SessionKind; label: string; hint: string }[] = [
  { kind: "subagent", label: "子任务", hint: "Codex 派生的子 agent 和审批审核员" },
  { kind: "background", label: "后台任务", hint: "agent 自己启动的，比如 Codex 的自动化和建议生成" },
  { kind: "scripted", label: "脚本调用", hint: "由脚本或其他 agent 启动，比如 codex exec、claude -p" },
];

function ToolRow({ t }: { t: ToolView }) {
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [justConnected, setJustConnected] = useState(false);

  const run = async (connect: boolean) => {
    setBusy(true);
    setError(null);
    try {
      await (connect ? api.connect(t.id) : api.disconnect(t.id));
      setJustConnected(connect);
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  };

  const state = t.connected ? "已连接" : t.detected ? "未连接" : "未检测到";
  return (
    <div className="tool">
      <div className="tool-main">
        <ToolAvatar tool={t.id} name={t.name} size={30} dim={!t.connected} />
        <div className="tool-text">
          <div className="tool-name">
            {t.name}
            <span className={`tool-state${t.connected ? " is-on" : ""}`}>{state}</span>
          </div>
          <div className="tool-caps">{capsLine(t)}</div>
        </div>
        <div className="tool-actions">
          {t.connected && (
            <button className="icon-btn" title={`查看配置文件 ${t.config_path}`} aria-label="查看配置文件" onClick={() => api.revealConfig(t.id)}>
              <FileCog size={14} strokeWidth={1.75} />
            </button>
          )}
          <button className={`btn${t.connected ? "" : " btn-primary"}`} disabled={busy} onClick={() => run(!t.connected)}>
            {busy && <Loader2 size={13} className="spin" />}
            {t.connected ? "断开" : "连接"}
          </button>
        </div>
      </div>
      {t.connected && t.setup_note && (
        <div className={`note${justConnected ? " note-fresh" : ""}`}>{t.setup_note}</div>
      )}
      {error && <div className="note note-error">{error}</div>}
    </div>
  );
}

export function SettingsView({ snap, onBack, closeIcon }: { snap: Snapshot; onBack?: () => void; closeIcon?: boolean }) {
  const [autostart, setAutostartState] = useState(false);
  useEffect(() => {
    api.getAutostart().then(setAutostartState).catch(() => {});
  }, []);

  const s = snap.settings;
  const set = (patch: Partial<Settings>) => api.updateSettings({ ...s, ...patch });
  const setShortcut = useCallback((shortcut: string) => api.updateSettings({ ...snap.settings, shortcut }), [snap.settings]);

  return (
    <div className="settings">
      {onBack && (
        <header className="sub-head">
          {!closeIcon && (
            <button className="icon-btn" onClick={onBack} aria-label="返回">
              <ChevronLeft size={16} strokeWidth={2} />
            </button>
          )}
          <h2>设置</h2>
          {closeIcon && (
            <button className="icon-btn push-right" onClick={onBack} aria-label="关闭">
              <X size={15} strokeWidth={2} />
            </button>
          )}
        </header>
      )}
      <div className="settings-scroll">
        <section>
          <h3>工具接入</h3>
          <p className="section-hint">连接后会在工具的配置里加几条只读的状态回调，原配置会先备份，断开时原样移除。</p>
          <div className="group">
            {snap.tools.map((t) => (
              <ToolRow key={t.id} t={t} />
            ))}
          </div>
        </section>

        <section>
          <h3>显示</h3>
          <div className="group">
            {SIDE_KINDS.map(({ kind, label, hint }) => {
              const hidden = s.hidden_kinds ?? [];
              return (
                <Toggle
                  key={kind}
                  label={`显示${label}`}
                  hint={hint}
                  checked={!hidden.includes(kind)}
                  onChange={(v) => set({ hidden_kinds: v ? hidden.filter((k) => k !== kind) : [...hidden, kind] })}
                />
              );
            })}
          </div>
          <p className="section-hint after-group">这些不是你自己开的会话。隐藏后不在看板上显示，也不会发通知。</p>
        </section>

        <section>
          <h3>通知</h3>
          <div className="group">
            <Toggle label="有会话在等你时提醒" checked={s.notify_waiting} onChange={(v) => set({ notify_waiting: v })} />
            <Toggle label="会话完成时提醒" checked={s.notify_done} onChange={(v) => set({ notify_done: v })} />
            <Toggle
              label="推断出的等待也提醒"
              hint="Cursor 不会告诉我们它在等你，只能根据一段时间没有动静来推断，可能误报"
              checked={s.notify_guess}
              disabled={!s.notify_waiting}
              onChange={(v) => set({ notify_guess: v })}
            />
            <Toggle label="提示音" checked={s.notify_sound} onChange={(v) => set({ notify_sound: v })} />
            <Toggle
              label="正在用对应 app 时不提醒"
              hint="比如你正在 iTerm 里，就不提醒 iTerm 里的 Claude Code"
              checked={s.quiet_when_focused}
              onChange={(v) => set({ quiet_when_focused: v })}
            />
            <Toggle label="勿扰" hint="暂停所有通知，看板照常更新" checked={s.do_not_disturb} onChange={(v) => set({ do_not_disturb: v })} />
          </div>
          <p className="section-hint after-group">
            点通知会直接跳到对应会话。确认这里的提醒正常后，可以关掉各 agent 自带的通知，避免重复。
            <button className="link inline" onClick={() => api.testNotification()}>
              发一条测试通知
            </button>
          </p>
        </section>

        <section>
          <h3>快捷键</h3>
          <div className="group">
            <ShortcutRecorder value={s.shortcut ?? ""} onChange={setShortcut} />
          </div>
        </section>

        <section>
          <h3>通用</h3>
          <div className="group">
            <Toggle
              label="登录时自动启动"
              checked={autostart}
              onChange={(v) => api.setAutostart(v).then(setAutostartState).catch(() => {})}
            />
          </div>
          <button className="btn btn-quiet quit" onClick={() => api.quit()}>
            <LogOut size={13} strokeWidth={1.75} />
            退出 Agent Board
          </button>
        </section>

        <p className="footnote">
          <ShieldCheck size={13} strokeWidth={1.75} />
          Agent Board 只接收各工具主动发出的状态事件，不读取账号凭证，也不会替你批准或发送任何内容。</p>
        <p className="version">Agent Board v{__APP_VERSION__}</p>
      </div>
    </div>
  );
}
