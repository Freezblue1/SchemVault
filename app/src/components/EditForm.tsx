import { useId, useMemo, useState } from "react";
import type {
  Category,
  Field,
  FieldOption,
  FieldValue,
  ItemInfo,
  SchematicDetail,
  SchematicEdit,
  VersionChoice,
} from "../api/vault";
import { ItemRatesInput } from "./inputs/ItemRatesInput";
import { TagInput } from "./inputs/TagInput";
import { VersionRangeInput } from "./inputs/VersionRangeInput";

export interface ValueChange {
  fieldId: string;
  /** `null` clears the value. */
  value: FieldValue | null;
}

interface Props {
  detail: SchematicDetail;
  categories: Category[];
  /** Every live field; the form shows those for the chosen category plus all-category ones. */
  allFields: Field[];
  versions: VersionChoice[];
  findItems: (query: string) => Promise<ItemInfo[]>;
  onCreateOption: (fieldId: string, label: string) => Promise<FieldOption>;
  onSave: (edit: SchematicEdit, changes: ValueChange[]) => Promise<void>;
  onCancel: () => void;
}

type Values = Record<string, FieldValue | null>;

const same = (a: FieldValue | null | undefined, b: FieldValue | null | undefined) =>
  JSON.stringify(a ?? null) === JSON.stringify(b ?? null);

function NumberRangeInput({ name, value, onChange }: {
  name: string;
  value: { min: number; max: number } | null;
  onChange: (v: { min: number; max: number } | null) => void;
}) {
  // Keep half-entered ranges locally; the value is only set once both ends are numbers.
  const [min, setMin] = useState(value ? String(value.min) : "");
  const [max, setMax] = useState(value ? String(value.max) : "");
  const update = (a: string, b: string) => {
    setMin(a);
    setMax(b);
    onChange(a !== "" && b !== "" ? { min: Number(a), max: Number(b) } : null);
  };
  return (
    <div className="range-inputs">
      <input type="number" aria-label={`${name} from`} value={min} onChange={(e) => update(e.target.value, max)} />
      <span aria-hidden="true">–</span>
      <input type="number" aria-label={`${name} to`} value={max} onChange={(e) => update(min, e.target.value)} />
    </div>
  );
}

function FieldInput({ field, value, options, versions, findItems, onChange, onCreateOption }: {
  field: Field;
  value: FieldValue | null;
  options: FieldOption[];
  versions: VersionChoice[];
  findItems: Props["findItems"];
  onChange: (v: FieldValue | null) => void;
  onCreateOption: (label: string) => Promise<FieldOption>;
}) {
  const id = useId();
  const heading = (
    <span className="form-label" id={id}>
      {field.name}
      {field.config.unit && <span className="muted"> ({field.config.unit})</span>}
    </span>
  );

  switch (field.kind) {
    case "text": {
      const text = value?.kind === "text" ? value.value : "";
      const set = (t: string) => onChange(t.trim() ? { kind: "text", value: t } : null);
      return (
        <div className="form-field">
          <label htmlFor={`${id}-in`}>{field.name}</label>
          {field.config.long ? (
            <textarea id={`${id}-in`} rows={3} value={text} onChange={(e) => set(e.target.value)} />
          ) : (
            <input id={`${id}-in`} type="text" value={text} onChange={(e) => set(e.target.value)} />
          )}
        </div>
      );
    }
    case "number":
      return (
        <div className="form-field">
          <label htmlFor={`${id}-in`}>
            {field.name}
            {field.config.unit && <span className="muted"> ({field.config.unit})</span>}
          </label>
          <input
            id={`${id}-in`}
            type="number"
            min={field.config.min}
            max={field.config.max}
            step={field.config.step ?? "any"}
            value={value?.kind === "number" ? value.value : ""}
            onChange={(e) => onChange(e.target.value === "" ? null : { kind: "number", value: Number(e.target.value) })}
          />
        </div>
      );
    case "number_range":
      return (
        <div className="form-field">
          {heading}
          <NumberRangeInput
            name={field.name}
            value={value?.kind === "number_range" ? value.value : null}
            onChange={(v) => onChange(v ? { kind: "number_range", value: v } : null)}
          />
        </div>
      );
    case "boolean": {
      const current = value?.kind === "boolean" ? (value.value ? "yes" : "no") : "unset";
      return (
        <div className="form-field">
          {heading}
          <div role="radiogroup" aria-labelledby={id} className="segmented">
            {(["unset", "yes", "no"] as const).map((v) => (
              <label key={v}>
                <input
                  type="radio"
                  name={`edit-bool-${field.id}`}
                  checked={current === v}
                  onChange={() => onChange(v === "unset" ? null : { kind: "boolean", value: v === "yes" })}
                />
                {v === "unset" ? "Not set" : v === "yes" ? "Yes" : "No"}
              </label>
            ))}
          </div>
        </div>
      );
    }
    case "single_choice":
      return (
        <div className="form-field">
          <label htmlFor={`${id}-in`}>{field.name}</label>
          <select
            id={`${id}-in`}
            value={value?.kind === "single_choice" ? value.value : ""}
            onChange={(e) => onChange(e.target.value ? { kind: "single_choice", value: e.target.value } : null)}
          >
            <option value="">Not set</option>
            {options.map((o) => (
              <option key={o.id} value={o.id}>
                {o.label}
              </option>
            ))}
          </select>
        </div>
      );
    case "tags":
      return (
        <div className="form-field">
          {heading}
          <TagInput
            name={field.name}
            options={options}
            selected={value?.kind === "tags" ? value.value : []}
            onChange={(ids) => onChange(ids.length ? { kind: "tags", value: ids } : null)}
            onCreate={onCreateOption}
          />
        </div>
      );
    case "items_with_rates":
      return (
        <div className="form-field">
          {heading}
          <ItemRatesInput
            name={field.name}
            value={value?.kind === "items_with_rates" ? value.value : []}
            findItems={findItems}
            onChange={(items) => onChange(items.length ? { kind: "items_with_rates", value: items } : null)}
          />
        </div>
      );
    case "version_range":
      return (
        <div className="form-field">
          {heading}
          <VersionRangeInput
            name={field.name}
            versions={versions}
            value={value?.kind === "version_range" ? value.value : null}
            onChange={(v) => onChange(v ? { kind: "version_range", value: v } : null)}
          />
        </div>
      );
  }
}

