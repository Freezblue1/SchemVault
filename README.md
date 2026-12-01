# Schematic Vault

Desktop app to catalog, search and recolor Minecraft schematics, plus a companion Fabric mod for Litematica.

- `app/` — Tauri 2 desktop app (React + TypeScript UI in `src/`, Rust backend in `src-tauri/`)
- `mod/` — Fabric companion mod for Litematica
- `docs/` — project brief, designs, plans, API and format notes

## Development

Requires Node 20+, Rust (stable, MSVC) and the Visual Studio C++ Build Tools.

```powershell
cd app
npm install
npm run tauri dev      # run the app
npm test               # UI tests
cd src-tauri; cargo test   # backend tests
```

## Building the installer

The installer includes the companion mod, so build the mod first. Gradle needs Java 25 (JDK 21 is also used for the older Minecraft versions; see `docs/manual-tests/companion-mod.md`).

```powershell
cd mod
.\gradlew buildAll
cd ..\app
npm run tauri build
```

`npm run tauri build` copies the nine jars from `mod/build/libs/all/` into the app and stops with a message if any are missing. The installer ends up in `app/src-tauri/target/release/bundle/nsis/`. It installs for the current user, with no admin rights needed. It isn't signed, so Windows SmartScreen asks before the first run.

## Where things are kept

- The library (database and stored schematic files): `%APPDATA%\com.schematicvault.app`
- Settings and the companion mod's connection file: the same folder
- Backups made before a restore: `backups\` inside it

Set `SCHEMATIC_VAULT_DATA_DIR` to use another folder for all of these (for trying things without touching your real library).
