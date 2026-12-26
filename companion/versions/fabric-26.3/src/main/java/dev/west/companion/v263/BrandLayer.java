package dev.west.companion.v263;

import dev.west.hud.WestHud;
import dev.west.hud.screen.Brand;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.GuiGraphicsExtractor;
import net.minecraft.client.gui.components.AbstractWidget;
import net.minecraft.client.gui.narration.NarrationElementOutput;
import net.minecraft.client.input.MouseButtonEvent;
import net.minecraft.network.chat.Component;

/** Vanilla ana menünün sol üstünde West Client logosu; tıklanınca West ana menüsüne geçer */
final class BrandLayer extends AbstractWidget {
    private int[] box = { 0, 0, 0, 0 };

    BrandLayer(int w, int h) {
        super(0, 0, w, h, Component.literal("West Client"));
    }

    @Override
    protected void extractWidgetRenderState(GuiGraphicsExtractor g, int mx, int my, float delta) {
        WestHud.safe("vanilla-brand", () -> {
            Gfx263 gfx = new Gfx263(g);
            // Sol üst: vanilla'da sağ üstü sarı slogan kullanıyor
            int[] b = Brand.bounds(gfx, getWidth());
            int dx = 6 - b[0];
            box = new int[] { b[0] + dx, b[1], b[2], b[3] };
            gfx.push();
            gfx.translate(dx, 0);
            Brand.draw(gfx, getWidth(), isMouseOver(mx, my) ? 1f : 0.9f);
            gfx.pop();
        });
    }

    @Override
    public boolean mouseClicked(MouseButtonEvent e, boolean doubleClick) {
        if (Input263.button(e.button()) != 0 || !isMouseOver(e.x(), e.y())) return false;
        WestHud.config.data.customTitle = true;
        WestHud.save();
        Minecraft.getInstance().gui.setScreen(new WestHost(WestHud.home()));
        return true;
    }

    @Override
    public boolean isMouseOver(double x, double y) {
        return x >= box[0] && y >= box[1] && x < box[0] + box[2] && y < box[1] + box[3];
    }

    @Override
    protected void updateWidgetNarration(NarrationElementOutput out) {}
}
