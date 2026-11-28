import { useEffect, useState } from "react";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import {
  addOption,
  createCategory,
  createField,
  deleteCategory,
  deleteField,
  deleteOption,
  listCategories,
  listFields,
  renameCategory,
  renameField,
  reorderCategories,
  reorderFields,
  reorderOptions,
  searchItems,
  updateFieldConfig,
  updateOption,
  type Category,
  type Field,
  type FieldConfig,
  type FieldKind,
  type FieldOption,
} from "../api/vault";
import { itemLabel } from "../format";
import { ItemIcon } from "./ItemIcon";
import { ItemSearch } from "./inputs/ItemSearch";

export const KIND_LABELS: Record<FieldKind, string> = {
  text: "Text",
  number: "Number",
  number_range: "Number range",
  boolean: "Yes/no",
  single_choice: "Single choice",
  tags: "Tags (multiple choice)",
  items_with_rates: "Items with rates",
  version_range: "Version range",
};

const COLORS: [string, string][] = [
  ["Green", "#5b8c3a"],
  ["Sand", "#c9a227"],
  ["Orange", "#d0702b"],
  ["Red", "#b3261e"],
  ["Pink", "#c25a8f"],
  ["Purple", "#7b5bb5"],
  ["Blue", "#3c72b8"],
  ["Teal", "#2f7f70"],
];

/** `ids` with the item at `index` moved by `delta` (−1 up, +1 down). */
function moved<T>(items: T[], index: number, delta: number): T[] {
  const j = index + delta;
  if (j < 0 || j >= items.length) return items;
  const next = items.slice();
  [next[index], next[j]] = [next[j], next[index]];
  return next;
}

/** A text input that commits on Enter or when it loses focus, if the text changed. */
function InlineName({ value, label, onCommit }: { value: string; label: string; onCommit: (v: string) => void }) {
  const [text, setText] = useState(value);
  useEffect(() => setText(value), [value]);
  const commit = () => {
    const t = text.trim();
    if (t && t !== value) onCommit(t);
    else setText(value);
  };
  return (
    <input
      type="text"
      className="inline-name"
      aria-label={label}
      value={text}
      onChange={(e) => setText(e.target.value)}
      onBlur={commit}
      onKeyDown={(e) => {
        if (e.key === "Enter") {
          e.preventDefault();
          commit();
        } else if (e.key === "Escape") setText(value);
      }}
    />
  );
}

function Confirm({ text, action, onConfirm, onCancel }: { text: string; action: string; onConfirm: () => void; onCancel: () => void }) {
  return (
    <div className="confirm-box" role="alertdialog" aria-label={action}>
      <p>{text}</p>
      <div className="row-actions">
        <button type="button" onClick={onCancel}>
          Cancel
        </button>
        <button type="button" className="danger" onClick={onConfirm}>
          {action}
        </button>
      </div>
    </div>
  );
}

function OptionsEditor({ field, refresh }: { field: Field; refresh: () => void }) {
  const [label, setLabel] = useState("");
  const [pickingIcon, setPickingIcon] = useState<string | null>(null);
  const opts = field.options;
  const save = (o: FieldOption, patch: Partial<FieldOption>) => {
    const n = { ...o, ...patch };
    void updateOption(o.id, n.label, n.color, n.iconItem).then(refresh);
  };
  return (
    <div className="options-editor">
      <ul className="option-rows" aria-label={`Options of ${field.name}`}>
        {opts.map((o, i) => (
          <li key={o.id}>
            <span className="swatch" style={{ background: o.color ?? "transparent" }} aria-hidden="true" />
            {o.iconItem ? (
              <span className="option-icon" title={itemLabel(o.iconItem)}>
                <ItemIcon itemId={o.iconItem} size={20} />
                <button type="button" className="icon-button" aria-label={`Clear icon of ${o.label}`}
                  onClick={() => save(o, { iconItem: null })}>
                  ×
                </button>
              </span>
            ) : (
              <button type="button" className="link-button" aria-label={`Set icon for ${o.label}`} aria-expanded={pickingIcon === o.id}
                onClick={() => setPickingIcon(pickingIcon === o.id ? null : o.id)}>
                Icon
              </button>
            )}
            <InlineName value={o.label} label={`Option ${i + 1} of ${field.name}`} onCommit={(v) => save(o, { label: v })} />
            <select
              aria-label={`Color of ${o.label}`}
              value={o.color ?? ""}
              onChange={(e) => save(o, { color: e.target.value || null })}
            >
              <option value="">No color</option>
              {COLORS.map(([name, hex]) => (
                <option key={hex} value={hex}>
                  {name}
                </option>
              ))}
            </select>
            <button type="button" className="icon-button" aria-label={`Move ${o.label} up`} disabled={i === 0}
              onClick={() => void reorderOptions(field.id, moved(opts, i, -1).map((x) => x.id)).then(refresh)}>
              ↑
            </button>
            <button type="button" className="icon-button" aria-label={`Move ${o.label} down`} disabled={i === opts.length - 1}
              onClick={() => void reorderOptions(field.id, moved(opts, i, 1).map((x) => x.id)).then(refresh)}>
              ↓
            </button>
            <button type="button" className="icon-button" aria-label={`Delete ${o.label}`}
              onClick={() => void deleteOption(o.id).then(refresh)}>
              ×
            </button>
            {pickingIcon === o.id && (
              <div className="option-icon-search">
                <ItemSearch
                  label={`Icon for ${o.label}`}
                  placeholder="Find the item to show…"
                  findItems={searchItems}
                  onPick={(it) => {
                    setPickingIcon(null);
                    save(o, { iconItem: it.id });
                  }}
                />
              </div>
            )}
          </li>
        ))}
      </ul>
      <form
        className="add-row"
        onSubmit={(e) => {
          e.preventDefault();
          const l = label.trim();
          if (!l) return;
          void addOption(field.id, l, null, null).then(() => {
            setLabel("");
            refresh();
          });
        }}
      >
        <input type="text" aria-label={`New option for ${field.name}`} placeholder="Add an option…" value={label} onChange={(e) => setLabel(e.target.value)} />
        <button type="submit">Add</button>
      </form>
    </div>
  );
}

