import { useId, useState } from "react";
import type { Category, Condition, Field, FilterDefinition, ItemInfo, Range, VersionChoice } from "../api/vault";
import { activeCount, conditionFor, emptyCondition, emptyFilter, setCondition } from "../filters";
import { itemLabel } from "../format";
import { ItemIcon } from "./ItemIcon";
import { ItemSearch } from "./inputs/ItemSearch";

interface Props {
  filter: FilterDefinition;
  categories: Category[];
  /** Fields to offer: the selected category's plus all-category ones. */
  fields: Field[];
  versions: VersionChoice[];
  /** Field ids of conditions the last query ignored. */
  dropped: string[];
  findItems: (query: string) => Promise<ItemInfo[]>;
  onChange: (filter: FilterDefinition) => void;
  onManage?: () => void;
}

const toNumber = (s: string): number | null => (s.trim() === "" || Number.isNaN(Number(s)) ? null : Number(s));
const show = (n: number | null | undefined) => (n == null ? "" : String(n));

function RangeInputs({ label, value, onChange, step }: {
  label: string;
  value: Range | null;
  onChange: (r: Range) => void;
  step?: number;
}) {
  const r = value ?? { min: null, max: null };
  return (
    <div className="range-inputs">
      <input
        type="number"
        aria-label={`${label} minimum`}
        placeholder="min"
        step={step ?? "any"}
        value={show(r.min)}
        onChange={(e) => onChange({ ...r, min: toNumber(e.target.value) })}
      />
      <span aria-hidden="true">–</span>
      <input
        type="number"
        aria-label={`${label} maximum`}
        placeholder="max"
        step={step ?? "any"}
        value={show(r.max)}
        onChange={(e) => onChange({ ...r, max: toNumber(e.target.value) })}
      />
    </div>
  );
}

function FieldFilter({ field, condition, findItems, onChange }: {
  field: Field;
  condition: Condition;
  findItems: Props["findItems"];
  onChange: (c: Condition) => void;
}) {
  const headingId = useId();
  const inputId = useId();
  // Names of picked items, so chips read "Iron Ingot" rather than an id.
  const [names, setNames] = useState<Record<string, string>>({});

  switch (field.kind) {
    case "text":
      return (
        <div className="filter-field">
          <label htmlFor={inputId}>{field.name}</label>
          <input
            id={inputId}
            type="text"
            placeholder="contains…"
            value={condition.text ?? ""}
            onChange={(e) => onChange({ ...condition, text: e.target.value || null })}
          />
        </div>
      );
    case "number":
    case "number_range":
      return (
        <div className="filter-field">
          <span className="filter-label">
            {field.name}
            {field.config.unit && <span className="muted"> ({field.config.unit})</span>}
          </span>
          <RangeInputs
            label={field.name}
            value={condition.range}
            step={field.config.step}
            onChange={(range) => onChange({ ...condition, range })}
          />
        </div>
      );
    case "boolean": {
      const current = condition.boolean == null ? "any" : condition.boolean ? "yes" : "no";
      return (
        <div className="filter-field">
          <span className="filter-label" id={headingId}>
            {field.name}
          </span>
          <div role="radiogroup" aria-labelledby={headingId} className="segmented">
            {(["any", "yes", "no"] as const).map((v) => (
              <label key={v}>
                <input
                  type="radio"
                  name={`bool-${field.id}`}
                  value={v}
                  checked={current === v}
                  onChange={() => onChange({ ...condition, boolean: v === "any" ? null : v === "yes" })}
                />
                {v === "any" ? "Any" : v === "yes" ? "Yes" : "No"}
              </label>
            ))}
          </div>
        </div>
      );
    }
    case "single_choice":
    case "tags":
      return (
        <fieldset className="filter-field">
          <legend className="filter-label">{field.name}</legend>
          {field.options.length === 0 && <p className="muted small">No options yet.</p>}
          <div className="option-list">
            {field.options.map((o) => (
              <label key={o.id} className="option">
                <input
                  type="checkbox"
                  checked={condition.options.includes(o.id)}
                  onChange={(e) =>
                    onChange({
                      ...condition,
                      options: e.target.checked
                        ? [...condition.options, o.id]
                        : condition.options.filter((x) => x !== o.id),
                    })
                  }
                />
                {o.color && <span className="swatch" style={{ background: o.color }} aria-hidden="true" />}
                {o.iconItem && <ItemIcon itemId={o.iconItem} />}
                {o.label}
              </label>
            ))}
          </div>
        </fieldset>
      );
    case "items_with_rates":
      return (
        <div className="filter-field">
          <span className="filter-label">{field.name}</span>
          {condition.items.length > 0 && (
            <ul className="chips">
              {condition.items.map((id) => {
                const name = names[id] ?? itemLabel(id);
                return (
                  <li key={id} className="chip">
                    <ItemIcon itemId={id} />
                    {name}
                    <button
                      type="button"
                      aria-label={`Remove ${name}`}
                      onClick={() => onChange({ ...condition, items: condition.items.filter((x) => x !== id) })}
                    >
                      ×
                    </button>
                  </li>
                );
              })}
            </ul>
          )}
          <ItemSearch
            label={`Search ${field.name}`}
            findItems={findItems}
            exclude={condition.items}
            onPick={(it) => {
              setNames((n) => ({ ...n, [it.id]: it.name }));
              onChange({ ...condition, items: [...condition.items, it.id] });
            }}
          />
          <label className="inline-number">
            at least
            <input
              type="number"
              min={0}
              aria-label={`${field.name} minimum per hour`}
              value={show(condition.minRate)}
              onChange={(e) => onChange({ ...condition, minRate: toNumber(e.target.value) })}
            />
            per hour
          </label>
        </div>
      );
    case "version_range":
      return null;
  }
}

