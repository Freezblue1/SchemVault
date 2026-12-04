# Project: Schematic Vault

> The original project brief, kept as the reference for all phases. Phase design docs live in `docs/superpowers/specs/`.

A desktop app to catalog, search, and recolor my Minecraft schematics (mainly farms, also buildings, trees, and more), plus a companion Fabric mod that adds a button inside Litematica to browse the library and load schematics in-game.

Work phase by phase. At the start, and whenever something below is ambiguous, ask me before building. After each phase: tests pass, `CHANGELOG.md` updated, work committed.

## Architecture

Monorepo with three parts:

```
app/          Tauri 2 desktop app
  src/        React + TypeScript UI
  src-tauri/  Rust backend: database, file storage, local API, NBT engine
mod/          Fabric companion mod (Java), multi-version
docs/         API contract, file format notes, color scheme format
```

- Storage: SQLite (via `sqlx` or `rusqlite`) + a `library/` folder with the schematic files, named by content hash. Original files are never modified; recolored versions are generated on demand.
- Built local, ready for online later: every record gets a UUID, `created_at`, `updated_at`, and a soft-delete flag. All data access goes through a repository layer, and the mod only talks to the app through a versioned REST API (`/api/v1/...`), so a hosted server can replace the local one later without changing the mod.
- Local API: the Tauri backend runs an HTTP server (e.g. `axum`) bound to `127.0.0.1` only, with a random token. The app writes the port and token to a connection file in the user's config directory; the mod reads it. Document the API in `docs/api.md`.
- Schematic parsing: Rust, using `fastnbt` + `flate2`. Support `.litematic` fully. Import of `.schem` (Sponge) and vanilla structure `.nbt` is a stretch goal; ask before doing it.

## Data model

### Built-in fields (all schematics)

Name, category, description, author/creator, source link, file(s), Minecraft version it was made in (read from the file's data version), dimensions, block count, material list (auto-extracted), preview image (use the litematic's embedded preview if present), notes, date added, favorite flag.

### Categories

Default: Farm, Building, Tree, Redstone, Decoration, Other. I can add, rename, reorder, and delete categories.

### Farm fields

- Output items — multiple items, each with a rate (items/hour); item picker with icons and search
- Supported versions — a version range (e.g. 1.20 → 26.2), not just one
- Difficulty — 1 to 5
- Carpet required — yes/no, plus which Carpet rules (free list)
- Other required mods, AFK requirements, notes on how it works

### Building fields

Style (medieval, modern, japanese...), size (small/medium/large or by dimensions), type (house, castle, tower, bridge...).

### Tree fields

Species/wood type, size, natural vs custom.

### Custom tags and fields (important)

I must be able to create my own filters, not only use built-in ones:

- Tag groups per category (e.g. "Style" for buildings, "Biome" for trees), each with its own tags, colors, and icons
- Custom fields per category with a type: text, number, number range, boolean, single choice, multiple choice
- Custom tags and fields show up automatically as filters

## App features

- Library view: grid (preview cards) and list (table) modes, sorting by any field
- Filter panel: category first, then the filters for that category (built-in and custom); combine filters with AND; number ranges for rates and dimensions; "compatible with version X" filter
- Full-text search over names, descriptions, notes, tags, output items
- Saved filters I can name and reuse
- Import: drag-and-drop files or folders; auto-fill everything readable from the file; open an edit form for the rest; detect duplicates by hash
- Detail page: all metadata, material list (with a toggle to show it after recoloring), previews, and actions: recolor, export, send to instance
- Export/backup: export the whole library (DB + files) as one archive and re-import it

## Color schemes (farms)

Goal: swap the "cosmetic" blocks of a farm to a color theme without touching functional blocks.

### How it works

- A color scheme maps source blocks → target blocks, e.g. Gray:
  - `glass` → `gray_stained_glass`
  - `glass_pane` → `gray_stained_glass_pane`
  - `smooth_stone` → `gray_concrete`
  - `smooth_stone_slab` → `deepslate_brick_slab`
  - `stone_brick_stairs` → `deepslate_brick_stairs`
  - ...and so on
- Ship built-in schemes for all 16 dye colors plus a few material themes (deepslate, quartz, blackstone...). I can create, edit, duplicate, and delete my own schemes in a mapping editor with block search and icons.
- Recoloring edits only the litematic's block state palettes, so the layout data is untouched. If two palette entries end up identical, merge them and remap indices correctly.

### Block state rules

- Copy every property from the source state that the target block also has (`type`, `half`, `facing`, `shape`, `waterlogged`...).
- Properties the target lacks are dropped; properties the target needs but the source lacks get the target's default.
- Keep a property table per supported Minecraft version so this works without the game running.

### Safety

- Only blocks listed in the scheme are ever changed.
- Per schematic, I can mark extra blocks as protected (never recolor), for farms where a block matters for spawning, light, or mechanics.
- Warn if a target block doesn't exist in the schematic's Minecraft version (e.g. a block added in a later update).
- Warn if a swap changes a property that matters for farms: spawnability, transparency, light level, slipperiness, blast resistance.