function ConfigEditor({ field, refresh }: { field: Field; refresh: () => void }) {
  const [cfg, setCfg] = useState<FieldConfig>(field.config);
  useEffect(() => setCfg(field.config), [field.config]);
  const save = (next: FieldConfig) => {
    setCfg(next);
    void updateFieldConfig(field.id, next).then(refresh);
  };
  if (field.kind === "text") {
    return (
      <label className="filter-check">
        <input type="checkbox" checked={!!cfg.long} onChange={(e) => save({ ...cfg, long: e.target.checked })} />
        Several lines
      </label>
    );
  }
  if (field.kind !== "number" && field.kind !== "number_range") return null;
  const num = (key: "min" | "max" | "step", label: string) => (
    <label>
      {label}
      <input
        type="number"
        value={cfg[key] ?? ""}
        onChange={(e) => setCfg({ ...cfg, [key]: e.target.value === "" ? undefined : Number(e.target.value) })}
        onBlur={() => save(cfg)}
      />
    </label>
  );
  return (
    <div className="config-row">
      {num("min", "Min")}
      {num("max", "Max")}
      {num("step", "Step")}
      <label>
        Unit
        <input type="text" value={cfg.unit ?? ""} onChange={(e) => setCfg({ ...cfg, unit: e.target.value || undefined })} onBlur={() => save(cfg)} />
      </label>
    </div>
  );
}

