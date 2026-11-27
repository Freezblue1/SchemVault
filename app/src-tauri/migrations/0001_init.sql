-- Phase 1 schema. Every record: UUID id, created_at, updated_at (UTC ISO-8601), deleted_at (NULL = live).

CREATE TABLE categories (
    id          TEXT PRIMARY KEY,
    name        TEXT NOT NULL,
    sort_order  INTEGER NOT NULL,
    created_at  TEXT NOT NULL,
    updated_at  TEXT NOT NULL,
    deleted_at  TEXT
);

INSERT INTO categories (id, name, sort_order, created_at, updated_at) VALUES
    ('00000000-0000-4000-8000-000000000001', 'Farm',       1, '2026-11-27T00:00:00Z', '2026-11-27T00:00:00Z'),
    ('00000000-0000-4000-8000-000000000002', 'Building',   2, '2026-11-27T00:00:00Z', '2026-11-27T00:00:00Z'),
    ('00000000-0000-4000-8000-000000000003', 'Tree',       3, '2026-11-27T00:00:00Z', '2026-11-27T00:00:00Z'),
    ('00000000-0000-4000-8000-000000000004', 'Redstone',   4, '2026-11-27T00:00:00Z', '2026-11-27T00:00:00Z'),
    ('00000000-0000-4000-8000-000000000005', 'Decoration', 5, '2026-11-27T00:00:00Z', '2026-11-27T00:00:00Z'),
    ('00000000-0000-4000-8000-000000000006', 'Other',      6, '2026-11-27T00:00:00Z', '2026-11-27T00:00:00Z');

CREATE TABLE schematics (
    id                 TEXT PRIMARY KEY,
    name               TEXT NOT NULL,
    category_id        TEXT REFERENCES categories(id),
    description        TEXT NOT NULL DEFAULT '',
    author             TEXT NOT NULL DEFAULT '',
    source_url         TEXT NOT NULL DEFAULT '',
    notes              TEXT NOT NULL DEFAULT '',
    favorite           INTEGER NOT NULL DEFAULT 0,
    mc_data_version    INTEGER NOT NULL,
    mc_version         TEXT NOT NULL,
    litematic_version  INTEGER NOT NULL,
    size_x             INTEGER NOT NULL,
    size_y             INTEGER NOT NULL,
    size_z             INTEGER NOT NULL,
    region_count       INTEGER NOT NULL,
    block_count        INTEGER NOT NULL,
    has_preview        INTEGER NOT NULL DEFAULT 0,
    original_filename  TEXT NOT NULL,
    file_created_at    TEXT,
    file_modified_at   TEXT,
    created_at         TEXT NOT NULL,
    updated_at         TEXT NOT NULL,
    deleted_at         TEXT
);

CREATE TABLE schematic_files (
    id            TEXT PRIMARY KEY,
    schematic_id  TEXT NOT NULL REFERENCES schematics(id),
    kind          TEXT NOT NULL CHECK (kind IN ('original', 'recolored')),
    sha256        TEXT NOT NULL,
    size_bytes    INTEGER NOT NULL,
    stored_path   TEXT NOT NULL,
    created_at    TEXT NOT NULL,
    updated_at    TEXT NOT NULL,
    deleted_at    TEXT
);
CREATE UNIQUE INDEX schematic_files_live_original_sha256
    ON schematic_files (sha256) WHERE deleted_at IS NULL AND kind = 'original';
CREATE INDEX schematic_files_sha256 ON schematic_files (sha256);
CREATE INDEX schematic_files_schematic ON schematic_files (schematic_id);

CREATE TABLE materials (
    id            TEXT PRIMARY KEY,
    schematic_id  TEXT NOT NULL REFERENCES schematics(id),
    item_id       TEXT NOT NULL,
    count         INTEGER NOT NULL,
    created_at    TEXT NOT NULL,
    updated_at    TEXT NOT NULL,
    deleted_at    TEXT
);
CREATE INDEX materials_schematic ON materials (schematic_id);
CREATE INDEX materials_item ON materials (item_id);

CREATE TABLE previews (
    id            TEXT PRIMARY KEY,
    schematic_id  TEXT NOT NULL REFERENCES schematics(id),
    png           BLOB NOT NULL,
    created_at    TEXT NOT NULL,
    updated_at    TEXT NOT NULL,
    deleted_at    TEXT
);
CREATE INDEX previews_schematic ON previews (schematic_id);
