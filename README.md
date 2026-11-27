# Schematic Vault

Desktop app to catalog, search and recolor Minecraft schematics, plus a companion Fabric mod for Litematica.

- `app/` — Tauri 2 desktop app (React + TypeScript UI in `src/`, Rust backend in `src-tauri/`)
- `mod/` — Fabric companion mod (Phase 5)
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
