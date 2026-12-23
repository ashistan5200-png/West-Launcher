package dev.west.companion.v121.mixin;

import dev.west.companion.v121.CinemaHost;
import dev.west.hud.WestHud;
import net.minecraft.client.Camera;
import net.minecraft.client.Minecraft;
import net.minecraft.world.entity.Entity;
import net.minecraft.world.level.Level;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.Shadow;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

/** Yalnızca giriş ya da çıkış sahnesi açıkken kamerayı sahnenin gösterdiği yere koyar. */
@Mixin(Camera.class)
public abstract class SpaceCameraMixin {
    @Shadow protected abstract void setPosition(double x, double y, double z);

    @Shadow protected abstract void setRotation(float yaw, float pitch);

    @Inject(method = "setup", at = @At("TAIL"))
    private void west$arrival(Level level, Entity entity, boolean third, boolean mirrored, float partial, CallbackInfo ci) {
        if (!(Minecraft.getInstance().screen instanceof CinemaHost host)) return;
        WestHud.safe("sahne kamerası", () -> {
            var pose = host.cinema.advance();
            if (pose == null) return;
            setRotation(pose.yaw, pose.pitch);
            setPosition(pose.x, pose.y, pose.z);
        });
    }
}
