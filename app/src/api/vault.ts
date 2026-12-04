// Typed wrappers around the Rust backend's Tauri commands. Shapes mirror the Rust types (camelCase).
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
  categoryId: string | null;
  categoryName: string | null;
  favorite: boolean;
  /** Values of the fields passed as `includeFields`; empty otherwise. */
  fieldValues: FieldValueEntry[];
  /** How many parts (files) the farm has. */
  partCount: number;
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
  litematicVersion: number;
  mcDataVersion: number;
  regionCount: number;
  originalFilename: string;
  fileCreatedAt: string | null;
  fileModifiedAt: string | null;
  sha256: string;
  materials: Material[];
  previewPngBase64: string | null;
  fieldValues: FieldValueEntry[];
  /** The farm's parts, in order; `materials` are their totals. */
  parts: Part[];
}

export interface Part {
  id: string;
  name: string;
  sortOrder: number;
  mcVersion: string;
  mcDataVersion: number;
  size: Size;
  blockCount: number;
  regionCount: number;
  originalFilename: string;
}

export interface SchematicEdit {
  name: string;
  categoryId: string | null;
  description: string;
  author: string;
  sourceUrl: string;
  notes: string;
  favorite: boolean;
}

// ---- Categories and fields ----

export interface Category {
  id: string;
  name: string;
  sortOrder: number;
  schematicCount: number;
}

export type FieldKind =
  | "text"
  | "number"
  | "number_range"
  | "boolean"
  | "single_choice"
  | "tags"
  | "items_with_rates"
  | "version_range";

export interface FieldConfig {
  min?: number;
  max?: number;
  step?: number;
  unit?: string;
  long?: boolean;
}

export interface FieldOption {
  id: string;
  label: string;
  color: string | null;
  iconItem: string | null;
  sortOrder: number;
}

export interface Field {
  id: string;
  categoryId: string | null;
  name: string;
  kind: FieldKind;
  sortOrder: number;
  config: FieldConfig;
  options: FieldOption[];
}

export interface NewField {
  categoryId: string | null;
  name: string;
  kind: FieldKind;
  config?: FieldConfig;
}

export interface ItemRate {
  itemId: string;
  rate: number | null;
}

export type FieldValue =
  | { kind: "text"; value: string }
  | { kind: "number"; value: number }
  | { kind: "number_range"; value: { min: number; max: number } }
  | { kind: "boolean"; value: boolean }
  | { kind: "single_choice"; value: string }
  | { kind: "tags"; value: string[] }
  | { kind: "items_with_rates"; value: ItemRate[] }
  | { kind: "version_range"; value: { from: string; to: string | null } };

export interface FieldValueEntry {
  fieldId: string;
  value: FieldValue;
}

// ---- Filters ----

export interface Range {
  min: number | null;
  max: number | null;
}

export interface VersionSpan {
  from: string | null;
  to: string | null;
}

export interface Builtins {
  favorite: boolean | null;
  sizeX: Range;
  sizeY: Range;
  sizeZ: Range;
  blockCount: Range;
  madeIn: VersionSpan | null;
}

export interface Condition {
  fieldId: string;
  text: string | null;
  range: Range | null;
  boolean: boolean | null;
  options: string[];
  items: string[];
  minRate: number | null;
}

/** `null` = all categories, `"none"` = no category, otherwise a category id. */
export type CategoryFilter = null | "none" | string;

export interface FilterDefinition {
  category: CategoryFilter;
  search: string;
  compatibleWith: string | null;
  builtins: Builtins;
  conditions: Condition[];
  /** Restricts to these schematics; never saved. */
  ids?: string[] | null;
}

export type SortKey =
  | "name"
  | "category"
  | "author"
  | "mcVersion"
  | "volume"
  | "blockCount"
  | "createdAt"
  | { field: string };

export interface Sort {
  key: SortKey;
  desc: boolean;
}

export interface QueryResult {
  items: SchematicSummary[];
  droppedConditions: string[];
}

export interface SavedFilter {
  id: string;
  name: string;
  definition: FilterDefinition;
  sortOrder: number;
}

export interface VersionChoice {
  label: string;
  dataVersion: number;
  isLine: boolean;
}

export interface ItemInfo {
  id: string;
  name: string;
}

// ---- Import ----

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

// ---- Commands ----

export const querySchematics = (filter: FilterDefinition, sort: Sort, includeFields: string[] = []) =>
  invoke<QueryResult>("query_schematics", { filter, sort, includeFields });
