# Changelog

All notable changes to this project are documented here. Format: [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).

## [Unreleased]

## [1.1.0] - 2026-12-04 — Multi-part farms

### Added
- **A farm can have several parts**, one schematic file each, for example an Overworld part and a Nether part. The farm stays one entry, with one name, category, set of tags and fields. Each part has its own name, file, size, version, block count and materials.
- In the detail panel, a **Parts** section lists the parts:
  - **Add part from file…** adds another `.litematic` to the farm.
  - **Join with another schematic…** moves an entry you've already imported into this farm as parts. Its own name, category, tags, fields, notes and kept blocks are removed, and the confirmation says so.
  - Rename a part, remove it, or split it back out into its own entry.
- A file that's already in your library can't be added as a part twice. The message says which farm it's in.
- Multi-part farms show "2 parts" in the list and the grid. Size, version and preview come from the first part; block counts and materials are totals. Searching a part's name finds the farm.
- **Recolor** covers every part. Saving asks for a folder and writes one file per part, named like `Gold Farm - Nether (Gray).litematic`.
- Local API: farm details list `parts`, list items carry `partCount`, and `/file?part=` downloads one part. Without `part=` you get the first part, so older companion mods keep working.
- Companion mod: the details show the parts. **Load** on a multi-part farm downloads every part into `schematics/Vault/<Farm>/` and opens Litematica's load screen there.

### Changed
- Your library is converted on first start: every schematic becomes a one-part farm. Older backups are converted the same way when restored.

## [1.0.2] - 2026-12-03

### Added
- A **Dirt cheap** built-in scheme, after the 16 colors: smooth stone becomes cobblestone, smooth stone slabs become cobblestone slabs, stone brick stairs become cobblestone stairs and stone brick walls become cobblestone walls, keeping every slab type, stair shape and wall connection. Glass and glass panes stay as they are, since farms rely on them for spawning and light. It works the same in every Minecraft version, with no warnings: cobblestone is as blast-resistant as smooth stone.

## [1.0.1] - 2026-12-02

### Fixed
- Instances: if an instance already has a newer companion mod than the one this app includes, it now says "Newer than this app's build" and offers no button, instead of offering to replace it with an older version.
- In-game browser: after resizing the game window, the list fetches a page that fits instead of running past the bottom or leaving a gap.
- In-game browser: a long **Load** download no longer holds up searching or opening other schematics while it runs.
- Instances: if jars from an older app version are ever left next to the new ones, the app installs the newest build.

## [1.0.0] - 2026-12-01 — Phase 6: CurseForge integration & polish

### Added
- **Instances** (top bar) lists your CurseForge instances: each one's Minecraft version and loader, and whether Litematica and the companion mod are installed. Mods are recognised by their mod id, so renamed jars count too.
- **Install** and **Update** put the right build of the companion mod into an instance's `mods` folder and remove older copies of it. Nothing else in the folder is touched. Instances on Forge, NeoForge or vanilla, and versions without a build, say why there's no button. If Litematica is missing, the row warns you, because the game won't start with the mod without it.
- **Settings** (top bar): choose the CurseForge instances folder, turn the companion mod's connection on or off (it starts or stops right away), export and import backups, open the backups and data folders, and see the app version.
- **Export backup** saves the whole library as one `.zip` file: the database, every stored schematic file and a small manifest.
- **Import backup** replaces your library with a backup after showing both libraries' schematic counts. Your current library is saved to the backups folder first. If anything goes wrong partway, the old library is put back. Older backups are brought up to date; backups from a newer app version are refused.
- A Windows installer that installs for the current user only, with no admin rights needed. It includes the companion mod for all nine Minecraft versions. It isn't signed, so Windows SmartScreen asks once before running it.
- A new app icon.

### Changed
- Opening the app a second time brings the open window forward instead of starting a second copy.
- The companion mod is now version 1.0.0 too.

## [0.5.0] - 2026-12-01 — Phase 5: Companion mod

### Added
- A Fabric companion mod (`mod/`) for Minecraft 1.16.5, 1.17.1, 1.18.2, 1.19.4, 1.20.6, 1.21.11, 26.1.2, 26.2 and 26.3, built from one codebase with Stonecutter.
- A **Schematic Vault** button on Litematica's main menu opens an in-game browser: search, category, saved filters, "for this game version" (on by default), details and tags, and a color picker that shows how many blocks change and any farm-relevant warnings.
- **Load** downloads the farm (recolored if a color is picked) into `schematics/Vault/` and opens Litematica's own load screen there.
- If the app isn't running, the screen says so and offers Retry. All requests run in the background, so the game never waits on the app.
- `docs/manual-tests/companion-mod.md`: installing a build by hand and checking it in each version.

### Not yet
- Schematic preview images aren't shown in-game.

## [0.4.0] - 2026-12-01 — Phase 4: Local API

### Added
- A local web API for the companion mod, running while the app is open: read-only, on `127.0.0.1` only, with a new random token each launch. Requests addressed to any other host name are refused, so web pages in a browser can't reach it.
- `connection.json` next to the library database (`%APPDATA%\com.schematicvault.app`) tells the mod the address and token. It's written when the app starts and removed when it closes.
- Endpoints for status, categories, fields, saved filters, schematic search (text, category, "compatible with version", favorites, saved filters, sorting and paging, or the full filter format), details, preview images, color schemes, recolor plans with warnings, and downloading a schematic as imported or recolored, honouring blocks kept for that farm.
- `docs/api.md`: the API reference, checked by a test that runs every example in it.

### Changed
- The Recolor command and the API share the same code for looking up schemes, reading the stored file, and naming recolored files.

## [0.3.0] - 2026-11-30 — Phase 3: Color schemes

