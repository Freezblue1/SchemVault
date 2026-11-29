import { useEffect, useId, useState } from "react";
import type { ItemInfo } from "../../api/vault";
import { ItemIcon } from "../ItemIcon";

interface Props {
  /** Accessible name of the search box, e.g. "Search Output items". */
  label: string;
  findItems: (query: string) => Promise<ItemInfo[]>;
  onPick: (item: ItemInfo) => void;
  /** Item ids already picked; hidden from the results. */
  exclude?: string[];
  /** Text shown in the empty box. */
  placeholder?: string;
}

/**
 * Search box with a short result list. Typing an exact id ("minecraft:foo") offers it even when
 * the game's item list isn't available.
 */
export function ItemSearch({ label, findItems, onPick, exclude = [], placeholder = "Find an item…" }: Props) {
  const [query, setQuery] = useState("");
  const [results, setResults] = useState<ItemInfo[]>([]);
  const listId = useId();

  useEffect(() => {
    const q = query.trim();
    if (!q) {
      setResults([]);
      return;
    }
    let cancelled = false;
    const t = setTimeout(() => {
      void findItems(q).then((r) => {
        if (cancelled) return;
        const typedId = /^[a-z0-9_.-]+:[a-z0-9_./-]+$/.test(q) && !r.some((i) => i.id === q);
        setResults(typedId ? [...r, { id: q, name: q }] : r);
      });
    }, 120);
    return () => {
      cancelled = true;
      clearTimeout(t);
    };
  }, [query, findItems]);

  const shown = results.filter((r) => !exclude.includes(r.id)).slice(0, 8);

  return (
    <div className="item-search">
      <input
        type="search"
        aria-label={label}
        aria-controls={listId}
        placeholder={placeholder}
        value={query}
        onChange={(e) => setQuery(e.target.value)}
      />
      {shown.length > 0 && (
        <ul id={listId} className="item-results">
          {shown.map((it) => (
            <li key={it.id}>
              <button
                type="button"
                onClick={() => {
                  onPick(it);
                  setQuery("");
                }}
              >
                <ItemIcon itemId={it.id} /> {it.name} <span className="muted">{it.id.replace(/^minecraft:/, "")}</span>
              </button>
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}
