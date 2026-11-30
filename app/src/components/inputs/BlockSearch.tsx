import { useCallback } from "react";
import { searchBlocks } from "../../api/vault";
import { ItemSearch } from "./ItemSearch";

interface Props {
  label: string;
  /** Gets the block id without namespace, e.g. `smooth_stone_slab`. */
  onPick: (blockId: string) => void;
  placeholder?: string;
}

/** Search over the blocks of the newest supported version, with icons. */
export function BlockSearch({ label, onPick, placeholder = "Find a block…" }: Props) {
  const find = useCallback(
    async (q: string) => (await searchBlocks(q)).map((b) => ({ id: `minecraft:${b.id}`, name: b.name })),
    [],
  );
  return <ItemSearch label={label} placeholder={placeholder} findItems={find} onPick={(it) => onPick(it.id.replace(/^minecraft:/, ""))} />;
}
