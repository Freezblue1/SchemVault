# Phase 5 — Companion mod: design

Status: approved by the user, 2026-12-01. Brief: `docs/project-spec.md` ("Companion mod", Phase 5). API contract: `docs/api.md`.

## Intent

A client-side Fabric mod that adds a "Schematic Vault" button to Litematica's main menu, opening an in-game screen to browse the library (through the local API) and load a farm, recolored or not, into Litematica.

**Done when** (from the brief): the user can load a recolored farm in-game from the library.

## Decisions (made with the user)

- **Versions:** the last release of each line from 1.16 to now: **1.16.5, 1.17.1, 1.18.2, 1.19.4, 1.20.6, 1.21.11, 26.1.2, 26.2, 26.3** (nine jars). Litematica and MaLiLib exist for all nine (checked on Modrinth).
- **Load:** downloads the file (recolored if a color is picked) into `<instance>/schematics/Vault/` and opens **Litematica's own load screen in that folder**. The player clicks Load there.
- **Build:** Stonecutter, one codebase producing nine jars.

## Approaches (build)

1. **Stonecutter (chosen):** one source tree, version-specific lines marked with comments, one jar per version.
2. Nine separate Gradle projects: rejected; nearly all code would be copied nine times.
3. One jar adapting at runtime through reflection: rejected; it breaks quietly when Minecraft or Litematica names change.

The hard part: 1.16.5–1.21.11 are obfuscated (built with mappings), while 26.x ships unobfuscated. The build has to handle both, and that's solved first.

## What Litematica allows (checked in its source)

On both `maruohon/litematica` `pre-rewrite/fabric/1.16.x` and `sakura-ryoko/litematica` `LTS/26.2`:

- `fi.dy.masa.litematica.gui.GuiMainMenu#initGui()` builds the main menu; the mod adds its button with a mixin at the end of it.
- `fi.dy.masa.litematica.gui.GuiSchematicLoad` is the load screen. Its browser context is `"schematic_load"`; its folder comes from `DataManager.getCurrentDirectoryForContext(context)`, else `DataManager.getSchematicsBaseDirectory()`.
- `DataManager.setCurrentDirectoryForContext("schematic_load", dir)` sets the folder it opens in. It takes a `File` on old versions and a `Path` on new ones.
- `GuiBase.openGui(screen)` (MaLiLib) opens a screen.

Exact signatures are confirmed per version from source while building, never guessed.

## In-game

- **Button:** "Schematic Vault" on Litematica's main menu.
- **Screen** (MaLiLib widgets, so it looks like Litematica's screens):
  - top row: search box, category picker ("All", each category, "No category"), saved-filter picker, and a **"Compatible with this version"** toggle that's on by default;
  - left: the results list (name, version, category), paged by the API;
  - right: the selected schematic's details (name, author, Minecraft version, size, block count, category, tags) and its preview image when it has one;
  - a color picker: Original, the 16 colors, then the player's own schemes. With a color picked, the recolor plan's warnings and "kept" blocks are shown in short lines;
  - **Load**: download, then open Litematica's load screen in `schematics/Vault/`. On failure, a short message stays on the screen.
- **App not running:** if the connection file is missing, its `pid` isn't running, or the connection is refused, the screen says "Schematic Vault isn't running. Start the app, then press Retry."
- **Never freezes the game:** all API calls run on a background thread; results are applied on the client thread.
- **API only:** reads `connection.json` from the platform config folder (`%APPDATA%\com.schematicvault.app` on Windows) and calls the API. It never touches the database.
- "This version" for the compatibility filter is the running game's version label (e.g. `1.21.11`, `26.2`), sent as `compatibleWith`. An unknown label falls back to no version filter, with a note.

## Structure

- `mod/`: Gradle with Stonecutter, Fabric Loom and Fabric Loader. Dependencies: Litematica and MaLiLib (from Modrinth's maven), Gson (bundled with Minecraft). No Fabric API unless a version needs it.
- **Version-free code** in `com.schematicvault.mod.client`: the connection file, the HTTP client (`HttpURLConnection`, since Java 8 has no `java.net.http`), the JSON models and a small task runner. Unit-tested with JUnit against an in-process HTTP server (`com.sun.net.httpserver`).
- **Version-specific code** behind small helpers: drawing, text, screen opening, the Litematica calls and the mixin.
- Java targets: 8 (1.16.5), 16 (1.17.1), 17 (1.18.2–1.20.4 range, i.e. 1.18.2, 1.19.4), 21 (1.20.6, 1.21.11) and 25 (26.x), using the JDKs already installed (21 and 25) with `--release`.

## Testing

- Unit tests for the version-free client against a fake API: reading the connection file, the stale-file and app-not-running cases, search parameters, paging, downloads with `Content-Disposition` names (ASCII and UTF-8), and errors.
- All nine jars build.
- By eye: the 26.2 build in a dev client (`runClient`), against the app on a throwaway library: the button, the screen, search, a Gray Load into Litematica's load screen, and the not-running message.
- `docs/manual-tests/companion-mod.md`: steps for checking each version in an instance.

## Non-goals

- Installing the mod into CurseForge instances (Phase 6).
- Writing to the library from the game (favorites, import).
- Forge, NeoForge and Quilt-specific builds.

## Left to the builder

The exact layout and sizes, and the Stonecutter, Loom and Gradle versions (whatever builds all nine).
