# Changelog

All notable changes to this project are documented here. Format: [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).

## [Unreleased]

## [0.1.0] - 2026-11-27 — Phase 1: Foundations

### Added
- Monorepo layout: `app/` (Tauri 2 + React + TypeScript), `mod/` (placeholder), `docs/` (brief, Phase 1 design and plan).
- `.litematic` reader and writer that keep the whole NBT tree, so unknown tags survive a read → write round trip (tested on 8 real farms, format v5–v7, Minecraft 1.17–1.21.10).
- Block data decoding (Litematica's tightly packed bit arrays, negative region sizes, multiple regions), block count (matches Litematica's own total on every sample), material list with Litematica-style item rules, embedded preview → PNG.
- Minecraft version labels from data versions (1.12 → 1.21.11, 26.1.x, 26.2).
- SQLite database with UUIDs, `created_at` / `updated_at` and soft-delete on every record; migrations; default categories (Farm, Building, Tree, Redstone, Decoration, Other); repository layer.
- Content-addressed file store (`library/<aa>/<sha256>.litematic`); originals are stored byte-identical and never modified.
- Import of dropped files and folders (recursive): duplicate detection by hash (including files dropped twice at once and previously deleted ones), per-file error reporting, progress events.
- Library window: sortable table, detail panel with metadata and material list, isometric size box when a file has no preview, drag-and-drop anywhere, Import files / Import folder buttons, import report. Light and dark themes.
