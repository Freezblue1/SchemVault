# Multi-part farms: design

Status: approved by the user, 2026-12-04 ("your pick" for the approach, then "Approve").

## Intent

Some farms need more than one schematic file, most often one per dimension (an Overworld part and a Nether part). Today each file is its own library entry, so the halves of one farm get separate tags and show up separately. A farm should be one entry that holds several named parts.

## Decisions (made with the user)

- **One entry with parts**, not two linked entries. The name, category, tags, fields, notes, favorite and kept blocks belong to the farm; each part has its own file, size, version, block count and materials.

Everything below was proposed by me and approved as a whole.

## Behavior

### Parts
- Every schematic has one or more parts, in order. Existing schematics become one-part farms; nothing visible changes for them.
- A part has a **name** (default: the name stored in the file, falling back to the file name; editable), its file, Minecraft version, size, region count, block count, materials and preview.
- **Add part from file…** (detail panel): picks a `.litematic`, reads it like an import, and adds it as the last part.
  - A file already in the library can't be added again: if it's a part of this farm, "That file is already a part of this farm"; if it's another farm, "That file is already in your library as <name>. Use Join instead."
- **Join with another schematic…** (detail panel): choose another library entry by searching its name; after confirming, its parts move into this farm (appended, in their order) and its entry is deleted. Its own name, category, tags, fields, notes and kept blocks are dropped; the confirmation says so.
- **Rename** a part inline. **Remove** a part (with confirmation; not possible for the only part — delete the schematic instead). **Split** a part out into its own entry, named after the part, with no category or tags.
- The farm's summary (what the list, grid, filters and sort use) comes from the parts: size, Minecraft version, data version and preview from the **first** part; block count and region count are totals. It's recomputed whenever parts change.

### Library
- A multi-part farm is one card or row, with a "2 parts" badge.
- The detail panel shows a **Parts** section, one row per part: name, size, version (only when it differs from the first part's), block count, and Rename / Remove / Split. Below it: Add part from file…, Join with another schematic….
- Materials in the detail panel are the totals over all parts.

### Recolor
- **Plan:** one combined plan. Counts per source block and the before/after material lists are summed over parts; warnings are merged; a block's outcome is taken from the first part that contains it.
- **Save:** a one-part farm keeps today's file save dialog. A multi-part farm asks for a **folder** and writes one file per part, `<Farm> - <Part> (<Scheme>).litematic`. The library folder is refused, as today. If any file can't be written, the ones already written stay and the error names the part.

### Local API (still `/api/v1`; additions only)
- `GET /schematics/{id}` gains `parts: [{ id, name, mcVersion, size, blockCount }]` and the list items gain `partCount`.
- `GET /schematics/{id}/file` gains `part={partId}`; without it, the first part (so older mods keep working). The download name for a part of a multi-part farm is `<Farm> - <Part>` (plus ` (<Scheme>)` when recolored).
- `GET /schematics/{id}/recolor` returns the combined plan.

### Companion mod
- The details show "2 parts: Overworld, Nether" for multi-part farms.
- **Load** on a multi-part farm downloads every part (recolored if a color is picked) into `schematics/Vault/<Farm>/` and opens Litematica's load screen in that folder. One-part farms work exactly as now.

### Backups
- Unchanged format: the database and the library files. Restoring an older backup migrates it (every schematic becomes one part).

## Data

- New table `schematic_parts` (id, schematic_id, name, sort_order, the per-file metadata now on `schematics`, timestamps, deleted_at).
- `schematic_files`, `materials` and `previews` gain `part_id`.
- Migration 0005: one part per existing schematic, **with the part id equal to the schematic id**, and every file, material and preview row pointed at it.
- The `schematics` columns that describe a file stay, as the cached summary described above.
- A file (by SHA-256) is still in the library at most once.

## Version

1.1.0 for the app and the mod.

## Testing

- **Repository:** migration of a one-part library; add part (and both duplicate cases); join (parts moved in order, other entry gone, its values dropped); remove (last part refused); split; rename; summary recomputed; materials summed; file lookup per part.
- **Recolor:** combined plan sums and merges; multi-part save writes one file per part with the right names, refuses the library folder.
- **API:** parts in details and `partCount` in lists; `part=` download (and the default); download names; docs examples still run.
- **UI:** Parts section (rename, remove, split, add, join with its confirmation); "2 parts" badge; Recolor save asks for a folder for multi-part farms.
- **Mod:** parsing `parts`; the folder name for a multi-part Load; the part file names.
- **By eye:** on a throwaway library: add a part, join two entries, recolor and save, and check the API's part download. In game: left to the user, as before.

## Non-goals

- Reordering parts (the first part stays first; split and re-add to change it).
- Per-part tags or notes.
- Placing parts automatically in game.
