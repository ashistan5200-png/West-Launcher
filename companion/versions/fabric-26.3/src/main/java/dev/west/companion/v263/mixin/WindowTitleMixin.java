package dev.west.companion.v263.mixin;

import net.minecraft.client.Minecraft;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfoReturnable;

/**
 * Pencere başlığı: "Minecraft* 26.2 - Multiplayer (3rd-party Server)" yerine
 * "Minecraft West Client 26.2-Fabric - Multiplayer (3rd-party Server)".
 */
@Mixin(Minecraft.class)
public class WindowTitleMixin {
    @Inject(method = "createTitle", at = @At("RETURN"), cancellable = true, require = 0)
    private void west$title(CallbackInfoReturnable<String> cir) {
        try {
            String s = cir.getReturnValue();
            if (s == null || !s.startsWith("Minecraft")) return;
            String rest = s.substring("Minecraft".length());
            if (rest.startsWith("*")) rest = rest.substring(1);
            rest = rest.stripLeading();
            int sp = rest.indexOf(' ');
            String version = sp < 0 ? rest : rest.substring(0, sp);
            String tail = sp < 0 ? "" : rest.substring(sp);
            if (version.isEmpty()) return;
            cir.setReturnValue("Minecraft West Client " + version + "-Fabric" + tail);
        } catch (Throwable ignored) {
        }
    }
}
