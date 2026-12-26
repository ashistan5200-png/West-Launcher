package dev.west.companion.v263.mixin;

import com.mojang.renderpearl.api.pipeline.RenderPipeline;
import dev.west.companion.v263.Gfx263;
import dev.west.hud.WestHud;
import dev.west.hud.ui.Skin;
import net.minecraft.client.gui.GuiGraphicsExtractor;
import net.minecraft.client.gui.components.AbstractWidget;
import net.minecraft.client.gui.components.AbstractSliderButton;
import net.minecraft.resources.Identifier;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Redirect;

/** Vanilla AbstractSliderButton dokusunu West görünümüyle değiştirir (handle). */
@Mixin(AbstractSliderButton.class)
abstract class SliderHandleMixin {
    @Redirect(method = "extractWidgetRenderState", require = 0, at = @At(value = "INVOKE", ordinal = 1,
            target = "Lnet/minecraft/client/gui/GuiGraphicsExtractor;blitSprite(Lcom/mojang/renderpearl/api/pipeline/RenderPipeline;Lnet/minecraft/resources/Identifier;IIIII)V"))
    private void west$skin(GuiGraphicsExtractor g, RenderPipeline p, Identifier id, int x, int y, int w, int h, int color) {
        if (!Skin.on()) { g.blitSprite(p, id, x, y, w, h, color); return; }
        AbstractWidget self = (AbstractWidget) (Object) this;
        boolean[] done = {false};
        WestHud.safe("skin-handle", () -> { Skin.sliderHandle(new Gfx263(g), x, y, w, h, self.isHoveredOrFocused()); done[0] = true; });
        if (!done[0]) g.blitSprite(p, id, x, y, w, h, color);
    }
}
