import { useState } from "react";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import {
  addOption,
  deleteSchematic,
  getSchematic,
  listAllFields,
  listCategories,
  listFields,
  listVersionChoices,
  searchItems,
  setFavorite,
  setFieldValue,
  updateSchematic,
  type Field,
  type FieldValue,
  type SchematicEdit,
} from "../api/vault";
import { formatFieldValue, formatItemRate, formatSize, itemLabel } from "../format";
import { DimensionBox } from "./DimensionBox";
import { ItemIcon } from "./ItemIcon";
import { EditForm, type ValueChange } from "./EditForm";
import { RecolorDialog } from "./RecolorDialog";
import { PartsSection } from "./PartsSection";

const formatDate = (iso: string | null) => (iso ? new Date(iso).toLocaleString() : "Not recorded");

function FieldValueView({ field, value }: { field: Field; value: FieldValue }) {
  switch (value.kind) {
    case "text":
      return <span className="pre-wrap">{value.value}</span>;
    case "number":
      return (
        <>
          {value.value.toLocaleString()}
          {field.config.unit && ` ${field.config.unit}`}
          {field.config.max != null && <span className="muted"> of {field.config.max}</span>}
        </>
      );
    case "number_range":
    case "boolean":
    case "version_range":
      return <>{formatFieldValue(field, value)}</>;
    case "single_choice":
    case "tags": {
      const ids = value.kind === "tags" ? value.value : [value.value];
      return (
        <ul className="chips">
          {ids.map((id) => {
            const o = field.options.find((x) => x.id === id);
            return o ? (
              <li key={id} className="chip static" style={o.color ? { boxShadow: `inset 3px 0 0 ${o.color}` } : undefined}>
                {o.iconItem && <ItemIcon itemId={o.iconItem} />}
                {o.label}
              </li>
            ) : null;
          })}
        </ul>
      );
    }
    case "items_with_rates":
      return (
        <ul className="plain-list">
          {value.value.map((it) => (
            <li key={it.itemId} className="with-icon">
              <ItemIcon itemId={it.itemId} />
              <span>{formatItemRate(it)}</span>
            </li>
          ))}
        </ul>
      );
  }
}

interface Props {
  id: string;
  onClose: () => void;
  /** Open straight into the edit form (right after importing this schematic). */
  startEditing?: boolean;
}

