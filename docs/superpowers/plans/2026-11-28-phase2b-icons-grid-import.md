# Phase 2 Part B — Icons, grid view, columns, after-import editing Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Finish Phase 2: Minecraft item icons wherever items appear, a grid view of cards, a column picker for category fields in the table, and an edit flow straight after import.

**Architecture:** Icons and previews are served to the webview through two Tauri custom URI schemes (`icon`, `preview`) so `<img>` tags load them on demand. Icon resolution follows the game's own item → model → texture chain inside the client jar. `query_schematics` gains an `includeFields` list so the table and cards can show field values without a request per row.

**Tech Stack:** As Part A, plus `percent-encoding` (Rust) for decoding scheme URLs, and `convertFileSrc` from `@tauri-apps/api/core`.

**Spec:** `docs/superpowers/specs/2026-11-28-phase2-library-filters-design.md` (Part B). Builds on `docs/superpowers/plans/2026-11-28-phase2a-library-filters.md`.

## Global Constraints

- Everything from Part A's Global Constraints.
- Nothing from the game jar is written into the repo or shipped; test jars are built in temp dirs.
- Icon misses never break a view: a missing icon shows a lettered placeholder.
- Per-viewer view settings (grid/list, chosen columns) live in `localStorage`, every access wrapped in try/catch, with working defaults when it's unavailable.

## Review Focus

1. **Items whose model uses a `select`/`range_dispatch` (clock, compass) or a special renderer (chest, bed):** an icon still resolves, or the placeholder shows — never a broken image. (Task 1 tests.)
2. **Animated textures (tall PNG strips like sea lantern):** shown as one square frame, not squashed. (CSS in Task 4; checked by eye in Task 8.)
3. **Columns chosen for a category whose field is then deleted:** the column disappears instead of erroring. (Task 6 test.)
4. **Review filter after import, then the user changes another filter:** the review restriction is dropped with its notice, not silently kept. (Task 7 test.)
5. **5,000 rows with two included fields:** the query stays under 1 s in debug. (Task 2 test.)

---

### Task 1: Item icon resolution

**Files:** Modify `app/src-tauri/src/gamedata.rs`; Test `app/src-tauri/tests/gamedata.rs` (extend the fake jar).

**Interfaces — Produces:**
- `ItemCatalog` keeps the jar path and an `icon_cache: Mutex<HashMap<String, Option<Vec<u8>>>>`.
- `ItemCatalog::icon_png(&self, item_id: &str) -> Option<Vec<u8>>` — `item_id` with or without `minecraft:`. Resolution: (1) in `assets/minecraft/items/<id>.json`, the first string value of a `"model"` key, depth-first; (2) load `assets/minecraft/models/<path>.json`, merging `textures` along the `parent` chain (child wins, max depth 8, `builtin/*` parents stop); (3) pick the first of `layer0, all, top, side, front, end, particle, texture, cross` and resolve `#name` references within the merged map; (4) read `assets/minecraft/textures/<path>.png`; (5) if any step fails, try `textures/item/<id>.png`, then `textures/block/<id>.png`, `<id>_top`, `<id>_side`, `<id>_front`. Results (including misses) are cached.

