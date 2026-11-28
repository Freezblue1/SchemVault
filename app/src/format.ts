import type { Field, FieldValue, ItemRate, Size } from "./api/vault";

export const formatSize = ([x, y, z]: Size) => `${x} × ${y} × ${z}`;

/** "minecraft:smooth_stone_slab" → "Smooth stone slab" */
export function itemLabel(itemId: string): string {
  const [ns, id] = itemId.includes(":") ? itemId.split(":", 2) : ["minecraft", itemId];
  const words = id.replace(/_/g, " ");
  const label = words.charAt(0).toUpperCase() + words.slice(1);
  return ns === "minecraft" ? label : `${label} (${ns})`;
}

/** "Iron ingot — 12,000/h", or just the name without a rate. */
export const formatItemRate = (it: ItemRate) =>
  it.rate != null ? `${itemLabel(it.itemId)} — ${it.rate.toLocaleString()}/h` : itemLabel(it.itemId);

/** A field value as one line of text, for table cells and wherever chips don't fit. */
export function formatFieldValue(field: Field, value: FieldValue): string {
  const label = (id: string) => field.options.find((o) => o.id === id)?.label;
  switch (value.kind) {
    case "text":
      return value.value;
    case "number":
      return `${value.value.toLocaleString()}${field.config.unit ? ` ${field.config.unit}` : ""}`;
    case "number_range":
      return `${value.value.min.toLocaleString()} – ${value.value.max.toLocaleString()}`;
    case "boolean":
      return value.value ? "Yes" : "No";
    case "single_choice":
      return label(value.value) ?? "";
    case "tags":
      return value.value
        .map(label)
        .filter((l): l is string => !!l)
        .join(", ");
    case "items_with_rates":
      return value.value.map(formatItemRate).join(", ");
    case "version_range":
      return value.value.to ? `${value.value.from} – ${value.value.to}` : `${value.value.from} and newer`;
  }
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
