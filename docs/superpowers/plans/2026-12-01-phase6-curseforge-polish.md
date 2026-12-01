# Phase 6 — CurseForge integration and polish Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Install the companion mod into CurseForge instances, back up and restore the library, add a settings screen, and package a 1.0.0 Windows installer.

**Architecture:** New backend modules `instances` (scan, match, install), `backup` (export, check, restore with in-place handle swap) and `settings` (JSON file), exposed as Tauri commands. `Db` gains `snapshot_to(path)` (`VACUUM INTO`) and `reopen(path)`, which swaps the connection inside the shared mutex so the window and the API both see a restored library. The local API gets a stop/start control. The UI adds an Instances view and a Settings view. Packaging copies the mod jars into Tauri resources and builds a per-user NSIS installer.

**Tech Stack:** As before, plus `tauri-plugin-single-instance = "2"` (2.5.5) and `zip` writing (already a dependency, with `deflate`).

**Spec:** `docs/superpowers/specs/2026-12-01-phase6-curseforge-polish-design.md`

## Global Constraints

- Never write into a real CurseForge instance during tests or checks; tests use temp folders.
- Install touches only `<instance>/mods/`: it adds the matching jar and removes jars whose `fabric.mod.json` id is `schematicvault`. Nothing else.
- Restore always writes the safety backup before changing anything, and restores the old files if any step fails.
- Backup `format` = 1; a newer format is refused.
- Settings live in `settings.json` in the app config folder (or `SCHEMATIC_VAULT_DATA_DIR` when set); a damaged file means the defaults.
- Version 1.0.0 for the app (`tauri.conf.json`, `Cargo.toml`, `package.json`) and the mod (`stonecutter.properties.toml`).

## Review Focus

1. **Restore fails halfway** (a locked file, a corrupt archive): the old library is back and working, and the safety backup exists. (Task 2 test `failed_swap_restores_old_library`.)
2. **A backup from a newer app, or a zip that isn't a backup:** refused before anything changes, with a clear message. (Task 2 tests `newer_format_refused`, `not_a_backup_refused`.)
3. **An instance whose `mods` folder holds odd files** (non-jars, broken jars, a folder named `x.jar`, an old companion jar under a different file name): the scan skips what it can't read, and install removes only real `schematicvault` jars. (Task 1 tests.)
4. **An instance on a version with no build** (e.g. 1.21.10, Forge): no install button, and a status saying why. (Task 1 and Task 4 tests.)
5. **Turning the API off and on again:** the server stops, `connection.json` disappears, and turning it on starts a new server with a new token. (Task 3 test `api_toggle_restarts_server`.)

---

### Task 1: Instance scanning, matching and install

**Files:** Create `app/src-tauri/src/instances.rs`; Modify `lib.rs` (module); Test `app/src-tauri/tests/instances.rs`.

**Interfaces — Produces:**
- `ModJar { path: PathBuf, id: String, version: String, minecraft: Option<String> }` and `read_mod_jar(path) -> Option<ModJar>` (`fabric.mod.json`, or `quilt.mod.json` → `quilt_loader.id`/`version`).
- `Loader { Fabric, Quilt, Forge, NeoForge, Vanilla }`, parsed from `baseModLoader.name`.
- `Instance { name, path, game_version, loader, litematica: Option<String>, malilib: Option<String>, companion: Option<String> }`.
- `scan(dir: &Path) -> io::Result<Vec<Instance>>`, sorted by name; a missing dir → `Ok(empty)`.
- `version_matches(range: &str, game: &str) -> bool`: `*`, exact, `~X` (X or X.*), `>=`/`<=`/`>`/`<`, and space-separated AND.
- `bundled_jars(dir: &Path) -> Vec<ModJar>`; `matching_jar(jars, game_version) -> Option<&ModJar>`.
- `InstanceStatus { NotFabric, NoBuild, UpToDate, UpdateAvailable, NotInstalled }`, plus `status(instance, jars) -> (InstanceStatus, Option<ModJar>)`.
- `install(instance_path: &Path, jar: &ModJar) -> io::Result<PathBuf>`: copies (temp file, then rename) into `mods/`, then removes the other `schematicvault` jars.

