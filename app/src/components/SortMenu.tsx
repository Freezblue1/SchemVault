import type { Field, Sort, SortKey } from "../api/vault";

type BuiltinKey = Exclude<SortKey, { field: string }>;

export const BUILTIN_SORTS: { key: BuiltinKey; label: string }[] = [
  { key: "name", label: "Name" },
  { key: "category", label: "Category" },
  { key: "author", label: "Author" },
  { key: "mcVersion", label: "Version" },
  { key: "volume", label: "Size" },
  { key: "blockCount", label: "Blocks" },
  { key: "createdAt", label: "Added" },
];

interface Props {
  sort: Sort;
  /** Fields of the current category, offered after the built-in keys. */
  fields: Field[];
  onChange: (sort: Sort) => void;
}

const keyValue = (key: SortKey) => (typeof key === "string" ? key : `field:${key.field}`);

/** Sort controls for the grid, which has no column headers to click. */
export function SortMenu({ sort, fields, onChange }: Props) {
  const current = keyValue(sort.key);
  const known = BUILTIN_SORTS.some((b) => b.key === current) || fields.some((f) => `field:${f.id}` === current);
  return (
    <div className="sort-menu">
      <label>
        <span className="muted">Sort by</span>
        <select
          aria-label="Sort by"
          value={known ? current : "createdAt"}
          onChange={(e) => {
            const v = e.target.value;
            const key: SortKey = v.startsWith("field:") ? { field: v.slice(6) } : (v as BuiltinKey);
            onChange({ key, desc: false });
          }}
        >
          {BUILTIN_SORTS.map((b) => (
            <option key={b.key} value={b.key}>
              {b.label}
            </option>
          ))}
          {fields.length > 0 && (
            <optgroup label="Fields">
              {fields.map((f) => (
                <option key={f.id} value={`field:${f.id}`}>
                  {f.name}
                </option>
              ))}
            </optgroup>
          )}
        </select>
      </label>
      <button type="button" onClick={() => onChange({ ...sort, desc: !sort.desc })}>
        <span aria-hidden="true">{sort.desc ? "▼ " : "▲ "}</span>
        {sort.desc ? "Descending" : "Ascending"}
      </button>
    </div>
  );
}
