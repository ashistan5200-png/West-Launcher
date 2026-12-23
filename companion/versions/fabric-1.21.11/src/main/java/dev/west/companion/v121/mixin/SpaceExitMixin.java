package dev.west.companion.v121.mixin;

import dev.west.hud.WestHud;
import dev.west.hud.space.SpaceScene;
import net.minecraft.client.Minecraft;
import net.minecraft.network.chat.Component;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

/** Tek oyunculu dünyadan çıkarken karakter uzaya yükselir. */
@Mixin(Minecraft.class)
public class SpaceExitMixin {
    @Inject(method = "disconnectFromWorld", at = @At("HEAD"))
    private void west$spaceExit(Component message, CallbackInfo ci) {
        var c = WestHud.config;
        if (c != null && c.data.spaceMenu && c.data.cutsceneExit && c.data.animations && WestHud.customTitle() && ((Minecraft) (Object) this).isLocalServer())
            SpaceScene.get().beginReturn();
    }
}