- [ ] Step 1: tests with a helper that writes fake instance folders and fake jars:
  - `scan_reads_name_version_loader`
  - `scan_finds_mods_by_id_not_file_name`
  - `scan_skips_broken_and_odd_files`
  - `missing_instances_dir_is_empty`
  - `version_ranges`: `1.21.11` vs `1.21.10`; `~26.2` vs `26.2`, `26.2.1`, `26.20`; `>=1.20 <1.21`
  - `status_per_case` (Forge, no build, up to date, update, not installed)
  - `install_adds_jar_and_removes_old_companion_only`
  - `install_twice_is_idempotent`
- [ ] Step 2–4: fail, implement, pass.
- [ ] Step 5: commit `feat: find CurseForge instances and install the companion mod`.

### Task 2: Backup export and replace-style restore

**Files:** Create `app/src-tauri/src/backup.rs`; Modify `src/db/mod.rs` (`snapshot_to`, `reopen`), `lib.rs`; Test `tests/backup.rs`.

**Interfaces — Produces:**
- `Db::snapshot_to(&self, path)`, using `VACUUM INTO`. `Db::reopen(&self, path)` opens and migrates a new connection and swaps it in under the mutex; on error the old connection stays.
- `BackupManifest { format: u32, app_version, created_at, schematic_count, file_count }`.
- `export(db: &Db, data_dir: &Path, dest: &Path, app_version) -> Result<BackupManifest>`: a temp file in the destination's folder, then rename.
- `inspect(archive: &Path, data_dir: &Path) -> Result<Prepared { manifest, schematic_count, staging_dir }>`. It extracts into `data_dir/.restore-<uuid>/` (zip-slip-safe), opens and migrates the staged db, and counts schematics. A newer format, a missing manifest or a bad db is an error, and the staging dir is removed.
- `restore(db: &Db, data_dir: &Path, prepared: Prepared, app_version) -> Result<PathBuf /* safety backup */>`: the safety backup into `data_dir/backups/`, then move aside, move in, `db.reopen`, and clean up; on failure, roll back.
- `BackupError` with readable messages.
- A test-only failure hook: `restore_with(…, fail_after: Option<Step>)` (`#[doc(hidden)]`), used by the rollback test.