export const getSchematic = (id: string) => invoke<SchematicDetail | null>("get_schematic", { id });
export const updateSchematic = (id: string, edit: SchematicEdit) => invoke<void>("update_schematic", { id, edit });
export const setFieldValue = (schematicId: string, fieldId: string, value: FieldValue | null) =>
  invoke<void>("set_field_value", { schematicId, fieldId, value });
export const setFavorite = (id: string, favorite: boolean) => invoke<void>("set_favorite", { id, favorite });
export const deleteSchematic = (id: string) => invoke<void>("delete_schematic", { id });
export const addPart = (schematicId: string, path: string) => invoke<SchematicDetail>("add_part", { schematicId, path });
export const joinSchematics = (targetId: string, otherId: string) =>
  invoke<SchematicDetail>("join_schematics", { targetId, otherId });
export const renamePart = (partId: string, name: string) => invoke<void>("rename_part", { partId, name });
export const removePart = (partId: string) => invoke<void>("remove_part", { partId });
export const splitPart = (partId: string) => invoke<string>("split_part", { partId });

export const listCategories = () => invoke<Category[]>("list_categories");
export const createCategory = (name: string) => invoke<Category>("create_category", { name });
export const renameCategory = (id: string, name: string) => invoke<void>("rename_category", { id, name });
export const reorderCategories = (ids: string[]) => invoke<void>("reorder_categories", { ids });
export const deleteCategory = (id: string) => invoke<number>("delete_category", { id });

export const listFields = (categoryId: string | null) => invoke<Field[]>("list_fields", { categoryId });
export const listAllFields = () => invoke<Field[]>("list_all_fields");
export const createField = (field: NewField) => invoke<Field>("create_field", { field });
export const renameField = (id: string, name: string) => invoke<void>("rename_field", { id, name });
export const updateFieldConfig = (id: string, config: FieldConfig) => invoke<void>("update_field_config", { id, config });
export const reorderFields = (ids: string[]) => invoke<void>("reorder_fields", { ids });
export const deleteField = (id: string) => invoke<void>("delete_field", { id });
export const addOption = (fieldId: string, label: string, color: string | null = null, iconItem: string | null = null) =>
  invoke<FieldOption>("add_option", { fieldId, label, color, iconItem });
export const updateOption = (id: string, label: string, color: string | null, iconItem: string | null) =>
  invoke<void>("update_option", { id, label, color, iconItem });
export const reorderOptions = (fieldId: string, ids: string[]) => invoke<void>("reorder_options", { fieldId, ids });
export const deleteOption = (id: string) => invoke<void>("delete_option", { id });

export const listSavedFilters = () => invoke<SavedFilter[]>("list_saved_filters");
export const saveFilter = (name: string, definition: FilterDefinition) =>
  invoke<SavedFilter>("save_filter", { name, definition });
export const renameSavedFilter = (id: string, name: string) => invoke<void>("rename_saved_filter", { id, name });
export const deleteSavedFilter = (id: string) => invoke<void>("delete_saved_filter", { id });

export const listVersionChoices = () => invoke<VersionChoice[]>("list_version_choices");
export const searchItems = (query: string, limit = 20) => invoke<ItemInfo[]>("search_items", { query, limit });

// ---- Color schemes ----

export interface SchemeLine {
  source: string;
  target: string;
  /** Used when the target doesn't exist in the schematic's version. */
  fallback: string | null;
}

export interface Scheme {
  /** `builtin:<color>` or a user scheme's id. */
  key: string;
  name: string;
  builtin: boolean;
  lines: SchemeLine[];
}

export type LineOutcome =
  | { kind: "replaced"; target: string }
  | { kind: "fallback"; target: string }
  | { kind: "keptMissing"; target: string }
  | { kind: "protected" }
  | { kind: "notPresent" };

export type Trait = "spawning" | "transparency" | "light" | "slipperiness" | "blastResistance";

export type RecolorWarning =
  | { kind: "changes"; what: Trait; from: string; to: string }
  | { kind: "notChecked"; block: string };

export interface SourceChange {
  source: string;
  count: number;
  outcome: LineOutcome;
  warnings: RecolorWarning[];
}

export interface RecolorPlan {
  tableVersion: string;
  tableNote: "unknownVersion" | "olderThanTables" | null;
  changes: SourceChange[];
  before: Record<string, number>;
  after: Record<string, number>;
}

