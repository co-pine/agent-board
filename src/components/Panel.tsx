import { ChevronRight, Columns3, Inbox, PlugZap, Search, Settings2, Sparkles, X } from "lucide-react";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { api } from "../lib/api";
import type { Filter, SessionView, Snapshot, Status } from "../lib/types";
import { filtered, type Groups } from "../lib/useBoard";
import { Segmented } from "./Controls";
import { SessionRow } from "./SessionRow";
import { SettingsView } from "./SettingsView";
import { ToolAvatar } from "./ToolAvatar";

function headline(g: Groups): { text: string; tone: string } {
  if (g.waitingExact > 0) return { text: `${g.waitingExact} 个会话在等你`, tone: "waiting" };
  if (g.waiting.length > 0) return { text: `${g.waiting.length} 个会话可能在等你`, tone: "waiting" };
  if (g.running.length > 0) return { text: `${g.running.length} 个会话正在运行`, tone: "running" };
  if (g.done.length > 0) return { text: "都处理完了", tone: "done" };
  return { text: "现在很安静", tone: "idle" };
}

const SECTION: Record<string, string> = { waiting: "等你处理", running: "运行中", done: "已完成" };
const LEAVE_MS = 200;

const COLLAPSE_KEY = "agent-board.collapsed";
function loadCollapsed(): Status[] {
  try {
    return JSON.parse(localStorage.getItem(COLLAPSE_KEY) ?? "[]");
  } catch {
    return [];
  }
}

function matches(s: SessionView, q: string) {
  if (!q) return true;
  const hay = [s.title, s.project, s.tool_name, s.host, s.message].filter(Boolean).join(" ").toLowerCase();
  return q
    .toLowerCase()
    .split(/\s+/)
    .every((w) => hay.includes(w));
}

