import type { Field } from "../api/vault";

interface Props {
  /** The category's fields, in their order. */
  fields: Field[];
  /** Ids of the fields shown as columns. Ids of fields that no longer exist are ignored. */
  chosen: string[];
  onChange: (ids: string[]) => void;
}

/** A menu of checkboxes for adding the category's fields to the table as columns. */
export function ColumnPicker({ fields, chosen, onChange }: Props) {
  const shown = fields.filter((f) => chosen.includes(f.id));
  const toggle = (id: string, on: boolean) =>
    onChange(fields.filter((f) => (f.id === id ? on : chosen.includes(f.id))).map((f) => f.id));
  return (
    <details className="column-picker">
      <summary>
        Columns {shown.length > 0 && <span className="muted">({shown.length})</span>}
      </summary>
      <div className="column-menu">
        {fields.length === 0 && <p className="muted small">This category has no fields yet.</p>}
        {fields.map((f) => (
          <label key={f.id} className="filter-check">
            <input type="checkbox" checked={chosen.includes(f.id)} onChange={(e) => toggle(f.id, e.target.checked)} />
            {f.name}
          </label>
        ))}
      </div>
    </details>
  );
}
