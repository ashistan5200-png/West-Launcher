package dev.west.companion.v121.mixin;

import dev.west.companion.v121.Gfx121;
import dev.west.hud.screen.SpaceHome;
import net.minecraft.client.gui.GuiGraphics;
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
    @Inject(method = "renderBackground", at = @At("HEAD"), cancellable = true)
    private void west$space(GuiGraphics g, int mouseX, int mouseY, float delta, CallbackInfo ci) {
        Object self = this;
        if (!(self instanceof GenericMessageScreen || self instanceof ConnectScreen || self instanceof ProgressScreen)) return;
        Gfx121 gfx = new Gfx121(g);
        if (SpaceHome.drawLeaving(gfx) || SpaceHome.drawLoading(gfx, self instanceof ConnectScreen ? -1 : 0)) ci.cancel();
    }

    /** Ortadaki siyah ileti kutusu sahnenin üstünde durmasın */
    @Inject(method = "render", at = @At("HEAD"), cancellable = true, require = 0)
    private void west$noMessageBox(GuiGraphics g, int mouseX, int mouseY, float delta, CallbackInfo ci) {
        Object self = this;
        if (self instanceof GenericMessageScreen message && SpaceHome.drawMessage(new Gfx121(g), message.getTitle().getString())) ci.cancel();
    }

    @Inject(method = "renderPanorama", at = @At("HEAD"), cancellable = true, require = 0)
    private void west$spacePanorama(GuiGraphics g, float delta, CallbackInfo ci) {
        if (SpaceHome.drawBackdrop(new Gfx121(g))) ci.cancel();
    }
}
