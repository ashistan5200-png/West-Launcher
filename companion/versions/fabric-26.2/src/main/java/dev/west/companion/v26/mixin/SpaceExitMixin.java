package dev.west.companion.v26.mixin;

import dev.west.companion.v26.CinemaHost;
import dev.west.hud.WestHud;
import dev.west.hud.screen.Cinema;
import dev.west.hud.space.SpaceScene;
import net.minecraft.client.Minecraft;
import net.minecraft.network.chat.Component;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

/** Dünyadan çıkarken önce karakter göğe fırlar, sonra çıkılır ve sahne uzayda sürer. */
@Mixin(Minecraft.class)
public class SpaceExitMixin {
    private boolean west$left;

    @Inject(method = "disconnectFromWorld", at = @At("HEAD"), cancellable = true)
    private void west$spaceExit(Component message, CallbackInfo ci) {
        Minecraft m = (Minecraft) (Object) this;
        var c = WestHud.config;
        if (c == null || !WestHud.spaceMenu() || !c.data.cutsceneExit || !c.data.animations) return;
        if (!west$left && m.level != null && m.player != null && m.player.isAlive()) {
            ci.cancel();
            m.gui.setScreen(new CinemaHost(Cinema.departure(() -> m.schedule(() -> {
                west$left = true;
                m.disconnectFromWorld(message);
            }))));
            return;
        }
        west$left = false;
        SpaceScene.get().beginReturn();
    }
}
