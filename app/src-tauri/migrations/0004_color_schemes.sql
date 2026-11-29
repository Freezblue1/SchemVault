-- The user's own color schemes. Built-in schemes live in code (keys like 'builtin:gray').
CREATE TABLE color_schemes (
    id          TEXT PRIMARY KEY,
    name        TEXT NOT NULL,
    sort_order  INTEGER NOT NULL,
    created_at  TEXT NOT NULL,
    updated_at  TEXT NOT NULL,
    deleted_at  TEXT
);

-- One "source → target" rule. Block ids have no namespace; fallback is used when the target
-- doesn't exist in a schematic's Minecraft version.
CREATE TABLE color_scheme_lines (
    id          TEXT PRIMARY KEY,
    scheme_id   TEXT NOT NULL REFERENCES color_schemes(id),
    source      TEXT NOT NULL,
    target      TEXT NOT NULL,
    fallback    TEXT,
    sort_order  INTEGER NOT NULL,
    created_at  TEXT NOT NULL,
    updated_at  TEXT NOT NULL,
    deleted_at  TEXT
);
CREATE INDEX color_scheme_lines_scheme ON color_scheme_lines (scheme_id);

-- Blocks never recolored in one schematic ("Keep for this farm").
CREATE TABLE protected_blocks (
    id            TEXT PRIMARY KEY,
    schematic_id  TEXT NOT NULL REFERENCES schematics(id),
    block_id      TEXT NOT NULL,
    created_at    TEXT NOT NULL,
    updated_at    TEXT NOT NULL,
    deleted_at    TEXT
);
CREATE INDEX protected_blocks_schematic ON protected_blocks (schematic_id);
