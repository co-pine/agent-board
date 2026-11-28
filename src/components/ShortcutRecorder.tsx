import { RotateCcw } from "lucide-react";
import { useEffect, useState } from "react";
import { api } from "../lib/api";

export const DEFAULT_SHORTCUT = "Cmd+L";

const MOD_ORDER = ["Ctrl", "Alt", "Shift", "Cmd"] as const;
const MOD_GLYPH: Record<string, string> = { Ctrl: "⌃", Alt: "⌥", Shift: "⇧", Cmd: "⌘" };
const KEY_GLYPH: Record<string, string> = {
  Up: "↑", Down: "↓", Left: "←", Right: "→", Enter: "↩", Tab: "⇥", Space: "Space",
  Minus: "-", Equal: "=", BracketLeft: "[", BracketRight: "]", Backslash: "\\",
  Semicolon: ";", Quote: "'", Comma: ",", Period: ".", Slash: "/", Backquote: "`",
};

/** "Cmd+Shift+K" → ["⇧", "⌘", "K"] (macOS order). */
export function shortcutGlyphs(accel: string): string[] {
  const parts = accel.split("+").filter(Boolean);
  const mods = MOD_ORDER.filter((m) => parts.includes(m)).map((m) => MOD_GLYPH[m]);
  const key = parts.find((p) => !(MOD_ORDER as readonly string[]).includes(p));
  return key ? [...mods, KEY_GLYPH[key] ?? key] : mods;
}

/** KeyboardEvent.code → accelerator key name, layout-independent. Null for keys we don't bind. */
function keyName(code: string): string | null {
  let m;
  if ((m = /^Key([A-Z])$/.exec(code))) return m[1];
  if ((m = /^Digit(\d)$/.exec(code))) return m[1];
  if (/^F([1-9]|1[0-9]|20)$/.test(code)) return code;
  if ((m = /^Arrow(Up|Down|Left|Right)$/.exec(code))) return m[1];
  if (code in KEY_GLYPH) return code;
  return null;
}

/** Click, then press a combo. Esc cancels, ⌫ turns the shortcut off. */
export function ShortcutRecorder({ value, onChange }: { value: string; onChange: (v: string) => Promise<void> }) {
  const [recording, setRecording] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [hint, setHint] = useState<string | null>(null);

  useEffect(() => {
    if (!recording) return;
    // While recording, the current hotkey must reach us instead of toggling the panel.
    api.setShortcutPaused(true).catch(() => {});
    const commit = (next: string) => {
      setRecording(false);
      onChange(next)
        .then(() => setError(null))
        .catch((e) => setError(String(e)));
    };
    const onKey = (e: KeyboardEvent) => {
      // Capture phase on document: runs before the panel's own shortcuts.
      e.preventDefault();
      e.stopPropagation();
      const plain = !e.metaKey && !e.ctrlKey && !e.altKey && !e.shiftKey;
      if (e.key === "Escape" && plain) return setRecording(false);
      if ((e.key === "Backspace" || e.key === "Delete") && plain) return commit("");
      const key = keyName(e.code);
      if (!key) return; // a bare modifier: keep waiting for the key
      if (!e.metaKey && !e.ctrlKey && !e.altKey) {
        setHint("需要至少包含 ⌘、⌃ 或 ⌥ 中的一个");
        return;
      }
      const mods = [e.ctrlKey && "Ctrl", e.altKey && "Alt", e.shiftKey && "Shift", e.metaKey && "Cmd"].filter(Boolean);
      commit([...mods, key].join("+"));
    };
    document.addEventListener("keydown", onKey, true);
    return () => {
      document.removeEventListener("keydown", onKey, true);
      api.setShortcutPaused(false).catch(() => {});
      setHint(null);
    };
  }, [recording, onChange]);

  const glyphs = shortcutGlyphs(value);
  return (
    <div className="shortcut-row">
      <span className="toggle-text">
        <span className="toggle-label">打开 / 收起面板</span>
        <span className="toggle-hint">
          {error ? <span className="danger">{error}</span> : recording ? hint ?? "按下新的组合键 · esc 取消 · ⌫ 关闭快捷键" : "在任何 app 里都能用"}
        </span>
      </span>
      {value !== DEFAULT_SHORTCUT && !recording && (
        <button className="icon-btn icon-btn-sm" title={`恢复默认（${shortcutGlyphs(DEFAULT_SHORTCUT).join("")}）`} onClick={() => onChange(DEFAULT_SHORTCUT).then(() => setError(null)).catch((e) => setError(String(e)))}>
          <RotateCcw size={12} strokeWidth={2} />
        </button>
      )}
      <button
        className={`shortcut${recording ? " is-recording" : ""}`}
        onClick={() => setRecording((r) => !r)}
        onBlur={() => setRecording(false)}
        aria-label="修改快捷键"
      >
        {recording ? (
          <span className="shortcut-wait">请按键…</span>
        ) : glyphs.length ? (
          glyphs.map((g, i) => <kbd key={i}>{g}</kbd>)
        ) : (
          <span className="shortcut-off">未设置</span>
        )}
      </button>
    </div>
  );
}
