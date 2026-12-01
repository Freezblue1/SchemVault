# Manual test: the companion mod in-game

The automated tests cover the mod's API client and text. These steps check the button, the
screen and the load flow inside the game. Checked so far: **26.2** (dev client, 2026-12-01).

## Install a build into an instance by hand

1. Build the jars (see `mod/README.md`) or take them from `mod/build/libs/all/`.
2. Pick the jar for the instance's Minecraft version, e.g. `schematicvault-0.5.0+1.21.11.jar`.
3. Copy it into the instance's `mods` folder (CurseForge: right-click the instance, Open Folder,
   then `mods`). The instance needs Fabric, Litematica and MaLiLib for that version.
   (Phase 6 adds an install button in the app.)

## Check

1. Start the Schematic Vault app.
2. Start the instance, open a world, press **M** (Litematica's menu).
3. **Schematic Vault** is under "Load schematics". Click it.
4. The list shows schematics compatible with this game version. **For <version>** switches to
   **All versions**; **Category** and **Saved** cycle (right-click goes back); typing searches.
5. Click a farm: name, author, version, size and tags appear on the right.
6. Click **Color: Original** until a color shows: a short summary appears (how many blocks change,
   blocks kept, warnings such as blast resistance).
7. Click **Load**: Litematica's load screen opens in `schematics/Vault`, with
   `<Farm name> (<Color>).litematic`. Load it and place it; the building blocks have the new color,
   slabs and stairs keep their shapes, and redstone parts are unchanged.
8. Close the app, go back to the Vault screen, press **Retry**: it says "Schematic Vault isn't
   running".

## Per version

| Version | Result | Date |
|---|---|---|
| 1.16.5 | not checked yet | |
| 1.17.1 | not checked yet | |
| 1.18.2 | not checked yet | |
| 1.19.4 | not checked yet | |
| 1.20.6 | not checked yet | |
| 1.21.11 | not checked yet | |
| 26.1.2 | not checked yet | |
| 26.2 | works (dev client) | 2026-12-01 |
| 26.3 | not checked yet | |

If something fails, note the version, the step, and the game log lines mentioning
`schematicvault`, `litematica` or `malilib`.