export function Panel({ snap, now, groups }: { snap: Snapshot; now: number; groups: Groups }) {
  const [view, setView] = useState<"list" | "settings">("list");
  const [filter, setFilter] = useState<Filter>("all");
  // -1 = no row highlighted. Arrows, hover or typing a search pick one.
  const [sel, setSel] = useState(-1);
  // Search keeps keyboard focus invisibly; it only looks focused once used.
  const [armed, setArmed] = useState(false);
  const [query, setQuery] = useState("");
  const [collapsed, setCollapsed] = useState<Status[]>(loadCollapsed);
  const [hoverProject, setHoverProject] = useState<string | null>(null);
  const [leaving, setLeaving] = useState<Set<string>>(new Set());
  const rows = useRef<(HTMLDivElement | null)[]>([]);
  const searchRef = useRef<HTMLInputElement>(null);

  const all = useMemo(() => filtered(groups, filter).filter((s) => matches(s, query.trim())), [groups, filter, query]);
  // Sections only collapse in the "all" view, and never while searching.
  const isCollapsed = (st: Status) => filter === "all" && !query && collapsed.includes(st);
  const list = useMemo(() => all.filter((s) => !isCollapsed(s.status)), [all, collapsed, filter, query]); // eslint-disable-line react-hooks/exhaustive-deps
  const connected = snap.tools.filter((t) => t.connected);
  const head = headline(groups);

  useEffect(() => setSel((i) => Math.min(i, list.length - 1)), [list.length]);
  // The hovered tag may have been re-rendered away without a mouseleave.
  useEffect(() => setHoverProject(null), [query, filter]);
  useEffect(() => {
    try {
      localStorage.setItem(COLLAPSE_KEY, JSON.stringify(collapsed));
    } catch {
      /* storage unavailable: collapse state just won't persist */
    }
  }, [collapsed]);

  useEffect(() => {
    // Each time the panel opens, start from the most urgent session.
    let off: (() => void) | undefined;
    let alive = true;
    api
      .onPanelShown(() => {
        setSel(-1);
        setArmed(false);
        setView("list");
        setQuery("");
        // The panel is key on show: put the caret in search so typing just works.
        requestAnimationFrame(() => searchRef.current?.focus());
      })
      .then((u) => (alive ? (off = u) : u()));
    return () => {
      alive = false;
      off?.();
    };
  }, []);

  useEffect(() => {
    if (view === "list") searchRef.current?.focus();
  }, [view]);

  const jump = useCallback((s: SessionView) => api.jump(s.key).catch((e) => console.warn(e)), []);

  const dismiss = useCallback((keys: string[], commit: () => Promise<void>) => {
    setLeaving((prev) => new Set([...prev, ...keys]));
    setTimeout(() => {
      commit().finally(() =>
        setLeaving((prev) => {
          const next = new Set(prev);
          keys.forEach((k) => next.delete(k));
          return next;
        }),
      );
    }, LEAVE_MS);
  }, []);

  const toggleSection = (st: Status) =>
    setCollapsed((c) => (c.includes(st) ? c.filter((x) => x !== st) : [...c, st]));

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      // Let an input method (e.g. pinyin) finish composing; its Enter/Esc are not ours.
      if (e.isComposing || e.keyCode === 229) return;
      const input = searchRef.current;
      const inInput = !!input && e.target === input;
      if (e.key === "Escape") {
        if (view === "settings") setView("list");
        else if (query) {
          setQuery("");
          setSel(-1);
        }
        else api.hidePanel();
        return;
      }
      if (e.metaKey && e.key === ",") {
        e.preventDefault();
        setView("settings");
        return;
      }
      if (view !== "list") return;
      if (e.metaKey && e.key === "f") {
        e.preventDefault();
        input?.focus();
        input?.select();
        setArmed(true);
      } else if (e.metaKey && ["1", "2", "3", "4"].includes(e.key)) {
        e.preventDefault();
        setFilter((["all", "waiting", "running", "done"] as Filter[])[Number(e.key) - 1]);
        setSel(-1);
      } else if (e.metaKey && (e.key === "Backspace" || e.key === "Delete")) {
        e.preventDefault();
        if (list[sel]?.status === "done") {
          const key = list[sel].key;
          dismiss([key], () => api.dismiss(key));
        }
      } else if (e.key === "ArrowDown" || e.key === "ArrowUp") {
        e.preventDefault();
        setSel((i) => {
          const n = i < 0 ? 0 : e.key === "ArrowDown" ? Math.min(list.length - 1, i + 1) : Math.max(0, i - 1);
          rows.current[n]?.scrollIntoView({ block: "nearest", behavior: "smooth" });
          return n;
        });
      } else if (e.key === "Enter" && list[sel]) {
        e.preventDefault();
        jump(list[sel]);
      } else if (!inInput && input && !e.metaKey && !e.ctrlKey && (e.key.length === 1 || e.key === "Backspace")) {
        // Focus moved elsewhere (a click): pull it back so this keystroke lands in search.
        input.focus();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [view, list, sel, jump, query, dismiss]);

  if (view === "settings") {
    return (
      <div className="panel">
        <div className="view-in">
          <SettingsView snap={snap} onBack={() => setView("list")} />
        </div>
      </div>
    );
  }

  // Render: walk the filtered list, emitting a section header whenever status changes.
  const sections: { status: Status; items: SessionView[] }[] = [];
  for (const s of all) {
    const last = sections[sections.length - 1];
    if (last && last.status === s.status) last.items.push(s);
    else sections.push({ status: s.status, items: [s] });
  }
  let idx = -1;

  return (
    <div className="panel">
      <header className="panel-head">
        <div className="panel-title">
          <h1 className={`headline tone-${head.tone}`}>{head.text}</h1>
          <p className="subline">
            <span className="stat">
              <i className="stat-dot stat-waiting" />
              {groups.waiting.length} 等你
            </span>
            <span className="stat">
              <i className="stat-dot stat-running" />
              {groups.running.length} 运行中
            </span>
            <span className="stat">
              <i className="stat-dot stat-done" />
              {groups.done.length} 已完成
            </span>
          </p>
        </div>
        <div className="head-actions">
          <button className="icon-btn" onClick={() => api.openBoard()} aria-label="打开看板" title="打开看板">
            <Columns3 size={15} strokeWidth={1.75} />
          </button>
          <button className="icon-btn" onClick={() => setView("settings")} aria-label="设置" title="设置  ⌘,">
            <Settings2 size={15} strokeWidth={1.75} />
          </button>
        </div>
      </header>

      {connected.length > 0 && (
        <div className="panel-filter">
          <div className={`search${armed || query ? " is-armed" : ""}`}>
            <Search size={13} strokeWidth={2} className="search-icon" />
            <input
              ref={searchRef}
              type="search"
              placeholder="输入即可搜索标题、项目、工具…"
              value={query}
              onChange={(e) => {
                setQuery(e.target.value);
                setSel(e.target.value ? 0 : -1);
              }}
              onMouseDown={() => setArmed(true)}
              onBlur={() => setArmed(false)}
              spellCheck={false}
              autoComplete="off"
              autoFocus
            />
            {!query && <kbd className="search-kbd">⌘F</kbd>}
            {query && (
              <button className="search-clear" onClick={() => {
                  setQuery("");
                  setSel(-1);
                  searchRef.current?.focus();
                }} aria-label="清除搜索">
                <X size={11} strokeWidth={2.5} />
              </button>
            )}
          </div>
          <Segmented
            value={filter}
            onChange={(f) => {
              setFilter(f);
              setSel(-1);
            }}
            options={[
              { value: "all", label: "全部", hint: "⌘1" },
              { value: "waiting", label: "等你", count: groups.waiting.length, tone: "waiting", hint: "⌘2" },
              { value: "running", label: "运行中", count: groups.running.length, hint: "⌘3" },
              { value: "done", label: "已完成", count: groups.done.length, hint: "⌘4" },
            ]}
          />
        </div>
      )}

      <div
        className="list"
        role="listbox"
        aria-label="会话"
        // Clicking a row shouldn't steal the caret from search.
        onMouseDown={(e) => !(e.target as HTMLElement).closest("input, button") && e.preventDefault()}
      >
        {connected.length === 0 ? (
          <div className="empty">
            <span className="empty-icon">
              <PlugZap size={20} strokeWidth={1.75} />
            </span>
            <p className="empty-title">还没有连接任何工具</p>
            <p className="empty-text">连接 Claude、Codex、Cursor 或 DSH 后，它们的 agent 在运行、等你处理、完成时都会出现在这里。</p>
            <button className="btn btn-primary" onClick={() => setView("settings")}>
              连接工具
            </button>
          </div>
        ) : all.length === 0 ? (
          <div className="empty">
            <span className="empty-icon">{query ? <Search size={20} strokeWidth={1.75} /> : filter === "all" ? <Sparkles size={20} strokeWidth={1.75} /> : <Inbox size={20} strokeWidth={1.75} />}</span>
            <p className="empty-title">
              {query ? `没有匹配“${query}”的会话` : filter === "all" ? "暂时没有会话" : `没有${SECTION[filter]}的会话`}
            </p>
            <p className="empty-text">
              {query
                ? "换个关键词试试，或按 esc 清除搜索。"
                : filter === "all"
                  ? "agent 开始工作、需要你处理或完成时，会出现在这里。"
                  : "切到“全部”看看其它会话。"}
            </p>
          </div>
        ) : (
          sections.map((sec) => {
            const folded = isCollapsed(sec.status);
            const showHeader = filter === "all";
            return (
              <section key={sec.status} className={`section section-${sec.status}`}>
                {showHeader && (
                  <div className="section-label">
                    <button
                      className={`section-toggle${folded ? " is-folded" : ""}`}
                      onClick={() => !query && toggleSection(sec.status)}
                      aria-expanded={!folded}
                    >
                      <ChevronRight size={12} strokeWidth={2.25} className="section-chev" />
                      {SECTION[sec.status]}
                      <span className="section-count">{sec.items.length}</span>
                    </button>
                    {sec.status === "done" && !folded && (
                      <button
                        className="link"
                        onClick={() => dismiss(groups.done.map((s) => s.key), () => api.clearDone())}
                      >
                        清空
                      </button>
                    )}
                  </div>
                )}
                {folded ? (
                  <button className="folded-peek" onClick={() => toggleSection(sec.status)}>
                    {sec.items.slice(0, 4).map((s) => (
                      <ToolAvatar key={s.key} tool={s.tool} name={s.tool_name} size={18} />
                    ))}
                    <span>{sec.items.map((s) => s.title).join("、")}</span>
                  </button>
                ) : (
                  sec.items.map((s) => {
                    const i = ++idx;
                    return (
                      <SessionRow
                        key={s.key}
                        ref={(el) => {
                          rows.current[i] = el;
                        }}
                        s={s}
                        now={now}
                        selected={i === sel}
                        leaving={leaving.has(s.key)}
                        muted={!!hoverProject && s.project !== hoverProject}
                        onProject={(p) => {
                          setHoverProject(null);
                          setQuery(p);
                          setSel(0);
                        }}
                        onProjectHover={setHoverProject}
                        onHover={() => setSel(i)}
                        onJump={() => jump(s)}
                        onDismiss={() => dismiss([s.key], () => api.dismiss(s.key))}
                      />
                    );
                  })
                )}
              </section>
            );
          })
        )}
        {snap.hidden > 0 && !query && filter === "all" && connected.length > 0 && (
          <button className="hidden-note" onClick={() => setView("settings")} title="在设置 › 显示 中调整">
            另有 {snap.hidden} 个子任务、后台或脚本会话已隐藏
          </button>
        )}
      </div>

      <footer className="panel-foot">
        <button className="tools-status" onClick={() => setView("settings")} title="工具接入">
          {snap.tools.map((t) => (
            <span key={t.id} className={`tool-pill${t.connected ? " is-on" : ""}`} title={`${t.name}${t.connected ? " 已连接" : " 未连接"}`}>
              <ToolAvatar tool={t.id} name={t.name} size={16} dim={!t.connected} />
            </span>
          ))}
        </button>
        <span className="keys">
          <span className="key-group">
            <kbd>↑</kbd>
            <kbd>↓</kbd>选择
          </span>
          <span className="key-group">
            <kbd>↩</kbd>打开
          </span>
          <span className="key-group">
            <kbd>esc</kbd>关闭
          </span>
        </span>
      </footer>
    </div>
  );
}
