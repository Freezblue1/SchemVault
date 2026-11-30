// Per-viewer view settings kept in this browser profile. Storage can be missing or blocked, so
// every access is guarded and the defaults always work.

export type View = "list" | "grid";

const VIEW_KEY = "schematic-vault.view";
const columnsKey = (categoryId: string) => `schematic-vault.columns.${categoryId}`;

function read(key: string): string | null {
  try {
    return localStorage.getItem(key);
  } catch {
    return null;
  }
}

function write(key: string, value: string) {
  try {
    localStorage.setItem(key, value);
  } catch {
    // Not remembered this time; the view still works.
  }
}

export const loadView = (): View => (read(VIEW_KEY) === "grid" ? "grid" : "list");

export const saveView = (v: View) => write(VIEW_KEY, v);

/** Field ids chosen as table columns for a category. */
export function loadColumns(categoryId: string): string[] {
  const raw = read(columnsKey(categoryId));
  if (!raw) return [];
  try {
    const parsed: unknown = JSON.parse(raw);
    return Array.isArray(parsed) ? parsed.filter((x): x is string => typeof x === "string") : [];
  } catch {
    return [];
  }
}

const RECOLOR_DIR_KEY = "schematic-vault.recolor-dir";

/** The folder the last recolored file was saved in. */
export const loadRecolorDir = (): string | null => read(RECOLOR_DIR_KEY) || null;

export const saveRecolorDir = (dir: string) => write(RECOLOR_DIR_KEY, dir);

export const saveColumns = (categoryId: string, ids: string[]) => write(columnsKey(categoryId), JSON.stringify(ids));
