import type { Size } from "./api/vault";

export const formatSize = ([x, y, z]: Size) => `${x} × ${y} × ${z}`;

/** "minecraft:smooth_stone_slab" → "Smooth stone slab" */
export function itemLabel(itemId: string): string {
  const [ns, id] = itemId.includes(":") ? itemId.split(":", 2) : ["minecraft", itemId];
  const words = id.replace(/_/g, " ");
  const label = words.charAt(0).toUpperCase() + words.slice(1);
  return ns === "minecraft" ? label : `${label} (${ns})`;
}

/** Compare labels like "1.20.4", "~1.21.10", "26.1.x", "unknown" by their numbers. */
export function compareVersions(a: string, b: string): number {
  const parts = (v: string) => v.replace(/^~/, "").split(".").map((p) => (/^\d+$/.test(p) ? Number(p) : -1));
  const pa = parts(a);
  const pb = parts(b);
  for (let i = 0; i < Math.max(pa.length, pb.length); i++) {
    const d = (pa[i] ?? 0) - (pb[i] ?? 0);
    if (d !== 0) return d;
  }
  return 0;
}
