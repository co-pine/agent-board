export type Status = "running" | "waiting" | "done" | "idle";
export type JumpPrecision = "session" | "window" | "app" | "none";

export interface SessionView {
  key: string;
  tool: string;
  tool_name: string;
  host: string | null;
  status: Status;
  guessed: boolean;
  title: string;
  message: string | null;
  project: string | null;
  cwd: string | null;
  started_at: number;
  status_since: number;
  last_activity: number;
  jump: JumpPrecision;
  /** Who started it: you (main), another session (subagent), the tool itself (background), a script (scripted). */
  kind: SessionKind;
  kind_label: string | null;
  parent_title: string | null;
  /** A subagent inside this session is the one waiting for you. */
  waiting_agent: string | null;
}

export type SessionKind = "main" | "subagent" | "background" | "scripted";

export interface ToolView {
  id: string;
  name: string;
  detected: boolean;
  connected: boolean;
  caps: { waiting: "exact" | "guess"; jump: JumpPrecision };
  setup_note: string | null;
  config_path: string;
  /** data: URL (app) or dev URL (browser preview) of the real app icon. */
  icon?: string | null;
}

export interface Settings {
  notify_waiting: boolean;
  notify_done: boolean;
  notify_guess: boolean;
  do_not_disturb: boolean;
  notify_sound: boolean;
  quiet_when_focused: boolean;
  muted_tools: string[];
  /** Global hotkey that toggles the panel, e.g. "Cmd+L". Empty = off. */
  shortcut: string;
  /** Session kinds kept off the board (and silent). Default: all but main. */
  hidden_kinds: SessionKind[];
}

export interface Snapshot {
  now: number;
  sessions: SessionView[];
  /** How many sessions were left out because their kind is hidden. */
  hidden: number;
  tools: ToolView[];
  settings: Settings;
}

export type Filter = "all" | "waiting" | "running" | "done";
