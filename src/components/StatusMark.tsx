import type { SessionView } from "../lib/types";

/** Status glyph. Shape differs per state too, so it reads without color. */
export function StatusMark({ s, size = 16 }: { s: Pick<SessionView, "status" | "guessed">; size?: number }) {
  const label =
    s.status === "waiting" ? (s.guessed ? "可能在等你" : "在等你") : s.status === "running" ? "运行中" : "已完成";

  if (s.status === "waiting" && !s.guessed) {
    return (
      <span className="mark mark-waiting" style={{ width: size, height: size }} role="img" aria-label={label}>
        <span className="mark-halo" />
        <svg viewBox="0 0 16 16" width={size} height={size}>
          <circle cx="8" cy="8" r="4.5" fill="currentColor" />
        </svg>
      </span>
    );
  }
  if (s.status === "waiting") {
    return (
      <span className="mark mark-guess" style={{ width: size, height: size }} role="img" aria-label={label}>
        <svg viewBox="0 0 16 16" width={size} height={size}>
          <circle cx="8" cy="8" r="4.6" fill="none" stroke="currentColor" strokeWidth="1.6" strokeDasharray="2.2 2" />
        </svg>
      </span>
    );
  }
  if (s.status === "running") {
    return (
      <span className="mark mark-running" style={{ width: size, height: size }} role="img" aria-label={label}>
        <svg viewBox="0 0 16 16" width={size} height={size}>
          <circle cx="8" cy="8" r="5.25" fill="none" stroke="currentColor" strokeOpacity="0.22" strokeWidth="1.75" />
          <path d="M8 2.75a5.25 5.25 0 0 1 5.25 5.25" fill="none" stroke="currentColor" strokeWidth="1.75" strokeLinecap="round" />
        </svg>
      </span>
    );
  }
  return (
    <span className="mark mark-done" style={{ width: size, height: size }} role="img" aria-label={label}>
      <svg viewBox="0 0 16 16" width={size} height={size}>
        <circle cx="8" cy="8" r="6" fill="currentColor" />
        <path d="M5.4 8.2l1.75 1.75L10.7 6.4" fill="none" stroke="var(--on-accent)" strokeWidth="1.6" strokeLinecap="round" strokeLinejoin="round" />
      </svg>
    </span>
  );
}
