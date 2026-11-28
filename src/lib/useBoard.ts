import { useEffect, useMemo, useState } from "react";
import { api } from "./api";
import type { Filter, SessionView, Snapshot } from "./types";

/** Live snapshot from the backend plus a clock for relative times. */
export function useBoard() {
  const [snap, setSnap] = useState<Snapshot | null>(null);
  const [now, setNow] = useState(Date.now());

  useEffect(() => {
    let off: (() => void) | undefined;
    let alive = true;
    api.snapshot().then((s) => alive && setSnap(s));
    api.onSnapshot((s) => setSnap(s)).then((u) => (alive ? (off = u) : u()));
    // Re-read (and re-detect tools) whenever the panel opens.
    let offShown: (() => void) | undefined;
    api.onPanelShown(() => api.snapshot().then(setSnap)).then((u) => (alive ? (offShown = u) : u()));
    return () => {
      alive = false;
      off?.();
      offShown?.();
    };
  }, []);

  useEffect(() => {
    // Relative times only change by the minute; refresh often enough to feel live.
    const t = setInterval(() => setNow(Date.now()), 15_000);
    return () => clearInterval(t);
  }, []);

  const groups = useMemo(() => group(snap?.sessions ?? []), [snap]);
  return { snap, now, groups };
}

export interface Groups {
  waiting: SessionView[];
  running: SessionView[];
  done: SessionView[];
  /** Waiting that the tool itself reported (not guessed) — what the badge counts. */
  waitingExact: number;
}

export function group(list: SessionView[]): Groups {
  const waiting = list.filter((s) => s.status === "waiting");
  return {
    waiting,
    running: list.filter((s) => s.status === "running"),
    done: list.filter((s) => s.status === "done"),
    waitingExact: waiting.filter((s) => !s.guessed).length,
  };
}

export function filtered(g: Groups, f: Filter): SessionView[] {
  if (f === "all") return [...g.waiting, ...g.running, ...g.done];
  return g[f];
}
