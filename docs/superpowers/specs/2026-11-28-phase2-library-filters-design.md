# Phase 2 — Library & filters: design

Status: draft for approval · 2026-11-28 · Full brief: [`docs/project-spec.md`](../../project-spec.md) · Builds on [Phase 1](2026-11-27-phase1-foundations-design.md)

## Intent

Turn the imported pile into a library you can sort through: give every schematic a category and the details that matter for it (a farm's outputs and rates, a build's style, a tree's species), let you invent your own tags and fields when the built-in ones don't cover what you care about, and find anything again through filters, search and saved filters.

The point of custom tags and fields (the brief marks them "important") is that the filters are yours, not a fixed list. So the farm, building and tree fields are not special: they are pre-made fields in the same system, which you can rename, change or delete like anything you add.

**Done when:** in the running app you create a tag group (e.g. "Biome" on Farm with a few tags), tag some farms, and filtering by one tag shows exactly those farms; `cargo test` and `npm test` pass.

## Goals

- Manage categories: add, rename, reorder, delete.
- One field system for everything category-specific, with eight field types, pre-made fields for Farm, Building and Tree, and an editor to add, rename, reorder and delete fields and their options.
- Edit a schematic: the brief's built-in fields (name, category, description, author, source link, notes, favorite) plus the values of its category's fields.
- Delete a schematic from the detail panel, with a confirm (soft delete; re-importing the same file later reports it as "deleted earlier", as Phase 1 already does). My call: the brief doesn't list it, but a library you can't remove things from gets in the way fast.
- Filter panel built automatically from the selected category's fields, plus built-in filters; AND across filters.
- Full-text search over names, descriptions, notes, author, text fields, tags and output items, working for any language.
- Saved filters you name and reuse.
- Minecraft item icons and an item picker with search, read from your installed game.
- Grid view (cards) beside the existing table; sorting by any field.
- After an import, a way into the edit form for the details the file can't provide.

## Non-goals (later phases)

- Recoloring and the material-list "after recolor" toggle (Phase 3).
- Local API and the mod (Phases 4–5). The mod's "compatible with this game version" filter will reuse this phase's version logic.
- Export/backup, settings screen, choosing the game jar by hand (Phase 6).
- Rendering previews from block data (deferred).
- `.schem` / `.nbt` import.

## Anti-goals

- A filter must never silently drop schematics because a field is missing or empty in a way you'd not expect (see the version fallback below).
- Deleting a field, option or category never destroys data: everything is a soft delete, and values stay in the database.
- A saved filter must never break the app because something it refers to was deleted.
- Editing a schematic never touches its stored file.

## Approaches considered (storing field values)

1. **One database row per value (chosen).** Each field value, each selected tag and each output item is its own row with an ID and timestamps. Filters are compiled into SQL. A future sync can merge edits field by field, and range filters query numeric columns directly. Costs the most code, concentrated in the filter-to-SQL compiler, which is the most heavily tested part of this phase.
2. **All values in one JSON column per schematic.** Simpler to save and load, but a future sync can only replace the whole blob (an edit on one machine can erase an edit on another), and range filters reach into JSON.
3. **Load the library into memory and filter in Rust.** Simplest filter logic and instant at a few thousand schematics, but nothing carries over to a hosted server and memory grows with the library.

You picked option 1 on 2026-11-28.

## Decisions you made in the conversation

- Farm, building and tree fields are **all editable**: pre-made fields in the same system as your own, renameable and deletable.
- Field values are stored one row per value (option 1 above).
- Two tags picked in the same group match either one; different filters must all match.
- A tag group or field belongs to one category or to all categories.
- Changing a schematic's category hides the old category's values but keeps them.
- Deleting a category moves its schematics to "No category".
- A saved filter remembers category, filters and search text, not sort order.
- The "compatible with version" filter uses the category's version-range field and falls back to the version the file was made in.
- Search is substring-based so Chinese names match.

## Field system

### Types

| Type | Value | Filter |
|---|---|---|
| Text (short or long) | text | contains (also covered by search) |
| Number | one number; optional min, max, step, unit | min / max |
| Number range | two numbers | overlaps the range you enter |
| Yes/no | true / false / unset | any · yes · no |
| Single choice | one option | any of the options you tick |
| Tags (multiple choice) | any number of options | any of the tags you tick |
| Items with rates | list of (item, items/hour) | has any of the items you pick, optional minimum rate |
| Version range | from version, to version or open-ended | via "compatible with" (below) |

A **tag group** is a Tags field, and "multiple choice" and "tag group" are the same thing (my call: one concept instead of two near-identical ones). Every option of a Single choice or Tags field can have a color and an icon; the icon is any Minecraft item icon, or none. In the edit form you can create a new option by typing it, so free lists like "Carpet rules" grow as you use them.

A field's type can't be changed after creation (my call: converting values between types is lossy); delete it and make a new one.

### Pre-made fields (seeded with fixed UUIDs, like the categories)

- **Farm:** Output items (items with rates) · Supported versions (version range) · Difficulty (number 1–5) · Carpet required (yes/no) · Carpet rules (tags, empty to start) · Other required mods (tags, empty) · AFK requirements (short text) · How it works (long text).
- **Building:** Style (tags: medieval, modern, japanese, fantasy, rustic) · Size (single choice: small, medium, large) · Type (single choice: house, castle, tower, bridge, base, other).
- **Tree:** Species (single choice: the wood types in the newest supported version) · Size (single choice: small, medium, large, huge) · Origin (single choice: natural, custom).

The starting option lists are my call; they're only seeds you can edit.

### The brief's built-in fields stay columns

Name, category, description, author, source link, notes, favorite, version made in, dimensions, block count, materials, preview and date added stay on the `schematics` table (from Phase 1). Their values are editable where the brief allows (the file-derived ones are read-only), but these fields can't be deleted: they apply to every schematic and the app needs them.

### Version ranges and "compatible with"

- The version picker lists release lines and releases from the Phase 1 version table (1.12 … 1.21.x, 26.1.x, 26.2). Both ends are inclusive; picking a line as the end ("1.21") includes all its patches. Stored as both labels (for display) and data-version bounds (for comparison); an open end has no upper bound.
- **Compatible with X:** a schematic matches if its category's version-range field (the first by sort order, if there are several) contains X. If the category has no such field, or the schematic's value is empty, it matches when X is the same as or newer than the version the file was made in. My call, and an imperfect one: a farm made in 1.17 that broke in 1.20 still matches 1.20 until you fill in its range.

## Data model (migration 0002)

All new tables carry `id` (UUID), `created_at`, `updated_at`, `deleted_at`, like Phase 1.

- `fields` — `category_id` (NULL = all categories), `name`, `kind`, `sort_order`, `config` (JSON: number min/max/step/unit, long vs short text). Config is presentation, not data you filter on, so JSON is fine here.
- `field_options` — `field_id`, `label`, `color`, `icon_item` (item id or NULL), `sort_order`.
- `field_values` — `schematic_id`, `field_id`, plus typed columns: `text_value`, `num_value`, `num_max`, `option_id`, `item_id`, and label columns for version ranges. Single-valued types have at most one live row per (schematic, field), updated in place. Tags and items are one row per selected tag or item; removing one soft-deletes its row. Indexed for the filter queries (field + option, field + item, field + numbers).
- `saved_filters` — `name`, `definition` (JSON, see below), `sort_order`.
- `search_text` — one row per schematic: a lowercase document of everything searchable, rebuilt in the same transaction as any edit to that schematic or to a field/option label it uses.

`schematics.category_id` already exists (NULL = No category).

## Backend

- New repositories behind traits, like Phase 1: `CategoryRepository`, `FieldRepository` (fields + options), `SavedFilterRepository`; `SchematicRepository` gains `update`, `set_field_values` and `query(filter, sort)`.
- **Filter definition** (shared by live filtering and saved filters):
  `{ categoryId | "none" | null, search, compatibleWith, builtins: { favorite, sizeX/Y/Z min–max, blockCount min–max, madeIn min–max }, conditions: [ { fieldId, … per-type operands } ] }`
  plus an optional `ids` list used only by "Review the N new schematics" (never saved).
- **Compiler:** turns a definition into one SQL query with `EXISTS` subqueries per condition (AND across conditions, OR among ticked options inside one). Conditions that reference a deleted field or option are dropped, and the result says which, so the UI can show "this saved filter refers to a field that was removed".
- **Search:** split the query into words, lowercase with Rust's Unicode-aware lowercasing, and require every word to appear as a substring of the schematic's search document (`LIKE`, escaped). Output items are indexed by id and readable name, so "iron" finds a farm producing `minecraft:iron_ingot`. Fast enough for thousands of schematics; an FTS index can replace it later without changing the API.
- **Sort:** any built-in column or field. Multi-valued fields sort by a representative value (my call): items by their highest rate, tags by their first tag alphabetically, version ranges by their start. Empty values sort last.
- **Game items and icons:** find the newest client jar in CurseForge's `Install/versions/*/` and the official launcher's `.minecraft/versions/*/`; read the item list from `assets/minecraft/items/*.json`, English names from `assets/minecraft/lang/en_us.json`, and icons from `textures/item/<id>.png`, falling back to the block's texture (`textures/block/<id>.png`, then `_top`/`_side`) for blocks. Icons are cached in the app data folder per game version. No jar found → items still pickable by id, with a lettered placeholder icon. Nothing from the jar is ever shipped with the app.

## UI

```
┌ Schematic Vault ──────────────────────────────────────────────────────────────┐
│ [🔍 search…]   [Saved filters ▾]   [▦ grid | ☰ list]   [Import files] [Import folder] │
├──────────────────┬────────────────────────────────────────┬──────────────────┤
│ Category [Farm▾] │ Name        Category  MC     Size  …   │ 72k岩浆机v2   [Edit]│
│ Compatible [26.2]│ 72k岩浆机v2  Farm      1.20.4 77×121×77│ details, values,   │
│ Output item [..] │ DynastIce Jr Farm      1.17  …         │ materials          │
│ Difficulty 1─5   │                                        │                    │
│ Biome ☐plains …  │                                        │                    │
│ [Save filters…]  │                                        │                    │
│ [Manage fields]  │                                        │                    │
└──────────────────┴────────────────────────────────────────┴──────────────────┘
```

- **Filter panel** (left, collapsible): category first ("All", each category, "No category"), then "Compatible with", the built-in filters, then one control per field of the selected category (and all-category fields), in field order. Active filters show a count and a "Clear" link. With "All" selected, only built-in and all-category filters appear.
- **Library:** table (existing) and grid of cards (preview or the proportional box, name, category, version, key tags). Sorting via column headers in the table and a sort menu in both views listing every built-in and field of the current category. With a category selected, a column picker adds its fields as table columns.
- **Detail panel:** gains category, favorite star, field values, and an Edit button that turns the panel into the edit form (built-in fields, category, then the category's fields with the right input per type; item picker with icons and search; version-range picker; tag chips with create-by-typing).
- **Manage categories & fields:** one screen: categories on the left (add, rename, drag to reorder, delete with a confirm that names how many schematics move to No category), the selected category's fields on the right (add with a type, rename, reorder, delete, edit options with color and icon, number config).
- **Saved filters:** "Save filters…" names the current filter; the menu applies, renames or deletes saved ones.
- **After import:** importing one file opens its edit form. Importing several shows the report with a "Review the N new schematics" button, which filters the library to just those so you can fill them in one by one (my call: opening many forms at once doesn't work).

## Work split

One design, two plans, each ending with working software:

- **Part A** (meets the "done" line): migration 0002 and seeds, repositories, filter compiler, search, saved filters, category and field management, edit form with every field type, schematic delete, filter panel, sort, and the item list with English names from the game jar (so the item picker can search by name, without icons yet).
- **Part B:** item icons (picker, tag icons, material list), grid view, column picker, the after-import edit flow.

## Testing

- **Rust:**
  - Filter compiler, one test per field type and operator; AND across conditions; OR among options in one tag group; built-in ranges; deleted field/option dropped and reported.
  - Compatible-with: inside range, outside, open end, line end includes patches, fallback to made-in version when no field or no value.
  - Search: "岩浆" finds 72k岩浆机v2 (fixture import); case-insensitive across scripts; multi-word AND; matches tags, output item names, custom text; `%` and `_` in a query are literal.
  - Field values: tags add/remove soft-deletes; category change keeps old values hidden; search document updates when a tag label is renamed.
  - Category delete → schematics to No category; seeds present after migration.
  - The done line end to end against a temp DB: create "Biome" tag group with tags, tag two of the fixture farms, filter by one tag → exactly those.
  - Jar reader against a small hand-built zip (no Mojang files in the repo).
- **UI (Vitest):** filter panel renders the right control per field type and updates the definition; edit form inputs per type; creating a tag by typing; saved filter save/apply/delete; "refers to a removed field" notice.
- **Manual:** the done-line check in the running app.

## Phase wrap-up

`CHANGELOG.md` gets `0.2.0 — Phase 2: Library & filters` (after Part B; Part A gets an Unreleased entry). Committed on a branch, merged to `main` when you've checked it.

## Left to the builder

Exact column names, index choices, component structure and styling, error wording, how the filter panel collapses, the starting colors of seeded tags, and icon fallbacks for blocks whose textures don't follow the naming pattern.
