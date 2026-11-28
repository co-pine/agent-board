import type { CSSProperties } from "react";

/** Fallback identity per tool when its app icon isn't available: a monogram on a tinted tile. */
const META: Record<string, { mono: string; hue: number; chroma: number }> = {
  claude: { mono: "Cl", hue: 42, chroma: 0.13 },
  codex: { mono: "Cx", hue: 285, chroma: 0.04 },
  cursor: { mono: "Cu", hue: 230, chroma: 0.06 },
  dsh: { mono: "DS", hue: 262, chroma: 0.16 },
};

export function toolMeta(id: string, name = id) {
  return META[id] ?? { mono: name.slice(0, 2), hue: 265, chroma: 0.02 };
}

/** Inline style that feeds the tile's --tool-h / --tool-c custom properties. */
export function toolStyle(id: string): CSSProperties {
  const m = toolMeta(id);
  return { ["--tool-h" as string]: m.hue, ["--tool-c" as string]: m.chroma };
}

/**
 * Stable colour per project name, so the same project reads the same
 * across every agent and every view.
 */
export function projectHue(name: string): number {
  let h = 2166136261;
  for (let i = 0; i < name.length; i++) h = Math.imul(h ^ name.charCodeAt(i), 16777619);
  // 24 evenly spaced hues keeps neighbours distinguishable.
  return ((h >>> 0) % 24) * 15;
}

export function projectStyle(name: string): CSSProperties {
  return { ["--p-h" as string]: projectHue(name) };
}
