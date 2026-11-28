import { PlugZap, Settings2, X } from "lucide-react";
import { useState } from "react";
import { api } from "../lib/api";
import { jumpLabel, statusTime } from "../lib/format";
import type { SessionView, Snapshot } from "../lib/types";
import type { Groups } from "../lib/useBoard";
import { JumpIcon, SessionMeta } from "./SessionRow";
import { SettingsView } from "./SettingsView";
import { StatusMark } from "./StatusMark";
import { ToolAvatar } from "./ToolAvatar";

function Card({ s, now }: { s: SessionView; now: number }) {
  const canJump = s.jump !== "none";
  return (
    <article
      className={`card card-${s.status}${s.guessed ? " card-guess" : ""}${canJump ? " is-link" : ""}`}
      onClick={() => canJump && api.jump(s.key)}
      title={canJump ? jumpLabel(s) : undefined}
    >
      <div className="card-top">
        <ToolAvatar tool={s.tool} name={s.tool_name} size={26} dim={s.status === "done"} />
        <div className="card-head">
          <h3 className="card-title">{s.title}</h3>
          <div className="card-meta">
            <SessionMeta s={s} />
          </div>
        </div>
      </div>
      {s.message && <p className="card-msg">{s.message}</p>}
      <div className="card-foot">
        <span className="card-time">
          <StatusMark s={s} size={12} />
          {statusTime(s, now)}
        </span>
        <span className="card-actions" onClick={(e) => e.stopPropagation()}>
          {s.status === "done" && (
            <button className="icon-btn icon-btn-sm" onClick={() => api.dismiss(s.key)} aria-label="从看板移除" title="从看板移除">
              <X size={13} strokeWidth={2} />
            </button>
          )}
          {canJump && (
            <button className="open-btn" onClick={() => api.jump(s.key)} title={jumpLabel(s)}>
              <JumpIcon s={s} size={12} />
              打开
            </button>
          )}
        </span>
      </div>
    </article>
  );
}

const COLUMNS = [
  { key: "waiting", title: "等你处理", empty: "没有需要你处理的会话" },
  { key: "running", title: "运行中", empty: "没有正在运行的会话" },
  { key: "done", title: "已完成", empty: "最近 24 小时没有完成的会话" },
] as const;

export function Board({ snap, now, groups }: { snap: Snapshot; now: number; groups: Groups }) {
  const [showSettings, setShowSettings] = useState(false);
  const connected = snap.tools.some((t) => t.connected);

  return (
    <div className="board">
      <header className="board-head" data-tauri-drag-region>
        <h1 data-tauri-drag-region>Agent Board</h1>
        <div className="board-summary" data-tauri-drag-region>
          <span className={`summary-chip${groups.waitingExact > 0 ? " is-hot" : ""}`}>
            <i className="stat-dot stat-waiting" />
            {groups.waiting.length} 等你
          </span>
          <span className="summary-chip">
            <i className="stat-dot stat-running" />
            {groups.running.length} 运行中
          </span>
          <span className="summary-chip">
            <i className="stat-dot stat-done" />
            {groups.done.length} 已完成
          </span>
        </div>
        <button
          className={`icon-btn${showSettings ? " is-on" : ""}`}
          onClick={() => setShowSettings((v) => !v)}
          aria-label="设置"
          title="设置"
        >
          <Settings2 size={16} strokeWidth={1.75} />
        </button>
      </header>

      <div className="board-body">
        {!connected ? (
          <div className="empty board-empty">
            <span className="empty-icon">
              <PlugZap size={20} strokeWidth={1.75} />
            </span>
            <p className="empty-title">还没有连接任何工具</p>
            <p className="empty-text">在设置里连接 Claude、Codex、Cursor 或 DSH，它们的 agent 会按状态出现在这里。</p>
            <button className="btn btn-primary" onClick={() => setShowSettings(true)}>
              连接工具
            </button>
          </div>
        ) : (
          <div className="columns">
            {COLUMNS.map((c) => {
              const items = groups[c.key];
              return (
                <section key={c.key} className={`column column-${c.key}`}>
                  <header className="column-head">
                    <StatusMark s={{ status: c.key, guessed: false }} size={14} />
                    <h2>{c.title}</h2>
                    <span className="column-count">{items.length}</span>
                    <span className="spacer" />
                    {c.key === "done" && items.length > 0 && (
                      <button className="link" onClick={() => api.clearDone()}>
                        清空
                      </button>
                    )}
                  </header>
                  <div className="column-list">
                    {items.length === 0 ? (
                      <p className="column-empty">{c.empty}</p>
                    ) : (
                      items.map((s) => <Card key={s.key} s={s} now={now} />)
                    )}
                  </div>
                </section>
              );
            })}
          </div>
        )}
        {showSettings && (
          <>
            <div className="scrim" onClick={() => setShowSettings(false)} />
            <aside className="sheet">
              <SettingsView snap={snap} onBack={() => setShowSettings(false)} closeIcon />
            </aside>
          </>
        )}
      </div>
    </div>
  );
}
