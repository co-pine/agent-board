// Realistic fake data so the UI can be developed in a plain browser (`pnpm dev`).
import type { Api } from "./api";
import type { SessionView, Settings, Snapshot, ToolView } from "./types";

const min = 60_000;
const now = () => Date.now();

function s(p: Partial<SessionView> & Pick<SessionView, "key" | "tool" | "tool_name" | "status" | "title">): SessionView {
  return {
    host: null,
    guessed: false,
    message: null,
    project: null,
    cwd: null,
    started_at: now() - 30 * min,
    status_since: now() - 2 * min,
    last_activity: now() - min,
    jump: "session",
    kind: "main",
    kind_label: null,
    parent_title: null,
    waiting_agent: null,
    ...p,
  };
}

let sessions: SessionView[] = [
  s({
    key: "claude:1", tool: "claude", tool_name: "Claude", status: "waiting",
    title: "把支付回调改成幂等，并补上重试测试", project: "billing-service",
    message: "需要你批准运行：pnpm test --filter billing", status_since: now() - 4 * min,
    waiting_agent: "Explore",
  }),
  s({
    key: "codex:2", tool: "codex", tool_name: "Codex", status: "waiting",
    title: "升级 React Router 到 v7", project: "web-console",
    message: "想执行 git push origin feat/router-v7，需要你确认", status_since: now() - 40_000,
  }),
  s({
    key: "cursor:3", tool: "cursor", tool_name: "Cursor", status: "waiting", guessed: true,
    title: "给设置页加暗色模式", project: "web-console", jump: "window", status_since: now() - 90_000,
  }),
  s({
    key: "claude:4", tool: "claude", tool_name: "Claude Code", host: "iTerm", status: "running",
    title: "排查 CI 里偶发的超时", project: "billing-service", jump: "app", status_since: now() - 7 * min,
  }),
  s({
    key: "codex:5", tool: "codex", tool_name: "Codex", status: "running",
    title: "为导出接口写 OpenAPI 文档", project: "api-gateway", status_since: now() - 18 * min,
  }),
  s({
    key: "codex:5a", tool: "codex", tool_name: "Codex", status: "running",
    title: "核对导出字段和数据库是否一致", project: "api-gateway", status_since: now() - 6 * min,
    kind: "subagent", kind_label: "Gibbs", parent_title: "为导出接口写 OpenAPI 文档",
  }),
  s({
    key: "codex:5b", tool: "codex", tool_name: "Codex", host: "Claude", status: "running",
    title: "用图像生成工具画一张图，然后把生成的 PNG 复制到 assets/scenes", project: "web-console", jump: "app",
    status_since: now() - 50_000, kind: "scripted", kind_label: "codex exec",
  }),
  s({
    key: "claude:6", tool: "claude", tool_name: "Claude", status: "done",
    title: "整理 README 的安装步骤", project: "multi-agent-board",
    message: "已更新安装步骤，并补了 Windows 的说明。", status_since: now() - 12 * min,
  }),
  s({
    key: "cursor:7", tool: "cursor", tool_name: "Cursor", status: "done", jump: "window",
    title: "把按钮组件迁移到新 token", project: "design-system",
    message: "迁移了 14 个组件，2 个需要你确认视觉差异。", status_since: now() - 55 * min,
  }),
  s({
    key: "codex:8", tool: "codex", tool_name: "Codex", status: "done",
    title: "修复登录页在 Safari 下的布局错位", project: "web-console",
    message: "根因是 flex gap 的兼容写法，已修复并加了回归测试。", status_since: now() - 3 * 60 * min,
  }),
  s({
    key: "codex:9", tool: "codex", tool_name: "Codex", status: "done",
    title: "Generate 0 to 3 hyperpersonalized suggestions", project: "web-console",
    message: "[]", status_since: now() - 25 * min, kind: "background", kind_label: "后台",
  }),
];

let tools: ToolView[] = [
  { id: "claude", name: "Claude", detected: true, connected: true, caps: { waiting: "exact", jump: "session" }, setup_note: null, icon: "/__dev/icon/com.anthropic.claudefordesktop", config_path: "~/.claude/settings.json" },
  { id: "codex", name: "Codex", detected: true, connected: true, caps: { waiting: "exact", jump: "session" }, setup_note: "还需在 Codex 里信任一次：命令行输入 /hooks，或在 Codex app 的 设置 › Hooks 中信任", icon: "/__dev/icon/com.openai.codex", config_path: "~/.codex/hooks.json" },
  { id: "cursor", name: "Cursor", detected: true, connected: false, caps: { waiting: "guess", jump: "window" }, setup_note: null, icon: "/__dev/icon/com.todesktop.230313mzl4w4u92", config_path: "~/.cursor/hooks.json" },
  { id: "dsh", name: "DSH", detected: true, connected: true, caps: { waiting: "exact", jump: "app" }, setup_note: null, icon: "/__dev/icon/com.deepseek.dsh", config_path: "~/.dsh/cordis.patch.yml" },
];