### Output

Recolored schematic saved as a new file, with the scheme name in its filename; the original stays as is. Show before/after material lists.

## Companion mod (Litematica integration)

### Behavior

- Adds a "Schematic Vault" button to Litematica's main menu (and, if practical, to its schematic browser screen).
- Opens an in-game screen: search, category, main filters (including "compatible with this game version", applied by default), preview, key metadata.
- I pick a schematic and optionally a color scheme, then click Load: the mod downloads the (recolored) file through the API into the instance's `schematics/Vault/` folder and either opens it in Litematica's load screen or creates a placement at my position. Confirm with me which, after checking what Litematica's API allows.
- If the app isn't running, show a clear message instead of failing.

### Technical

- Fabric, client-side only, depends on Litematica and MaLiLib.
- Multi-version: use Stonecutter (or another approach you recommend; explain why) to build one codebase for several Minecraft versions. Ask me for the exact version list before starting, and check that Litematica and MaLiLib exist for each one.
- Find Litematica's real classes and methods by reading its source for each target version; do not guess names.
- The mod should only use the API, never read the database directly.

### Install into CurseForge instances

- In the app, detect my CurseForge instances (default path under the user's home `curseforge/minecraft/Instances/`; let me change it) and read each instance's Minecraft version and loader from its metadata file.
- Show which instances have Litematica installed, and offer a button that copies the matching companion mod jar into that instance's `mods` folder.
- Warn if the instance's version has no matching build.

## Phases

1. **Foundations:** monorepo, Tauri app skeleton, SQLite schema with sync fields, `.litematic` reader (metadata, dimensions, materials, preview, palettes), import of files. Done when: I can import a folder of litematics and see them with correct metadata.
2. **Library & filters:** categories, built-in fields, farm/building/tree forms, custom tag groups and fields, filter panel, search, saved filters. Done when: I can create my own tag group and filter by it.
3. **Color schemes:** scheme engine with property rules and version tables, built-in schemes, scheme editor, protected blocks, warnings, before/after materials. Done when: recoloring a farm with Gray gives the expected blocks with all slab types and stair shapes preserved, verified by tests.
4. **Local API:** REST endpoints, token auth, connection file, API docs.
5. **Companion mod:** multi-version setup, Litematica button, browser screen, load flow. Done when: I can load a recolored farm in-game from the library.
6. **CurseForge integration & polish:** instance detection, mod install button, export/backup, settings, packaging for Windows.

## Testing

- Rust unit tests for the litematic reader/writer and recoloring, using real sample files in `app/src-tauri/tests/fixtures/` (round-trip: read → write → read gives identical data when no changes are made).
- Test that recolored files load in Litematica for at least one version (give me manual steps if this can't be automated).
- UI tests for filters and custom fields.

## Decisions made after the brief

- 2026-12-04: A farm can hold several parts (one file each, e.g. per dimension) as one library entry. Name, category, tags, fields, notes and kept blocks belong to the farm; Join merges an existing entry in as parts and drops its own values. See the multi-part farms design.
- 2026-12-03: One material scheme was added after all, at the user's request: "Dirt cheap" (cobblestone versions of the stone blocks; glass is kept because farms rely on it for spawning and light).
- 2026-12-01: Restoring a backup replaces the whole library; the current one is saved to `backups/before-restore-<time>.zip` first. There is no merging. The app installs the companion mod into CurseForge instances from jars it ships with; it never installs Litematica itself. The installer is per-user and unsigned. See the Phase 6 design.
- 2026-12-01: The companion mod targets the last release of each line from 1.16 to now (1.16.5, 1.17.1, 1.18.2, 1.19.4, 1.20.6, 1.21.11, 26.1.2, 26.2, 26.3), built with Stonecutter. Load downloads into `schematics/Vault/` and opens Litematica's own load screen there (no automatic placement). See the Phase 5 design.
- 2026-12-01: The local API is read-only in v1 (browse, details, previews, schemes, recolor plans, downloads). It binds 127.0.0.1 on a port chosen at each launch, with a per-launch token and a Host-header check; `connection.json` lives in the app config folder. See the Phase 4 design and `docs/api.md`.
- 2026-11-30: Color schemes replace only a fixed source palette (glass, glass_pane, smooth_stone, smooth_stone_slab, stone_brick_stairs, stone_brick_wall). Built-ins are the 16 dye colors only, with no material themes. From 26.3, slabs and stairs become concrete slabs and stairs; before that, Gray uses deepslate brick and the other colors leave them unchanged; only Gray changes walls. Block tables come from Mojang's data reports. Recolors are saved through a save dialog, not stored. See the Phase 3 design.
- 2026-11-28: The farm, building and tree fields are pre-made fields in the custom field system, all renameable and deletable. Field values are stored one database row per value. See the Phase 2 design.
- 2026-11-27: Rendering previews from the schematic itself is deferred. Until then, cards show the embedded Litematica preview if present, otherwise a placeholder. (Option on the table: render in the app's webview with the `deepslate` library, textures read from the user's installed Minecraft client jar.)
