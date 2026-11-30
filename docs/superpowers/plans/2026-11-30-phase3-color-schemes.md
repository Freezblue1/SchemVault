# Phase 3 — Color schemes Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Recolor a farm's six palette blocks to one of 16 colors (or a user scheme), preserving block properties per Minecraft version, with protected blocks, warnings, before/after materials, and a save dialog.

**Architecture:** Per-version block tables are generated at dev time from Mojang's data reports and embedded in the binary. A `recolor` module maps palette entries (property rules, fallbacks, protection), merges duplicates, and repacks block data through a new region writer on `Litematic`. User schemes and protected blocks are stored in SQLite; built-in schemes live in code. The UI adds a recolor dialog to the detail panel and a scheme editor to the manage screen.

**Tech Stack:** As Phases 1–2, plus `@tauri-apps/plugin-dialog` `save`. No new Rust crates (gzip via `flate2`, already present).

**Spec:** `docs/superpowers/specs/2026-11-30-phase3-color-schemes-design.md`

## Global Constraints

- Only blocks named as a scheme line's `source` are ever changed; everything else keeps its exact state and position.
- Original library files are never modified; recolors are written only to the path the user picks, never inside `<data dir>/library/`.
- Built-in schemes: 16 dye colors only, no material themes. Keys `builtin:<color>`, e.g. `builtin:light_blue`; names "White" … "Light blue" … "Black".
- Concrete slabs/stairs exist from 26.3 (data version 5023); Gray falls back to deepslate brick slab/stairs; other colors have no fallback; only Gray maps the wall (`deepslate_brick_wall`).
- Block tables: 1.17, 1.18, 1.19, 1.19.3, 1.19.4, 1.20, 1.20.3, 1.20.5, 1.21, 1.21.2, 1.21.4, 1.21.5, 1.21.6, 1.21.9, 1.21.11, 26.1, 26.2, 26.3. The server jars are never committed.
- Default save name: `<Schematic name> (<Scheme name>).litematic`, with characters invalid in Windows file names replaced.
- Every new table has `id`, `created_at`, `updated_at`, `deleted_at`; deletes are soft.

## Review Focus

1. **A palette shrinks across a bit-width boundary** (e.g. 5 entries merge to 4, so 3 bits per block become 2): the data is repacked at the new width, and Litematica reads it back correctly. (Task 2 test `merge_repacks_at_new_width`.)
2. **A multi-region file where one region has no source blocks:** that region's palette and block data stay byte-identical. (Task 2 test `untouched_region_is_identical`.)
3. **Property values the target doesn't allow, and modded or unknown names:** the target default is used for disallowed values; non-`minecraft:` or unknown sources are never touched; a target missing from the table is never written. (Task 2 tests.)
4. **Saving onto the library file or into the library folder:** refused with a clear message. (Task 5 test `save_refuses_library_paths`.)
5. **Schematic names with `: / ? *` and similar:** the default file name is still valid on Windows. (Task 6 test `defaultRecolorName sanitizes`.)

---

### Task 1: Block tables and 26.3

**Files:** Create `app/src-tauri/tools/block_tables.py`, `app/src-tauri/data/blocks/*.json.gz`, `app/src-tauri/src/blocks.rs`, `app/src-tauri/tests/blocks.rs`; Modify `src/lib.rs` (module), `src/mcversion.rs`, `tests/litematic.rs` (version label test).