export function DetailPanel({ id, onClose, startEditing = false }: Props) {
  const queryClient = useQueryClient();
  const { data: s, isPending, error } = useQuery({ queryKey: ["schematic", id], queryFn: () => getSchematic(id) });
  const { data: fields = [] } = useQuery({
    queryKey: ["fields", s?.categoryId ?? null],
    queryFn: () => listFields(s?.categoryId ?? null),
    enabled: !!s,
  });
  const [editing, setEditing] = useState(startEditing);
  const [confirmDelete, setConfirmDelete] = useState(false);
  const [recoloring, setRecoloring] = useState(false);
  const editData = useQuery({
    queryKey: ["edit-data"],
    queryFn: async () => ({
      categories: await listCategories(),
      allFields: await listAllFields(),
      versions: await listVersionChoices(),
    }),
    enabled: editing,
  });

  const refresh = () =>
    Promise.all([
      queryClient.invalidateQueries({ queryKey: ["schematics"] }),
      queryClient.invalidateQueries({ queryKey: ["schematic", id] }),
      queryClient.invalidateQueries({ queryKey: ["categories"] }),
    ]);

  if (isPending) return <aside className="detail" aria-busy="true" />;
  if (error || !s)
    return (
      <aside className="detail">
        <p className="detail-error">{error ? String(error) : "This schematic is no longer in the library."}</p>
      </aside>
    );

  if (editing) {
    return (
      <aside className="detail" aria-label={`Edit ${s.name}`}>
        <div className="detail-head">
          <h2>Edit details</h2>
        </div>
        {editData.data ? (
          <EditForm
            detail={s}
            categories={editData.data.categories}
            allFields={editData.data.allFields}
            versions={editData.data.versions}
            findItems={searchItems}
            onCreateOption={async (fieldId, label) => {
              const o = await addOption(fieldId, label);
              void queryClient.invalidateQueries({ queryKey: ["fields"] });
              return o;
            }}
            onSave={async (edit: SchematicEdit, changes: ValueChange[]) => {
              await updateSchematic(id, edit);
              for (const c of changes) await setFieldValue(id, c.fieldId, c.value);
              await Promise.all([refresh(), queryClient.invalidateQueries({ queryKey: ["edit-data"] })]);
              setEditing(false);
            }}
            onCancel={() => setEditing(false)}
          />
        ) : (
          <p className="muted">Loading…</p>
        )}
      </aside>
    );
  }

  const totalItems = s.materials.reduce((n, m) => n + m.count, 0);
  const shown = s.fieldValues
    .map((v) => ({ v, field: fields.find((f) => f.id === v.fieldId) }))
    .filter((x): x is { v: (typeof s.fieldValues)[number]; field: Field } => !!x.field);

  return (
    <aside className="detail" aria-label={`Details for ${s.name}`}>
      <div className="detail-head">
        <button
          type="button"
          className="star"
          aria-label={`Favorite ${s.name}`}
          aria-pressed={s.favorite}
          onClick={async () => {
            await setFavorite(id, !s.favorite);
            await refresh();
          }}
        >
          {s.favorite ? "★" : "☆"}
        </button>
        <h2>{s.name}</h2>
        <button type="button" className="icon-button" onClick={onClose} aria-label="Close details">
          ✕
        </button>
      </div>
      {s.author && <p className="byline">by {s.author}</p>}
      <div className="detail-actions">
        <button type="button" onClick={() => setEditing(true)}>
          Edit
        </button>
        <button type="button" onClick={() => setRecoloring(true)}>
          Recolor…
        </button>
        <button type="button" onClick={() => setConfirmDelete(true)}>
          Delete
        </button>
      </div>
      {recoloring && (
        <RecolorDialog schematicId={id} schematicName={s.name} partCount={s.parts.length} onClose={() => setRecoloring(false)} />
      )}
      {confirmDelete && (
        <div className="confirm-box" role="alertdialog" aria-labelledby="confirm-delete-text">
          <p id="confirm-delete-text">Delete “{s.name}” from your library?</p>
          <p className="muted small">Importing the same file again later will bring it back.</p>
          <div className="row-actions">
            <button type="button" onClick={() => setConfirmDelete(false)}>
              Cancel
            </button>
            <button
              type="button"
              className="danger"
              aria-label="Delete schematic"
              onClick={async () => {
                await deleteSchematic(id);
                onClose();
                await Promise.all([
                  queryClient.invalidateQueries({ queryKey: ["schematics"] }),
                  queryClient.invalidateQueries({ queryKey: ["categories"] }),
                ]);
              }}
            >
              Delete
            </button>
          </div>
        </div>
      )}

      <figure className="preview">
        {s.previewPngBase64 ? (
          <img src={`data:image/png;base64,${s.previewPngBase64}`} alt={`Preview of ${s.name}`} />
        ) : (
          <DimensionBox size={s.size} />
        )}
        <figcaption>
          {formatSize(s.size)} <span className="muted">width × height × depth</span>
        </figcaption>
      </figure>

      <dl className="facts">
        <dt>Category</dt>
        <dd className={s.categoryName ? undefined : "muted"}>{s.categoryName ?? "No category"}</dd>
        {shown.map(({ v, field }) => (
          <div key={field.id} className="fact-row">
            <dt>{field.name}</dt>
            <dd>
              <FieldValueView field={field} value={v.value} />
            </dd>
          </div>
        ))}
        <dt>Minecraft</dt>
        <dd>
          {s.mcVersion} <span className="muted">data version {s.mcDataVersion || "missing"}</span>
        </dd>
        <dt>Blocks</dt>
        <dd>{s.blockCount.toLocaleString()}</dd>
        <dt>Regions</dt>
        <dd>{s.regionCount}</dd>
        <dt>File</dt>
        <dd className="break">{s.originalFilename}</dd>
        <dt>Format</dt>
        <dd>Litematic v{s.litematicVersion}</dd>
        <dt>Made</dt>
        <dd>{formatDate(s.fileCreatedAt)}</dd>
        <dt>Last saved</dt>
        <dd>{formatDate(s.fileModifiedAt)}</dd>
        <dt>Added</dt>
        <dd>{formatDate(s.createdAt)}</dd>
        {s.sourceUrl && (
          <>
            <dt>Source</dt>
            <dd className="break">{s.sourceUrl}</dd>
          </>
        )}
        {s.description && (
          <>
            <dt>Description</dt>
            <dd className="pre-wrap">{s.description}</dd>
          </>
        )}
        {s.notes && (
          <>
            <dt>Notes</dt>
            <dd className="pre-wrap">{s.notes}</dd>
          </>
        )}
      </dl>

      <PartsSection
        detail={s}
        onChanged={async () => {
          await refresh();
        }}
      />

      <section className="materials" aria-labelledby="materials-heading">
        <h3 id="materials-heading">
          Materials <span className="muted">{totalItems.toLocaleString()} items, {s.materials.length} kinds</span>
        </h3>
        <table>
          <tbody>
            {s.materials.map((m) => (
              <tr key={m.itemId}>
                <td className="with-icon">
                  <ItemIcon itemId={m.itemId} />
                  <span>{itemLabel(m.itemId)}</span>
                </td>
                <td className="num">{m.count.toLocaleString()}</td>
              </tr>
            ))}
          </tbody>
        </table>
      </section>
    </aside>
  );
}
