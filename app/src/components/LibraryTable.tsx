import type { SchematicSummary, Sort, SortKey } from "../api/vault";
import { formatSize } from "../format";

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
}

export function LibraryTable({ items, selectedId, onSelect, sort, onSortChange, onToggleFavorite }: Props) {
  const toggle = (key: BuiltinKey) =>
    onSortChange(sort.key === key ? { key, desc: !sort.desc } : { key, desc: false });

  return (
    <table className="library-table">
      <thead>
        <tr>
          <th className="fav-col">
            <span className="visually-hidden">Favorite</span>
          </th>
          {COLUMNS.map((c) => {
            const active = sort.key === c.key;
            return (
              <th
                key={c.key}
                className={c.numeric ? "num" : undefined}
                aria-sort={active ? (sort.desc ? "descending" : "ascending") : "none"}
              >
                <button type="button" onClick={() => toggle(c.key)}>
                  {c.label}
                  <span className="sort-mark" aria-hidden="true">
                    {active ? (sort.desc ? "▼" : "▲") : ""}
                  </span>
                </button>
              </th>
            );
          })}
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
            <td className="name">{s.name}</td>
            <td className={s.categoryName ? undefined : "muted"}>{s.categoryName ?? "No category"}</td>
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