**Interfaces — Produces:**
- `tools/block_tables.py JARS_DIR OUT_DIR`: for each `JARS_DIR/<version>/server.jar`, it runs the data generator (or reuses `JARS_DIR/<version>/gen/reports/blocks.json`), reads `version.json`'s `world_version`, and writes `OUT_DIR/<version>.json.gz` = `{"version": "1.17", "dataVersion": 2724, "blocks": {"stone_brick_stairs": {"p": {"facing": ["north", …]}, "d": {"facing": "north", …}}, …}}`. Ids have no namespace.
- `blocks::BlockInfo { properties: BTreeMap<String, Vec<String>>, defaults: BTreeMap<String, String> }`
- `blocks::BlockTable { pub version: String, pub data_version: i32, … }` with `get(&self, id) -> Option<&BlockInfo>` and `contains(id)`. `id` may have the `minecraft:` prefix; other namespaces → `None`.
- `blocks::tables() -> &'static [BlockTable]`: decoded once (`OnceLock`) from `include_bytes!`, sorted by data version.
- `blocks::TableNote { UnknownVersion, OlderThanTables }`, serialized camelCase.
- `blocks::table_for(data_version: i32) -> (&'static BlockTable, Option<TableNote>)`: the highest table ≤ the version. 0 → 1.17 with `UnknownVersion`; 1..2723 → 1.17 with `OlderThanTables`; above 26.3 → 26.3.
- `blocks::newest() -> &'static BlockTable`
- `mcversion`: 26.3 at data version 5023 (label "26.3", choice "26.3.x").

- [ ] Step 1: tests `eighteen_tables_in_order`, `stairs_properties_in_1_17` (exact property map of `stone_brick_stairs`, matching the design doc), `concrete_slab_only_from_26_3` (absent in 26.2, present in 26.3 with `type` and `waterlogged`), `table_for_boundaries` (0, 2000, 2724, 2725, 4903, 5022, 5023, 9999), `namespace_handling` (`minecraft:glass` yes, `create:glass` no), `version_label_26_3`.
- [ ] Step 2: `cargo test --test blocks` → FAIL.
- [ ] Step 3: write the script; run it on the scratchpad `mcjars/`; commit the 18 tables (≈140 KB total); implement `blocks.rs` and the 26.3 entry.
- [ ] Step 4: PASS; whole `cargo test` green.
- [ ] Step 5: commit `feat: per-version block tables from Mojang's data reports`.

### Task 2: Region writer, property rules, recolor engine

**Files:** Modify `src/litematic/model.rs`; Create `src/recolor/mod.rs`; Test `tests/recolor.rs`.

**Interfaces — Consumes:** Task 1 `BlockTable`, `table_for`. **Produces:**
- `Litematic::set_region_blocks(&mut self, region: &str, palette: &[BlockState], block_states: Vec<i64>) -> Result<()>`: rewrites `BlockStatePalette` (a compound per entry: `Name`, plus `Properties` only when non-empty) and `BlockStates` as a `LongArray`; every other tag is untouched.
- `recolor::SchemeLine { source, target, fallback: Option<String> }`; `recolor::Scheme { key, name, builtin: bool, lines: Vec<SchemeLine> }`. Serde camelCase; ids stored without namespace.
- `recolor::map_state(src: &BlockState, target: &str, table: &BlockTable) -> BlockState`. Rules: copy a property the target has when the value is allowed; drop properties the target lacks; fill the rest from the target's defaults. The output name is `minecraft:<target>`.
- `recolor::LineOutcome { Replaced { target }, Fallback { target }, KeptMissing { target }, Protected, NotPresent }`
- `recolor::Warning { Changes { what: Trait, from: String, to: String }, NotChecked { block } }` and `recolor::Trait { Spawning, Transparency, Light, Slipperiness, BlastResistance }`, serialized camelCase; defined here, filled in by Task 4.
- `recolor::SourceChange { source, count: u64, outcome, warnings: Vec<Warning> }` (warnings are empty until Task 4)
- `recolor::RecolorPlan { table_version: String, table_note: Option<TableNote>, changes: Vec<SourceChange>, before: BTreeMap<String, u64>, after: BTreeMap<String, u64> }`, where `before`/`after` are `material_list` outputs.
- `recolor::plan(lit: &Litematic, scheme: &Scheme, protected: &[String]) -> Result<RecolorPlan>`
- `recolor::apply(lit: &Litematic, scheme: &Scheme, protected: &[String]) -> Result<(Litematic, RecolorPlan)>`. Per region: map entries, merge equal entries (first occurrence keeps its index order), remap indices, encode with `bits_for(new_len)`. A region with nothing mapped is not rewritten.

