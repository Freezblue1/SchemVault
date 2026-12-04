# Multi-part farms Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Let one library entry hold several named schematic files (parts), for example one per dimension, across the library, recolor, the local API and the companion mod.

**Architecture:** A new `schematic_parts` table owns the per-file metadata; `schematic_files`, `materials` and `previews` point at a part. The `schematics` row keeps its file columns as a cached summary (first part's size, version and preview; totals for blocks and regions), recomputed whenever parts change. Commands, the API and the mod gain part operations and part-aware downloads; one-part farms behave exactly as before.

**Tech Stack:** As before (Tauri 2, Rust + rusqlite, React + TS, Fabric mod with Stonecutter). No new dependencies.

**Spec:** `docs/superpowers/specs/2026-12-04-multi-part-farms-design.md`

## Global Constraints

- Migration 0005: one part per existing schematic, part id = schematic id; `schematic_files`, `materials`, `previews` get `part_id` set to it.
- A file (SHA-256) is in the library at most once (the existing unique index stays).
- Summary: size, mc_version, mc_data_version, litematic_version, original_filename, has_preview from the first live part (lowest sort_order); block_count and region_count are sums.
- Part name default: the file's metadata name, or the file stem when empty or "Unnamed" (the import's `display_name`).
- Duplicate messages: "That file is already a part of this farm" / "That file is already in your library as <name>. Use Join instead."
- Removing the only part is refused: "A farm needs at least one part. Delete the schematic instead."
- Multi-part recolor file name: `<Farm> - <Part> (<Scheme>).litematic`; API part download name: `<Farm> - <Part>.litematic` (plus ` (<Scheme>)` when recolored). One-part farms keep today's names.
- Mod multi-part Load folder: `schematics/Vault/<Farm>/` (file-safe name).
- API stays `/api/v1`; only additions. Without `part=`, downloads give the first part.
- Version 1.1.0 for the app and the mod.

## Review Focus

1. **Joining a farm into itself, or joining a deleted one:** refused with a message, nothing changes. (Task 1 test `join_refuses_self_and_deleted`.)
2. **Adding a part whose file was in a deleted schematic:** allowed (the file is free again), and stored once. (Task 2 test `add_part_reuses_file_of_deleted_schematic`.)
3. **Parts on different Minecraft versions:** the recolor uses each part's own block table, and the combined plan still lists every source once. (Task 3 test `merge_plans_sums_and_keeps_first_outcome`, with parts on 1.21 and 26.3.)
4. **A part name with characters Windows forbids in file names** (`Nether: top/bottom`): recolor files, API download names and the mod's folder are file-safe. (Tasks 3, 4, 6 tests.)
5. **An old backup restored after this update:** migrates to one part per schematic, every part downloadable. (Task 1 test `migration_makes_one_part_each`, run on a database built at schema version 4.)

---

### Task 1: Parts in the database

**Files:** Create `app/src-tauri/migrations/0005_parts.sql`, `app/src-tauri/src/db/parts.rs`; Modify `src/db/mod.rs` (migration, module, re-exports), `src/db/schematics.rs` (insert creates a part, detail reads parts, `stored_path` per part, materials summed, `partCount` in summaries), `src/db/filter.rs` (summary select gains part count); Test `tests/parts.rs`.

