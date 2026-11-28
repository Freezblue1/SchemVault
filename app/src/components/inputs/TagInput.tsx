import { useState } from "react";
import type { FieldOption } from "../../api/vault";
import { ItemIcon } from "../ItemIcon";

interface Props {
  /** The field's name; the text box is labelled "Add to <name>". */
  name: string;
  options: FieldOption[];
  selected: string[];
  /** For single choice, picking replaces the selection. */
  single?: boolean;
  onChange: (ids: string[]) => void;
  /** Creates (or finds, case-insensitively) an option with this label. */
  onCreate: (label: string) => Promise<FieldOption>;
}

const norm = (s: string) => s.trim().toLowerCase();

export function TagInput({ name, options, selected, single, onChange, onCreate }: Props) {
  const [text, setText] = useState("");
  const [busy, setBusy] = useState(false);
  const q = norm(text);
  const picked = selected.map((id) => options.find((o) => o.id === id)).filter((o): o is FieldOption => !!o);
  const suggestions = q
    ? options.filter((o) => !selected.includes(o.id) && norm(o.label).includes(q)).slice(0, 8)
    : [];
  const exact = options.some((o) => norm(o.label) === q);

  const pick = (id: string) => {
    onChange(single ? [id] : [...selected, id]);
    setText("");
  };

  async function create() {
    setBusy(true);
    try {
      const o = await onCreate(text.trim());
      if (!selected.includes(o.id)) pick(o.id);
      else setText("");
    } finally {
      setBusy(false);
    }
  }

  return (
    <div className="tag-input">
      {picked.length > 0 && (
        <ul className="chips">
          {picked.map((o) => (
            <li key={o.id} className="chip" style={o.color ? { boxShadow: `inset 3px 0 0 ${o.color}` } : undefined}>
              {o.iconItem && <ItemIcon itemId={o.iconItem} />}
              {o.label}
              <button type="button" aria-label={`Remove ${o.label}`} onClick={() => onChange(selected.filter((x) => x !== o.id))}>
                ×
              </button>
            </li>
          ))}
        </ul>
      )}
      <input
        type="text"
        aria-label={`Add to ${name}`}
        placeholder={options.length ? "Type to find or add…" : "Type to add…"}
        value={text}
        onChange={(e) => setText(e.target.value)}
        onKeyDown={(e) => {
          if (e.key !== "Enter" || !q) return;
          e.preventDefault();
          const match = options.find((o) => norm(o.label) === q);
          if (match) {
            if (!selected.includes(match.id)) pick(match.id);
          } else void create();
        }}
      />
      {(suggestions.length > 0 || (q && !exact)) && (
        <ul className="item-results">
          {suggestions.map((o) => (
            <li key={o.id}>
              <button type="button" onClick={() => pick(o.id)}>
                {o.iconItem && <ItemIcon itemId={o.iconItem} />} {o.label}
              </button>
            </li>
          ))}
          {q && !exact && (
            <li>
              <button type="button" disabled={busy} onClick={() => void create()}>
                Add “{text.trim()}”
              </button>
            </li>
          )}
        </ul>
      )}
    </div>
  );
}
