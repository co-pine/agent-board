import type { Settings, Snapshot } from "./types";
import { mockApi } from "./mock";

const inTauri = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

async function invoke<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  const { invoke } = await import("@tauri-apps/api/core");
  return invoke<T>(cmd, args);
}

async function listen<T>(event: string, cb: (payload: T) => void): Promise<() => void> {
  const { listen } = await import("@tauri-apps/api/event");
  return listen<T>(event, (e) => cb(e.payload));
}

const tauriApi = {
  snapshot: () => invoke<Snapshot>("get_snapshot"),
  onSnapshot: (cb: (s: Snapshot) => void) => listen<Snapshot>("snapshot", cb),
  onPanelShown: (cb: () => void) => listen<null>("panel-shown", cb),
  onPanelHidden: (cb: () => void) => listen<null>("panel-hidden", cb),
  jump: (key: string) => invoke<void>("jump", { key }),
  dismiss: (key: string) => invoke<void>("dismiss", { key }),
  clearDone: () => invoke<void>("clear_done"),
  connect: (id: string) => invoke<void>("connect_tool", { id }),
  disconnect: (id: string) => invoke<void>("disconnect_tool", { id }),
  revealConfig: (id: string) => invoke<void>("reveal_config", { id }),
  updateSettings: (settings: Settings) => invoke<void>("update_settings", { settings }),
  setShortcutPaused: (paused: boolean) => invoke<void>("set_shortcut_paused", { paused }),
  testNotification: () => invoke<void>("test_notification"),
  getAutostart: () => invoke<boolean>("get_autostart"),
  setAutostart: (enabled: boolean) => invoke<boolean>("set_autostart", { enabled }),
  openBoard: () => invoke<void>("open_board"),
  hidePanel: () => invoke<void>("hide_panel"),
  quit: () => invoke<void>("quit"),
};

export type Api = typeof tauriApi;
export const api: Api = inTauri ? tauriApi : mockApi;
export const isMock = !inTauri;