### Added
- Recolor a farm into any of the 16 dye colors from its detail panel (**Recolor…**). Only six building blocks are ever replaced: glass, glass panes, smooth stone, smooth stone slabs, stone brick stairs and stone brick walls. Everything else in the farm keeps its exact block and position.
- The colors depend on the farm's Minecraft version. From 26.3, slabs and stairs become that color's concrete slabs and stairs. In older versions, Gray uses deepslate brick and the other colors leave slabs and stairs as built. Gray also turns stone brick walls into deepslate brick walls.
- Block properties carry over: slabs stay top, bottom or double, stairs keep their direction, upside-down state and corner shape, walls and panes keep their connections, and waterlogging is kept. This works offline for every version from 1.17 to 26.3, from block data generated from Mojang's own reports.
- The recolor dialog lists each block it changes with its count, lets you tick **Keep** to protect a block for that farm (remembered per farm), warns when a swap changes spawning, light, transparency, slipperiness or blast resistance, and shows the materials before and after.
- **Save…** writes the recolored file wherever you choose, named like `Iron Farm (Gray).litematic`; the original in the library is never changed.
- Your own color schemes on the manage screen (**Color schemes**): create, rename, duplicate and delete them; each line replaces one block with another, with an optional fallback for versions where the new block doesn't exist yet. Built-in colors can be duplicated to make an editable copy.
- Minecraft 26.3 is recognised in version labels and filters.
- `docs/manual-tests/recolor-in-litematica.md`: steps for checking a recolored file in Litematica.

### Fixed
- The category list on the manage screen no longer overflows its column.

## [0.2.0] - 2026-11-28 — Phase 2: Library & filters

### Added
- One field system for everything category-specific, with eight field types: text, number, number range, yes/no, single choice, tags (multiple choice), items with rates, and version range. Each option of a choice or tags field can have a color.
- Pre-made fields for Farm (output items, supported versions, difficulty, Carpet required, Carpet rules, other required mods, AFK requirements, how it works), Building (style, size, type) and Tree (species, size, origin). They are ordinary fields you can rename, reorder or delete.
- A manage screen for categories and fields: add, rename, reorder and delete categories, fields and options; set number limits and units; choose short or long text. Deleting a category moves its schematics to "No category". Nothing is ever hard-deleted.
- Edit form in the detail panel: name, category, author, source link, description, notes, favorite, and every field of the category. Tags can be created by typing; items are picked by name with a rate per hour; version ranges can be left open ("and newer").
- A filter panel built from the selected category's fields, plus built-in filters: compatible with a version, favorites only, size and block-count ranges. Tags ticked in one group match either; different filters must all match.
- "Compatible with" uses the category's version-range field, and falls back to the version the file was saved in when the field is missing or empty.
- Search over names, authors, descriptions, notes, filenames, text fields, tags and output items. It matches substrings, so Chinese names like 72k岩浆机v2 are found by "岩浆".
- Saved filters you can name, apply, rename and delete. A filter that refers to a removed field or category still works and says what was ignored.
- Sorting by any column, done in the database. Favorites can be starred from the table. Schematics can be deleted from the detail panel, with a confirm.
- The Minecraft item list and English names are read from your installed game (CurseForge or the official launcher) while the app runs. Nothing from the game is shipped with the app.

- Minecraft item icons wherever items appear: the item picker, output items, filter chips, materials, and tags or options that have an icon. Icons are read from your installed game the first time they're shown. Items the game draws with special code (chests, banners, heads, the shield) show their first letter instead.
- An icon can be set for any tag or choice option on the manage screen.
- Grid view: cards with the preview (or the size box), name, category, version and up to three tags, with a sort menu. The list/grid choice is remembered.
- Extra table columns: with a category selected, "Columns" adds any of its fields to the table. The choice is remembered per category, and columns of deleted fields disappear.
- Editing right after import: one imported file opens straight into its edit form; several show "Review the N new schematics", which narrows the library to just those until you change the filter or choose "Show all".

### Changed
- Filtering and sorting on field values is much faster on large libraries (a 5,000-schematic filter went from about 1 s to 11 ms) thanks to a new database index.
- Switching to another schematic now closes an open edit form instead of carrying it over.

### Developer
- `SCHEMATIC_VAULT_DATA_DIR` points the app at another data folder, for trying changes without touching your real library.

## [0.1.0] - 2026-11-27 — Phase 1: Foundations

### Added
- Monorepo layout: `app/` (Tauri 2 + React + TypeScript), `mod/` (placeholder), `docs/` (brief, Phase 1 design and plan).
- `.litematic` reader and writer that keep the whole NBT tree, so unknown tags survive a read → write round trip (tested on 8 real farms, format v5–v7, Minecraft 1.17–1.21.10).
- Block data decoding (Litematica's tightly packed bit arrays, negative region sizes, multiple regions), block count (matches Litematica's own total on every sample), material list with Litematica-style item rules, embedded preview → PNG.
- Minecraft version labels from data versions (1.12 → 1.21.11, 26.1.x, 26.2).
- SQLite database with UUIDs, `created_at` / `updated_at` and soft-delete on every record; migrations; default categories (Farm, Building, Tree, Redstone, Decoration, Other); repository layer.
- Content-addressed file store (`library/<aa>/<sha256>.litematic`); originals are stored byte-identical and never modified.
- Import of dropped files and folders (recursive): duplicate detection by hash (including files dropped twice at once and previously deleted ones), per-file error reporting, progress events.
- Library window: sortable table, detail panel with metadata and material list, isometric size box when a file has no preview, drag-and-drop anywhere, Import files / Import folder buttons, import report. Light and dark themes.
