package dev.west.companion.v263.mixin;

import dev.west.hud.space.SpaceScene;
import net.minecraft.client.gui.screens.ConnectScreen;
import net.minecraft.client.gui.screens.Screen;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.ModifyArg;

/** Sunucuya bağlanırken durum yazısı gezegenin üstünde değil, "İptal" düğmesinin hemen üstünde durur. */
@Mixin(ConnectScreen.class)
public class SpaceConnectMixin {
    @ModifyArg(method = "extractRenderState", at = @At(value = "INVOKE", target = "Lnet/minecraft/client/gui/GuiGraphicsExtractor;centeredText(Lnet/minecraft/client/gui/Font;Lnet/minecraft/network/chat/Component;III)V"), index = 3, require = 0)
    private int west$statusBelow(int y) {
        return SpaceScene.get().launching() ? ((Screen) (Object) this).height / 4 + 116 : y;
    }
}
