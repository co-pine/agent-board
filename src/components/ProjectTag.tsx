import { projectStyle } from "../lib/tools";

/** Project name in its own stable colour; same project = same colour across agents. */
export function ProjectTag({
  name,
  onPick,
  onHover,
}: {
  name: string;
  onPick?: (name: string) => void;
  onHover?: (name: string | null) => void;
}) {
  return (
    <span
      className={`project${onPick ? " is-link" : ""}`}
      style={projectStyle(name)}
      onClick={
        onPick
          ? (e) => {
              e.stopPropagation();
              onPick(name);
            }
          : undefined
      }
      onMouseEnter={onHover && (() => onHover(name))}
      onMouseLeave={onHover && (() => onHover(null))}
      title={onPick ? `只看 ${name}` : name}
    >
      <i className="project-dot" />
      <span className="project-name">{name}</span>
    </span>
  );
}
