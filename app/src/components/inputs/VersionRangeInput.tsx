import type { VersionChoice } from "../../api/vault";

interface Props {
  name: string;
  value: { from: string; to: string | null } | null;
  versions: VersionChoice[];
  onChange: (value: { from: string; to: string | null } | null) => void;
}

/** Two selects; "1.21.x" entries mean the whole release line. An empty "to" means "and newer". */
export function VersionRangeInput({ name, value, versions, onChange }: Props) {
  const fromIndex = value ? versions.findIndex((v) => v.label === value.from) : -1;
  return (
    <div className="version-range">
      <select
        aria-label={`${name} from`}
        value={value?.from ?? ""}
        onChange={(e) => onChange(e.target.value ? { from: e.target.value, to: value?.to ?? null } : null)}
      >
        <option value="">Not set</option>
        {versions.map((v) => (
          <option key={v.label} value={v.label}>
            {v.label}
          </option>
        ))}
      </select>
      <span aria-hidden="true">to</span>
      <select
        aria-label={`${name} to`}
        value={value?.to ?? ""}
        disabled={!value}
        onChange={(e) => value && onChange({ ...value, to: e.target.value || null })}
      >
        <option value="">and newer</option>
        {versions.map((v, i) => (
          <option key={v.label} value={v.label} disabled={i < fromIndex}>
            {v.label}
          </option>
        ))}
      </select>
    </div>
  );
}
