import type { Field, FieldOption, SchematicSummary } from "../api/vault";
import { previewUrl } from "../api/images";
import { DimensionBox } from "./DimensionBox";
import { ItemIcon } from "./ItemIcon";

const MAX_CHIPS = 3;

interface Props {
  /** Already filtered and sorted by the backend, with tag values included. */
  items: SchematicSummary[];
  /** Fields whose values may appear as chips (tags and single choice). */
  fields: Field[];
  selectedId: string | null;
  onSelect: (id: string) => void;
  onToggleFavorite: (id: string, favorite: boolean) => void;
}

/** The chip options for one schematic: its own category's (or all-category) choice fields only. */
function chipOptions(s: SchematicSummary, fields: Field[]): FieldOption[] {
  const out: FieldOption[] = [];
  for (const v of s.fieldValues) {
    const field = fields.find((f) => f.id === v.fieldId);
    if (!field || (field.categoryId !== null && field.categoryId !== s.categoryId)) continue;
    const ids = v.value.kind === "tags" ? v.value.value : v.value.kind === "single_choice" ? [v.value.value] : [];
    for (const id of ids) {
      const o = field.options.find((x) => x.id === id);
      if (o) out.push(o);
    }
  }
  return out;
}

export function LibraryGrid({ items, fields, selectedId, onSelect, onToggleFavorite }: Props) {
  return (
    <ul className="library-grid">
      {items.map((s) => {
        const chips = chipOptions(s, fields);
        const selected = s.id === selectedId;
        return (
          <li key={s.id} className={selected ? "card selected" : "card"}>
            <button type="button" className="card-main" aria-current={selected || undefined} onClick={() => onSelect(s.id)}>
              {/* Decorative here: the name follows, and the size label would only lengthen it. */}
              <span className="card-figure" aria-hidden="true">
                {s.hasPreview ? (
                  <img className="card-preview" src={previewUrl(s.id)} alt="" loading="lazy" />
                ) : (
                  <DimensionBox size={s.size} width={200} height={140} />
                )}
              </span>
              <span className="card-name">{s.name}</span>
              <span className="card-meta">
                <span className={s.categoryName ? undefined : "muted"}>{s.categoryName ?? "No category"}</span>
                <span className="muted">{s.mcVersion}</span>
                {s.partCount > 1 && <span className="parts-badge">{s.partCount} parts</span>}
              </span>
              {chips.length > 0 && (
                <span className="card-chips">
                  {chips.slice(0, MAX_CHIPS).map((o) => (
                    <span key={o.id} className="chip static" style={o.color ? { boxShadow: `inset 3px 0 0 ${o.color}` } : undefined}>
                      {o.iconItem && <ItemIcon itemId={o.iconItem} />}
                      {o.label}
                    </span>
                  ))}
                  {chips.length > MAX_CHIPS && <span className="muted small">+{chips.length - MAX_CHIPS}</span>}
                </span>
              )}
            </button>
            <button
              type="button"
              className="star card-star"
              aria-label={`Favorite ${s.name}`}
              aria-pressed={s.favorite}
              onClick={() => onToggleFavorite(s.id, !s.favorite)}
            >
              {s.favorite ? "★" : "☆"}
            </button>
          </li>
        );
      })}
    </ul>
  );
}
