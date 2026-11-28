# Phase 2 Part A — Library & filters Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Categories, an editable field system (with pre-made Farm/Building/Tree fields), schematic editing, filters, search and saved filters, so the user can create a tag group and filter by it.

**Architecture:** New SQLite tables (`fields`, `field_options`, `field_values`, `saved_filters`, `search_text`) behind repository traits in `app/src-tauri/src/db/`. A filter definition (JSON-serialisable struct) is compiled to one SQL query with `EXISTS` subqueries. Thin Tauri commands expose everything; the React UI gets a filter panel, search box, saved-filter menu, edit form and a management screen.

**Tech Stack:** Rust (rusqlite 0.37, rusqlite_migration 2, serde_json, uuid, new: `zip`), React 19 + TypeScript, TanStack Query, Vitest + Testing Library.

**Spec:** `docs/superpowers/specs/2026-11-28-phase2-library-filters-design.md` (Part A section). Brief: `docs/project-spec.md`.

## Global Constraints

- Every new table has `id TEXT PRIMARY KEY` (UUID v4), `created_at`, `updated_at` (UTC ISO-8601 via `db::now()`), `deleted_at` (NULL = live). Never `DELETE FROM`; deletes set `deleted_at`.
- All SQL lives in `app/src-tauri/src/db/`. Tauri commands in `commands.rs` stay thin.
- Seeded rows use fixed UUIDs in the `00000000-0000-4000-8000-0000000001xx` (fields) and `…0000000002xx` (options) ranges.
- Editing a schematic never touches its stored file.
- A condition referring to a deleted field or option is dropped from the query and reported, never an error.
- UI copy: sentence case, plain verbs, no ALL-CAPS labels.
- Package manager npm; tests: `cargo test` in `app/src-tauri`, `npm test` in `app`.
- Bash needs `export PATH="$USERPROFILE/.cargo/bin:$PATH"` before cargo.

## Review Focus

1. **A condition on an all-category field while "All" is selected:** schematics with no value for that field simply don't match; schematics from other categories are not errors. (Test in Task 6.)
2. **Typing a tag that already exists with different case** ("Plains" vs "plains") reuses the existing option instead of creating a duplicate. (Test in Task 3.)
3. **Number filter with min > max:** swapped, not an empty result. (Test in Task 6.)
4. **Deleting the category the current filter is set to:** the UI falls back to "All" with a notice instead of showing an empty library. (Test in Task 11.)
5. **5,000 schematics:** a query with search plus two conditions returns in under 1 s in a debug build. (Test in Task 6.)

---

### Task 1: Migration 0002 and pre-made fields

**Files:**
- Create: `app/src-tauri/migrations/0002_fields.sql`
- Modify: `app/src-tauri/src/db/mod.rs` (register migration)
- Test: `app/src-tauri/tests/fields.rs`

**Interfaces:**
- Produces: tables `fields(category_id NULL=all, name, kind, sort_order, config TEXT JSON)`, `field_options(field_id, label, color, icon_item, sort_order)`, `field_values(schematic_id, field_id, text_value, text_max, num_value, num_max, option_id, item_id)`, `saved_filters(name, definition TEXT JSON, sort_order)`, `search_text(schematic_id PRIMARY KEY, doc TEXT, updated_at)`. `kind` ∈ `text, number, number_range, boolean, single_choice, tags, items_with_rates, version_range`. Indexes: `field_values(field_id, option_id)`, `(field_id, item_id)`, `(field_id, num_value)`, `(schematic_id)`, `fields(category_id)`, `field_options(field_id)`.
- `search_text` has no id/created_at: it is a derived cache, rebuilt from the other tables, never synced. (Ruling already in the design: "rebuilt in the same transaction".)

- [ ] **Step 1: Write the failing tests** in `tests/fields.rs`. They use a new `Db::field_names(&self, category_name: &str) -> Result<Vec<String>>` beside `category_names` (live fields of that category by `sort_order`); no raw-SQL test hooks.

```rust
#[test]
fn seeds_farm_fields_in_order() {
    let db = Db::open_in_memory().unwrap();
    assert_eq!(db.field_names("Farm").unwrap(), [
        "Output items", "Supported versions", "Difficulty", "Carpet required",
        "Carpet rules", "Other required mods", "AFK requirements", "How it works",
    ]);
}
#[test]
fn seeds_building_and_tree_fields() {
    let db = Db::open_in_memory().unwrap();
    assert_eq!(db.field_names("Building").unwrap(), ["Style", "Size", "Type"]);
    assert_eq!(db.field_names("Tree").unwrap(), ["Species", "Size", "Origin"]);
    assert!(db.field_names("Redstone").unwrap().is_empty());
}
```

