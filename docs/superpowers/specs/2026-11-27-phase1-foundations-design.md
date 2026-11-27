# Phase 1 — Foundations: design

Status: draft for approval · 2026-11-27 · Full brief: [`docs/project-spec.md`](../../project-spec.md)

## Intent

Lay the base everything else stands on: drop a folder of `.litematic` files on the app and see each one in the library with correct metadata (name, author, Minecraft version, size, block count, materials). The data layer is shaped from day one for a future hosted server (UUIDs, timestamps, soft-delete, a repository layer), and the litematic reader/writer is built to the standard Phase 3's recoloring will need: lossless round-trips on real files.

**Done when:** importing the 8 sample farms (a folder drop) lists all 8 with correct metadata, a second drop reports them as duplicates, and `cargo test` + `npm test` pass.

## Goals

- Monorepo: `app/` (Tauri 2 + React + TypeScript), `mod/` (placeholder README only), `docs/`.
- SQLite schema with sync fields, versioned migrations, a repository layer the rest of the app goes through.
- `.litematic` reader: metadata, enclosing size, regions, palettes, decoded block data, block count, material list, embedded preview, Minecraft version from data version.
- `.litematic` writer: write back a parsed file; round-trip read → write → read is identical.
- Import: drag-and-drop files and folders (recursive), content-hash storage, duplicate detection, per-file error reporting.
- A minimal library table and detail panel showing what was imported.

## Non-goals (later phases)