**Interfaces — Produces:**
- `Part { id: Uuid, name: String, sort_order: i64, mc_version: String, mc_data_version: i32, size: [i32;3], block_count: u64, region_count: u32, original_filename: String }` (Serialize camelCase).
- `SchematicSummary.part_count: u32`; `SchematicDetail.parts: Vec<Part>`; detail materials are summed per item over live parts.
- On `SchematicRepository`: `parts(id) -> Result<Vec<Part>>`; `add_part(id, &NewSchematic) -> Result<Uuid>` (part name = `s.name`; appended); `rename_part(part, &str)`; `remove_part(part)` (refuses last part with `DbError::Invalid` and the constraint's message); `split_part(part) -> Result<Uuid>` (new schematic named after the part, no category or values; refuses the only part); `join(target, other) -> Result<()>` (moves other's live parts after target's, soft-deletes other with its values, kept blocks and search text; refuses self and missing/deleted with `DbError::Invalid`); `part_stored_path(id, part: Option<Uuid>) -> Result<Option<(Part, String)>>` (None part = first).
- `HashMatch` gains `part_id: Uuid`.
- Every part change runs `refresh_summary(tx, schematic_id)` and `search::rebuild`.

- [ ] Step 1: tests in `tests/parts.rs`:
  - `insert_creates_one_part` (part id ≠ nil, name = schematic name, detail.parts.len()==1, part_count 1)
  - `migration_makes_one_part_each` (build a db by running 0001–0004 by hand with user_version 4 and two schematics with files/materials/previews; open with `Db::open`; each has one part with id = schematic id; `part_stored_path(id, None)` gives the file)
  - `add_part_appends_and_updates_summary` (blocks summed, size/version from first, part_count 2, materials summed per item)
  - `rename_and_remove_part` (rename shows; remove second → back to one part and summary of the first; removing the last → Err with the exact message)
  - `split_part_makes_its_own_entry` (new schematic named after the part with its file, size and materials; original keeps the rest)
  - `join_moves_parts_and_drops_the_other` (target parts then other's in order; other not in query results; other's field values and kept blocks gone; target's kept)
  - `join_refuses_self_and_deleted`
  - `part_stored_path_picks_part_or_first`
- [ ] Step 2–4: fail, implement, pass; existing repository/filter/api tests still pass.
- [ ] Step 5: commit `feat: schematics can have several parts`.

### Task 2: Part commands (add, join, rename, remove, split)

**Files:** Modify `src/import/mod.rs` (split `import_file` so the read-check-store-parse half is reusable), `src/commands.rs`, `src/lib.rs`, `app/src/api/vault.ts`; Test `tests/import.rs` (extend).

**Interfaces — Produces:**
- `import::add_part_from_file(path: &Path, schematic: Uuid, repo, store) -> Result<Uuid, String>` with the two duplicate messages from Global Constraints (a match in a deleted schematic is not a duplicate).
- Commands: `add_part(schematicId, path) -> SchematicDetail`, `join_schematics(targetId, otherId) -> SchematicDetail`, `rename_part(partId, name)`, `remove_part(partId)`, `split_part(partId) -> String` (new id).
- TS: `Part` type, `parts` on `SchematicDetail`, `partCount` on `SchematicSummary`, and the five wrappers.

- [ ] Step 1: tests `add_part_from_file_adds_a_part`, `add_part_refuses_a_file_in_this_farm`, `add_part_refuses_a_file_in_another_farm` (message names it), `add_part_reuses_file_of_deleted_schematic`.
- [ ] Step 2–4: fail, implement, pass; tsc clean.
- [ ] Step 5: commit `feat: commands to add, join, rename, remove and split parts`.

### Task 3: Recolor across parts

**Files:** Modify `src/recolor/mod.rs`, `src/commands.rs`, `src/library/mod.rs` (`read_part`), `app/src/api/vault.ts`; Test `tests/recolor.rs`, `tests/recolor_save.rs`.

**Interfaces — Produces:**
- `recolor::merge_plans(plans: Vec<RecolorPlan>) -> RecolorPlan`: table version and note from the first; one change per source in the first plan's order (sources only in later plans appended); counts summed; outcome from the first plan where that source's count > 0 (else the first plan's); warnings de-duplicated in order; before/after summed.
- `recolor::part_file_name(farm: &str, part: &str, scheme: &str) -> String` (`<Farm> - <Part> (<Scheme>).litematic`, file-safe).
- `recolor::save_parts_to(parts: &[(String, Vec<u8>)], farm: &str, scheme: &Scheme, protected: &[String], folder: &Path, library_dir: &Path) -> Result<(RecolorPlan, Vec<PathBuf>), SaveError>`; an error after some files names the part: `SaveError::Part { part, source }`.
- `library::read_part(store, repo, id, part: Option<Uuid>) -> Result<(Part, Vec<u8>), ReadOriginalError>`.
- `plan_recolor` merges the parts' plans; new command `save_recolor_parts(schematicId, schemeKey, folder) -> { plan, files }`. `save_recolor` stays for one-part farms.

- [ ] Step 1: tests `merge_plans_sums_and_keeps_first_outcome` (a 1.21 part where slabs are KeptMissing with Red and a 26.3 part where they're Replaced: the merged outcome is the first part's that contains slabs; counts summed), `part_file_names_are_file_safe` (`part_file_name("Gold Farm", "Nether: top/bottom", "Gray")` == `"Gold Farm - Nether_ top_bottom (Gray).litematic"`, using the existing `file_safe`), `save_parts_writes_one_file_per_part`, `save_parts_refuses_the_library`.
- [ ] Step 2–4: fail, implement, pass.
- [ ] Step 5: commit `feat: recolor every part of a farm`.

### Task 4: Local API parts

**Files:** Modify `src/api/schematics.rs`, `src/api/recolor.rs`, `docs/api.md`; Test `tests/api.rs`.

**Interfaces — Produces:** details include `parts`, list items `partCount`; `GET /schematics/{id}/file?part=` (unknown part → 404 `not_found`); names per Global Constraints; recolor plan merged (Task 3).

- [ ] Step 1: tests `details_list_parts`, `file_downloads_a_part_and_defaults_to_first`, `part_download_names` (one-part farm unchanged; multi-part `Gold Farm - Nether.litematic` and recolored `Gold Farm - Nether (Gray).litematic`; forbidden characters made safe), `unknown_part_is_404`. Update the docs examples; `api_docs` still runs every example.
- [ ] Step 2–4: fail, implement, pass.
- [ ] Step 5: commit `feat(api): parts in details and part downloads`.

### Task 5: Library UI for parts

**Files:** Create `app/src/components/PartsSection.tsx` (+ test), `app/src/components/JoinPicker.tsx` (+ test); Modify `DetailPanel.tsx`, `LibraryGrid.tsx`, `LibraryTable.tsx`, `RecolorDialog.tsx` (+ tests), `App.css`.

**Interfaces — Produces:**
- `<PartsSection detail onChanged />`: rows (name via `InlineName`, size, version when different from the first part, blocks, Remove with `Confirm`, Split), "Add part from file…" (open dialog, `.litematic`), "Join with another schematic…" (shows `JoinPicker`). Hidden controls: Remove and Split when there's one part.
- `<JoinPicker excludeId onPick onCancel />`: search box (`querySchematics` with `search`), up to 10 results, then a `Confirm`: "<Other> becomes a part of <Farm>. Its own name, category, tags, fields, notes and kept blocks are removed." action "Join".
- "N parts" badge on grid cards and in the table name cell when `partCount > 1`.
- RecolorDialog: when `detail.parts.length > 1`, Save opens a folder dialog and calls `saveRecolorParts`; the result line lists the files.

- [ ] Step 1: tests `shows one row per part`, `rename calls renamePart`, `remove asks first and is hidden for one part`, `split calls splitPart`, `add part opens the file dialog and calls addPart`, `join searches, confirms and calls joinSchematics`, `badge shows for multi-part`, `recolor saves parts into a folder`.
- [ ] Step 2–4: fail, implement, pass.
- [ ] Step 5: commit `feat(ui): parts in the detail panel, join and multi-part recolor`.

### Task 6: Companion mod

**Files:** Modify `mod/src/main/java/com/schematicvault/mod/api/{Models,VaultApi}.java`, `gui/{VaultScreen,Texts}.java`; Test `VaultApiTest`, `TextsTest`.

**Interfaces — Produces:** `Models.Part { id, name, mcVersion, size, blockCount }`, `SchematicDetail.parts`; `VaultApi.download(id, scheme, part, dir)` (part may be null); `Texts.partsLine(detail)` ("2 parts: Overworld, Nether", empty for one part); `Texts.farmFolder(name)` (file-safe via `FileNames.safe`, "Schematic" when empty). Load: one part → as today; several → download each into `vaultDirectory()/<farmFolder>` then open the load screen there.

- [ ] Step 1: tests `parts_are_parsed`, `download_passes_the_part`, `parts_line`, `farm_folder_is_file_safe`.
- [ ] Step 2–4: fail, implement, pass (`:26.2:test`), then `buildAll`, `check_jars.py`, `check_deps.py`.
- [ ] Step 5: commit `feat(mod): load every part of a multi-part farm`.

### Task 7: 1.1.0 and wrap-up

- [ ] Version 1.1.0 (app `package.json`/lock, `tauri.conf.json`, `Cargo.toml`, mod `stonecutter.properties.toml`); rebuild jars and the installer.
- [ ] By eye on a throwaway library through the debugging port: add a part, join two entries, recolor-save a two-part farm into a folder, API part download.
- [ ] `CHANGELOG.md` 1.1.0, a Decisions line in `docs/project-spec.md`; full tests, clippy, tsc; self-review; commit `docs: changelog and version for 1.1.0`.