- [ ] **Step 2: Run** `cargo test --test fields` → FAIL (`field_names` not found).
- [ ] **Step 3: Write `0002_fields.sql`** with the tables above and seeds. Kinds and config:
  - Farm: Output items `items_with_rates`; Supported versions `version_range`; Difficulty `number` config `{"min":1,"max":5,"step":1}`; Carpet required `boolean`; Carpet rules `tags`; Other required mods `tags`; AFK requirements `text` `{"long":false}`; How it works `text` `{"long":true}`.
  - Building: Style `tags` (medieval, modern, japanese, fantasy, rustic); Size `single_choice` (small, medium, large); Type `single_choice` (house, castle, tower, bridge, base, other).
  - Tree: Species `single_choice` (oak, spruce, birch, jungle, acacia, dark oak, mangrove, cherry, pale oak, crimson, warped, azalea); Size `single_choice` (small, medium, large, huge); Origin `single_choice` (natural, custom).
  - Option colors: leave NULL. Timestamps `2026-11-28T00:00:00Z`.
  Add `Db::field_names`.
- [ ] **Step 4: Run** `cargo test` → all pass (including `migrations_are_valid`).
- [ ] **Step 5: Commit** `feat(db): fields, options, values and saved filter tables with pre-made fields`.

### Task 2: Version ranges

**Files:**
- Modify: `app/src-tauri/src/mcversion.rs`
- Test: unit tests in the same file

**Interfaces:**
- Produces:
  - `pub struct VersionChoice { pub label: String, pub data_version: i32, pub is_line: bool }` (Serialize, camelCase)
  - `pub fn version_choices() -> Vec<VersionChoice>` — every release in `RELEASES` plus one line entry per `major.minor` (`"1.20.x"`, …, `"1.21.x"`, `"26.1.x"`, `"26.2.x"`), ascending by data version, line entry placed before its first release.
  - `pub fn data_version_of(label: &str) -> Option<i32>` — exact release, or a line's first data version.
  - `pub fn range_bounds(from: &str, to: Option<&str>) -> Option<(i32, Option<i32>)>` — `from` → its first data version; `to` release → its data version; `to` line → next line's first data version − 1, or `None` for the newest line; `to: None` → open. `None` if a label is unknown or from > to.

- [ ] **Step 1: Write failing tests:**

```rust
#[test] fn range_of_releases() { assert_eq!(range_bounds("1.17", Some("1.20.4")), Some((2724, Some(3700)))); }
#[test] fn line_end_includes_patches() { assert_eq!(range_bounds("1.20", Some("1.21.x")), Some((3463, Some(4763)))); }
#[test] fn open_end() { assert_eq!(range_bounds("1.20", None), Some((3463, None))); }
#[test] fn newest_line_is_open() { assert_eq!(range_bounds("1.21", Some("26.2.x")), Some((3953, None))); }
#[test] fn line_26_1_bounds() { assert_eq!(range_bounds("26.1.x", Some("26.1.x")), Some((4764, Some(4902)))); }
#[test] fn bad_ranges() { assert_eq!(range_bounds("1.99", None), None); assert_eq!(range_bounds("1.21", Some("1.20")), None); }
#[test] fn choices_have_lines_before_releases() {
    let c = version_choices();
    let i = c.iter().position(|v| v.label == "1.20.x").unwrap();
    assert_eq!(c[i + 1].label, "1.20");
}
```

- [ ] **Step 2: Run** `cargo test mcversion` → FAIL.
- [ ] **Step 3: Implement** the three functions. `26.1.x` line starts at `FIRST_26_1`; there is no `"26.1"` release entry.
- [ ] **Step 4: Run** `cargo test mcversion` → PASS.
- [ ] **Step 5: Commit** `feat: version range bounds and version choices`.

### Task 3: Category and field repositories

