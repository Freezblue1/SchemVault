# Phase 6 — CurseForge integration and polish: design

Status: approved by the user, 2026-12-01. Brief: `docs/project-spec.md` ("Install into CurseForge instances", "Export/backup", Phase 6).

## Intent

Finish the brief: install the companion mod into CurseForge instances from the app, back up and restore the whole library, a settings screen, and a Windows installer. This release is **1.0.0**.

## Decisions (made with the user)

- **Restoring a backup replaces the library.** The current library is saved as an automatic backup first. No merging.
- Everything else as proposed and approved: bundled mod jars, Litematica detected from the jars in `mods`, a settings file per computer, a single-copy guard, and an unsigned per-user installer.

## CurseForge instances

- A new **Instances** view (top bar), next to the library and Manage.
- **Instances folder:** default `%USERPROFILE%\curseforge\minecraft\Instances`, changeable in Settings.
- **Scan:** each subfolder with a `minecraftinstance.json`. From it: `name`, `gameVersion`, and the loader from `baseModLoader.name` (`fabric-…`, `forge-…`, `neoforge-…`, `quilt-…`, none = vanilla).
- **Mods:** every `.jar` in `<instance>/mods` is opened and its `fabric.mod.json` (or `quilt.mod.json`) read for `id` and `version`. This finds Litematica (`litematica`), MaLiLib (`malilib`) and the companion mod (`schematicvault`) however they were installed. Unreadable jars are skipped.
- **Bundled jars:** the app ships the nine jars as resources (`resources/mods/`). Each jar's own `depends.minecraft` decides which instance versions it fits: exact (`1.21.11`), `~26.2` (any 26.2.x), or a space-separated range.
- **Status per instance** (first that applies):
  - "Not a Fabric instance" (Quilt counts as Fabric-compatible);
  - "No build for <version>";
  - "Up to date" (installed version equals the bundled one);
  - "Update available" (an older companion jar is installed);
  - "Not installed".

  Also shown: "Litematica isn't installed", when that's the case.
- **Install / Update:** copies the matching jar into `mods` (temp file, then rename), then removes every other jar whose mod id is `schematicvault`. Nothing else in the folder is touched. Install works without Litematica, with a warning. Unavailable when there's no matching build or it isn't Fabric.
- **Open folder** for each instance; **Refresh** for the list.

## Backup and restore

- **Format:** a `.zip` holding
  - `backup.json` (`{ "format": 1, "appVersion", "createdAt", "schematicCount", "fileCount" }`),
  - `vault.db`, a consistent snapshot made with SQLite `VACUUM INTO`,
  - `library/**`, every stored schematic file.
- **Export:** a save dialog with the default name `Schematic Vault backup <date>.zip`; written through a temp file.
- **Import:**
  1. **Check:** extract into a temp folder inside the data folder. Read `backup.json`: a `format` newer than this app's is refused; a missing manifest or a database that won't open is refused. Opening the database runs migrations, so older backups come up to date. Count the schematics.
  2. **Confirm** in the UI: "Replace your library (N schematics) with this backup (M schematics, from <date>)? Your current library is saved first."
  3. **Safety backup:** export the current library to `<data>/backups/before-restore-<timestamp>.zip`.
  4. **Swap:** move the current `vault.db` (+ `-wal`/`-shm`) and `library/` aside, move the extracted ones into place, then reopen the shared database handle in place, so the window and the local API see the restored library at once. On any failure the moved-aside files are put back and the handle is reopened on them.
  5. **Clean up** the moved-aside copies and the temp folder. The window reloads every list.
- `Open backups folder` in Settings.

## Settings

- Saved in `settings.json` in the app config folder, on this computer only:
  - `curseforgeInstancesDir` (null = default)
  - `apiEnabled` (default true)
- **Screen** (opened from the top bar):
  - the instances folder (Browse, Reset to default);
  - the local API switch, which starts or stops the server right away and removes `connection.json` when off;
  - Export backup, Import backup, Open backups folder;
  - the app version and the data folder (Open).

## Polish

- **Single copy:** `tauri-plugin-single-instance`. A second launch focuses the existing window and exits.
- **Icon:** a simple app icon (a vault-door shape in the app's teal on a dark square), generated into all sizes with `tauri icon`.
- **Installer:**
  - Tauri's NSIS bundle, per-user install (`installMode: currentUser`), no admin. Unsigned, so SmartScreen warns once.
  - `npm run tauri build` copies the jars from `mod/build/libs/all/` into `resources/mods/` first, and stops with a clear message if they haven't been built.
  - The installer is built but not run (installing changes the user's system; that's theirs to do).
- **Version:** 1.0.0 for the app and the mod.

## Testing

- **Instances:**
  - fake instance folders with fake jars (temp dirs): scan, loader parsing, mod detection, version matching per range kind, statuses;
  - install puts the jar in place and removes only older companion jars;
  - a missing instances folder gives an empty list with a message.
- **Backup:**
  - export then import round trip (schematic count, a file byte-identical, the safety backup exists);
  - an import with a newer `format` is refused;
  - a failure in the middle of the swap restores the old library;
  - the shared handle sees the restored data.
- **Settings:** defaults, round trip, and a damaged file reads as the defaults.
- **UI tests:** the Instances view (statuses, install calls), Settings (switch, folder, export and import), and the restore confirmation.
- **By eye:** on a throwaway library and a copy of an instance folder, never the real instance.

## Non-goals

- Merging backups; cloud sync; auto-updates; code signing; Modrinth or Prism launchers; installing Litematica itself.
