package dev.west.companion.v121.mixin;

import dev.west.companion.v121.Splash;
import dev.west.hud.WestHud;
import net.minecraft.client.gui.GuiGraphics;
import net.minecraft.client.gui.screens.LoadingOverlay;
import net.minecraft.util.Util;
import org.spongepowered.asm.mixin.Final;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.Shadow;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.Redirect;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;
import com.mojang.blaze3d.pipeline.RenderPipeline;
import com.mojang.blaze3d.systems.CommandEncoder;
import com.mojang.blaze3d.textures.GpuTexture;
import net.minecraft.resources.Identifier;

/**
 * Mojang yükleme ekranı yerine West açılış ekranı. Vanilla'nın kendi zemini, logosu ve ilerleme
 * çubuğu hiç çizilmez (yoksa sonda West ekranı saydamlaşırken altından Mojang logosu görünüyordu);
 * zamanlama, kaynak yükleme ve kapanış vanilla'da kalır.
 */
@Mixin(LoadingOverlay.class)
abstract class LoadingSkinMixin {
    @Shadow private float currentProgress;
    @Shadow private long fadeOutStart;
    @Shadow private long fadeInStart;
    @Shadow @Final private boolean fadeIn;

    @Redirect(method = "render", at = @At(value = "INVOKE", target = "Lnet/minecraft/client/gui/GuiGraphics;fill(IIIII)V"), require = 0)
    private void west$noFill(GuiGraphics g, int x0, int y0, int x1, int y1, int color) {}

    @Redirect(method = "render", at = @At(value = "INVOKE", target = "Lnet/minecraft/client/gui/GuiGraphics;blit(Lcom/mojang/blaze3d/pipeline/RenderPipeline;Lnet/minecraft/resources/Identifier;IIFFIIIIIII)V"), require = 0)
    private void west$noLogo(GuiGraphics g, RenderPipeline p, Identifier id, int x, int y, float u, float v, int w, int h, int uw, int vh, int tw, int th, int color) {}

    @Inject(method = "drawProgressBar", at = @At("HEAD"), cancellable = true, require = 0)
    private void west$noBar(CallbackInfo ci) {
        ci.cancel();
    }

    /** Pencerenin temizlenme rengi Mojang kırmızısı değil, West zemini */
    @Redirect(method = "render", at = @At(value = "INVOKE", target = "Lcom/mojang/blaze3d/systems/CommandEncoder;clearColorTexture(Lcom/mojang/blaze3d/textures/GpuTexture;I)V"), require = 0)
    private void west$clear(CommandEncoder enc, GpuTexture tex, int color) {
        enc.clearColorTexture(tex, 0xFF0E1016);
    }

    @Inject(method = "render", at = @At("TAIL"), require = 0)
    private void west$splash(GuiGraphics g, int mx, int my, float delta, CallbackInfo ci) {
        long now = Util.getMillis();
        float out = fadeOutStart > -1 ? (now - fadeOutStart) / 1000f : -1;
        float in = fadeInStart > -1 ? (now - fadeInStart) / 500f : 0;
        float alpha = out >= 1 ? 1 - Math.min(1, out - 1) : fadeIn ? Math.max(0, Math.min(1, in)) : 1;
        float p = currentProgress;
        WestHud.safe("splash", () -> Splash.draw(g, alpha, p));
    }
}
