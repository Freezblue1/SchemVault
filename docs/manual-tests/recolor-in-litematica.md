# Manual test: a recolored farm loads in Litematica

Automated tests check the recolored file's blocks. This check confirms that Litematica itself
accepts the file and shows the expected blocks. Do it once on a 1.21.x instance and once on 26.3.

## Prepare

1. In Schematic Vault, import a farm built from the six palette blocks (glass, glass pane, smooth
   stone, smooth stone slab, stone brick stairs, stone brick wall). Include slabs at the top and
   bottom of a block, and stairs that are upside down and on corners.
2. Open the farm, choose **Recolor…**, pick **Gray**, and check the dialog:
   - 26.3 farm: slabs → "Gray concrete slab", stairs → "Gray concrete stairs".
   - 1.21.x farm: slabs → "Deepslate brick slab", stairs → "Deepslate brick stairs", each marked
     as "the fallback for this version".
   - Walls → "Deepslate brick wall"; glass → gray stained glass; smooth stone → gray concrete.
3. Choose **Save…** and save into the instance's `schematics` folder (for CurseForge:
   `curseforge/minecraft/Instances/<instance>/schematics/`).

## In the game

1. Start the instance with Litematica, open a creative world, press **M** and choose **Load
   schematics**. The file `<Farm name> (Gray).litematic` is listed.
2. Load it and place it near you. Litematica opens it without an error message.
3. Look at the placement (the ghost blocks):
   - Top slabs are still at the top of their block, bottom slabs at the bottom, double slabs full.
   - Stairs face the same way, upside-down stairs are still upside down, and corner stairs keep
     their inner and outer corner shapes.
   - Walls and panes connect the same way as in the original.
   - Observers, hoppers, redstone and every other block are the same as in the original.
4. Open Litematica's **Material list** for the placement. It matches the dialog's "After" column.
5. Optional: with the **Keep** box ticked for smooth stone, save again and check that smooth stone
   stayed smooth stone while the rest turned gray.

If any step fails, note the Minecraft and Litematica versions and the block that looks wrong.