- [ ] Step 1: tests:
  - `export_then_restore_round_trip` (a second library replaced by the first's backup: counts, a stored file byte-equal, the handle sees the new data)
  - `restore_writes_safety_backup_first`
  - `newer_format_refused`
  - `not_a_backup_refused`
  - `zip_slip_entries_refused`
  - `failed_swap_restores_old_library`
  - `old_backup_is_migrated` (a manifest with format 1 and a db at an older migration level)
- [ ] Step 2–4: fail, implement, pass.
- [ ] Step 5: commit `feat: back up and restore the whole library`.

### Task 3: Settings, API toggle, commands, single instance

**Files:** Create `app/src-tauri/src/settings.rs`; Modify `commands.rs`, `lib.rs`, `Cargo.toml`, `capabilities/default.json` (`dialog:allow-save` is already there), `app/src/api/vault.ts`; Test `tests/settings.rs`, `tests/api_server.rs` (extend).

**Interfaces — Produces:**
- `Settings { curseforge_instances_dir: Option<String>, api_enabled: bool }` (default `None`, `true`). `settings::load(dir)` and `settings::save(dir, &Settings)`, written atomically; a damaged file loads as the defaults.
- `instances::default_instances_dir()` (`%USERPROFILE%\curseforge\minecraft\Instances`).
- Managed state for the API: `ApiControl` gains `start(&self)` and `stop(&self)`, reusing `api::start`/`ApiHandle::shutdown` with the stored `ApiState` and connection dir.
- Commands:
  - `get_settings`, `set_instances_dir(path|null)`, `set_api_enabled(bool)`
  - `list_instances() -> { dir, instances: [InstanceView { name, path, gameVersion, loader, litematica, malilib, companion, status, bundledVersion }] }`
  - `install_mod(instancePath)`
  - `export_backup(path) -> BackupManifest`, `inspect_backup(path) -> { manifest, schematicCount, currentCount, token }` (the prepared restore is kept in state under `token`), `restore_backup(token) -> safetyBackupPath`, `cancel_restore(token)`
  - `open_path(path)`: only the data, backups or instance folders, through the opener in `tauri-plugin-dialog`'s companion `tauri-plugin-opener`. If that would add a plugin, use `std::process::Command::new("explorer")` with the path.
  - `app_info() -> { version, dataDir, backupsDir }`
- `tauri-plugin-single-instance`: on a second launch, show and focus the main window.
- TS wrappers and types in `vault.ts`.

- [ ] Step 1: tests `settings_defaults_and_round_trip`, `damaged_settings_are_defaults`, `api_toggle_restarts_server` (stop removes the file and the port refuses; start gives a new token).
- [ ] Step 2–4: fail, implement, pass; `cargo build` and tsc clean.
- [ ] Step 5: commit `feat: settings, API switch, instance and backup commands`.

### Task 4: Instances view

**Files:** Create `app/src/components/InstancesScreen.tsx` (+ test); Modify `App.tsx` (top bar button and view), `App.css`.

**Interfaces — Produces:** `<InstancesScreen onClose />`:
- a header with the folder path, Refresh and "Change in Settings";
- one row per instance: name, Minecraft version and loader, Litematica (version or "not installed"), the companion mod (version or "–"), the status text, and the action button (Install / Update; none when unavailable), plus "Open folder";
- after installing: "Installed 1.0.0 in <name>" and the list refreshes;
- empty folder: "No CurseForge instances found in <path>".

- [ ] Step 1: tests `lists instances with statuses`, `install calls the command and refreshes`, `no button for no build or not Fabric`, `warns when Litematica is missing`, `empty folder message`.
- [ ] Step 2–4: fail, implement, pass.
- [ ] Step 5: commit `feat(ui): instances view with mod install`.

### Task 5: Settings view with backup and restore

**Files:** Create `app/src/components/SettingsScreen.tsx` (+ test); Modify `App.tsx`, `App.css`.

**Interfaces — Produces:** `<SettingsScreen onClose onRestored />`:
- **Instances folder:** the path or "(default) …", with Browse (directory dialog) and Reset.
- **Local API switch,** with a line saying what it does.
- **Export backup…:** a save dialog, then "Saved <path> (N schematics)".
- **Import backup…:** an open dialog, `inspect_backup`, then a confirm box with both counts and the backup date, then `restore_backup`, a "Restored. Your previous library was saved to <path>" line, and `onRestored()` (App invalidates every query). Cancel calls `cancel_restore`.
- **Open backups folder**, the app version, and the data folder with Open.

- [ ] Step 1: tests `toggles the API`, `changes and resets the instances folder`, `exports a backup`, `import asks before replacing and restores`, `cancelling an import discards it`.
- [ ] Step 2–4: fail, implement, pass.
- [ ] Step 5: commit `feat(ui): settings with backup and restore`.

### Task 6: Icon, installer and 1.0.0

**Files:** Create `app/scripts/copy-mod-jars.mjs`, `app/src-tauri/icons/app-icon.svg` (+ generated icons); Modify `tauri.conf.json` (`bundle.targets: ["nsis"]`, `bundle.windows.nsis.installMode: "currentUser"`, `bundle.resources: { "resources/mods/*.jar": "mods/" }`, `beforeBuildCommand`), `package.json`, `.gitignore` (`app/src-tauri/resources/mods/`); version 1.0.0 everywhere.

- [ ] Step 1: `copy-mod-jars.mjs` copies the nine jars and fails with "Build the mod first: cd mod; .\gradlew buildAll" if any is missing. A UI-free test: run it against an empty folder and expect exit code 1 with that message.
- [ ] Step 2: make the icon (an SVG, rendered to a 1024 px PNG, then `npm run tauri icon`).
- [ ] Step 3: `npm run tauri build` → the NSIS installer in `src-tauri/target/release/bundle/nsis/`. Check that it exists and that the bundled jars are inside the built app's resources.
- [ ] Step 4: commit `build: app icon, per-user installer with the mod jars, 1.0.0`.

### Task 7: Wrap-up

- [ ] `cargo test`, `npm test`, clippy (no new warnings), tsc; the mod checks still pass.
- [ ] By eye on a throwaway library and a **copy** of the user's instance folder: the Instances view shows it, Install puts the 26.2 jar in the copy's `mods`, export and import round trip, the API switch. Screenshots, taken while the user isn't driving the mouse (or the user runs the clicks).
- [ ] `CHANGELOG.md` `1.0.0 — Phase 6: CurseForge integration & polish`; a Decisions line in `docs/project-spec.md`; README notes on installing.
- [ ] Commit `docs: changelog and version for 1.0.0`; self-review; ledger.