let settings: Settings = { notify_waiting: true, notify_done: true, notify_guess: false, do_not_disturb: false, notify_sound: true, quiet_when_focused: true, muted_tools: [], shortcut: "Cmd+L", hidden_kinds: ["subagent", "background", "scripted"] };
let autostart = false;
const listeners = new Set<(s: Snapshot) => void>();

const snap = (): Snapshot => {
  const shown = sessions.filter((x) => !settings.hidden_kinds.includes(x.kind));
  return { now: now(), sessions: shown, hidden: sessions.length - shown.length, tools: [...tools], settings: { ...settings } };
};
const emit = () => listeners.forEach((l) => l(snap()));
const delay = <T,>(v: T) => new Promise<T>((r) => setTimeout(() => r(v), 120));

// Simulate a session finishing now and then, to see live updates.
if (typeof window !== "undefined") {
  setInterval(() => {
    const r = sessions.find((x) => x.status === "running");
    if (!r || Math.random() > 0.3) return;
    sessions = sessions.map((x) =>
      x.key === r.key ? { ...x, status: "done", status_since: now(), message: "已完成，测试全部通过。" } : x,
    );
    emit();
  }, 15_000);
}

export const mockApi: Api = {
  snapshot: () => delay(snap()),
  onSnapshot: async (cb) => {
    listeners.add(cb);
    return () => listeners.delete(cb);
  },
  onPanelShown: async () => () => {},
  onPanelHidden: async () => () => {},
  jump: async (key) => console.info("[mock] jump", key),
  dismiss: async (key) => {
    sessions = sessions.filter((x) => x.key !== key);
    emit();
  },
  clearDone: async () => {
    sessions = sessions.filter((x) => x.status !== "done");
    emit();
  },
  connect: async (id) => {
    await delay(null);
    tools = tools.map((t) => (t.id === id ? { ...t, connected: true } : t));
    emit();
  },
  disconnect: async (id) => {
    tools = tools.map((t) => (t.id === id ? { ...t, connected: false } : t));
    emit();
  },
  revealConfig: async () => {},
  updateSettings: async (next) => {
    settings = next;
    emit();
  },
  setShortcutPaused: async (p) => console.info("[mock] shortcut paused", p),
  testNotification: async () => console.info("[mock] test notification"),
  getAutostart: async () => autostart,
  setAutostart: async (v) => (autostart = v),
  openBoard: async () => {
    location.hash = "board";
  },
  hidePanel: async () => {},
  quit: async () => {},
};

// ---------- dev helpers (browser preview only) ----------
const NEW_TASKS: [string, string, string][] = [
  ["claude", "Claude", "重构通知队列，避免重复推送"],
  ["codex", "Codex", "给 CLI 加 --json 输出"],
  ["cursor", "Cursor", "把表格组件改成虚拟滚动"],
  ["dsh", "DSH", "分析慢查询日志并给出索引建议"],
];
const ASKS = ["需要你批准运行：cargo test --workspace", "想修改 6 个文件，需要你确认", "要访问 api.github.com，是否允许？"];
let seq = 100;
const pick = <T,>(a: T[]) => a[Math.floor(Math.random() * a.length)];

export const mockDev = {
  /** Advance one random session along its lifecycle, or start a new one. */
  step() {
    const running = sessions.filter((x) => x.status === "running");
    const waiting = sessions.filter((x) => x.status === "waiting");
    const r = Math.random();
    if (r < 0.3 || running.length === 0) {
      const [tool, tool_name, title] = pick(NEW_TASKS);
      sessions = [
        s({ key: `${tool}:${++seq}`, tool, tool_name, status: "running", title, project: pick(["billing-service", "web-console", "design-system", "multi-agent-board"]), status_since: now(), jump: tool === "cursor" ? "window" : "session" }),
        ...sessions,
      ];
    } else if (r < 0.6 && running.length) {
      const t = pick(running);
      sessions = sessions.map((x) => (x.key === t.key ? { ...x, status: "waiting", message: pick(ASKS), status_since: now() } : x));
    } else if (r < 0.8 && waiting.length) {
      const t = pick(waiting);
      sessions = sessions.map((x) => (x.key === t.key ? { ...x, status: "running", guessed: false, message: null, status_since: now() } : x));
    } else {
      const t = pick(running);
      sessions = sessions.map((x) => (x.key === t.key ? { ...x, status: "done", message: "已完成，测试全部通过。", status_since: now() } : x));
    }
    emit();
  },
  clearAll() {
    sessions = [];
    emit();
  },
  toggleTools() {
    const any = tools.some((t) => t.connected);
    tools = tools.map((t) => ({ ...t, connected: !any }));
    emit();
  },
};
