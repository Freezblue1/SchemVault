// Addresses for images the backend serves through its `icon` and `preview` schemes.
import { convertFileSrc } from "@tauri-apps/api/core";

/** The inventory icon of an item id such as `minecraft:iron_ingot` (404 when unknown). */
export const iconUrl = (itemId: string) => convertFileSrc(itemId, "icon");

/** The preview image stored for a schematic. */
export const previewUrl = (schematicId: string) => convertFileSrc(schematicId, "preview");
