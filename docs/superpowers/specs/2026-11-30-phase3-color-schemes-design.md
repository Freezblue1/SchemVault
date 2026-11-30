# Phase 3 — Color schemes: design

Status: draft for approval, 2026-11-30. Brief: `docs/project-spec.md` ("Color schemes (farms)", Phase 3).

## Intent

Recolor a farm's building blocks to one of 16 colors without touching anything that makes the farm work. The user's own farms are all built from one fixed set of building blocks; every other block in a farm is functional and must never change. Recoloring makes a new file. The original is never modified.

**Done when** recoloring a farm with Gray gives the expected blocks, with every slab type and stair shape preserved, proven by tests.

## Goals

- A recolor engine that edits only the litematic's block palettes, merges entries that become identical, and rewrites the packed block data to match.
- Block property rules backed by real per-version block tables, so properties carry over correctly offline.
- 16 built-in color schemes, plus the user's own schemes in an editor.
- Per-schematic protected blocks, warnings, and before/after material lists.

## Non-goals

- **No material themes** (deepslate, quartz…). The user ruled these out.
- No recoloring outside the scheme's listed source blocks, ever.
- No stored recolored files: recolors are made on demand and saved where the user picks. Later, the mod will fetch them through the API the same way.
- No `.schem`/`.nbt` support, no previews rendered from blocks (both still deferred).
- No special handling for block entities (chest contents, signs). Schemes are for building blocks; a user scheme that targets a container gets a plain block with no extra data.

## The source palette (decided)

Farms are built with exactly these six blocks. Built-in schemes replace only these.

| Shape | Source block |
|---|---|
| Glass | `glass` |
| Glass pane | `glass_pane` |
| Full block | `smooth_stone` |
| Slab | `smooth_stone_slab` |
| Stairs | `stone_brick_stairs` |
| Wall | `stone_brick_wall` |

## Built-in schemes (decided)

One per dye color: white, orange, magenta, light blue, yellow, lime, pink, gray, light gray, cyan, purple, blue, brown, green, red, black. For color `C`:

| Source | Target | In versions before 26.3 |
|---|---|---|
| `glass` | `C_stained_glass` | same |
| `glass_pane` | `C_stained_glass_pane` | same |
| `smooth_stone` | `C_concrete` | same |
| `smooth_stone_slab` | `C_concrete_slab` | Gray: `deepslate_brick_slab`. Others: unchanged |
| `stone_brick_stairs` | `C_concrete_stairs` | Gray: `deepslate_brick_stairs`. Others: unchanged |
| `stone_brick_wall` | Gray: `deepslate_brick_wall`. Others: unchanged | same |

Concrete slabs and stairs were added in 26.3 (data version 5023). No version has concrete walls. All other targets exist back to 1.17 (checked against the generated tables).

Built-in schemes live in code, so they can't be edited or deleted and update with the app. "Duplicate" turns one into an editable scheme of the user's own.

## Scheme model

A scheme is a name plus mapping lines. Each line is:

- **source** block id,
- **target** block id,
- optional **fallback** block id, used when the target doesn't exist in the schematic's version.

When the target doesn't exist in the schematic's version: use the fallback if it exists there; otherwise leave the block unchanged and say so in the recolor dialog ("Kept 34 smooth stone slabs: red concrete slab needs 26.3"). Built-in Gray uses the fallback for its slab and stairs; the other colors have none. Only id-to-id lines exist; there's no wildcard or family matching.

User schemes are stored in the database (`color_schemes`, `color_scheme_lines`), with UUIDs, timestamps and soft delete like everything else. Built-in schemes have stable string keys (`builtin:gray`).

## Block property rules (from the brief)

For each palette entry `{Name, Properties}` whose name is a mapped source (and not protected):

1. The new name is the line's target (or its fallback).
2. Every source property that the target block also has is copied, if the target allows that value.
3. Source properties the target lacks are dropped.
4. Target properties not covered by step 2 get the target block's default value.

Example: `smooth_stone_slab[type=top,waterlogged=true]` → `gray_concrete_slab[type=top,waterlogged=true]`. `stone_brick_stairs[facing=east,half=top,shape=inner_left,waterlogged=false]` keeps all four properties on any stairs target.

## Version tables