export interface BlockChoice {
  id: string;
  name: string;
}

export const listColorSchemes = () => invoke<Scheme[]>("list_color_schemes");
export const createColorScheme = (name: string) => invoke<Scheme>("create_color_scheme", { name });
export const renameColorScheme = (key: string, name: string) => invoke<void>("rename_color_scheme", { key, name });
export const duplicateColorScheme = (key: string) => invoke<Scheme>("duplicate_color_scheme", { key });
export const deleteColorScheme = (key: string) => invoke<void>("delete_color_scheme", { key });
export const setSchemeLines = (key: string, lines: SchemeLine[]) => invoke<void>("set_scheme_lines", { key, lines });
export const getProtectedBlocks = (schematicId: string) => invoke<string[]>("get_protected_blocks", { schematicId });
export const setProtectedBlocks = (schematicId: string, blocks: string[]) =>
  invoke<void>("set_protected_blocks", { schematicId, blocks });
export const planRecolor = (schematicId: string, schemeKey: string) =>
  invoke<RecolorPlan>("plan_recolor", { schematicId, schemeKey });
export const saveRecolor = (schematicId: string, schemeKey: string, path: string) =>
  invoke<RecolorPlan>("save_recolor", { schematicId, schemeKey, path });
export const saveRecolorParts = (schematicId: string, schemeKey: string, folder: string) =>
  invoke<{ plan: RecolorPlan; files: string[] }>("save_recolor_parts", { schematicId, schemeKey, folder });
/** The given block ids that don't exist in the newest supported version. */
export const unknownBlocks = (ids: string[]) => invoke<string[]>("unknown_blocks", { ids });
export const searchBlocks = (query: string, limit = 20) => invoke<BlockChoice[]>("search_blocks", { query, limit });

export const importPaths = (paths: string[]) => invoke<ImportReport>("import_paths", { paths });
export const onImportProgress = (cb: (p: ImportProgress) => void): Promise<UnlistenFn> =>
  listen<ImportProgress>("import://progress", (e) => cb(e.payload));

// ---- Settings, CurseForge instances, backups ----

export interface Settings {
  /** `null` = the default folder. */
  instancesDir: string | null;
  defaultInstancesDir: string | null;
  apiEnabled: boolean;
  apiRunning: boolean;
}

export type Loader = "fabric" | "quilt" | "forge" | "neoForge" | "vanilla" | "other";
export type InstanceStatus = "notFabric" | "noBuild" | "upToDate" | "updateAvailable" | "newerInstalled" | "notInstalled";

export interface Instance {
  name: string;
  path: string;
  gameVersion: string;
  loader: Loader;
  litematica: string | null;
  malilib: string | null;
  companion: string | null;
  status: InstanceStatus;
  /** The bundled version this instance would get, when there's a build for it. */
  bundledVersion: string | null;
}

export interface InstancesList {
  dir: string | null;
  exists: boolean;
  bundledVersion: string | null;
  instances: Instance[];
}

export interface BackupManifest {
  format: number;
  appVersion: string;
  createdAt: string;
  schematicCount: number;
  fileCount: number;
}

export interface RestorePreview {
  token: string;
  manifest: BackupManifest;
  /** Schematics in the backup. */
  schematicCount: number;
  /** Schematics in the current library. */
  currentCount: number;
}

export interface RestoreResult {
  safetyBackup: string;
  schematicCount: number;
}

export interface AppInfo {
  version: string;
  dataDir: string;
  backupsDir: string;
}

export const getSettings = () => invoke<Settings>("get_settings");
export const setInstancesDir = (path: string | null) => invoke<Settings>("set_instances_dir", { path });
export const setApiEnabled = (enabled: boolean) => invoke<Settings>("set_api_enabled", { enabled });
export const listInstances = () => invoke<InstancesList>("list_instances");
export const installMod = (instancePath: string) => invoke<Instance>("install_mod", { instancePath });
export const exportBackup = (path: string) => invoke<BackupManifest>("export_backup", { path });
export const inspectBackup = (path: string) => invoke<RestorePreview>("inspect_backup", { path });
export const restoreBackup = (token: string) => invoke<RestoreResult>("restore_backup", { token });
export const cancelRestore = (token: string) => invoke<void>("cancel_restore", { token });
export const appInfo = () => invoke<AppInfo>("app_info");
export const openPath = (path: string) => invoke<void>("open_path", { path });
