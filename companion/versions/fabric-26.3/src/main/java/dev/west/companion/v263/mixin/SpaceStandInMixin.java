package dev.west.companion.v263.mixin;

import dev.west.companion.v263.CinemaHost;
import net.minecraft.client.Minecraft;
import net.minecraft.client.renderer.culling.Frustum;
import net.minecraft.client.renderer.entity.EntityRenderDispatcher;
import net.minecraft.world.entity.Entity;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfoReturnable;

/** Giriş ve çıkış sahnesinde karakteri sahne çizer; oyunun kendi karakteri (F5'te, gövdeyi gösteren modlarda) yerde ikinci kez durmasın. */
@Mixin(EntityRenderDispatcher.class)
public class SpaceStandInMixin {
    @Inject(method = "shouldRender", at = @At("HEAD"), cancellable = true)
    private void west$standIn(Entity entity, Frustum frustum, double x, double y, double z, float extra, CallbackInfoReturnable<Boolean> cir) {
        if (entity == Minecraft.getInstance().player && Minecraft.getInstance().gui.screen() instanceof CinemaHost host && host.cinema.staged()) cir.setReturnValue(false);
    }
}
