package dev.west.companion.v263.mixin;

import dev.west.companion.v263.CinemaHost;
import dev.west.companion.v263.Game263;
import dev.west.companion.v263.WestHost;
import dev.west.hud.WestHud;
import dev.west.hud.screen.Cinema;
import dev.west.hud.screen.SpaceHome;
import dev.west.hud.space.SpaceScene;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.screens.LevelLoadingScreen;
import net.minecraft.client.gui.Gui;
import net.minecraft.client.gui.screens.Screen;
import net.minecraft.client.gui.screens.TitleScreen;
import net.minecraft.client.gui.screens.multiplayer.JoinMultiplayerScreen;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.ModifyVariable;

/**
 * Minecraft'ın başlık ekranı hiç açılmadan West ana menüsü açılır. Önceden başlık ekranı bir kare açılıp sonra
 * değiştiriliyordu; Essential gibi modlar o kısa anda kendi parçalarını (arkadaş listesi vb.) ekleyip menünün
 * üstünde bırakıyordu.
 */
@Mixin(Gui.class)
public class TitleRedirectMixin {
    @ModifyVariable(method = "setScreen", at = @At("HEAD"), argsOnly = true)
    private Screen west$redirectTitle(Screen screen) {
        // Uzay menüsünden girilen dünyanın yüklemesi bitti: giriş sahnesi
        if (screen == null && SpaceScene.get().launching() && Minecraft.getInstance().gui.screen() instanceof LevelLoadingScreen
                && Minecraft.getInstance().level != null) {
            var c = WestHud.config;
            if (c != null && c.data.animations) return new CinemaHost(Cinema.arrival(c.data.cutsceneArrival));
            SpaceScene.get().reset();
        }
        // Dünya, uzay menüsü dışından (dünya oluşturma ekranı gibi) yükleniyor
        if (screen instanceof LevelLoadingScreen && Minecraft.getInstance().level == null) WestHud.safe("yeni gezegen", SpaceHome::freshWorld);
        if ((screen instanceof TitleScreen || screen instanceof JoinMultiplayerScreen && SpaceScene.get().returning()) && WestHud.config != null && WestHud.customTitle()) {
            try {
                Game263.refreshWorlds();
                return new WestHost(WestHud.home());
            } catch (Throwable t) {
                WestHud.LOG.warn("West ana menüsü açılamadı, Minecraft menüsü kullanılıyor: {}", t.toString());
            }
        }
        return screen;
    }
}