**Files:**
- Create: `app/src-tauri/src/db/categories.rs`, `app/src-tauri/src/db/fields.rs`
- Modify: `app/src-tauri/src/db/mod.rs` (modules, re-exports, `DbError::Invalid(String)` and `DbError::NotFound`)
- Test: `app/src-tauri/tests/fields.rs` (extend), `app/src-tauri/tests/categories.rs`

**Interfaces:**
- Consumes: Task 1 tables.
- Produces (all types `Serialize`/`Deserialize`, camelCase):
  - `Category { id: Uuid, name: String, sort_order: i64, schematic_count: u64 }`
  - `trait CategoryRepository { list() -> Vec<Category>; create(name: &str) -> Category; rename(id, name: &str); reorder(ids: &[Uuid]); delete(id) -> u64 /* schematics moved to No category */ }`
  - `enum FieldKind { Text, Number, NumberRange, Boolean, SingleChoice, Tags, ItemsWithRates, VersionRange }` (serde `snake_case`, matching the SQL `kind` strings)
  - `FieldOption { id: Uuid, label: String, color: Option<String>, icon_item: Option<String>, sort_order: i64 }`
  - `Field { id: Uuid, category_id: Option<Uuid>, name: String, kind: FieldKind, sort_order: i64, config: serde_json::Value, options: Vec<FieldOption> }`
  - `NewField { category_id: Option<Uuid>, name: String, kind: FieldKind, config: serde_json::Value }`
  - `trait FieldRepository { list_for(category: Option<Uuid>) -> Vec<Field> /* that category's fields then all-category fields; None → all-category only */; get(id) -> Option<Field>; create(&NewField) -> Field; rename(id, &str); update_config(id, serde_json::Value); reorder(ids: &[Uuid]); delete(id); add_option(field_id, label: &str, color: Option<&str>, icon_item: Option<&str>) -> FieldOption; update_option(id, label, color, icon_item); reorder_options(field_id, ids: &[Uuid]); delete_option(id) }`
  - `SqliteCategoryRepository::new(Db)`, `SqliteFieldRepository::new(Db)`.
  - `add_option` with a label equal (Unicode case-insensitive, trimmed) to a live option of the same field returns that option instead of inserting.
  - `SchematicRepository::set_category(id, Option<Uuid>)` — temporary, so this task can test category deletion; Task 4 replaces it with `update`.

