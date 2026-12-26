package dev.west.companion.v263.mixin;

import dev.west.companion.v263.CinemaHost;
import dev.west.hud.WestHud;
import dev.west.hud.screen.Cinema;
import dev.west.hud.api.Game;
import dev.west.hud.screen.SpaceHome;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.screens.DisconnectedScreen;
import net.minecraft.client.gui.screens.Screen;
import net.minecraft.network.chat.Component;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

/** Dünyadan çıkarken önce karakter göğe fırlar, sonra çıkılır; menü dünyaların ya da sunucuların başında açılır. */
@Mixin(Minecraft.class)
public class SpaceExitMixin {
    private boolean west$left, west$list;

    @Inject(method = "disconnectFromWorld", at = @At("HEAD"), cancellable = true)
    private void west$spaceExit(Component message, CallbackInfo ci) {
        Minecraft m = (Minecraft) (Object) this;
        var c = WestHud.config;
        var server = m.getCurrentServer();
        west$list = false;
        if (c == null || m.level == null || server != null && server.isRealm()) return;
        if (!WestHud.spaceMenu()) {
            west$list = WestHud.customTitle() && m.hasSingleplayerServer();
            return;
        }
        boolean film = c.data.cutsceneExit && c.data.animations;
        if (film && !west$left && m.player != null && m.player.isAlive()) {
            ci.cancel();
            m.gui.setScreen(new CinemaHost(Cinema.departure(() -> m.schedule(() -> {
                west$left = true;
                m.disconnectFromWorld(message);
            }))));
            return;
        }
        west$left = false;
        boolean single = m.hasSingleplayerServer();
        WestHud.safe("uzaya dönüş", () -> SpaceHome.leave(single, film));
    }

    /** Sade ana sayfada tek oyunculu dünyadan çıkınca dünya listesi açılır (sunucudan çıkınca Minecraft zaten listeyi açar) */
    @Inject(method = "disconnectFromWorld", at = @At("TAIL"))
    private void west$worldList(Component message, CallbackInfo ci) {
        if (!west$list) return;
        west$list = false;
        WestHud.safe("dünya listesi", () -> WestHud.game.open(Game.Target.SINGLEPLAYER));
    }

    /** Ölüm ekranından ana menüye dönüş buradan geçer */
    @Inject(method = "disconnectWithSavingScreen", at = @At("HEAD"))
    private void west$afterDeath(CallbackInfo ci) {
        Minecraft m = (Minecraft) (Object) this;
        boolean single = m.hasSingleplayerServer();
        if (m.level != null && WestHud.config != null) WestHud.safe("uzaya dönüş", () -> SpaceHome.leave(single, false));
    }

    /** Sunucudan atılınca ya da bağlantı kopunca */
    @Inject(method = "disconnect(Lnet/minecraft/client/gui/screens/Screen;Z)V", at = @At("HEAD"))
    private void west$kicked(Screen screen, boolean transferring, CallbackInfo ci) {
        Minecraft m = (Minecraft) (Object) this;
        if (screen instanceof DisconnectedScreen && m.level != null && WestHud.config != null) WestHud.safe("uzaya dönüş", () -> SpaceHome.leave(false, false));
    }
}
