# Phase 5 — Companion mod Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A client-side Fabric mod, built for nine Minecraft versions from one codebase, that adds a "Schematic Vault" button to Litematica's main menu, browses the library through the local API, and on Load downloads the (recolored) file into `schematics/Vault/` and opens Litematica's load screen there.

**Architecture:** Gradle with Stonecutter 0.10 in `mod/`. Each version node applies `net.fabricmc.fabric-loom` (26.x, unobfuscated) or `net.fabricmc.fabric-loom-remap` with Mojang mappings (1.16.5–1.21.11), so source code uses Mojang names everywhere. Version-free code (connection file, HTTP client, JSON models, background tasks) is plain Java 8 and unit-tested. Version-specific code (screen drawing, Litematica calls, the menu mixin) sits behind small classes with Stonecutter conditionals.

**Tech Stack:** Gradle 9.9.3 (wrapper), Stonecutter 0.10, Fabric Loom 1.19.6, Fabric Loader 0.20.1, Litematica and MaLiLib from Modrinth's maven (`maven.modrinth:litematica:<versionId>`), Gson (bundled with Minecraft), JUnit 5 for tests. Gradle runs on the CurseForge Java 25 runtime; per-version bytecode with `options.release`.

**Spec:** `docs/superpowers/specs/2026-12-01-phase5-companion-mod-design.md`. API: `docs/api.md`.

## Global Constraints

- Versions: 1.16.5, 1.17.1, 1.18.2, 1.19.4, 1.20.6, 1.21.11, 26.1.2, 26.2, 26.3. Java release: 8, 16, 17, 17, 21, 21, 25, 25, 25.
- Mod id `schematicvault`, package `com.schematicvault.mod`, client-side only (`"environment": "client"`), depends on `litematica` and `malilib`.
- Litematica and MaLiLib names are taken from their source for each version (`maruohon/litematica` `pre-rewrite/fabric/1.16.x`–`1.19.x`; `sakura-ryoko/litematica` `LTS/1.20.6`…`LTS/26.2`, `26.3`; and the matching malilib repos), never guessed. Each confirmed signature that differs between versions is noted in the ledger.
- The mod talks only to the API in `docs/api.md`; it never reads the database.
- No API call on the render or client thread: calls run on a single background executor; results are applied with `Minecraft.getInstance().execute(...)`.
- Downloads go to `DataManager.getSchematicsBaseDirectory()/Vault/` under the file name from `Content-Disposition` (`filename*` preferred), with path separators and `..` stripped.
- The jars, Gradle caches and dev-client assets are never committed. `mod/build/` and `mod/.gradle/` are git-ignored.

## Review Focus

1. **The app isn't running, or was restarted** (new port and token): the screen shows the "isn't running" message with Retry; after a restart, a `401` re-reads the connection file once and retries. (Task 2 tests `missing_file_means_not_running`, `stale_pid_means_not_running`, `refused_connection_means_not_running`, `token_rotation_retries_once`.)
2. **A slow or hung app:** connect and read timeouts (2 s and 10 s), so the screen shows an error instead of spinning forever. (Task 2 test `slow_server_times_out`.)
3. **Hostile or odd file names from the server** (`../../x.litematic`, `a/b`, empty): saved inside `Vault/` with a safe name. (Task 2 test `download_name_cannot_escape_folder`.)
4. **The game version has no matching label in the app** (a future 26.4): the compatibility filter is dropped with a note instead of every search failing with `400`. (Task 2 test `unknown_version_label_falls_back`.)
5. **Clicking Load twice, or closing the screen mid-download:** one download at a time, and nothing touches a closed screen. (Task 4, `VaultScreen` state handling; checked by eye in Task 5.)

---

### Task 1: Multi-version build that produces nine jars

**Files:** Create `mod/settings.gradle.kts`, `mod/stonecutter.gradle.kts`, `mod/build.gradle.kts`, `mod/gradle.properties`, `mod/versions/<v>/gradle.properties` (×9), `mod/gradle/wrapper/*`, `mod/gradlew(.bat)`, `mod/src/main/resources/fabric.mod.json`, `mod/src/main/java/com/schematicvault/mod/SchematicVaultClient.java`, `mod/.gitignore`; Modify `mod/README.md`, root `.gitignore`.

