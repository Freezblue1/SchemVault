# Phase 1 — Foundations Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Drop a folder of `.litematic` files on the app and see each one listed with correct metadata, stored by content hash, duplicates detected.

**Architecture:** Tauri 2 app in `app/`. Rust backend split into `litematic/` (NBT tree + typed views + codec), `db/` (rusqlite + migrations + repository trait), `library/` (content-hash file store), `import/` (pipeline), `commands/` (thin Tauri handlers). React UI calls three commands and listens to one progress event.

**Tech Stack:** Tauri 2.x, React 19 + TypeScript + Vite, TanStack Query, Vitest + Testing Library; Rust: fastnbt 2.6, flate2, rusqlite (bundled) + rusqlite_migration, uuid v4, sha2, image (png), walkdir, chrono, thiserror, serde; dev: tempfile, proptest.

**Spec:** `docs/superpowers/specs/2026-11-27-phase1-foundations-design.md` (brief: `docs/project-spec.md`)

## Global Constraints

- Original files are never modified; the stored copy is byte-identical to the dropped file.
- Every record: UUID v4 `id`, `created_at`, `updated_at` (UTC ISO-8601), `deleted_at` (NULL = live).
- All data access goes through the repository layer; Tauri commands contain no SQL.
- One bad file never aborts a batch import.
- Bundle identifier `com.schematicvault.app`; product name `Schematic Vault`.
- Round-trip "identical" = decoded NBT trees equal (`fastnbt::Value` equality), not gzip bytes.
- Tauri must be 2.x (crates.io's newest is a 3.0 alpha — pin `tauri = "2"`).

## Review Focus

1. **Non-ASCII filenames** (half the fixtures have Chinese names) — import, storage and display must work; covered by the fixture-folder import test asserting all 8 rows.
2. **Corrupt / non-litematic file inside a dropped folder** — reported with a reason, the rest imported; Task 5 test `corrupt_file_reported_others_imported`.
3. **The same file twice in one drop** (two copies with different names) — second is a duplicate, not a second row or a UNIQUE-constraint crash; Task 5 test `same_file_twice_in_one_batch`.
4. **Multi-region schematics** — none in the fixtures; block count, materials and enclosing size must sum regions; Task 3 test `multi_region_counts_sum` builds a 2-region tree in memory.
5. **Empty or "Unnamed" metadata name** — falls back to the filename stem; Task 5 test `unnamed_falls_back_to_filename`.

---

### Task 1: Scaffold monorepo and Tauri app

**Files:**
- Create: `app/` via `npm create tauri-app@latest app -- --template react-ts --manager npm --identifier com.schematicvault.app`, then set `productName`/window title "Schematic Vault" in `app/src-tauri/tauri.conf.json`.
- Create: `README.md`, `CHANGELOG.md` (Keep a Changelog, `## [Unreleased]`), `mod/README.md` ("Companion mod — Phase 5").
- Move: the 8 `*.litematic` files from repo root → `app/src-tauri/tests/fixtures/`.
- Modify: `.gitignore` (add `app/src-tauri/target/`, `app/dist/`, `app/node_modules/`).

- [ ] Step 1: Scaffold; add Rust deps to `app/src-tauri/Cargo.toml` (listed in Tech Stack, `tauri = "2"`, `tauri-plugin-dialog = "2"`, rusqlite `features = ["bundled"]`, uuid `features = ["v4"]`), npm deps `@tauri-apps/plugin-dialog @tanstack/react-query`, dev `vitest jsdom @testing-library/react @testing-library/jest-dom`; `"test": "vitest run"` script.
- [ ] Step 2: Verify: `cargo build` in `app/src-tauri` succeeds; `npm run build` in `app/` succeeds.
- [ ] Step 3: Commit `chore: scaffold Tauri app and monorepo layout`.

### Task 2: Block-state bit array codec

**Files:** Create `app/src-tauri/src/litematic/codec.rs`, `app/src-tauri/src/litematic/mod.rs`.

**Interfaces — Produces:**
- `pub fn bits_for(palette_len: usize) -> u32` — `max(2, ceil(log2(palette_len)))`.
- `pub fn decode(longs: &[i64], bits: u32, count: usize) -> Vec<u32>`
- `pub fn encode(values: &[u32], bits: u32) -> Vec<i64>` — output length `ceil(count·bits / 64)`.

Packing (Litematica `LitematicaBitArray`): entry `i` starts at bit `i·bits`; `startLong = bit/64`, `endLong = (bit+bits-1)/64`; if they differ, low part from `startLong >>> offset`, high part from `endLong << (64-offset)`.

- [ ] Step 1: Tests (in-module): `bits_for(1)==2, bits_for(4)==2, bits_for(5)==3, bits_for(17)==5`; proptest `roundtrip(values, bits in 2..=12)` with values `< 2^bits`, lengths 0..2000 — `decode(&encode(&v,b),b,v.len()) == v`; explicit spanning case: bits 5, 13 entries (entry 12 spans longs 0/1).
- [ ] Step 2: Run `cargo test codec` → fails (unresolved). Step 3: implement. Step 4: passes.
- [ ] Step 5: Commit `feat(litematic): bit array codec`.

### Task 3: Litematic reader, writer, analysis

**Files:** Create `app/src-tauri/src/litematic/{model.rs, materials.rs, preview.rs}`, `app/src-tauri/src/mcversion.rs`; tests `app/src-tauri/tests/litematic.rs`.

**Interfaces — Produces:**
- `pub struct Litematic { pub root: fastnbt::Value }`; `Litematic::from_bytes(&[u8]) -> Result<Self, LitematicError>` (gunzip + parse; root must be a compound with `Regions` and `Metadata`); `to_bytes(&self) -> Result<Vec<u8>, LitematicError>` (gzip).
- `fn header(&self) -> Result<Header>`: `Header { version: i32, sub_version: Option<i32>, data_version: i32, name: String, author: String, description: String, enclosing_size: [i32;3] /* abs */, total_blocks: Option<i64>, time_created: Option<i64>, time_modified: Option<i64>, preview: Option<Vec<i32>> }`.
- `fn regions(&self) -> Result<Vec<Region>>`: `Region { name: String, position: [i32;3], size: [i32;3] /* signed */, palette: Vec<BlockState>, block_states: Vec<i64> }`; `Region::volume() -> usize` (product of abs sizes); `Region::indices() -> Vec<u32>`.
- `BlockState { name: String, properties: BTreeMap<String,String> }`.
- `pub fn block_count(regions: &[Region]) -> u64` — excludes `minecraft:air|cave_air|void_air`.
- `pub fn material_list(regions: &[Region]) -> BTreeMap<String, u64>` (materials.rs) — item id → count; rules from the design doc (double slab ×2; upper halves of doors/beds/tall plants ×0 — bed counts `part=head` only; `wall_torch`→`torch`, `soul_wall_torch`→`soul_torch`, `redstone_wall_torch`→`redstone_torch`, `*_wall_sign`→`*_sign`, `*_wall_hanging_sign`→`*_hanging_sign`, `*_wall_banner`→`*_banner`, `*_wall_head`→`*_head`, `*_wall_skull`→`*_skull`, `*_wall_fan`→`*_fan`; `water|lava|bubble_column|air variants|piston_head|moving_piston|fire|soul_fire|nether_portal|end_portal|end_gateway`→0; `redstone_wire`→`redstone`; `tripwire`→`string`; `wheat`→`wheat_seeds`, `carrots`→`carrot`, `potatoes`→`potato`, `beetroots`→`beetroot_seeds`, `cocoa`→`cocoa_beans`, `sweet_berry_bush`→`sweet_berries`, `melon_stem|attached_melon_stem`→`melon_seeds`, `pumpkin_stem|attached_pumpkin_stem`→`pumpkin_seeds`, `kelp_plant`→`kelp`, `cave_vines|cave_vines_plant`→`glow_berries`; `farmland`/`dirt_path`→`dirt`; `snow` layers ×`layers`; `sea_pickle` ×`pickles`; `candle`s ×`candles`; `turtle_egg` ×`eggs`).
- `pub fn preview_png(argb: &[i32]) -> Result<Vec<u8>>` (preview.rs) — square side = √len, error if not a square.
- `pub fn mc_version_label(data_version: i32) -> String` (mcversion.rs) — table 1.12 (1139) … 1.21.10 (4556), 1.21.11 (4671) plus 26.x from the local client jar's `version.json`; exact → `"1.21.1"`, else nearest lower → `"~1.21.10"`, below table → `"pre-1.12"`.

- [ ] Step 1: Tests in `tests/litematic.rs`:
  - `roundtrip_all_fixtures`: for each fixture, `from_bytes(to_bytes(from_bytes(f)))`.root == first.root.
  - `fixture_headers`: table of (file, name, author, data_version, enclosing_size) — e.g. `72k岩浆机v2.litematic` → `"72k岩浆机v2"`, `"acaciachan"`, 3700, `[77,121,77]`; `DynastIce Jr.litematic` → `"Workete"`, 2724, `[106,62,137]`; `Lag_Friendly_Cobblestone_Farm_v5.0.litematic` → `"justlukie"`, 2730, `[21,25,21]`.
  - `block_count_matches_total_blocks`: every fixture, `block_count == header.total_blocks`.
  - `version_labels`: 2724→"1.17", 2730→"1.17.1", 3700→"1.20.4", 3953→"1.21", 3955→"1.21.1", 4556→"1.21.10", 4557→"~1.21.10".
  - `materials_rules`: unit cases built from `BlockState`s — double `smooth_stone_slab` counts 2; `oak_door` lower+upper counts 1; `wall_torch` → `minecraft:torch`.
  - `multi_region_counts_sum`: take Lag_Friendly fixture, clone its region under a second key, re-read → `block_count` doubles, `regions().len()==2`.
  - `preview_png_roundtrip`: 4×4 ARGB input decodes as a 4×4 PNG; length 15 → error.
- [ ] Step 2: `cargo test --test litematic` → fails. Step 3: implement. Step 4: passes (if `block_count != TotalBlocks` on a fixture, inspect which blocks Litematica excludes before changing the rule).
- [ ] Step 5: Commit `feat(litematic): reader, writer, materials, preview, version labels`.

### Task 4: Database, repositories, file store

**Files:** Create `app/src-tauri/migrations/0001_init.sql`, `app/src-tauri/src/db/{mod.rs, schematics.rs}`, `app/src-tauri/src/library/store.rs`; tests in-module.

Schema exactly as the design doc's "Database schema" section; categories seeded with fixed UUIDs `00000000-0000-4000-8000-00000000000{1..6}` (Farm…Other, sort_order 1–6). `UNIQUE` on `schematic_files(sha256) WHERE deleted_at IS NULL AND kind='original'` (partial index).

**Interfaces — Produces:**
- `Db::open(path: &Path) -> Result<Db>`, `Db::open_in_memory() -> Result<Db>` (WAL, foreign keys, migrations). `Db` is `Clone` (`Arc<Mutex<Connection>>`).
- `trait SchematicRepository { fn insert_imported(&self, s: &NewSchematic) -> Result<Uuid>; fn list(&self) -> Result<Vec<SchematicSummary>>; fn get(&self, id: Uuid) -> Result<Option<SchematicDetail>>; fn find_by_hash(&self, sha256: &str) -> Result<Option<HashMatch>>; fn soft_delete(&self, id: Uuid) -> Result<()>; }` implemented by `SqliteSchematicRepository { db: Db }`.
- `NewSchematic { name, author, description, mc_data_version, mc_version, litematic_version, size: [i32;3], region_count, block_count, original_filename, file_created_at: Option<String>, file_modified_at: Option<String>, sha256, size_bytes, stored_path, materials: Vec<(String,u64)>, preview_png: Option<Vec<u8>> }` — inserted in one transaction.
- `SchematicSummary { id, name, author, mc_version, size: [i32;3], block_count, has_preview, created_at }`; `SchematicDetail` = summary fields + `description, notes, source_url, favorite, category_id, litematic_version, mc_data_version, region_count, original_filename, file_created_at, file_modified_at, sha256, materials: Vec<Material{item_id,count}> (desc by count), preview_png_base64: Option<String>`. All `#[derive(Serialize)]`, `serde(rename_all="camelCase")`.
- `HashMatch { schematic_id: Uuid, deleted: bool }`.
- `FileStore::new(root: PathBuf)`; `store(&self, bytes: &[u8]) -> Result<StoredFile { sha256, rel_path, size_bytes }>` — `library/<aa>/<hash>.litematic`, temp file + rename, no-op if already present; `pub fn sha256_hex(bytes: &[u8]) -> String`.

- [ ] Step 1: Tests: `migrations_seed_six_categories`; `insert_then_list_and_get` (materials order desc); `soft_deleted_hidden_from_list_and_get`; `find_by_hash_reports_deleted`; `store_is_content_addressed` (same bytes twice → same path, file bytes equal input).
- [ ] Step 2: fail → Step 3: implement → Step 4: `cargo test db:: library::` passes.
- [ ] Step 5: Commit `feat: sqlite schema, schematic repository, content-hash file store`.

### Task 5: Import pipeline

**Files:** Create `app/src-tauri/src/import/mod.rs`; tests `app/src-tauri/tests/import.rs`.

**Interfaces:**
- Consumes: Task 3 `Litematic`, `block_count`, `material_list`, `preview_png`, `mc_version_label`; Task 4 repository + `FileStore`.
- Produces: `pub fn import_paths(paths: &[PathBuf], repo: &dyn SchematicRepository, store: &FileStore, on_progress: &mut dyn FnMut(ImportProgress)) -> ImportReport`; `ImportProgress { done: usize, total: usize, current: String }`; `ImportReport { imported: Vec<ImportedItem{id,name}>, duplicates: Vec<DuplicateItem{path, existing_id, previously_deleted: bool}>, skipped: usize, failed: Vec<FailedItem{path, reason}> }` (Serialize, camelCase).

Folders walked recursively; `.litematic` matched case-insensitively; other files count as skipped. Name = metadata name unless empty or `"Unnamed"` (trimmed, case-insensitive) → filename stem. `time_created/modified` (epoch ms) → ISO-8601. A file whose parse fails is never copied to the store.

- [ ] Step 1: Tests (temp dirs, in-memory DB): `imports_fixture_folder` (8 imported, names include `72k岩浆机v2` and `The S.S.S v1.1.2` for the Unnamed one, stored files byte-equal originals); `second_import_reports_duplicates` (8 duplicates, 0 imported); `corrupt_file_reported_others_imported` (folder with fixtures + `broken.litematic` of random bytes + `readme.txt` → 8 imported, 1 failed with non-empty reason, 1 skipped); `same_file_twice_in_one_batch` (one fixture copied under two names → 1 imported, 1 duplicate); `unnamed_falls_back_to_filename`; `previously_deleted_is_flagged`.
- [ ] Step 2: fail → Step 3: implement → Step 4: `cargo test --test import` passes.
- [ ] Step 5: Commit `feat(import): folder import with hashing, duplicates, per-file errors`.

### Task 6: Tauri commands and app state

**Files:** Create `app/src-tauri/src/commands.rs`; modify `app/src-tauri/src/lib.rs`.

**Interfaces — Produces (invoked from TS):**
- `import_paths(paths: Vec<String>) -> Result<ImportReport, String>` — async, runs pipeline in `tauri::async_runtime::spawn_blocking`, emits `import://progress` with `ImportProgress`.
- `list_schematics() -> Result<Vec<SchematicSummary>, String>`
- `get_schematic(id: String) -> Result<Option<SchematicDetail>, String>`

App state: `AppState { repo: SqliteSchematicRepository, store: FileStore }` created in `setup` from `app_data_dir()` (`vault.db`, `library/`). Register `tauri-plugin-dialog`; capabilities allow `dialog:allow-open` and core events.

- [ ] Step 1: `cargo build` succeeds; `cargo test` (all) passes.
- [ ] Step 2: Commit `feat: tauri commands for import and library`.

### Task 7: Library UI

**Files:** Create `app/src/api/vault.ts`, `app/src/components/{LibraryTable.tsx, DetailPanel.tsx, DropOverlay.tsx, ImportReport.tsx}`, `app/src/App.tsx` (replace template), `app/src/App.css`, `app/vitest.config.ts`, `app/src/test/setup.ts`, test `app/src/components/LibraryTable.test.tsx`.

**Interfaces:** `vault.ts` exports `listSchematics(): Promise<SchematicSummary[]>`, `getSchematic(id): Promise<SchematicDetail|null>`, `importPaths(paths: string[]): Promise<ImportReport>`, `onImportProgress(cb): Promise<UnlistenFn>`, and TS types mirroring Task 4/5 (camelCase).

Behaviour: table columns Name, Author, MC, Size (`x×y×z`), Blocks (`toLocaleString`), Added; click header sorts (toggle asc/desc); click row opens `DetailPanel` (preview `<img>` or placeholder box, all detail fields, materials table). `getCurrentWebview().onDragDropEvent` → overlay on `enter/over`, `importPaths` on `drop`. "Import…" button → dialog `open({ multiple: true, directory: false, filters: [{name:'Litematic', extensions:['litematic']}] })`, plus "Import folder…" with `directory: true`. Progress bar while importing; `ImportReport` dialog after.

- [ ] Step 1: Test `LibraryTable.test.tsx`: renders 3 rows from props; clicking "Blocks" header sorts ascending then descending (first row name checked each time); clicking a row calls `onSelect(id)`.
- [ ] Step 2: `npm test` fails → Step 3: implement → Step 4: `npm test` passes; `npm run build` passes.
- [ ] Step 5: Commit `feat(ui): library table, detail panel, drag-and-drop import`.

### Task 8: Verify and wrap up Phase 1

- [ ] Step 1: `cargo test` (app/src-tauri) and `npm test` (app) all pass.
- [ ] Step 2: `npm run tauri dev`; import `app/src-tauri/tests/fixtures/` via the folder button; 8 rows with labels matching Task 3's table; re-import → 8 duplicates. Screenshot if possible.
- [ ] Step 3: `CHANGELOG.md` → `## [0.1.0] - 2026-11-27 — Phase 1: Foundations` listing features; `README.md` dev commands.
- [ ] Step 4: Commit `docs: changelog for Phase 1`.
