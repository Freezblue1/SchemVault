// Typed wrappers around the Rust backend's Tauri commands.
import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

export type Size = [number, number, number];

export interface SchematicSummary {
  id: string;
  name: string;
  author: string;
  mcVersion: string;
  size: Size;
  blockCount: number;
  hasPreview: boolean;
  createdAt: string;
}

export interface Material {
  itemId: string;
  count: number;
}

export interface SchematicDetail extends SchematicSummary {
  updatedAt: string;
  description: string;
  notes: string;
  sourceUrl: string;
  favorite: boolean;
  categoryId: string | null;
  litematicVersion: number;
  mcDataVersion: number;
  regionCount: number;
  originalFilename: string;
  fileCreatedAt: string | null;
  fileModifiedAt: string | null;
  sha256: string;
  materials: Material[];
  previewPngBase64: string | null;
}

export interface ImportProgress {
  done: number;
  total: number;
  current: string;
}

export interface ImportReport {
  imported: { id: string; name: string }[];
  duplicates: { path: string; existingId: string; previouslyDeleted: boolean }[];
  skipped: number;
  failed: { path: string; reason: string }[];
}

export const listSchematics = () => invoke<SchematicSummary[]>("list_schematics");

export const getSchematic = (id: string) => invoke<SchematicDetail | null>("get_schematic", { id });

export const importPaths = (paths: string[]) => invoke<ImportReport>("import_paths", { paths });

export const onImportProgress = (cb: (p: ImportProgress) => void): Promise<UnlistenFn> =>
  listen<ImportProgress>("import://progress", (e) => cb(e.payload));