export function EditForm({ detail, categories, allFields, versions, findItems, onCreateOption, onSave, onCancel }: Props) {
  const ids = { name: useId(), category: useId(), author: useId(), source: useId(), description: useId(), notes: useId(), fav: useId() };
  const [edit, setEdit] = useState<SchematicEdit>({
    name: detail.name,
    categoryId: detail.categoryId,
    description: detail.description,
    author: detail.author,
    sourceUrl: detail.sourceUrl,
    notes: detail.notes,
    favorite: detail.favorite,
  });
  const initial = useMemo<Values>(
    () => Object.fromEntries(detail.fieldValues.map((v) => [v.fieldId, v.value])),
    [detail.fieldValues],
  );
  const [values, setValues] = useState<Values>(initial);
  // Options created while editing, until the field list refreshes.
  const [created, setCreated] = useState<Record<string, FieldOption[]>>({});
  const [error, setError] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);

  const fields = allFields.filter((f) => f.categoryId === null || f.categoryId === edit.categoryId);
  const set = <K extends keyof SchematicEdit>(key: K, v: SchematicEdit[K]) => setEdit((e) => ({ ...e, [key]: v }));

  async function submit(e: React.FormEvent) {
    e.preventDefault();
    if (!edit.name.trim()) {
      setError("A name is required.");
      return;
    }
    const changes: ValueChange[] = fields
      .filter((f) => !same(values[f.id], initial[f.id]))
      .map((f) => ({ fieldId: f.id, value: values[f.id] ?? null }));
    setSaving(true);
    setError(null);
    try {
      await onSave({ ...edit, name: edit.name.trim() }, changes);
    } catch (err) {
      setError(String(err));
    } finally {
      setSaving(false);
    }
  }

  return (
    <form className="edit-form" onSubmit={submit} noValidate>
      <div className="form-field">
        <label htmlFor={ids.name}>Name</label>
        <input id={ids.name} type="text" value={edit.name} onChange={(e) => set("name", e.target.value)} />
      </div>
      <div className="form-field">
        <label htmlFor={ids.category}>Category</label>
        <select id={ids.category} value={edit.categoryId ?? ""} onChange={(e) => set("categoryId", e.target.value || null)}>
          <option value="">No category</option>
          {categories.map((c) => (
            <option key={c.id} value={c.id}>
              {c.name}
            </option>
          ))}
        </select>
      </div>
      <div className="form-field">
        <label htmlFor={ids.author}>Author</label>
        <input id={ids.author} type="text" value={edit.author} onChange={(e) => set("author", e.target.value)} />
      </div>
      <div className="form-field">
        <label htmlFor={ids.source}>Source link</label>
        <input id={ids.source} type="url" placeholder="https://" value={edit.sourceUrl} onChange={(e) => set("sourceUrl", e.target.value)} />
      </div>
      <div className="form-field">
        <label htmlFor={ids.description}>Description</label>
        <textarea id={ids.description} rows={2} value={edit.description} onChange={(e) => set("description", e.target.value)} />
      </div>
      <div className="form-field">
        <label htmlFor={ids.notes}>Notes</label>
        <textarea id={ids.notes} rows={2} value={edit.notes} onChange={(e) => set("notes", e.target.value)} />
      </div>
      <label className="filter-check" htmlFor={ids.fav}>
        <input id={ids.fav} type="checkbox" checked={edit.favorite} onChange={(e) => set("favorite", e.target.checked)} />
        Favorite
      </label>

      {fields.length > 0 && <hr />}
      {fields.map((f) => (
        <FieldInput
          key={f.id}
          field={f}
          value={values[f.id] ?? null}
          options={[...f.options, ...(created[f.id] ?? []).filter((c) => !f.options.some((o) => o.id === c.id))]}
          versions={versions}
          findItems={findItems}
          onChange={(v) => setValues((vs) => ({ ...vs, [f.id]: v }))}
          onCreateOption={async (label) => {
            const o = await onCreateOption(f.id, label);
            setCreated((c) => ({ ...c, [f.id]: [...(c[f.id] ?? []), o] }));
            return o;
          }}
        />
      ))}

      {error && (
        <p className="form-error" role="alert">
          {error}
        </p>
      )}
      <div className="form-actions">
        <button type="button" onClick={onCancel}>
          Cancel
        </button>
        <button type="submit" className="primary" disabled={saving}>
          Save
        </button>
      </div>
    </form>
  );
}
