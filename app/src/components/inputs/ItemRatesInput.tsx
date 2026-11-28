import { useState } from "react";
import type { ItemInfo, ItemRate } from "../../api/vault";
import { itemLabel } from "../../format";
import { ItemIcon } from "../ItemIcon";
import { ItemSearch } from "./ItemSearch";

interface Props {
  name: string;
  value: ItemRate[];
  onChange: (items: ItemRate[]) => void;
  findItems: (query: string) => Promise<ItemInfo[]>;
}

export function ItemRatesInput({ name, value, onChange, findItems }: Props) {
  const [names, setNames] = useState<Record<string, string>>({});
  const label = (id: string) => names[id] ?? itemLabel(id);

  return (
    <div className="item-rates">
      {value.length > 0 && (
        <ul className="item-rate-rows">
          {value.map((it) => (
            <li key={it.itemId}>
              <ItemIcon itemId={it.itemId} />
              <span className="item-name">{label(it.itemId)}</span>
              <input
                type="number"
                min={0}
                placeholder="rate"
                aria-label={`${label(it.itemId)} per hour`}
                value={it.rate ?? ""}
                onChange={(e) => {
                  const rate = e.target.value === "" ? null : Number(e.target.value);
                  onChange(value.map((x) => (x.itemId === it.itemId ? { ...x, rate } : x)));
                }}
              />
              <span className="muted">/h</span>
              <button
                type="button"
                className="icon-button"
                aria-label={`Remove ${label(it.itemId)}`}
                onClick={() => onChange(value.filter((x) => x.itemId !== it.itemId))}
              >
                ×
              </button>
            </li>
          ))}
        </ul>
      )}
      <ItemSearch
        label={`Add to ${name}`}
        findItems={findItems}
        exclude={value.map((v) => v.itemId)}
        onPick={(it) => {
          setNames((n) => ({ ...n, [it.id]: it.name }));
          onChange([...value, { itemId: it.id, rate: null }]);
        }}
      />
    </div>
  );
}
