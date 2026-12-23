package dev.west.companion.v121.mixin;

import dev.west.companion.v121.ArrivalHost;
import dev.west.companion.v121.Game121;
import dev.west.companion.v121.WestHost;
import dev.west.hud.WestHud;
import dev.west.hud.space.SpaceScene;
import net.minecraft.client.gui.screens.LevelLoadingScreen;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.screens.Screen;
import net.minecraft.client.gui.screens.TitleScreen;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.ModifyVariable;

/**
 * Minecraft'ın başlık ekranı hiç açılmadan West ana menüsü açılır. Önceden başlık ekranı bir kare açılıp sonra
 * değiştiriliyordu; Essential gibi modlar o kısa anda kendi parçalarını (arkadaş listesi vb.) ekleyip menünün
 * üstünde bırakıyordu.
 */
@Mixin(Minecraft.class)
public class TitleRedirectMixin {
    @ModifyVariable(method = "setScreen", at = @At("HEAD"), argsOnly = true)
    private Screen west$redirectTitle(Screen screen) {
        // Uzay menüsünden girilen dünyanın yüklemesi bitti: giriş sahnesi
        if (screen == null && SpaceScene.get().launching() && Minecraft.getInstance().screen instanceof LevelLoadingScreen
                && Minecraft.getInstance().level != null) {
            SpaceScene.get().reset();
            var c = WestHud.config;
            if (c != null && c.data.cutsceneArrival && c.data.animations) return new ArrivalHost();
        }
        if (screen instanceof TitleScreen && WestHud.config != null && WestHud.customTitle()) {
            try {
                Game121.refreshWorlds();
                return new WestHost(WestHud.home());
            } catch (Throwable t) {
                WestHud.LOG.warn("West ana menüsü açılamadı, Minecraft menüsü kullanılıyor: {}", t.toString());
            }
        }
        return screen;
    }
}
