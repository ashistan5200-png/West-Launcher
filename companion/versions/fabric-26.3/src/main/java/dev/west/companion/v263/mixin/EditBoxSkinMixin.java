package dev.west.companion.v263.mixin;

import com.mojang.renderpearl.api.pipeline.RenderPipeline;
import dev.west.companion.v263.Gfx263;
import dev.west.hud.WestHud;
import dev.west.hud.ui.Skin;
import net.minecraft.client.gui.GuiGraphicsExtractor;
import net.minecraft.client.gui.components.AbstractWidget;
import net.minecraft.client.gui.components.EditBox;
import net.minecraft.resources.Identifier;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Redirect;

/** Vanilla EditBox dokusunu West görünümüyle değiştirir (field). */
@Mixin(EditBox.class)
abstract class EditBoxSkinMixin {
    @Redirect(method = "extractWidgetRenderState", require = 0, at = @At(value = "INVOKE", ordinal = 0,
            target = "Lnet/minecraft/client/gui/GuiGraphicsExtractor;blitSprite(Lcom/mojang/renderpearl/api/pipeline/RenderPipeline;Lnet/minecraft/resources/Identifier;IIII)V"))
    private void west$skin(GuiGraphicsExtractor g, RenderPipeline p, Identifier id, int x, int y, int w, int h) {
        if (!Skin.on()) { g.blitSprite(p, id, x, y, w, h); return; }
        AbstractWidget self = (AbstractWidget) (Object) this;
        boolean[] done = {false};
        WestHud.safe("skin-field", () -> { Skin.field(new Gfx263(g), x, y, w, h, self.isFocused()); done[0] = true; });
        if (!done[0]) g.blitSprite(p, id, x, y, w, h);
    }
}