- [ ] **Step 1: Write failing tests:** `categories.rs`: `create_appends_at_end`, `rename_and_reorder`, `delete_moves_schematics_to_no_category` (insert two schematics with `insert_imported`, `set_category` to a new category, delete it → returns 2, both have `category_id == None`), `deleted_category_hidden_from_list`. `fields.rs`: `list_for_category_includes_all_category_fields_last`, `create_field_appends`, `delete_field_hides_it`, `add_option_reuses_case_insensitive_match` (`add_option(f, "Plains")` then `"  plains "` → same id, one option), `option_update_and_reorder`, `options_listed_in_order`.
- [ ] **Step 2: Run** `cargo test --test categories --test fields` → FAIL.
- [ ] **Step 3: Implement** both repositories. `delete` of a category: one transaction, `UPDATE schematics SET category_id = NULL, updated_at = ?` for its live schematics, soft-delete the category and its fields (options and values stay; they're unreachable through deleted fields). `reorder` writes `sort_order` = position.
- [ ] **Step 4: Run** `cargo test` → PASS.
- [ ] **Step 5: Commit** `feat(db): category and field repositories`.

### Task 4: Editing schematics and field values

**Files:**
- Modify: `app/src-tauri/src/db/schematics.rs`, `app/src-tauri/src/db/mod.rs`
- Create: `app/src-tauri/src/db/values.rs` (FieldValue mapping to/from rows)
- Test: `app/src-tauri/tests/values.rs`

**Interfaces:**
- Consumes: `FieldKind`, `Field`, `FieldRepository::add_option`, `mcversion::range_bounds`.
- Produces:
  - `ItemRate { item_id: String, rate: Option<f64> }`
  - `enum FieldValue` (serde `tag = "kind", content = "value"`, snake_case): `Text(String)`, `Number(f64)`, `NumberRange { min: f64, max: f64 }`, `Boolean(bool)`, `SingleChoice(Uuid)`, `Tags(Vec<Uuid>)`, `ItemsWithRates(Vec<ItemRate>)`, `VersionRange { from: String, to: Option<String> }`.
  - `SchematicEdit { name, category_id: Option<Uuid>, description, author, source_url, notes, favorite: bool }`
  - `SchematicRepository` gains: `update(id, &SchematicEdit)`, `set_field_value(id, field_id, Option<&FieldValue>)` (`None` or an empty text/list clears), `set_favorite(id, bool)`. `set_category` from Task 3 is removed in favour of `update`.
  - `SchematicDetail` gains `category_name: Option<String>` and `field_values: Vec<FieldValueEntry { field_id: Uuid, value: FieldValue }>` — only fields returned by `list_for(category_id)`.
  - `soft_delete` also soft-deletes the schematic's `field_values` and removes its `search_text` row.
  - Version ranges store `text_value`/`text_max` labels and `num_value`/`num_max` bounds from `range_bounds`; an invalid range → `DbError::Invalid`.
  - A value whose kind doesn't match the field's kind → `DbError::Invalid`. Option ids must belong to the field.

- [ ] **Step 1: Write failing tests** in `values.rs`: one round-trip test per `FieldValue` kind (set then `get(id).field_values`); `tags_removed_are_soft_deleted` (set [a,b] then [b]: detail shows [b]); `empty_text_clears`; `kind_mismatch_is_rejected`; `option_from_other_field_rejected`; `invalid_version_range_rejected`; `category_change_hides_then_restores_values` (Farm Difficulty=3 → move to Building → no Difficulty in detail → back to Farm → Difficulty=3); `update_edits_builtins`; `soft_delete_hides_values`.
- [ ] **Step 2: Run** `cargo test --test values` → FAIL.
- [ ] **Step 3: Implement.** Single-valued kinds: update the live row in place or insert. Tags/items: diff against live rows, soft-delete removed, insert added (items: update rate in place when the item stays). Every write bumps `schematics.updated_at`.
- [ ] **Step 4: Run** `cargo test` → PASS.
- [ ] **Step 5: Commit** `feat(db): edit schematics and store field values`.

### Task 5: Search documents

**Files:**
- Create: `app/src-tauri/src/db/search.rs`
- Modify: `schematics.rs` (call rebuild in `insert_imported`, `update`, `set_field_value`), `fields.rs` (`update_option`, `delete_option`, `delete` rebuild affected schematics), `db/mod.rs` (`init` calls `search::backfill(&conn)`)
- Test: `app/src-tauri/tests/search.rs`

**Interfaces:**
- Produces:
  - `pub(crate) fn rebuild(conn: &Connection, schematic_id: &str) -> Result<()>` — doc = lowercase (`str::to_lowercase`) of name, author, description, notes, original filename, live text values, labels of selected live options, and for each live output item both its id without namespace and that id with `_` → space; joined with `\n`.
  - `pub(crate) fn backfill(conn: &Connection) -> Result<()>` — rebuilds docs for live schematics without one.
  - `pub(crate) fn where_clause(query: &str) -> Option<(String, Vec<String>)>` — `None` for blank queries; otherwise `st.doc LIKE ? ESCAPE '\'` per whitespace-separated word, ANDed, with `%`, `_`, `\` escaped and the word lowercased.

- [ ] **Step 1: Write failing tests** (they call a temporary `SchematicRepository::search(q) -> Vec<Uuid>` that Task 6 replaces with `query`; keep the tests by switching them to `query` there): `finds_chinese_substring` (import fixtures dir, "岩浆" → exactly the `72k岩浆机v2` row), `case_insensitive_across_scripts` (name "Éclair Farm", query "ÉCLAIR"), `multi_word_and`, `matches_tag_label_and_output_item` ("iron" finds farm with `minecraft:iron_ingot`), `percent_is_literal` ("100%" matches only a name containing "100%"), `renaming_tag_updates_hits`, `blank_query_matches_everything`, `backfill_indexes_rows_without_doc`.
- [ ] **Step 2: Run** `cargo test --test search` → FAIL.
- [ ] **Step 3: Implement** as specified.
- [ ] **Step 4: Run** `cargo test` → PASS.
- [ ] **Step 5: Commit** `feat(db): substring search documents`.

### Task 6: Filter compiler, query and sort

**Files:**
- Create: `app/src-tauri/src/db/filter.rs`
- Modify: `schematics.rs` (`query` replaces `list` and the temporary `search`), `SchematicSummary` (+ `category_id: Option<Uuid>`, `category_name: Option<String>`, `favorite: bool`)
- Test: `app/src-tauri/tests/filter.rs`; update `tests/search.rs`, `tests/repository.rs`, `tests/import.rs` to use `query(&FilterDefinition::default(), &Sort::default())`

**Interfaces:**
- Consumes: `search::where_clause`, `mcversion::data_version_of`, field kinds.
- Produces (serde camelCase, all fields optional/defaulted):
  - `enum CategoryFilter { All, None, Id(Uuid) }` (JSON: `null` → All, `"none"`, or a UUID string)
  - `Range { min: Option<f64>, max: Option<f64> }` — min > max is swapped.
  - `Builtins { favorite: Option<bool>, size_x: Range, size_y: Range, size_z: Range, block_count: Range, made_in: Option<(String, String)> /* version labels */ }`
  - `Condition { field_id: Uuid, text: Option<String>, range: Option<Range>, boolean: Option<bool>, options: Vec<Uuid>, items: Vec<String>, min_rate: Option<f64> }` — interpreted by the field's kind: text → contains; number → range; number_range → overlaps; boolean; single_choice/tags → any of `options`; items_with_rates → any of `items`, each with rate ≥ `min_rate` if set. A condition with no operands is ignored.
  - `FilterDefinition { category: CategoryFilter, search: String, compatible_with: Option<String>, builtins: Builtins, conditions: Vec<Condition>, ids: Option<Vec<Uuid>> }` (Default = everything)
  - `enum SortKey { Name, Category, Author, McVersion, Volume, BlockCount, CreatedAt, Field(Uuid) }` (JSON `"name"` … or `{"field": uuid}`); `Sort { key: SortKey, desc: bool }`, default `CreatedAt` ascending.
  - `QueryResult { items: Vec<SchematicSummary>, dropped_conditions: Vec<Uuid> }`
  - `SchematicRepository::query(&FilterDefinition, &Sort) -> Result<QueryResult>`
  - Compatible-with X (X = `data_version_of(label)`): the schematic's version-range value from the first live `version_range` field (by `sort_order`, category's own fields before all-category ones) for its category; if none or empty → `mc_data_version <= X`, and `mc_data_version = 0` matches.
  - Sort by field: number → value; number_range → min; text/single_choice → text/label (case-insensitive); tags → alphabetically first label; items → highest rate; version_range → start bound; boolean → false < true. Empty values last in both directions. Ties broken by name.

- [ ] **Step 1: Write failing tests** in `filter.rs` (helpers: `seed_farm(name, values)` using the repositories): `category_filter_all_none_id`; `text_contains`; `number_range_inclusive`; `number_min_gt_max_is_swapped`; `number_range_field_overlaps`; `boolean_yes_no`; `single_choice_any_of`; `tags_or_within_and_across` (plains-or-forest AND carpet=no); `items_any_with_min_rate`; `builtin_size_and_block_count_ranges`; `favorite_only`; `compatible_inside_outside_open_end_line_end`; `compatible_falls_back_to_made_in` (no value: made in 1.17 matches 1.20, not 1.16; data version 0 matches); `deleted_field_condition_dropped_and_reported`; `deleted_option_dropped`; `all_category_field_condition_with_all_selected`; `ids_restricts_results`; `sort_by_field_number_empty_last_both_directions`; `sort_items_by_highest_rate`; `sort_tags_by_first_label`; `done_line_tag_group_filter` (import fixtures, create Tags field "Biome" on Farm with plains/desert, set all 8 to Farm, tag two with plains, filter plains → exactly those two); `five_thousand_rows_query_under_one_second` (insert 5,000 synthetic schematics in one transaction via `insert_imported`, query with a search word and two conditions, assert elapsed < 1 s).
- [ ] **Step 2: Run** `cargo test --test filter` → FAIL.
- [ ] **Step 3: Implement** the compiler: build `WHERE` fragments and a `Vec<rusqlite::types::Value>` of params; one `EXISTS (SELECT 1 FROM field_values fv WHERE fv.schematic_id = s.id AND fv.field_id = ? AND fv.deleted_at IS NULL AND …)` per condition. Look up fields/options first to drop dead ones. Sorting by field uses a correlated subquery in `ORDER BY` with `(x IS NULL)` first.
- [ ] **Step 4: Run** `cargo test` → PASS.
- [ ] **Step 5: Commit** `feat(db): filter compiler, query and sort`.

### Task 7: Saved filters, game items and commands

**Files:**
- Create: `app/src-tauri/src/db/saved_filters.rs`, `app/src-tauri/src/gamedata.rs`
- Modify: `Cargo.toml` (`zip = { version = "2", default-features = false, features = ["deflate"] }`), `commands.rs`, `lib.rs`
- Test: `app/src-tauri/tests/saved_filters.rs`, `app/src-tauri/tests/gamedata.rs`

**Interfaces:**
- Produces:
  - `SavedFilter { id: Uuid, name: String, definition: FilterDefinition, sort_order: i64 }`; `trait SavedFilterRepository { list(); create(name, &FilterDefinition) -> SavedFilter; rename(id, name); delete(id) }`. A stored definition that no longer parses (future format) loads as `FilterDefinition::default()` with the name kept.
  - `gamedata::ItemInfo { id: String /* "minecraft:iron_ingot" */, name: String /* "Iron Ingot" */ }`
  - `gamedata::find_client_jar(roots: &[PathBuf]) -> Option<PathBuf>` — under each root, `<version>/<version>.jar`; picks the highest version folder name by numeric comparison, ignoring names with letters (snapshots, modloader profiles).
  - `gamedata::default_roots() -> Vec<PathBuf>` — `%USERPROFILE%\curseforge\minecraft\Install\versions`, `%APPDATA%\.minecraft\versions`.
  - `gamedata::ItemCatalog { pub game_version: Option<String>, items: Vec<ItemInfo> }` with `from_jar(path) -> Result<ItemCatalog, GameDataError>`, `empty()`, `search(query: &str, limit: usize) -> Vec<ItemInfo>` (lowercase substring over id and name; exact id or name matches first, then by name). Items = file stems of `assets/minecraft/items/*.json`; name = `item.minecraft.<id>` or `block.minecraft.<id>` from `assets/minecraft/lang/en_us.json`, else derived from the id.
  - `AppState` holds all four repositories, the file store and `items: ItemCatalog` (loaded at startup on a background thread; empty until loaded is acceptable — use `std::sync::OnceLock`/`RwLock`).
  - Commands (camelCase args, `Result<_, String>`): `query_schematics(filter, sort)`, `get_schematic(id)`, `update_schematic(id, edit)`, `set_field_value(schematicId, fieldId, value: Option<FieldValue>)`, `set_favorite(id, favorite)`, `delete_schematic(id)`, `list_categories`, `create_category(name)`, `rename_category(id, name)`, `reorder_categories(ids)`, `delete_category(id)`, `list_fields(categoryId: Option)`, `list_all_fields`, `create_field(field)`, `rename_field(id, name)`, `update_field_config(id, config)`, `reorder_fields(ids)`, `delete_field(id)`, `add_option(fieldId, label, color, iconItem)`, `update_option(…)`, `reorder_options(fieldId, ids)`, `delete_option(id)`, `list_saved_filters`, `save_filter(name, definition)`, `rename_saved_filter(id, name)`, `delete_saved_filter(id)`, `list_version_choices`, `search_items(query, limit)`. `list_schematics` is removed; `import_paths` unchanged.

- [ ] **Step 1: Write failing tests:** `saved_filters.rs`: `create_list_rename_delete`, `definition_round_trips` (a definition with every field set), `unparseable_definition_loads_as_default`. `gamedata.rs` (build a zip in a tempdir with `zip::ZipWriter`: `assets/minecraft/items/iron_ingot.json`, `.../stone.json`, `.../mystery_thing.json`, and `lang/en_us.json` with `item.minecraft.iron_ingot` = "Iron Ingot", `block.minecraft.stone` = "Stone"): `reads_items_and_names`, `falls_back_to_id_label`, `search_ranks_exact_first`, `find_client_jar_picks_highest_release` (folders `1.21.4`, `26.2`, `26.2-fabric`, `25w10a` with jars → `26.2`), `missing_jar_is_none`.
- [ ] **Step 2: Run** `cargo test --test saved_filters --test gamedata` → FAIL.
- [ ] **Step 3: Implement** the repository, `gamedata.rs`, commands and state wiring.
- [ ] **Step 4: Run** `cargo test` → PASS; `cargo build` → no warnings about unused commands.
- [ ] **Step 5: Commit** `feat: saved filters, game item catalog, tauri commands for the library`.

### Task 8: Frontend API, search box and server-side sorting

**Files:**
- Modify: `app/src/api/vault.ts`, `app/src/App.tsx`, `app/src/components/LibraryTable.tsx`, `app/src/components/LibraryTable.test.tsx`, `app/src/App.css`
- Create: `app/src/filters.ts` (filter state helpers), `app/src/filters.test.ts`

**Interfaces:**
- Consumes: every Task 7 command, mirrored as TS types/functions in `vault.ts` with identical camelCase shapes.
- Produces:
  - `filters.ts`: `emptyFilter(): FilterDefinition`; `activeCount(f): number` (search counts as one; each condition with operands as one; each set builtin as one; category not counted); `setCondition(f, c): FilterDefinition` (replace by `fieldId`, remove when no operands); `conditionFor(f, fieldId): Condition | undefined`.
  - `LibraryTable` becomes controlled: props `items`, `selectedId`, `onSelect`, `sort: Sort`, `onSortChange(sort)`, plus Category and a favorite-star column (star button calls `onToggleFavorite(id, value)`, `aria-pressed`).
  - App holds `filter` and `sort` state; the library query key is `["schematics", filter, sort]`; search input in the top bar debounced 200 ms.

- [ ] **Step 1: Write failing tests:** `filters.test.ts` for `activeCount`, `setCondition` replace/remove. Update `LibraryTable.test.tsx`: header click calls `onSortChange({key:"blockCount",desc:false})`, second click on the active column calls it with `desc:true`; star click calls `onToggleFavorite("a", true)`; renders the category name or "No category".
- [ ] **Step 2: Run** `npm test` → FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run** `npm test` → PASS; `npx tsc --noEmit` → no errors.
- [ ] **Step 5: Commit** `feat(ui): search box, server-side sort, favorites column`.

### Task 9: Filter panel and saved filters

**Files:**
- Create: `app/src/components/FilterPanel.tsx`, `app/src/components/FilterPanel.test.tsx`, `app/src/components/SavedFilters.tsx`, `app/src/components/SavedFilters.test.tsx`
- Modify: `app/src/App.tsx`, `app/src/App.css`

**Interfaces:**
- Consumes: `listCategories`, `listFields`, `listVersionChoices`, `searchItems`, `listSavedFilters`, `saveFilter`, `renameSavedFilter`, `deleteSavedFilter`; `filters.ts` helpers.
- Produces: `<FilterPanel filter categories fields versions onChange />` (pure: data via props, so tests need no mocks of `invoke`); `<SavedFilters current onApply />`. Controls per kind: text → text input; number/number_range → two number inputs (min, max); boolean → radio any/yes/no; single_choice/tags → checkbox list of options (with color swatch); items_with_rates → item search combobox (from `searchItems`) adding chips + "minimum rate" input; version_range → not shown per field (covered by "Compatible with"). Built-ins: Compatible with (select of releases, "Any" default), favorite only, size X/Y/Z min/max, blocks min/max. Category select: All, each category, No category. "Clear" link when `activeCount > 0`. A notice lists `droppedConditions` from the last query ("This filter refers to a field that was removed").

- [ ] **Step 1: Write failing tests:** `FilterPanel.test.tsx`: `shows_only_builtins_for_all`; `renders_control_per_field_kind` (fixture fields of each kind → expected inputs by label); `ticking_tag_calls_onChange_with_condition`; `clearing_removes_condition`; `selecting_category_resets_field_conditions_not_builtins`; `clear_link_shows_count`. `SavedFilters.test.tsx` (mock `../api/vault` with `vi.mock`): `save_names_current_filter`, `apply_calls_onApply_with_definition`, `delete_asks_then_removes`, `dropped_conditions_notice_renders`.
- [ ] **Step 2: Run** `npm test` → FAIL.
- [ ] **Step 3: Implement**; App layout becomes three columns (filter panel, library, detail).
- [ ] **Step 4: Run** `npm test` → PASS; `npx tsc --noEmit` clean.
- [ ] **Step 5: Commit** `feat(ui): filter panel and saved filters`.

### Task 10: Detail values, edit form and delete

**Files:**
- Create: `app/src/components/EditForm.tsx`, `app/src/components/EditForm.test.tsx`, `app/src/components/inputs/TagInput.tsx`, `inputs/ItemRatesInput.tsx`, `inputs/VersionRangeInput.tsx`
- Modify: `app/src/components/DetailPanel.tsx`, `app/src/App.css`

**Interfaces:**
- Consumes: `getSchematic`, `updateSchematic`, `setFieldValue`, `deleteSchematic`, `listCategories`, `listFields`, `addOption`, `searchItems`, `listVersionChoices`.
- Produces: `<EditForm detail categories fields versions onSave(edit, values) onCancel />` — pure, so tests pass data as props. On save the panel calls `updateSchematic` then `setFieldValue` for each changed field, then invalidates `["schematics"]` and `["schematic", id]`. Changing the category in the form swaps the field section to the new category's fields immediately (values of the old category are left untouched server-side). `TagInput`: chips for selected options, a text box that suggests matching options and offers "Add “<text>”" which calls `onCreate(label)` (the panel calls `addOption`, which reuses case-insensitive matches). DetailPanel shows category, favorite star, and each field's value (tags as colored chips, items as "Iron ingot — 12,000/h"), plus Edit and Delete buttons; Delete opens a confirm dialog naming the schematic, then calls `deleteSchematic`, closes the panel and invalidates queries.

- [ ] **Step 1: Write failing tests** in `EditForm.test.tsx`: `prefills_builtins_and_values`; `input_per_field_kind`; `changing_category_swaps_fields`; `tag_input_creates_by_typing` (type "Badlands", choose Add → `onCreate("Badlands")`); `items_input_adds_item_with_rate`; `version_range_open_end`; `save_reports_only_changed_fields`; `cancel_discards`.
- [ ] **Step 2: Run** `npm test` → FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run** `npm test` → PASS; `npx tsc --noEmit` clean.
- [ ] **Step 5: Commit** `feat(ui): edit form, field values in details, delete`.

### Task 11: Manage categories and fields

**Files:**
- Create: `app/src/components/ManageScreen.tsx`, `app/src/components/ManageScreen.test.tsx`
- Modify: `app/src/App.tsx` (a "Manage fields" button in the filter panel opens it as a full-window view with a Back button), `app/src/App.css`

**Interfaces:**
- Consumes: all category, field and option commands.
- Produces: `<ManageScreen onClose />`. Left: categories plus an "All categories" entry (for fields with `categoryId = null`); add, rename inline, move up/down buttons (keyboard-accessible reordering instead of drag, my call for this part), delete with a confirm "Delete Farm? Its 8 schematics move to No category." Right: the selected category's fields in order: add (name + type select of the 8 kinds), rename, move up/down, delete with confirm, number config (min, max, step, unit), long-text toggle; for choice/tags fields the option list with label, color (8 preset swatches), move up/down, delete. App: if the filter's category was deleted, reset it to All and show a one-line notice.

- [ ] **Step 1: Write failing tests** (mock `../api/vault`): `lists_categories_and_fields`; `add_field_with_type`; `rename_option_inline`; `delete_category_confirm_names_count`; `move_field_down_calls_reorder`. In `App` (new `App.test.tsx` with mocked api): `deleted_category_resets_filter_to_all_with_notice`.
- [ ] **Step 2: Run** `npm test` → FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run** `npm test` → PASS; `npx tsc --noEmit` clean.
- [ ] **Step 5: Commit** `feat(ui): manage categories, fields and options`.

### Task 12: Wrap-up and manual check

**Files:**
- Modify: `CHANGELOG.md` (an `Unreleased — Phase 2 Part A` section), `README.md` if commands changed

- [ ] **Step 1: Run** `cargo test` (in `app/src-tauri`) and `npm test` (in `app`) → all pass; `cargo clippy --all-targets` → no warnings in new code.
- [ ] **Step 2: Launch** `npm run tauri dev`; confirm the existing 8 schematics appear (backfilled search docs), search "岩浆" narrows to one, and screenshot the window.
- [ ] **Step 3: Write the changelog entry** listing what Part A adds.
- [ ] **Step 4: Commit** `docs: changelog for Phase 2 Part A`.
- [ ] **Step 5: Hand the done-line check to the user:** Manage fields → Farm → add a Tags field "Biome" with plains and desert → edit two farms (category Farm, Biome plains) → tick plains in the filter panel → exactly those two show → save the filter as "Plains farms" and reapply it.