export function ManageScreen({ onClose }: { onClose: () => void }) {
  const queryClient = useQueryClient();
  const { data: categories = [] } = useQuery({ queryKey: ["categories"], queryFn: listCategories });
  /** `undefined` until categories load; `null` = the all-categories fields. */
  const [selected, setSelected] = useState<string | null | undefined>(undefined);
  const current = selected === undefined ? categories[0]?.id ?? null : selected;
  const { data: listed = [] } = useQuery({ queryKey: ["fields", current], queryFn: () => listFields(current) });
  const fields = listed.filter((f) => f.categoryId === current);
  const [newCategory, setNewCategory] = useState("");
  const [newField, setNewField] = useState<{ name: string; kind: FieldKind }>({ name: "", kind: "tags" });
  const [confirm, setConfirm] = useState<{ kind: "category"; c: Category } | { kind: "field"; f: Field } | null>(null);

  const refresh = () => {
    void queryClient.invalidateQueries({ queryKey: ["categories"] });
    void queryClient.invalidateQueries({ queryKey: ["fields"] });
    void queryClient.invalidateQueries({ queryKey: ["schematics"] });
    void queryClient.invalidateQueries({ queryKey: ["schematic"] });
    void queryClient.invalidateQueries({ queryKey: ["edit-data"] });
  };

  const currentName = current === null ? "All categories" : categories.find((c) => c.id === current)?.name ?? "";

  return (
    <div className="manage">
      <header className="manage-head">
        <button type="button" onClick={onClose}>
          Back to library
        </button>
        <h2>Categories and fields</h2>
      </header>
      <div className="manage-body">
        <section className="manage-categories" aria-label="Categories">
          <ul>
            {categories.map((c) => (
              <li key={c.id} className={c.id === current ? "selected" : undefined}>
                <button type="button" className="manage-pick" aria-current={c.id === current} onClick={() => setSelected(c.id)}>
                  {c.name}
                </button>
                <span className="muted small">{c.schematicCount}</span>
              </li>
            ))}
            <li className={current === null ? "selected" : undefined}>
              <button type="button" className="manage-pick" aria-current={current === null} onClick={() => setSelected(null)}>
                All categories
              </button>
            </li>
          </ul>
          <form
            className="add-row"
            onSubmit={(e) => {
              e.preventDefault();
              const n = newCategory.trim();
              if (!n) return;
              void createCategory(n).then((c) => {
                setNewCategory("");
                setSelected(c.id);
                refresh();
              });
            }}
          >
            <input type="text" aria-label="New category name" placeholder="New category…" value={newCategory} onChange={(e) => setNewCategory(e.target.value)} />
            <button type="submit">Add category</button>
          </form>
        </section>

        <section className="manage-fields" aria-label="Fields">
          {current !== null && (() => {
            const i = categories.findIndex((c) => c.id === current);
            const c = categories[i];
            if (!c) return null;
            return (
              <div className="category-tools">
                <InlineName value={c.name} label="Category name" onCommit={(v) => void renameCategory(c.id, v).then(refresh)} />
                <button type="button" aria-label={`Move ${c.name} up`} disabled={i === 0}
                  onClick={() => void reorderCategories(moved(categories, i, -1).map((x) => x.id)).then(refresh)}>
                  Move up
                </button>
                <button type="button" aria-label={`Move ${c.name} down`} disabled={i === categories.length - 1}
                  onClick={() => void reorderCategories(moved(categories, i, 1).map((x) => x.id)).then(refresh)}>
                  Move down
                </button>
                <button type="button" aria-label={`Delete ${c.name}`} onClick={() => setConfirm({ kind: "category", c })}>
                  Delete
                </button>
              </div>
            );
          })()}
          {current === null && <p className="muted">Fields here apply to every schematic, whatever its category.</p>}

          {confirm?.kind === "category" && (
            <Confirm
              text={`Delete ${confirm.c.name}? Its ${confirm.c.schematicCount} ${confirm.c.schematicCount === 1 ? "schematic moves" : "schematics move"} to No category.`}
              action="Delete category"
              onCancel={() => setConfirm(null)}
              onConfirm={() =>
                void deleteCategory(confirm.c.id).then(() => {
                  setConfirm(null);
                  setSelected(undefined);
                  refresh();
                })
              }
            />
          )}

          <ul className="field-rows" aria-label={`Fields in ${currentName}`}>
            {fields.map((f, i) => (
              <li key={f.id} className="field-row">
                <div className="field-row-head">
                  <InlineName value={f.name} label={`Name of ${f.name}`} onCommit={(v) => void renameField(f.id, v).then(refresh)} />
                  <span className="kind-label">{KIND_LABELS[f.kind]}</span>
                  <span className="visually-hidden">{f.name}</span>
                  <button type="button" className="icon-button" aria-label={`Move ${f.name} up`} disabled={i === 0}
                    onClick={() => void reorderFields(moved(fields, i, -1).map((x) => x.id)).then(refresh)}>
                    ↑
                  </button>
                  <button type="button" className="icon-button" aria-label={`Move ${f.name} down`} disabled={i === fields.length - 1}
                    onClick={() => void reorderFields(moved(fields, i, 1).map((x) => x.id)).then(refresh)}>
                    ↓
                  </button>
                  <button type="button" className="icon-button" aria-label={`Delete ${f.name}`} onClick={() => setConfirm({ kind: "field", f })}>
                    ×
                  </button>
                </div>
                {confirm?.kind === "field" && confirm.f.id === f.id && (
                  <Confirm
                    text={`Delete the ${f.name} field? Values already entered stay saved but are hidden.`}
                    action="Delete field"
                    onCancel={() => setConfirm(null)}
                    onConfirm={() =>
                      void deleteField(f.id).then(() => {
                        setConfirm(null);
                        refresh();
                      })
                    }
                  />
                )}
                {(f.kind === "tags" || f.kind === "single_choice") && <OptionsEditor field={f} refresh={refresh} />}
                <ConfigEditor field={f} refresh={refresh} />
              </li>
            ))}
            {fields.length === 0 && <li className="muted">No fields yet.</li>}
          </ul>

          <form
            className="add-row add-field"
            onSubmit={(e) => {
              e.preventDefault();
              const name = newField.name.trim();
              if (!name) return;
              void createField({ categoryId: current, name, kind: newField.kind, config: {} }).then(() => {
                setNewField((n) => ({ ...n, name: "" }));
                refresh();
              });
            }}
          >
            <input type="text" aria-label="New field name" placeholder="New field…" value={newField.name}
              onChange={(e) => setNewField((n) => ({ ...n, name: e.target.value }))} />
            <label className="visually-hidden" htmlFor="new-field-kind">
              Type
            </label>
            <select id="new-field-kind" value={newField.kind} onChange={(e) => setNewField((n) => ({ ...n, kind: e.target.value as FieldKind }))}>
              {(Object.keys(KIND_LABELS) as FieldKind[]).map((k) => (
                <option key={k} value={k}>
                  {KIND_LABELS[k]}
                </option>
              ))}
            </select>
            <button type="submit">Add field</button>
          </form>
        </section>
      </div>
    </div>
  );
}