- Editing metadata, categories UI, farm/building/tree fields, tags, filters, search, grid view (Phase 2). The import edit form arrives with Phase 2's forms.
- Rendering previews from block data (deferred, see the brief's "Decisions" section).
- `.schem` / `.nbt` import (stretch goal, ask first).
- Recoloring, local API, mod, CurseForge, backup, settings screen.

## Anti-goals

- Never modify or re-save an original file. The library copy is byte-identical to what was dropped.
- Never let one bad file abort an import of a folder.
- No data access outside the repository layer, even "just this once" from a Tauri command.

## What the sample files tell us

Eight farms, all single-region, litematic format versions 5–7, data versions 2724 (1.17) → 4556 (1.21.10). None has an embedded preview. Several regions have **negative sizes** (Litematica stores the region's extent relative to its position, sign meaning direction) — the reader must handle that. Two have the internal name "Unnamed".

## Approaches considered

1. **Typed structs only (serde into `Litematic { regions, … }`).** Cleanest code, but any tag we don't model (future format fields, mod-added data, entity NBT details) is lost on write, which breaks round-trip and risks damaging files in Phase 3.
2. **Untyped `fastnbt::Value` tree + typed views (chosen).** Parse the whole file into a `Value` tree and keep it; typed accessor functions read metadata, regions and palettes out of it, and Phase 3 edits only palette and block-state arrays inside the same tree. Everything we don't understand is carried through untouched. Slightly more verbose accessors; correctness wins.
3. **Hand-rolled NBT parser.** Byte-exact output possible, but reinvents `fastnbt` for no real gain.

"Identical" in the round-trip test means the decoded NBT trees are equal (tag types, names, values; compound key order ignored), not identical gzip bytes — gzip output varies by compressor settings and Litematica itself doesn't care.

Other calls (mine, correct me): **`rusqlite`** (bundled SQLite) over `sqlx` — synchronous and simple; the repository trait is what makes a hosted Postgres possible later, not the driver. **npm** as package manager (already installed). UI: React + TypeScript + Vite, TanStack Query for backend calls, plain CSS modules (no UI framework yet — Phase 2 can add one when the forms arrive).

## Repository layout

```
app/
  package.json, vite.config.ts, index.html
  src/                      React UI
    api/                    typed wrappers around Tauri commands
    components/             LibraryTable, DetailPanel, DropOverlay, ImportReport
  src-tauri/
    Cargo.toml, tauri.conf.json
    migrations/             0001_init.sql, …
    src/
      main.rs, lib.rs       Tauri setup, command registration
      commands/             thin Tauri command handlers (no SQL here)
      db/                   connection, migrations, repositories (trait + SQLite impl)
      library/              file store (hash, copy, paths)
      import/               folder walk, per-file pipeline, progress events
      litematic/            reader, writer, block data codec, materials, preview
      mcversion.rs          data version → Minecraft version table
    tests/
      fixtures/             the 8 sample .litematic files (moved here from repo root)
      litematic_roundtrip.rs, litematic_metadata.rs, import.rs
mod/README.md               "Phase 5"
docs/project-spec.md, docs/superpowers/specs/…
CHANGELOG.md, README.md, .gitignore
```

## Data storage

- **App data directory:** Tauri's `app_data_dir()` → `%APPDATA%\com.schematicvault.app\`. Holds `vault.db` and `library/`. Moving it becomes a Phase 6 setting.
- **File store:** `library/<first 2 hex of hash>/<sha256>.litematic`. SHA-256 of the raw file bytes. Copy to a temp name in the same folder, then rename, so a crash never leaves a half file under a real name.
- **Duplicates:** same hash = duplicate. A re-saved copy of the same build has different bytes and won't be caught — acceptable for now, noted in the docs.

## Database schema (migration 0001)

All tables: `id TEXT PRIMARY KEY` (UUID v4), `created_at`, `updated_at` (UTC ISO-8601 text), `deleted_at` (NULL = live; non-NULL = soft-deleted — this is the brief's soft-delete flag, with a timestamp so a future sync can order deletions). Repositories filter `deleted_at IS NULL` by default.

- `categories` — `name`, `sort_order`. Seeded with Farm, Building, Tree, Redstone, Decoration, Other (fixed UUIDs in the migration so seeds are stable across installs). Management UI is Phase 2.
- `schematics` — `name`, `category_id` (FK, nullable; imports land uncategorised), `description`, `author`, `source_url`, `notes`, `favorite` (0/1), `mc_data_version`, `mc_version` (resolved label, e.g. `1.21.1`), `litematic_version`, `size_x/y/z` (enclosing size, absolute values), `region_count`, `block_count`, `has_preview`, `original_filename`, `file_created_at` / `file_modified_at` (from metadata `TimeCreated` / `TimeModified`).
- `schematic_files` — `schematic_id`, `kind` (`original` now; `recolored` in Phase 3), `sha256` (unique among live `original` rows), `size_bytes`, `stored_path` (relative to app data dir).
- `materials` — `schematic_id`, `item_id` (e.g. `minecraft:smooth_stone_slab`), `count`. Recomputable from the file, stored for search/filtering later.
- `previews` — `schematic_id`, `png` BLOB (decoded embedded preview). Separate table so list queries stay light.

Migrations run on startup via `rusqlite_migration`; the DB is opened with WAL mode and foreign keys on.

## Litematic reader / writer

- **Read:** gunzip → `fastnbt::Value`. Typed views over it:
  - `Version`, `SubVersion` (optional), `MinecraftDataVersion`.
  - `Metadata`: `Name`, `Author`, `Description`, `EnclosingSize`, `TotalBlocks`, `TotalVolume`, `RegionCount`, `TimeCreated`, `TimeModified`, `PreviewImageData` (optional).
  - `Regions`: per region `Position`, `Size` (signed), `BlockStatePalette` (list of `{Name, Properties?}`), `BlockStates` (long array), plus entities / tile entities / pending ticks carried untouched.
- **Block data codec:** bits per entry = `max(2, ceil(log2(palette_len)))`; entries are packed tightly and **may span two longs** (Litematica's `LitematicaBitArray`, unlike vanilla's post-1.16 padded layout). Volume = |x|·|y|·|z|; index order `y, z, x` (index = (y·sizeZ + z)·sizeX + x). Decode and encode both live here; Phase 3 uses encode when merging palette entries changes the bit width.
- **Block count:** non-air entries across all regions (`air`, `cave_air`, `void_air` excluded). Cross-checked against `Metadata.TotalBlocks` in tests.
- **Material list:** count per block state, then convert to items the way Litematica's material list does for the common cases: double slabs count 2; door/bed/tall-plant upper halves count 0; wall-mounted variants map to their item (`wall_torch` → `torch`, `*_wall_sign` → `*_sign`, `*_wall_banner`, `*_wall_head`/`skull`); `water`/`lava`/`bubble_column` → 0 (listed separately as fluids later if wanted); `redstone_wire` → `redstone`; `tripwire` → `string`; crops map to seeds where the item differs. The rule table is one file, so mistakes are one-line fixes. Unknown blocks pass through as their own id.
- **Preview:** `PreviewImageData` is an int array of ARGB pixels for a square image (side = √length); convert to PNG with the `image` crate.
- **Minecraft version:** table of data version → release label for 1.12 → 1.21.x from the Minecraft Wiki, plus 26.x entries read from the installed client jar's `version.json` (`world_version`) at build time of the table. Exact match gives the label; otherwise the nearest lower known version with a `~` prefix (e.g. `~1.21.10`).
- **Write:** serialize the (possibly edited) `Value` tree with `fastnbt`, gzip with `flate2`. Not used by import; exists so the round-trip test locks in correctness before Phase 3.

## Import pipeline

1. UI receives Tauri 2's drag-drop event (file/folder paths) and calls `import_paths(paths)`.
2. Backend walks folders recursively, collects `*.litematic` (case-insensitive); other files are counted as "skipped".
3. Per file, in a worker thread: read bytes → hash → duplicate check (a soft-deleted match is reported as "previously deleted", not re-imported) → parse → copy into the store → one DB transaction for the schematic, its file row, materials, preview.
4. Progress is emitted as Tauri events (`import://progress`: current file, done/total). Failures are collected per file with a readable reason ("not a gzip file", "missing Regions tag", …).
5. Result: `{ imported, duplicates, skipped, failed: [{path, reason}] }`, shown in an import report dialog.

Name default: metadata `Name`, unless it's empty or `Unnamed`, then the filename without extension.

## UI (Phase 1 only)

```
┌ Schematic Vault ─────────────────────────────────────────────┐
│  Library (8)                                   [Import…]     │
│ ┌──────────────────────────────────────────────┬───────────┐ │
│ │ Name              Author     MC     Size      Blocks│ ▸ Detail │
│ │ 72k岩浆机v2       acaciachan 1.20.4 77×121×77 203,702│ preview  │
│ │ DynastIce Jr      Workete    1.17   106×62×137 84,592│ metadata │
│ │ …                                                    │ materials│
│ └──────────────────────────────────────────────┴───────────┘ │
│        (drop files or folders anywhere to import)            │
└──────────────────────────────────────────────────────────────┘
```

- Library table, sortable by clicking column headers.
- Detail side panel: preview or placeholder, every stored field, material list sorted by count.
- Full-window drop overlay; an Import… button opens a native folder/file picker as an alternative.
- Import progress bar, then the report dialog.

## Testing

- **Rust (`cargo test`):**
  - Round-trip every fixture: read → write → read, trees equal.
  - Metadata per fixture: name, author, data version → label, enclosing size, region count, block count = `TotalBlocks`.
  - Codec: encode/decode property tests on random palettes and sizes, including entries spanning longs and negative region sizes.
  - Materials: rule-table cases (double slab, door, wall torch).
  - Import against a temp dir: folder of fixtures → 8 rows; second run → 8 duplicates; a corrupt file → reported, others still imported.
  - Repository: soft-deleted rows hidden by default.
- **UI (`npm test`, Vitest + Testing Library):** library table renders rows from a mocked API and sorts by column. Fuller UI tests come with Phase 2's filters.
- **Manual check:** `npm run tauri dev`, drop the fixtures folder, compare values against Litematica's own schematic info for two files.

## Phase wrap-up

`CHANGELOG.md` (Keep a Changelog format) gets a `0.1.0 — Phase 1: Foundations` entry; work committed on `main` with the attribution line.

## Left to the builder

Exact crate versions, component styling, error message wording, the precise wiki-sourced version table values, and additional material-rule cases found while testing.

## Notes

- The 8 fixtures are other people's farms. Fine in a private repo; if this ever goes on public GitHub, check their authors' terms or swap in your own builds.
