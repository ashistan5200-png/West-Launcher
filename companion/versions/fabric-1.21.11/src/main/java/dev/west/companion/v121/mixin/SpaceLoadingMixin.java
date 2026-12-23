package dev.west.companion.v121.mixin;

import dev.west.companion.v121.Gfx121;
import dev.west.hud.screen.SpaceHome;
import dev.west.hud.space.SpaceScene;
import net.minecraft.client.gui.GuiGraphics;
import net.minecraft.client.gui.screens.LevelLoadingScreen;
import net.minecraft.client.multiplayer.LevelLoadTracker;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.Shadow;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

/** Uzay menüsünden girilirken Minecraft'ın yükleme ekranı yerine sahne sürer. */
@Mixin(LevelLoadingScreen.class)
public class SpaceLoadingMixin {
    @Shadow private LevelLoadTracker loadTracker;

    @Inject(method = "render", at = @At("HEAD"), cancellable = true)
    private void west$space(GuiGraphics g, int mouseX, int mouseY, float delta, CallbackInfo ci) {
        float progress = loadTracker != null && loadTracker.hasProgress() ? loadTracker.serverProgress() : 0;
        if (SpaceHome.drawLoading(new Gfx121(g), progress)) ci.cancel();
    }

    @Inject(method = "renderBackground", at = @At("HEAD"), cancellable = true)
    private void west$spaceBackground(GuiGraphics g, int mouseX, int mouseY, float delta, CallbackInfo ci) {
        if (SpaceScene.get().launching()) ci.cancel();
    }
}