- [ ] Step 1: tests `icon_from_generated_item_model` (iron_ingot → layer0 texture bytes), `icon_from_block_model_parent_chain` (oak_stairs → parent `block/stairs` with `#side` refs → oak_planks bytes), `icon_from_select_model` (clock items json with nested select/range_dispatch → first model's texture), `icon_falls_back_to_texture_names` (item with no items json but `textures/block/<id>_top.png`), `unknown_icon_is_none`, `namespace_prefix_is_optional`. The fake jar writes distinct byte strings per texture so tests assert which file was chosen.
- [ ] Step 2: run `cargo test --test gamedata` → FAIL.
- [ ] Step 3: implement.
- [ ] Step 4: run → PASS; whole `cargo test` green.
- [ ] Step 5: commit `feat: resolve item icons from the game's models`.

### Task 2: Previews by id and field values in query results

**Files:** Modify `db/schematics.rs`, `db/filter.rs`, `db/values.rs`; Test `tests/filter.rs`, `tests/repository.rs`.

**Interfaces — Produces:**
- `SchematicRepository::preview_png(id) -> Result<Option<Vec<u8>>>`.
- `SchematicRepository::query(&FilterDefinition, &Sort, include_fields: &[Uuid])`; `SchematicSummary.field_values: Vec<FieldValueEntry>` holds values of the included fields that are live (one batched query for all result rows; deleted fields are skipped silently).
- `values::read_many(conn, schematic_ids: &[String], fields: &[Field]) -> HashMap<String, Vec<FieldValueEntry>>`, sharing the row→value mapping with `read`.

- [ ] Step 1: tests `preview_png_returns_stored_bytes`, `preview_png_none_without_preview`, `query_includes_requested_field_values`, `query_skips_deleted_included_field`, `query_without_include_has_no_values`, `five_thousand_rows_with_two_included_fields_under_one_second`; update existing `query(...)` calls with `&[]`.
- [ ] Step 2–4: fail, implement, pass.
- [ ] Step 5: commit `feat(db): previews by id, field values in query results`.

### Task 3: `icon` and `preview` schemes, command changes

**Files:** Modify `Cargo.toml` (`percent-encoding = "2"`), `lib.rs`, `commands.rs`, `app/src/api/vault.ts`; Create `app/src-tauri/src/protocols.rs`; Test unit tests in `protocols.rs`.

**Interfaces — Produces:**
- `protocols::path_key(uri_path: &str) -> String` — strips the leading `/` and percent-decodes (`/minecraft%3Airon_ingot` → `minecraft:iron_ingot`).
- Schemes registered with `register_asynchronous_uri_scheme_protocol`: `icon` → `items.icon_png(key)`; `preview` → `repo.preview_png(uuid)`. 200 with `Content-Type: image/png` and `Cache-Control: max-age=86400`, else 404.
- `query_schematics(filter, sort, includeFields: Vec<String>)`.
- TS: `iconUrl(itemId) = convertFileSrc(itemId, "icon")`, `previewUrl(id) = convertFileSrc(id, "preview")`; `querySchematics(filter, sort, includeFields = [])`; `SchematicSummary.fieldValues`.

- [ ] Step 1: unit tests `path_key_decodes_namespace_colon`, `path_key_without_leading_slash`, `path_key_decodes_spaces_and_unicode`.
- [ ] Step 2–4: fail, implement, pass; `cargo build` clean; `npx tsc --noEmit` clean.
- [ ] Step 5: commit `feat: serve item icons and previews to the window`.

### Task 4: Icons in the UI

**Files:** Create `app/src/components/ItemIcon.tsx` (+ test); Modify `inputs/ItemSearch.tsx`, `inputs/ItemRatesInput.tsx`, `FilterPanel.tsx` (item chips, option icons), `DetailPanel.tsx` (materials, item values, tag chips), `inputs/TagInput.tsx` (option icons), `ManageScreen.tsx` (set/clear an option's icon with `ItemSearch`), `App.css`.

**Interfaces — Produces:** `<ItemIcon itemId size? />` — `<img src={iconUrl(id)} alt="" width height>`; on error swaps to a span with the item's first letter. Square, `object-fit: cover; object-position: top; image-rendering: pixelated` (one frame of animated strips).

- [ ] Step 1: tests `ItemIcon renders image for item`, `ItemIcon falls back to letter on error` (fire `error` on the img), ManageScreen `sets an option icon` (search, pick → `updateOption(id, label, color, "minecraft:sand")`), DetailPanel `materials show icons`.
- [ ] Step 2–4: fail, implement, pass; tsc clean.
- [ ] Step 5: commit `feat(ui): item icons in pickers, tags and materials`.

### Task 5: Grid view

**Files:** Create `app/src/components/LibraryGrid.tsx` (+ test), `app/src/components/SortMenu.tsx`, `app/src/viewPrefs.ts` (+ test); Modify `App.tsx`, `App.css`.

**Interfaces — Produces:**
- `viewPrefs.ts`: `loadView(): "list" | "grid"`, `saveView(v)`, `loadColumns(categoryId): string[]`, `saveColumns(categoryId, ids)` — try/catch around `localStorage`, defaults `"list"` / `[]`.
- `<LibraryGrid items fields selectedId onSelect onToggleFavorite />` — cards: preview image (`previewUrl`) when `hasPreview`, else `DimensionBox`; name; category; version; up to 3 tag chips from `fieldValues` of tags/single-choice fields (labels and colors from `fields`). Cards are buttons in a list; arrow keys not required.
- `<SortMenu sort fields onChange />` — a select listing built-in keys and the given fields, plus a direction toggle; shown above the grid (the table keeps header sorting).
- App: a "Grid / List" toggle in the top bar (`aria-pressed`), persisted; in grid view `includeFields` = the category's tags/single-choice field ids.

- [ ] Step 1: tests `grid renders a card per schematic with tags`, `grid uses preview image when present`, `card click selects`, `sort menu lists fields and flips direction`, `viewPrefs survives a throwing localStorage`.
- [ ] Step 2–4: fail, implement, pass.
- [ ] Step 5: commit `feat(ui): grid view and sort menu`.

### Task 6: Column picker

**Files:** Create `app/src/components/ColumnPicker.tsx` (+ test); Modify `LibraryTable.tsx` (+ test), `App.tsx`.

**Interfaces — Produces:** `<ColumnPicker fields chosen onChange />` — a menu of checkboxes for the category's fields (version range included). `LibraryTable` gains `columns: Field[]`: extra header cells after Category (sortable via `{field: id}`), cells formatted with a shared `formatFieldValue(field, value): string` (move the display logic from DetailPanel into `format.ts`; tags joined with ", "). App: the picker shows only when a category is selected; chosen ids persist per category; ids of deleted fields are dropped; `includeFields` = chosen ids in list view.

- [ ] Step 1: tests `picker toggles a field`, `table shows field columns with formatted values`, `field column header sorts by field`, `formatFieldValue per kind`, App-level `deleted field column disappears` (chosen ids include a missing field → no column, no error).
- [ ] Step 2–4: fail, implement, pass.
- [ ] Step 5: commit `feat(ui): field columns in the table`.

### Task 7: Edit right after import

**Files:** Modify `App.tsx`, `ImportReport.tsx` (+ test), `DetailPanel.tsx` (`startEditing` prop); Test `App.test.tsx`.

**Interfaces — Produces:**
- One imported file → its detail opens in edit mode (`<DetailPanel id startEditing />`).
- Several → the report shows "Review the N new schematics"; clicking it closes the report and sets `filter = { ...emptyFilter(), ids }` with a notice "Showing the N schematics you just imported" and a "Show all" button. Any other filter change drops `ids` and the notice.

- [ ] Step 1: tests ImportReport `offers review for several imports`, `no review button for one`; App `review filter restricts and clears on other change`; DetailPanel `startEditing opens the form`.
- [ ] Step 2–4: fail, implement, pass.
- [ ] Step 5: commit `feat(ui): edit details right after import`.

### Task 8: Wrap-up

- [ ] `cargo test`, `npm test`, `cargo clippy --all-targets` (no new warnings), `npx tsc --noEmit`.
- [ ] Launch the app, screenshot list and grid, and check by eye that icons render in the item picker (needs the game jar).
- [ ] `CHANGELOG.md`: move Part A's Unreleased entry and Part B into `0.2.0 — Phase 2: Library & filters`; bump `version` to 0.2.0 in `tauri.conf.json`, `Cargo.toml`, `package.json`.
- [ ] Commit `docs: changelog and version for Phase 2`; final self-review; ledger.
