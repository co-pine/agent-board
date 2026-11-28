import type { JumpPrecision, SessionView } from "./types";

/** "刚刚" · "4 分钟" · "1 小时 20 分" · "3 小时" */
export function duration(ms: number): string {
  const m = Math.floor(ms / 60_000);
  if (m < 1) return "刚刚";
  if (m < 60) return `${m} 分钟`;
  const h = Math.floor(m / 60);
  const rest = m % 60;
  if (h < 3 && rest > 0) return `${h} 小时 ${rest} 分`;
  return `${h} 小时`;
}

/** Time label next to a session: how long it has been in its current state. */
export function statusTime(s: SessionView, now: number): string {
  const d = duration(now - s.status_since);
  switch (s.status) {
    case "waiting":
      return d === "刚刚" ? "刚刚" : `等了 ${d}`;
    case "running":
      return d === "刚刚" ? "刚开始" : `已运行 ${d}`;
    case "done":
      return d === "刚刚" ? "刚刚完成" : `${d}前`;
    default:
      return d;
  }
}

export function jumpLabel(s: SessionView): string {
  const p: JumpPrecision = s.jump;
  if (p === "session") return `在 ${s.tool_name} 中打开这个会话`;
  if (p === "window") return `打开 ${s.project ?? "项目"} 的 ${s.tool_name} 窗口`;
  if (p === "app") return `切到 ${s.host ?? s.tool_name}`;
  return "无法跳转";
}
