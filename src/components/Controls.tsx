import type { ReactNode } from "react";

export function Toggle({
  checked,
  onChange,
  label,
  hint,
  disabled,
}: {
  checked: boolean;
  onChange: (v: boolean) => void;
  label: string;
  hint?: ReactNode;
  disabled?: boolean;
}) {
  return (
    <label className={`toggle-row${disabled ? " is-disabled" : ""}`}>
      <span className="toggle-text">
        <span className="toggle-label">{label}</span>
        {hint && <span className="toggle-hint">{hint}</span>}
      </span>
      <input
        type="checkbox"
        role="switch"
        className="switch"
        checked={checked}
        disabled={disabled}
        onChange={(e) => onChange(e.target.checked)}
      />
    </label>
  );
}

export function Segmented<T extends string>({
  value,
  options,
  onChange,
}: {
  value: T;
  options: { value: T; label: string; count?: number; tone?: string; hint?: string }[];
  onChange: (v: T) => void;
}) {
  const i = Math.max(0, options.findIndex((o) => o.value === value));
  return (
    <div
      className="segmented"
      role="tablist"
      style={{ ["--n" as string]: options.length, ["--i" as string]: i }}
    >
      <span className="seg-thumb" aria-hidden />
      {options.map((o) => (
        <button
          key={o.value}
          role="tab"
          aria-selected={value === o.value}
          className={`seg${value === o.value ? " is-on" : ""}`}
          onClick={() => onChange(o.value)}
          title={o.hint}
        >
          {o.label}
          {o.count !== undefined && o.count > 0 && (
            <span className={`seg-count${o.tone ? ` seg-count-${o.tone}` : ""}`}>{o.count}</span>
          )}
        </button>
      ))}
    </div>
  );
}
