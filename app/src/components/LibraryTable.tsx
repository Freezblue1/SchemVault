import { useMemo, useState } from "react";
import type { SchematicSummary } from "../api/vault";
import { formatSize, compareVersions } from "../format";

type SortKey = "name" | "author" | "mcVersion" | "volume" | "blockCount" | "createdAt";

const COLUMNS: { key: SortKey; label: string; numeric?: boolean }[] = [
  { key: "name", label: "Name" },
  { key: "author", label: "Author" },
  { key: "mcVersion", label: "Version" },
  { key: "volume", label: "Size", numeric: true },
  { key: "blockCount", label: "Blocks", numeric: true },
  { key: "createdAt", label: "Added" },
];

const collator = new Intl.Collator(undefined, { numeric: true, sensitivity: "base" });

function compare(a: SchematicSummary, b: SchematicSummary, key: SortKey): number {
  switch (key) {
    case "volume":
      return a.size[0] * a.size[1] * a.size[2] - b.size[0] * b.size[1] * b.size[2];
    case "blockCount":
      return a.blockCount - b.blockCount;
    case "mcVersion":
      return compareVersions(a.mcVersion, b.mcVersion);
    default:
      return collator.compare(a[key], b[key]);
  }
}

interface Props {
  items: SchematicSummary[];
  selectedId: string | null;
  onSelect: (id: string) => void;
}

export function LibraryTable({ items, selectedId, onSelect }: Props) {
  const [sort, setSort] = useState<{ key: SortKey; dir: 1 | -1 } | null>(null);

  const rows = useMemo(() => {
    if (!sort) return items;
    return [...items].sort((a, b) => compare(a, b, sort.key) * sort.dir);
  }, [items, sort]);

  const toggle = (key: SortKey) =>
    setSort((s) => (s?.key === key ? { key, dir: s.dir === 1 ? -1 : 1 } : { key, dir: 1 }));

  return (
    <table className="library-table">
      <thead>
        <tr>
          {COLUMNS.map((c) => {
            const active = sort?.key === c.key;
            return (
              <th
                key={c.key}
                className={c.numeric ? "num" : undefined}
                aria-sort={active ? (sort.dir === 1 ? "ascending" : "descending") : "none"}
              >
                <button type="button" onClick={() => toggle(c.key)}>
                  {c.label}
                  <span className="sort-mark" aria-hidden="true">
                    {active ? (sort.dir === 1 ? "▲" : "▼") : ""}
                  </span>
                </button>
              </th>
            );
          })}
        </tr>
      </thead>
      <tbody>
        {rows.map((s) => (
          <tr
            key={s.id}
            aria-selected={s.id === selectedId}
            tabIndex={0}
            onClick={() => onSelect(s.id)}
            onKeyDown={(e) => {
              if (e.key === "Enter" || e.key === " ") {
                e.preventDefault();
                onSelect(s.id);
              }
            }}
          >
            <td className="name">{s.name}</td>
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