**Interfaces — Produces:**
- `versions/<v>/gradle.properties`: `minecraft_version`, `java_release`, `litematica_version` and `malilib_version` (Modrinth version ids) and `loom_plugin` (`net.fabricmc.fabric-loom` or `net.fabricmc.fabric-loom-remap`).
- The build applies the plugin named by `loom_plugin`. Remap builds use `mappings(loom.officialMojangMappings())` and `modImplementation`/`modCompileOnly`; 26.x uses `implementation`/`compileOnly`.
- `fabric.mod.json` with `${version}`, `${minecraft_dependency}` and the Java version filled per node.
- A Gradle task that builds every version and copies the jars to `mod/build/libs/all/schematicvault-<modver>+<mc>.jar`.

- [ ] Step 1: write a check script `mod/scripts/check-jars.ps1` that expects nine jars in `build/libs/all/`, each with `fabric.mod.json` naming the right Minecraft version. Run it → FAIL (nothing built).
- [ ] Step 2: set up the build. Spike the riskiest pair first: build only 1.16.5 and 26.2. If Loom 1.19.6 can't build 1.16.5, rule on the smallest change (e.g. an older Loom for the remap nodes via the settings-level plugin version), ledger it, then add the other seven.
- [ ] Step 3: the build-all task → nine jars; run the check script → PASS.
- [ ] Step 4: commit `build(mod): Stonecutter build for nine Minecraft versions`.

### Task 2: API client (version-free, tested)

**Files:** Create `mod/src/main/java/com/schematicvault/mod/api/{ConnectionInfo,ConnectionFile,VaultApi,ApiException,NotRunningException,Json,Models}.java`, `mod/src/main/java/com/schematicvault/mod/util/{Tasks,FileNames}.java`; Test `mod/src/test/java/com/schematicvault/mod/api/VaultApiTest.java` (run on the newest node only).

