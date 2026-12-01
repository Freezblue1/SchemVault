# Schematic Vault companion mod

A client-side Fabric mod that adds a **Schematic Vault** button to Litematica's main menu. It
browses the library through the app's local API (`docs/api.md`), and **Load** downloads a farm
(recolored if a color is picked) into `schematics/Vault/` and opens Litematica's load screen there.

## Versions

One codebase, built with [Stonecutter](https://stonecutter.kikugie.dev), produces a jar for the
last release of each version line:

| Minecraft | Java | Litematica | MaLiLib |
|---|---|---|---|
| 1.16.5 | 8 | 0.0.0-dev.20210917 | 0.10.0-dev.21 |
| 1.17.1 | 16 | 0.9.0 | 0.10.0-dev.26 |
| 1.18.2 | 17 | 0.11.7 | 0.12.3-alpha.1 |
| 1.19.4 | 17 | 0.14.7 | 0.15.4 |
| 1.20.6 | 21 | 0.18.3 | 0.19.2 |
| 1.21.11 | 21 | 0.26.16 | 0.27.21 |
| 26.1.2 | 25 | 0.27.14 | 0.28.13 |
| 26.2 | 25 | 0.28.8 | 0.29.6 |
| 26.3 | 25 | 0.29.1 | 0.30.2 |

Up to 1.21.11 the build uses `net.fabricmc.fabric-loom-remap` with Mojang's official mappings;
from 26.1 (unobfuscated) it uses `net.fabricmc.fabric-loom`. The source uses Mojang names
everywhere, so the version-specific code is tiny (only `LitematicaBridge`, where folder methods
take `File` up to 1.20.6 and `Path` after).

## Building

Gradle needs a Java 25 runtime; compiling uses the installed JDK 21 for 1.16.5–1.21.11 and a
JDK 25 (fetched by Gradle's toolchains if missing) for 26.x.

```powershell
cd mod
$env:JAVA_HOME = "$env:USERPROFILE\curseforge\minecraft\Install\java\java-runtime-epsilon"
.\gradlew buildAll ":26.2:test"
python scripts/check_jars.py
python scripts/check_deps.py
```

- `buildAll` builds all nine and collects the jars in `build/libs/all/`.
- `check_jars.py` checks there's one jar per version with the right Minecraft range and Java level.
- `check_deps.py` checks every Litematica/MaLiLib pair against the requirements in their jars.

### Trying it in a dev client

Run the app on a throwaway library, then point the dev client at its connection file:

```powershell
$env:SCHEMATIC_VAULT_CONNECTION = "C:\path\to\throwaway\connection.json"
.\gradlew ":26.2:runClient"
```

## Adding a Minecraft version

1. Add it to `versions(...)` in `settings.gradle.kts`.
2. Add a section in `stonecutter.properties.toml` with `mod.mc_compat` and the Modrinth version
   ids of Litematica and MaLiLib (the newest Litematica, and a MaLiLib its `depends` accepts and
   whose `breaks` doesn't refuse it).
3. Add the expected values to `scripts/check_jars.py`, build, and run both check scripts.
4. If Litematica's or MaLiLib's API changed, confirm signatures with `javap` on the jars in the
   Gradle cache and add a Stonecutter condition where needed.

## Layout

- `api/`: connection file, HTTP client and JSON models (plain Java 8, unit-tested against a fake API).
- `gui/`: the Vault screen (MaLiLib widgets only) and its tested text helpers.
- `litematica/`: the calls into Litematica.
- `mixin/`: the main-menu button.
