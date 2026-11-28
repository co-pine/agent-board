import { AppWindow, ArrowUpRight, Braces, CircleDashed, CornerDownLeft, GitBranch, MessageSquare, SquareTerminal, X } from "lucide-react";
import { forwardRef } from "react";
import { jumpLabel, statusTime } from "../lib/format";
import type { SessionView } from "../lib/types";
import { ProjectTag } from "./ProjectTag";
import { ToolAvatar } from "./ToolAvatar";

interface Props {
  s: SessionView;
  now: number;
  selected: boolean;
  leaving?: boolean;
  /** Another project is being hovered: fade this row back. */
  muted?: boolean;
  onProject?: (name: string) => void;
  onProjectHover?: (name: string | null) => void;
  onJump: () => void;
  onDismiss: () => void;
  onHover: () => void;
}

export const JumpIcon = ({ s, size = 14 }: { s: SessionView; size?: number }) =>
  s.jump === "session" ? (
    <MessageSquare size={size} strokeWidth={1.75} />
  ) : s.jump === "window" ? (
    <AppWindow size={size} strokeWidth={1.75} />
  ) : (
    <ArrowUpRight size={size} strokeWidth={1.75} />
  );

/** Agent apps (Claude, Codex, Cursor, DSH…) spawn the CLI themselves; terminals/editors just host it. */
const AGENT_HOSTS = new Set(["Claude", "Codex", "Cursor", "DSH"]);

const hostTitle = (tool: string, host: string) =>
  AGENT_HOSTS.has(host) ? `由 ${host} 调用的 ${tool}` : `${tool} 运行在 ${host}`;

const KIND = {
  subagent: { word: "子任务", Icon: GitBranch },
  background: { word: "后台", Icon: CircleDashed },
  scripted: { word: "脚本", Icon: Braces },
} as const;

function kindTitle(s: SessionView): string {
  switch (s.kind) {
    case "subagent":
      return s.parent_title ? `「${s.parent_title}」派生的子任务` : `${s.tool_name} 派生的子任务`;
    case "background":
      return `${s.tool_name} 自己在后台启动的任务，不是你开的会话`;
    case "scripted":
      return `由脚本或其他 agent 启动${s.kind_label ? `（${s.kind_label}）` : ""}，不是你直接开的会话`;
    default:
      return "";
  }
}

/** Marks sessions you didn't start yourself: subagents, background jobs, scripted runs. */
export function KindBadge({ s }: { s: SessionView }) {
  if (s.kind === "main") return null;
  const { word, Icon } = KIND[s.kind];
  const extra = s.kind_label && s.kind_label !== word ? s.kind_label : null;
  return (
    <span className={`kind kind-${s.kind}`} title={kindTitle(s)}>
      <Icon size={10.5} strokeWidth={2.25} />
      {word}
      {extra && <span className="kind-extra">· {extra}</span>}
    </span>
  );
}

/** Project tag + host (for CLI sessions). The tool itself is shown by its icon. */
export function SessionMeta({
  s,
  onProject,
  onProjectHover,
}: {
  s: SessionView;
  onProject?: (name: string) => void;
  onProjectHover?: (name: string | null) => void;
}) {
  return (
    <>
      <KindBadge s={s} />
      {s.project && <ProjectTag name={s.project} onPick={onProject} onHover={onProjectHover} />}
      {s.host && (
        <span className="host" title={hostTitle(s.tool_name, s.host)}>
          <SquareTerminal size={11} strokeWidth={2} />
          {s.host}
        </span>
      )}
      {!s.project && !s.host && <span className="row-meta-text">{s.tool_name}</span>}
      {s.guessed && <span className="chip chip-guess">推断</span>}
      {s.status === "waiting" && s.waiting_agent && (
        <span className="chip chip-guess" title={`是这个会话里的子任务 ${s.waiting_agent} 在等你`}>
          子任务 {s.waiting_agent} 在等
        </span>
      )}
    </>
  );
}

export const SessionRow = forwardRef<HTMLDivElement, Props>(function SessionRow(
  { s, now, selected, leaving, muted, onProject, onProjectHover, onJump, onDismiss, onHover },
  ref,
) {
  const showMessage = s.message && (s.status === "waiting" || s.status === "done");
  const canJump = s.jump !== "none";
  return (
    <div className={`collapse${leaving ? " is-leaving" : ""}`}>
      <div
        ref={ref}
        role="option"
        aria-selected={selected}
        className={`row row-${s.status}${s.guessed ? " row-guess" : ""}${muted ? " is-muted" : ""}`}
        onClick={onJump}
        onMouseMove={onHover}
        title={canJump ? jumpLabel(s) : undefined}
      >
        <ToolAvatar tool={s.tool} name={s.tool_name} status={s} dim={s.status === "done"} />
        <div className="row-body">
          <div className="row-line">
            <span className="row-title">{s.title}</span>
            <span className="row-end">
              <span className="row-time">{statusTime(s, now)}</span>
            <span className="row-actions" onClick={(e) => e.stopPropagation()}>
              {s.status === "done" && (
                <button className="icon-btn icon-btn-sm" onClick={onDismiss} aria-label="从列表移除" title="从列表移除  ⌘⌫">
                  <X size={13} strokeWidth={2} />
                </button>
              )}
              {canJump && (
                <button className="open-btn" onClick={onJump} aria-label={jumpLabel(s)} title={jumpLabel(s)}>
                  <JumpIcon s={s} size={12} />
                  打开
                  <CornerDownLeft size={11} strokeWidth={2} className="open-key" />
                </button>
              )}
            </span>
            </span>
          </div>
          <div className="row-meta">
            <SessionMeta s={s} onProject={onProject} onProjectHover={onProjectHover} />
          </div>
          {showMessage && <div className="row-msg">{s.message}</div>}
        </div>
      </div>
    </div>
  );
});
