import type { Field, SchematicSummary, Sort, SortKey } from "../api/vault";
import { formatFieldValue, formatSize } from "../format";

type BuiltinKey = Exclude<SortKey, { field: string }>;

const COLUMNS: { key: BuiltinKey; label: string; numeric?: boolean }[] = [
  { key: "name", label: "Name" },
  { key: "category", label: "Category" },
  { key: "author", label: "Author" },
  { key: "mcVersion", label: "Version" },
  { key: "volume", label: "Size", numeric: true },
  { key: "blockCount", label: "Blocks", numeric: true },
  { key: "createdAt", label: "Added" },
];

interface Props {
  /** Already filtered and sorted by the backend. */
  items: SchematicSummary[];
  selectedId: string | null;
  onSelect: (id: string) => void;
  sort: Sort;
  onSortChange: (sort: Sort) => void;
  onToggleFavorite: (id: string, favorite: boolean) => void;
  /** Category fields shown as extra columns after Category; values come in `fieldValues`. */
  columns?: Field[];
}

const sameKey = (a: SortKey, b: SortKey) =>
  typeof a === "string" || typeof b === "string" ? a === b : a.field === b.field;

function SortHeader({ label, numeric, sortKey, sort, onSortChange }: {
  label: string;
  numeric?: boolean;
  sortKey: SortKey;
  sort: Sort;
  onSortChange: (sort: Sort) => void;
}) {
  const active = sameKey(sort.key, sortKey);
  return (
    <th className={numeric ? "num" : undefined} aria-sort={active ? (sort.desc ? "descending" : "ascending") : "none"}>
      <button type="button" onClick={() => onSortChange(active ? { key: sortKey, desc: !sort.desc } : { key: sortKey, desc: false })}>
        {label}
        <span className="sort-mark" aria-hidden="true">
          {active ? (sort.desc ? "▼" : "▲") : ""}
        </span>
      </button>
    </th>
  );
}

export function LibraryTable({ items, selectedId, onSelect, sort, onSortChange, onToggleFavorite, columns = [] }: Props) {
  const [first, second, ...rest] = COLUMNS;
  const header = (c: (typeof COLUMNS)[number]) => (
    <SortHeader key={c.key} label={c.label} numeric={c.numeric} sortKey={c.key} sort={sort} onSortChange={onSortChange} />
  );

  return (
    <table className="library-table">
      <thead>
        <tr>
          <th className="fav-col">
            <span className="visually-hidden">Favorite</span>
          </th>
          {header(first)}
          {header(second)}
          {columns.map((f) => (
            <SortHeader
              key={f.id}
              label={f.name}
              numeric={f.kind === "number" || f.kind === "number_range"}
              sortKey={{ field: f.id }}
              sort={sort}
              onSortChange={onSortChange}
            />
          ))}
          {rest.map(header)}
        </tr>
      </thead>
      <tbody>
        {items.map((s) => (
          <tr
            key={s.id}
            aria-selected={s.id === selectedId}
            tabIndex={0}
            onClick={() => onSelect(s.id)}
            onKeyDown={(e) => {
              if (e.target === e.currentTarget && (e.key === "Enter" || e.key === " ")) {
                e.preventDefault();
                onSelect(s.id);
              }
            }}
          >
            <td className="fav-col">
              <button
                type="button"
                className="star"
                aria-label={`Favorite ${s.name}`}
                aria-pressed={s.favorite}
                onClick={(e) => {
                  e.stopPropagation();
                  onToggleFavorite(s.id, !s.favorite);
                }}
              >
                {s.favorite ? "★" : "☆"}
              </button>
            </td>
            <td className="name">
              {s.name}
              {s.partCount > 1 && <span className="parts-badge">{s.partCount} parts</span>}
            </td>
            <td className={s.categoryName ? undefined : "muted"}>{s.categoryName ?? "No category"}</td>
            {columns.map((f) => {
              const v = s.fieldValues.find((x) => x.fieldId === f.id);
              return (
                <td key={f.id} className={f.kind === "number" || f.kind === "number_range" ? "num field-cell" : "field-cell"}>
                  {v ? formatFieldValue(f, v.value) : ""}
                </td>
              );
            })}
            <td>{s.author}</td>
            <td>{s.mcVersion}</td>
            <td className="num">{formatSize(s.size)}</td>
            <td className="num">{s.blockCount.toLocaleString()}</td>
            <td>{new Date(s.createdAt).toLocaleDateString()}</td>
          </tr>
        ))}
      </tbody>
    </table>
  );
}
