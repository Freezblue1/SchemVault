-- Multi-part farms: a schematic holds one or more parts, each with its own file.
-- Every existing schematic becomes one part whose id is the schematic's id.
-- The file columns on `schematics` stay as a cached summary of its parts.

CREATE TABLE schematic_parts (
    id                 TEXT PRIMARY KEY,
    schematic_id       TEXT NOT NULL REFERENCES schematics(id),
    name               TEXT NOT NULL,
    sort_order         INTEGER NOT NULL,
    mc_data_version    INTEGER NOT NULL,
    mc_version         TEXT NOT NULL,
    litematic_version  INTEGER NOT NULL,
    size_x             INTEGER NOT NULL,
    size_y             INTEGER NOT NULL,
    size_z             INTEGER NOT NULL,
    region_count       INTEGER NOT NULL,
    block_count        INTEGER NOT NULL,
    original_filename  TEXT NOT NULL,
    file_created_at    TEXT,
    file_modified_at   TEXT,
    created_at         TEXT NOT NULL,
    updated_at         TEXT NOT NULL,
    deleted_at         TEXT
);
CREATE INDEX schematic_parts_schematic ON schematic_parts (schematic_id, sort_order);

INSERT INTO schematic_parts (id, schematic_id, name, sort_order, mc_data_version, mc_version, litematic_version,
    size_x, size_y, size_z, region_count, block_count, original_filename, file_created_at, file_modified_at,
    created_at, updated_at, deleted_at)
SELECT id, id, name, 0, mc_data_version, mc_version, litematic_version,
    size_x, size_y, size_z, region_count, block_count, original_filename, file_created_at, file_modified_at,
    created_at, updated_at, deleted_at
FROM schematics;

ALTER TABLE schematic_files ADD COLUMN part_id TEXT REFERENCES schematic_parts(id);
UPDATE schematic_files SET part_id = schematic_id;
CREATE INDEX schematic_files_part ON schematic_files (part_id);

ALTER TABLE materials ADD COLUMN part_id TEXT REFERENCES schematic_parts(id);
UPDATE materials SET part_id = schematic_id;
CREATE INDEX materials_part ON materials (part_id);

ALTER TABLE previews ADD COLUMN part_id TEXT REFERENCES schematic_parts(id);
UPDATE previews SET part_id = schematic_id;
CREATE INDEX previews_part ON previews (part_id);
