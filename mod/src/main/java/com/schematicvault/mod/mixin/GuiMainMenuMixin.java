package com.schematicvault.mod.mixin;

import com.schematicvault.mod.gui.VaultScreen;
import fi.dy.masa.litematica.gui.GuiMainMenu;
import fi.dy.masa.malilib.gui.GuiBase;
import fi.dy.masa.malilib.gui.button.ButtonGeneric;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.Shadow;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

/**
 * Adds "Schematic Vault" to Litematica's main menu, in the free slot under "Load schematics"
 * (the left column skips one row there on every supported version).
 */
@Mixin(value = GuiMainMenu.class, remap = false)
public abstract class GuiMainMenuMixin {
    @Shadow
    private int getButtonWidth() {
        throw new AssertionError();
    }

    @Inject(method = "initGui", at = @At("TAIL"))
    private void schematicvault$addButton(CallbackInfo ci) {
        GuiBase self = (GuiBase) (Object) this;
        ButtonGeneric button = new ButtonGeneric(12, 96, getButtonWidth(), 20, "Schematic Vault",
                "Browse your Schematic Vault library and load a farm");
        self.addButton(button, (b, mouseButton) -> GuiBase.openGui(new VaultScreen(self)));
    }
}