- A dev-time script, `app/src-tauri/tools/block_tables.py`, takes a folder of Mojang server jars, runs each one's data generator (`--reports`), and writes one compact table per version: block id → property names with allowed values, and the default state. Each table also records the version's name and data version. The jars are never committed.
- Tables cover 1.17, 1.18, 1.19, 1.19.3, 1.19.4, 1.20, 1.20.3, 1.20.5, 1.21, 1.21.2, 1.21.4, 1.21.5, 1.21.6, 1.21.9, 1.21.11, 26.1, 26.2 and 26.3. These are the releases that changed blocks; patch releases in between reuse the table before them. All of them together are about 140 KB gzipped, committed under `app/src-tauri/data/blocks/` and embedded in the app binary.
- For a schematic, the app uses the table with the highest data version ≤ the file's data version. A file with no data version (0) or older than 1.17 uses the 1.17 table, with a note in the dialog. A file newer than the newest table uses the newest one.
- `mcversion` gains 26.3 (data version 5023) so files saved in it are labelled correctly.

## Warnings

Shown in the recolor dialog before saving; they never block saving.

1. **Missing in this version.** A target (and its fallback, if any) doesn't exist in the schematic's version, so those blocks are kept.
2. **Farm-relevant change.** A swap changes one of: mob spawning on it, transparency (light and redstone pass-through), light level, slipperiness, or blast resistance. These come from a small hand-kept table of block traits, written as family rules: concrete, stained glass, panes, wool, terracotta, stone and deepslate families, slabs by type, stairs, walls, ice, light sources, and blast-proof blocks. A block the table doesn't know is listed as "not checked" rather than silently passing.
   - With built-in schemes this will flag **blast resistance**: smooth stone is 6, concrete is 1.8. That matters for TNT-powered farms, and protecting smooth stone for that farm is the answer.
3. **Unknown version.** The file has no data version, so the 1.17 table is used.

## Protected blocks

Per schematic, a set of block ids that are never recolored. In the recolor dialog, each source block present in the schematic has a "Keep for this farm" checkbox; ticking it saves it (`protected_blocks`: schematic id, block id, sync fields). Protected blocks apply to every scheme, built-in or the user's own.

## Recolor flow (UI)

- The detail panel gets a **Recolor…** action that opens a dialog:
  - Scheme picker: 16 color swatches, then the user's schemes.
  - The list of source blocks found in this farm, each with its count and the "Keep for this farm" box.
  - Warnings.
  - Before/after material lists side by side, with changed rows highlighted. This is the brief's "material list after recoloring" toggle.
  - **Save…**, which opens a save dialog with the name `<Schematic name> (<Scheme name>).litematic`, in the folder used last time.
- The manage screen gets a **Color schemes** section: built-ins listed read-only with Duplicate; user schemes can be created, renamed, duplicated and deleted. A scheme's lines are edited with block search: icons, plus names from the newest table. Each line has source, target and an optional fallback. Lines whose blocks don't exist in the newest table are marked.

## Engine (backend)

- `recolor::plan(litematic, scheme, protected, table)` returns what would change: per source block, its count, the target used, kept or missing, and warnings, plus before/after material lists. It doesn't write anything; the dialog uses it for its preview.
- `recolor::apply(...)` rewrites each region's `BlockStatePalette`. Entries that become identical are merged; block indices are remapped and repacked with `bits_for(new palette length)`. Everything else in the NBT tree (metadata, entities, tile entities, preview) is left as it was. The preview image still shows the old colors; noted in the dialog.
- Commands: `list_color_schemes`, `create/rename/duplicate/delete_color_scheme`, `set_scheme_lines`, `get_protected_blocks`/`set_protected_blocks`, `plan_recolor(schematicId, schemeKey)`, `save_recolor(schematicId, schemeKey, path)`, `search_blocks(query)`.

## Testing

- **Done line:** a test farm built from the six palette blocks in every state (slab top/bottom/double, waterlogged; stairs in all 4 facings × 2 halves × 5 shapes; walls with mixed connections; panes with connections), saved once as 26.3 and once as 1.21. Gray on it gives:
  - 26.3: concrete slabs and stairs with every state preserved.
  - 1.21: deepslate brick slabs and stairs.
  - Walls become deepslate brick in both.
  
  The test farm is built in the test from an existing fixture's structure, so no new binary fixture is needed. When the user provides one of their real farms, it becomes a fixture too.
- Palette merging: a schematic that already contains gray concrete and smooth stone ends up with one gray concrete entry, and every block position is right after write → read.
- Property rules: copy, drop and default cases, using real table entries.
- Version choice: data version below, at, between and above the tables.
- Unchanged blocks: every non-source block keeps its exact state and position (compare full block arrays).
- Round trip: recolor with a scheme that matches nothing gives a file with the same block data as the original.
- UI tests for the recolor dialog (scheme pick, protect, warnings shown, save called with the default name) and the scheme editor.
- **Manual:** load a recolored file in Litematica, once in 1.21.x and once in 26.3 (steps in the plan).

## Left to the builder

The trait table's exact values, the dialog layout, and how the block search ranks results.