export function FilterPanel({ filter, categories, fields, versions, dropped, findItems, onChange, onManage }: Props) {
  const ids = { category: useId(), compatible: useId(), favorite: useId() };
  const count = activeCount(filter);
  const releases = versions.filter((v) => !v.isLine).slice().reverse();
  const b = filter.builtins;
  const sizesOpen = [b.sizeX, b.sizeY, b.sizeZ, b.blockCount].some((r) => r.min != null || r.max != null);

  return (
    <aside className="filter-panel" aria-label="Filters">
      <div className="filter-field">
        <label htmlFor={ids.category}>Category</label>
        <select
          id={ids.category}
          value={filter.category ?? ""}
          onChange={(e) => onChange({ ...filter, category: e.target.value === "" ? null : e.target.value, conditions: [] })}
        >
          <option value="">All categories</option>
          {categories.map((c) => (
            <option key={c.id} value={c.id}>
              {c.name}
            </option>
          ))}
          <option value="none">No category</option>
        </select>
        {onManage && (
          <button type="button" className="link-button manage-link" onClick={onManage}>
            Manage categories and fields
          </button>
        )}
      </div>

      <div className="filter-field">
        <label htmlFor={ids.compatible}>Compatible with</label>
        <select
          id={ids.compatible}
          value={filter.compatibleWith ?? ""}
          onChange={(e) => onChange({ ...filter, compatibleWith: e.target.value || null })}
        >
          <option value="">Any version</option>
          {releases.map((v) => (
            <option key={v.label} value={v.label}>
              {v.label}
            </option>
          ))}
        </select>
      </div>

      <label className="filter-check" htmlFor={ids.favorite}>
        <input
          id={ids.favorite}
          type="checkbox"
          checked={b.favorite === true}
          onChange={(e) => onChange({ ...filter, builtins: { ...b, favorite: e.target.checked ? true : null } })}
        />
        Favorites only
      </label>

      <details className="filter-group" open={sizesOpen || undefined}>
        <summary>Size and blocks</summary>
        {(
          [
            ["sizeX", "Width"],
            ["sizeY", "Height"],
            ["sizeZ", "Depth"],
            ["blockCount", "Blocks"],
          ] as const
        ).map(([key, label]) => (
          <div className="filter-field" key={key}>
            <span className="filter-label">{label}</span>
            <RangeInputs
              label={label}
              value={b[key]}
              step={1}
              onChange={(r) => onChange({ ...filter, builtins: { ...b, [key]: r } })}
            />
          </div>
        ))}
      </details>

      {fields.length > 0 && <hr />}
      {fields.map((f) => (
        <FieldFilter
          key={f.id}
          field={f}
          condition={conditionFor(filter, f.id) ?? emptyCondition(f.id)}
          findItems={findItems}
          onChange={(c) => onChange(setCondition(filter, c))}
        />
      ))}

      {dropped.length > 0 && (
        <p className="notice" role="status">
          This filter refers to a field or tag that was removed, so that part is ignored.
        </p>
      )}

      <div className="filter-actions">
        {count > 0 && (
          <button type="button" className="link-button" onClick={() => onChange({ ...emptyFilter(), category: filter.category })}>
            Clear {count} {count === 1 ? "filter" : "filters"}
          </button>
        )}
      </div>
    </aside>
  );
}