- [ ] Step 1: tests `map_state_copies_drops_and_defaults` (real 1.17 table entries: slab→slab keeps `type` and `waterlogged`; stairs keep all four properties; slab→full block drops everything; `glass_pane`→stained pane keeps its connections; a disallowed value falls back to the target default), `apply_replaces_only_sources` (full block arrays compared position by position), `merge_repacks_at_new_width`, `untouched_region_is_identical`, `unknown_and_modded_sources_untouched`, `missing_target_is_kept` (`KeptMissing`; never written), `fallback_used_when_target_missing`, `protected_source_untouched`, `noop_scheme_round_trips` (same block data and palette after write → read), `plan_counts_and_materials` (before/after lists change by exactly the swapped counts).
- [ ] Step 2–4: fail, implement, pass.
- [ ] Step 5: commit `feat: recolor engine with per-version property rules`.

### Task 3: Built-in schemes and the done line

**Files:** Create `src/recolor/builtin.rs`; Test `tests/recolor.rs` (extend).

**Interfaces — Produces:** `recolor::builtin_schemes() -> Vec<Scheme>` (16, in dye order); `recolor::builtin(key) -> Option<Scheme>`; `recolor::SOURCE_PALETTE: [&str; 6]`.

- [ ] Step 1: tests `sixteen_builtins_with_expected_lines` (Gray's six lines including fallbacks; Red has 5 lines and no fallbacks), `builtin_targets_exist` (every target in 26.3; every fallback and every non-slab/stairs target in 1.17), and the **done line**: `gray_on_test_farm_26_3` and `gray_on_test_farm_1_21`. The test farm is built in the test by taking a fixture's root, setting `MinecraftDataVersion`, and writing one region whose palette holds every state of the six source blocks: slabs top/bottom/double × waterlogged; stairs 4 facings × 2 halves × 5 shapes; walls with mixed `none`/`low`/`tall` and `up`; panes with mixed connections; plus a few functional blocks. Assertions:
  - 26.3: every slab becomes `gray_concrete_slab` with the same `type`/`waterlogged`, and every stairs state becomes `gray_concrete_stairs` with identical properties.
  - 1.21: the same with `deepslate_brick_slab`/`deepslate_brick_stairs`.
  - Both: walls become `deepslate_brick_wall` with identical properties, glass becomes `gray_stained_glass`, smooth stone becomes `gray_concrete`, and the functional blocks are unchanged. Also `red_on_1_21_keeps_slabs_stairs_walls`.
- [ ] Step 2–4: fail, implement, pass.
- [ ] Step 5: commit `feat: 16 built-in color schemes`.

### Task 4: Farm-relevant traits and warnings

**Files:** Create `src/recolor/traits.rs`; Modify `src/recolor/mod.rs` (fill `SourceChange.warnings`); Test `tests/recolor.rs` (extend).

**Interfaces — Produces:**
- `traits::Traits { spawnable: bool, transparent: bool, light: u8, slippery: bool, blast: f32 }`
- `traits::of(state: &BlockState) -> Option<Traits>`, from family rules on the id and state. Spawnable depends on slab `type` and stairs `half`.
- Fills Task 2's `Warning` values: computed per distinct source → target state pair and deduplicated per source.
- Values (vanilla): glass and stained glass 0.3, transparent, not spawnable; panes the same; concrete 1.8; concrete powder 0.5; wool 0.8; terracotta 4.2; glazed terracotta 1.4; stone, smooth stone, stone bricks, deepslate brick/tile/polished/cobbled, smooth quartz, smooth sandstone, blackstone family, (red) nether brick, purpur, prismarine family 6; quartz and sandstone 0.8; end stone bricks 9; obsidian and crying obsidian 1200. Slabs, stairs and walls use their material's value; 26.3 concrete slabs and stairs use 1.8. Slabs: spawnable unless `type=bottom`, transparent unless `double`. Stairs: spawnable only with `half=top`, transparent. Walls: not spawnable, transparent. Light: sea lantern, glowstone, shroomlight, froglights, jack o'lantern 15; crying obsidian 10; magma 3. Slippery: ice, packed ice, blue ice, frosted ice, slime.

- [ ] Step 1: tests `smooth_stone_to_concrete_warns_blast`, `glass_to_stained_glass_no_warning`, `bottom_slab_to_top_slab_spawning` (state-level), `unknown_target_not_checked`, `gray_plan_warnings` (only blast resistance, for smooth stone and its slab).
- [ ] Step 2–4: fail, implement, pass.
- [ ] Step 5: commit `feat: warnings for farm-relevant block changes`.

### Task 5: Storage, commands and save

**Files:** Create `migrations/0004_color_schemes.sql`, `src/db/schemes.rs`, `src/db/protected.rs`; Modify `src/db/mod.rs`, `src/db/schematics.rs` (`stored_path`), `src/commands.rs`, `src/lib.rs`, `capabilities/default.json` (`dialog:allow-save`), `app/src/api/vault.ts`; Test `tests/schemes.rs`, `tests/recolor_commands.rs` (repository-level tests of the save helper).

**Interfaces — Produces:**
- Tables:
  - `color_schemes(id, name, sort_order, …sync)`
  - `color_scheme_lines(id, scheme_id, source, target, fallback, sort_order, …sync)`
  - `protected_blocks(id, schematic_id, block_id, …sync)`
- `SchemeRepository`: `list() -> Vec<Scheme>` (user schemes, key = uuid string), `get(id)`, `create(name) -> Scheme`, `rename(id, name)`, `delete(id)`, `set_lines(id, &[SchemeLine])`. Lines are replaced: old lines are soft-deleted. Block ids are normalized (namespace stripped, lowercased) and must match `[a-z0-9_]+`, else `Invalid`.
- `ProtectedBlockRepository`: `list(schematic_id) -> Vec<String>` and `set(schematic_id, &[String])`, which diffs with soft deletes.
- `SchematicRepository::stored_path(id) -> Result<Option<String>>`
- `recolor::save_to(bytes_of_original: &[u8], scheme, protected, dest: &Path, library_root: &Path) -> Result<RecolorPlan>`. It refuses when `dest` is inside `library_root` (checked after canonicalizing the parent folder) and writes through a temp file and rename.
- Commands:
  - `list_color_schemes()` (built-ins first)
  - `create_color_scheme(name)`, `rename_color_scheme(key, name)`, `duplicate_color_scheme(key)` (name "<Name> copy"; copies lines), `delete_color_scheme(key)`, `set_scheme_lines(key, lines)`. Built-in keys are rejected for rename, delete and set lines.
  - `get_protected_blocks(schematicId)`, `set_protected_blocks(schematicId, blocks)`
  - `plan_recolor(schematicId, schemeKey) -> RecolorPlan`, `save_recolor(schematicId, schemeKey, path) -> RecolorPlan`
  - `search_blocks(query, limit) -> Vec<BlockChoice { id, name }>`: ids from `blocks::newest()`, ranked like item search; names from the item catalog when an item shares the id, else derived from the id.
- TS: matching types and wrappers in `vault.ts`.

- [ ] Step 1: tests `scheme_crud_and_lines`, `lines_replace_soft_deletes_old`, `invalid_block_id_rejected`, `protected_set_diffs`, `deleted_schematic_keeps_nothing_visible`, `save_writes_recolored_file` (read back: gray blocks present, original file unchanged), `save_refuses_library_paths`, `search_blocks_ranks_exact_first`.
- [ ] Step 2–4: fail, implement, pass; `cargo build` clean; `npx tsc --noEmit` clean.
- [ ] Step 5: commit `feat: store schemes and protected blocks, recolor commands`.

### Task 6: Recolor dialog

**Files:** Create `app/src/components/RecolorDialog.tsx` (+ test); Modify `DetailPanel.tsx` (+ test), `format.ts` (+ test), `viewPrefs.ts` (+ test), `App.css`.

**Interfaces — Produces:**
- `defaultRecolorName(schematicName, schemeName) -> string`: replaces `<>:"/\|?*` and control characters with `_` and trims trailing dots and spaces.
- `viewPrefs.loadRecolorDir()` and `saveRecolorDir(dir)`, guarded like the other preferences.
- `<RecolorDialog schematicId schematicName onClose />`, a `<dialog>`:
  - A scheme picker: 16 color swatch buttons (`aria-pressed`, labelled by color name), then user schemes.
  - Per source present in the farm: its count, an outcome line ("→ Gray concrete slab", "Kept: needs 26.3", "Fallback: deepslate brick slab") and a "Keep for this farm" checkbox that calls `setProtectedBlocks` and re-plans.
  - Warnings, in plain words ("Blast resistance drops from 6 to 1.8, which matters for TNT farms").
  - The table note, if any, and a line saying the saved file keeps the old preview picture until Litematica saves it again.
  - Before/after materials side by side, with changed rows marked.
  - **Save…**, which opens `save({ defaultPath: <last dir>/<default name>, filters: [litematic] })`, then calls `saveRecolor` and shows "Saved to …".
- DetailPanel: a **Recolor…** button next to Edit.

- [ ] Step 1: tests `defaultRecolorName sanitizes`, `loadRecolorDir survives a throwing localStorage`, RecolorDialog `picks a color and shows the plan`, `keep for this farm protects and re-plans`, `shows warnings and table note`, `save uses the default name and reports the path`, `cancelled save does nothing`; DetailPanel `Recolor opens the dialog`.
- [ ] Step 2–4: fail, implement, pass; tsc clean.
- [ ] Step 5: commit `feat(ui): recolor dialog`.

### Task 7: Scheme editor

**Files:** Create `app/src/components/SchemesEditor.tsx` (+ test), `app/src/components/inputs/BlockSearch.tsx`; Modify `ManageScreen.tsx` (+ test), `App.css`.

**Interfaces — Produces:**
- `<BlockSearch label onPick />`: like `ItemSearch`, but over `searchBlocks`, with icons.
- `<SchemesEditor />`, shown when "Color schemes" is chosen in the manage screen's left list:
  - Built-ins are listed read-only with **Duplicate**.
  - User schemes have an inline rename, **Duplicate** and **Delete** (with a confirm).
  - Lines are shown as rows of source → target with an optional fallback, each set with `BlockSearch`, plus remove and add-line; every change calls `setSchemeLines`.
  - A line whose block isn't in the newest table is marked "Not in 26.3".

- [ ] Step 1: tests `lists builtins read-only with duplicate`, `creates and renames a scheme`, `adds a line with block search`, `sets and clears a fallback`, `deletes after confirm`; ManageScreen `color schemes entry opens the editor`.
- [ ] Step 2–4: fail, implement, pass; tsc clean.
- [ ] Step 5: commit `feat(ui): color scheme editor`.

### Task 8: Wrap-up

- [ ] `cargo test`, `npm test`, `cargo clippy --all-targets` (no new warnings), `npx tsc --noEmit`.
- [ ] By eye, on a throwaway library (`SCHEMATIC_VAULT_DATA_DIR`): recolor the test farm Gray and Red, check the dialog, save, re-import the saved file and check its materials. Screenshots.
- [ ] `docs/manual-tests/recolor-in-litematica.md`: steps to load a recolored file in Litematica on 1.21.x and on 26.3 and check slabs and stairs.
- [ ] `CHANGELOG.md` `0.3.0 — Phase 3: Color schemes`; bump to 0.3.0 in `tauri.conf.json`, `Cargo.toml`, `package.json` (+ locks).
- [ ] Commit `docs: changelog and version for Phase 3`; final self-review; ledger.
