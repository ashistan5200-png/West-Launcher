package dev.west.companion.v263.mixin;

import dev.west.companion.v263.Gfx263;
import dev.west.hud.screen.SpaceHome;
import net.minecraft.client.gui.GuiGraphicsExtractor;
import net.minecraft.client.gui.screens.ConnectScreen;
import net.minecraft.client.gui.screens.GenericMessageScreen;
import net.minecraft.client.gui.screens.ProgressScreen;
import net.minecraft.client.gui.screens.Screen;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

/** "Dünya verisi okunuyor", "Kaydediliyor" ve sunucuya bağlanma ekranlarının arkasında uzay sürer. */
@Mixin({ Screen.class, GenericMessageScreen.class })
public class SpaceBackdropMixin {
    @Inject(method = "extractBackground", at = @At("HEAD"), cancellable = true)
    private void west$space(GuiGraphicsExtractor g, int mouseX, int mouseY, float delta, CallbackInfo ci) {
        Object self = this;
        if (!(self instanceof GenericMessageScreen || self instanceof ConnectScreen || self instanceof ProgressScreen)) return;
        Gfx263 gfx = new Gfx263(g);
        if (SpaceHome.drawLeaving(gfx) || SpaceHome.drawLoading(gfx, self instanceof ConnectScreen ? -1 : 0)) ci.cancel();
    }

    /** Ortadaki siyah ileti kutusu sahnenin üstünde durmasın */
    @Inject(method = "extractRenderState", at = @At("HEAD"), cancellable = true, require = 0)
    private void west$noMessageBox(GuiGraphicsExtractor g, int mouseX, int mouseY, float delta, CallbackInfo ci) {
        Object self = this;
        if (self instanceof GenericMessageScreen message && SpaceHome.drawMessage(new Gfx263(g), message.getTitle().getString())) ci.cancel();
    }

    @Inject(method = "extractPanorama", at = @At("HEAD"), cancellable = true, require = 0)
    private void west$spacePanorama(GuiGraphicsExtractor g, float delta, CallbackInfo ci) {
        if (SpaceHome.drawBackdrop(new Gfx263(g))) ci.cancel();
    }
}
