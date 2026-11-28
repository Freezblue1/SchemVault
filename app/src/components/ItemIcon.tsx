import { useState } from "react";
import { iconUrl } from "../api/images";

interface Props {
  /** e.g. `minecraft:iron_ingot` */
  itemId: string;
  /** Edge length in pixels. */
  size?: number;
}

/**
 * An item's inventory icon. Decorative: the item's name is always shown next to it. When the game
 * has no flat icon for the item (chests, banners, heads) or no game jar was found, shows the
 * item's first letter instead.
 */
export function ItemIcon({ itemId, size = 16 }: Props) {
  const [failedId, setFailedId] = useState<string | null>(null);
  if (failedId === itemId) {
    const letter = itemId.replace(/^[^:]*:/, "").charAt(0).toUpperCase();
    return (
      <span className="item-icon letter" style={{ width: size, height: size, fontSize: size * 0.65 }} aria-hidden="true">
        {letter}
      </span>
    );
  }
  return (
    <img
      className="item-icon"
      src={iconUrl(itemId)}
      alt=""
      width={size}
      height={size}
      loading="lazy"
      onError={() => setFailedId(itemId)}
    />
  );
}
