import { createContext, useContext, useState } from "react";
import { toolMeta, toolStyle } from "../lib/tools";
import type { SessionView } from "../lib/types";
import { StatusMark } from "./StatusMark";

/** tool id → icon URL, provided once from the snapshot. */
export const ToolIcons = createContext<Record<string, string | null | undefined>>({});

/** The tool's real app icon (monogram tile as fallback), optionally with a status badge. */
export function ToolAvatar({
  tool,
  name,
  size = 30,
  status,
  dim,
}: {
  tool: string;
  name?: string;
  size?: number;
  status?: Pick<SessionView, "status" | "guessed">;
  dim?: boolean;
}) {
  const src = useContext(ToolIcons)[tool];
  const [broken, setBroken] = useState(false);
  const m = toolMeta(tool, name);
  const useImg = src && !broken;
  return (
    <span
      className={`avatar${useImg ? " avatar-img" : ""}${dim ? " avatar-dim" : ""}`}
      style={{ ...toolStyle(tool), width: size, height: size, fontSize: size * 0.37 }}
      title={name}
    >
      {useImg ? <img src={src} alt={name ?? tool} draggable={false} onError={() => setBroken(true)} /> : m.mono}
      {status && (
        <span className="avatar-badge">
          <StatusMark s={status} size={14} />
        </span>
      )}
    </span>
  );
}
