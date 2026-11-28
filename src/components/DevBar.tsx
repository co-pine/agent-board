import { useEffect, useState } from "react";
import { mockDev } from "../lib/mock";

type Theme = "auto" | "light" | "dark";
const THEME_KEY = "agent-board.dev-theme";

function readTheme(): Theme {
  try {
    return (localStorage.getItem(THEME_KEY) as Theme) || "auto";
  } catch {
    return "auto";
  }
}

/** Floating dev controls, rendered only in the browser preview (mock data). */
export function DevBar({ view }: { view: "panel" | "board" }) {
  const [theme, setTheme] = useState<Theme>(readTheme);
  useEffect(() => {
    const root = document.documentElement;
    if (theme === "auto") delete root.dataset.theme;
    else root.dataset.theme = theme;
    try {
      localStorage.setItem(THEME_KEY, theme);
    } catch {
      /* ignore */
    }
  }, [theme]);

  return (
    <div className="devbar" role="toolbar" aria-label="开发工具">
      <span className="devbar-tag">DEV</span>
      <div className="devbar-group">
        {(["panel", "board"] as const).map((v) => (
          <button key={v} className={view === v ? "is-on" : ""} onClick={() => (location.hash = v)}>
            {v === "panel" ? "面板" : "看板"}
          </button>
        ))}
      </div>
      <div className="devbar-group">
        {(["auto", "light", "dark"] as Theme[]).map((t) => (
          <button key={t} className={theme === t ? "is-on" : ""} onClick={() => setTheme(t)}>
            {t === "auto" ? "跟随" : t === "light" ? "浅色" : "深色"}
          </button>
        ))}
      </div>
      <div className="devbar-group">
        <button onClick={() => mockDev.step()}>模拟事件</button>
        <button onClick={() => mockDev.clearAll()}>清空</button>
        <button onClick={() => mockDev.toggleTools()}>切换连接</button>
      </div>
    </div>
  );
}
