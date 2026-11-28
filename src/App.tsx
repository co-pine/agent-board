import { useEffect, useMemo, useState } from "react";
import { Board } from "./components/Board";
import { DevBar } from "./components/DevBar";
import { Panel } from "./components/Panel";
import { ToolIcons } from "./components/ToolAvatar";
import { api, isMock } from "./lib/api";
import { useBoard } from "./lib/useBoard";

type TauriWindow = { __TAURI_INTERNALS__?: { metadata?: { currentWindow?: { label?: string } } } };

/** In the app the window decides the view (its label); in the browser preview, the URL hash. */
/** `?shot` in the browser preview: hide dev tools for clean screenshots. */
const SHOT = new URLSearchParams(location.search).has("shot");

const route = (): "board" | "panel" => {
  const label = (window as TauriWindow).__TAURI_INTERNALS__?.metadata?.currentWindow?.label;
  return (label ?? location.hash.replace("#", "")) === "board" ? "board" : "panel";
};

export function App() {
  const { snap, now, groups } = useBoard();
  const [view, setView] = useState(route);

  useEffect(() => {
    const on = () => setView(route());
    window.addEventListener("hashchange", on);
    return () => window.removeEventListener("hashchange", on);
  }, []);

  useEffect(() => {
    document.documentElement.dataset.view = view;
    document.documentElement.dataset.host = isMock ? "browser" : "app";
  }, [view]);

  useEffect(() => {
    // The menu-bar panel starts hidden; keep animations paused whenever it is.
    if (isMock || view !== "panel") return;
    const root = document.documentElement;
    root.dataset.paused = "";
    const offs: Promise<() => void>[] = [
      api.onPanelShown(() => delete root.dataset.paused),
      api.onPanelHidden(() => (root.dataset.paused = "")),
    ];
    return () => offs.forEach((p) => p.then((u) => u()));
  }, [view]);

  const icons = useMemo(() => Object.fromEntries((snap?.tools ?? []).map((t) => [t.id, t.icon])), [snap?.tools]);

  if (!snap) return null;
  return (
    <ToolIcons.Provider value={icons}>
      {view === "board" ? <Board snap={snap} now={now} groups={groups} /> : <Panel snap={snap} now={now} groups={groups} />}
      {isMock && !SHOT && <DevBar view={view} />}
    </ToolIcons.Provider>
  );
}