**Interfaces — Produces** (Java 8 source, no Minecraft classes):
- `ConnectionFile.locate() -> Path` (Windows `%APPDATA%\com.schematicvault.app\connection.json`; macOS and Linux per `docs/api.md`) and `ConnectionFile.read(Path) -> ConnectionInfo`. Missing file or bad JSON → `NotRunningException`.
- `ProcessCheck.isRunning(pid) -> Boolean` (`null` when the Java version can't tell; on Java 8 the check is skipped).
- `VaultApi(Supplier<ConnectionInfo>)` with:
  - `status()`, `categories()`, `savedFilters()`, `schemes()`
  - `search(SearchParams) -> Page`
  - `schematic(id) -> SchematicDetail`
  - `recolorPlan(id, scheme) -> RecolorPlan`
  - `download(id, scheme|null, Path dir) -> Path`
  - Behaviour: connect timeout 2 s, read timeout 10 s. A refused connection or missing file → `NotRunningException`. `401` → re-read the connection file once and retry. Other errors → `ApiException(code, message)`.
- `Models`: plain classes matching the JSON in `docs/api.md`. Gson ignores unknown fields.
- `SearchParams` with `search`, `category`, `savedFilter`, `compatibleWith`, `limit` and `offset`; `VersionLabels.forGame(String) -> String|null`.
- `FileNames.fromContentDisposition(String) -> String`, safe for a single file name.
- `Tasks.run(Callable<T>, Consumer<T> onClientThread, Consumer<Throwable> onError)` on one daemon executor; the client-thread hop is injected (`Executor`), so tests use a direct executor.

- [ ] Step 1: tests against an in-process `com.sun.net.httpserver.HttpServer` that mimics the API (token and host checks, sample JSON taken from `docs/api.md`):
  - `reads_connection_file`
  - `missing_file_means_not_running`
  - `stale_pid_means_not_running`
  - `refused_connection_means_not_running`
  - `token_rotation_retries_once`
  - `search_sends_parameters_and_parses_page`
  - `download_writes_file_with_server_name` (UTF-8 `filename*` → `72k岩浆机v2 (Gray).litematic`)
  - `download_name_cannot_escape_folder`
  - `api_error_carries_code_and_message`
  - `slow_server_times_out`
  - `unknown_version_label_falls_back`
- [ ] Step 2: run the tests (newest node) → FAIL.
- [ ] Step 3: implement.
- [ ] Step 4: PASS; all nine nodes still compile.
- [ ] Step 5: commit `feat(mod): API client for the local Schematic Vault API`.

### Task 3: Litematica bridge and the menu button

**Files:** Create `mod/src/main/java/com/schematicvault/mod/litematica/LitematicaBridge.java`, `mod/src/main/java/com/schematicvault/mod/mixin/GuiMainMenuMixin.java`, `mod/src/main/resources/schematicvault.mixins.json`; Modify `fabric.mod.json`.

**Interfaces — Produces:**
- `LitematicaBridge.vaultDirectory() -> Path` (`DataManager.getSchematicsBaseDirectory()` + `Vault`, created if needed).
- `LitematicaBridge.openLoadScreenAt(Path dir)`, which sets `DataManager.setCurrentDirectoryForContext("schematic_load", …)` (with `File` or `Path` per version) and then opens `new GuiSchematicLoad()` with its parent set to the current screen where the API allows.
- A mixin at the end of `GuiMainMenu#initGui` that adds a "Schematic Vault" button (MaLiLib `ButtonGeneric`) below Litematica's own buttons, opening `VaultScreen` (a placeholder until Task 4).
- In the ledger: each version's confirmed signature of `setCurrentDirectoryForContext`, `getSchematicsBaseDirectory`, `ButtonGeneric`'s constructor and the main menu's button layout.

- [ ] Step 1: read the six differing source variants (1.16.x, 1.17.x, 1.18.x, 1.19.x, 1.20.6–1.21.11, 26.x) and note the signatures.
- [ ] Step 2: implement with Stonecutter conditionals; all nine nodes compile.
- [ ] Step 3: commit `feat(mod): Litematica menu button and load-screen bridge`.

### Task 4: The Vault screen

**Files:** Create `mod/src/main/java/com/schematicvault/mod/gui/{VaultScreen,ResultList,DetailsPanel,ColorPicker}.java`, `mod/src/main/java/com/schematicvault/mod/gui/Draw.java` (version-specific drawing helpers), `mod/src/main/resources/assets/schematicvault/lang/en_us.json`.

**Interfaces — Produces:** `VaultScreen` (MaLiLib `GuiBase`):
- **Top row:** search field (debounced 300 ms), category cycle button, saved filter cycle button, and the "Compatible with <version>" toggle (on by default).
- **Results list:** `ResultList`, pages of 50 with "More".
- **Details:** `DetailsPanel` with name, author, version, size, blocks, category, tags, and the preview when present (`NativeImage`/`DynamicTexture` per version).
- **Colors:** `ColorPicker` cycling Original, the 16 colors and the player's schemes. With a color picked, it fetches the recolor plan and shows "N blocks recolored", plus warnings and kept blocks.
- **Load:** disabled while a download runs; status text; on success, `LitematicaBridge.openLoadScreenAt(vaultDirectory())`.
- **Not running:** a centered message with Retry; `401` and timeout errors show their messages.
- **Leaving the screen:** the screen ignores results that arrive after it closed (a `closed` flag checked on the client thread).

- [ ] Step 1: implement on the 26.2 node first, then add conditionals until all nine compile.
- [ ] Step 2: commit `feat(mod): Vault screen with search, details, colors and Load`.

### Task 5: Check it in the game

- [ ] Start the app on a throwaway library (`SCHEMATIC_VAULT_DATA_DIR`) holding the palette test farms. Run the 26.2 node's dev client, which reads the throwaway `connection.json` (via a `-Dschematicvault.connection=<path>` override added for dev).
- [ ] By eye, with screenshots:
  - the button on Litematica's main menu;
  - the screen lists the farms; search and the compatibility toggle work;
  - details show;
  - Gray shows its plan line;
  - Load writes `schematics/Vault/Palette test farm 26.2… (Gray).litematic` and opens Litematica's load screen in `Vault`;
  - loading it there shows gray blocks;
  - closing the app then pressing Retry shows the "isn't running" message.
- [ ] Fix anything found, test-first where testable; ledger each finding.
- [ ] Commit fixes.

### Task 6: Wrap-up

- [ ] All nine jars build; unit tests pass; app tests still pass (`cargo test`, `npm test`).
- [ ] `docs/manual-tests/companion-mod.md`: where the jars are, how to install one into an instance by hand, and what to check per version.
- [ ] `mod/README.md`: building, the version list, and adding a version.
- [ ] `CHANGELOG.md` `0.5.0 — Phase 5: Companion mod`; bump the app to 0.5.0 (mod version 0.5.0 too).
- [ ] Commit `docs: changelog and version for Phase 5`; final self-review; ledger.
