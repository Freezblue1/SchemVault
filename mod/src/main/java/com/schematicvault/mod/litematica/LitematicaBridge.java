package com.schematicvault.mod.litematica;

import fi.dy.masa.litematica.data.DataManager;
import fi.dy.masa.litematica.gui.GuiSchematicLoad;
import fi.dy.masa.malilib.gui.GuiBase;
import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import net.minecraft.client.gui.screens.Screen;

/**
 * The few Litematica calls the mod makes. Signatures checked with javap against each version's
 * jar: up to 1.20.6 the folder methods use java.io.File, from 1.21.11 java.nio.file.Path.
 */
public final class LitematicaBridge {
    /** The load screen's browser context ({@code GuiSchematicLoad#getBrowserContext}). */
    private static final String LOAD_CONTEXT = "schematic_load";

    private LitematicaBridge() {
    }

    /** {@code <schematics folder>/Vault}, created if needed. */
    public static Path vaultDirectory() throws IOException {
        //? if >=1.21.11 {
        Path base = DataManager.getSchematicsBaseDirectory();
        //?} else {
        /*Path base = DataManager.getSchematicsBaseDirectory().toPath();
        *///?}
        Path dir = base.resolve("Vault");
        Files.createDirectories(dir);
        return dir;
    }

    /** Opens Litematica's own load screen, showing {@code dir}. */
    public static void openLoadScreenAt(Path dir, Screen parent) {
        //? if >=1.21.11 {
        DataManager.getDirectoryCache().setCurrentDirectoryForContext(LOAD_CONTEXT, dir);
        //?} else {
        /*DataManager.getDirectoryCache().setCurrentDirectoryForContext(LOAD_CONTEXT, dir.toFile());
        *///?}
        GuiSchematicLoad gui = new GuiSchematicLoad();
        gui.setParent(parent);
        GuiBase.openGui(gui);
    }
}
