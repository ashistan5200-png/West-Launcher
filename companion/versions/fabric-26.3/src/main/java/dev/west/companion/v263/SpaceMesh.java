package dev.west.companion.v263;

import com.mojang.renderpearl.api.pipeline.RenderPipeline;
import com.mojang.blaze3d.vertex.VertexConsumer;
import dev.west.hud.space.Mesh;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.GuiGraphicsExtractor;
import net.minecraft.client.gui.navigation.ScreenRectangle;
import net.minecraft.client.gui.render.TextureSetup;
import net.minecraft.client.renderer.RenderPipelines;
import net.minecraft.client.renderer.state.gui.GuiElementRenderState;
import net.minecraft.world.entity.player.PlayerSkin;

import java.util.List;
import java.util.function.Supplier;

/** Uzay sahnesinin dörtgenlerini GUI çizim listesine ekler; art arda aynı tür tek öğe olur (sıra korunur). */
final class SpaceMesh implements GuiElementRenderState {
    private static Supplier<PlayerSkin> skin;

    private final List<Mesh.Quad> quads;
    private final int from, to;
    private final RenderPipeline pipeline;
    private final TextureSetup texture;
    private final ScreenRectangle bounds;

    private SpaceMesh(List<Mesh.Quad> quads, int from, int to, RenderPipeline pipeline, TextureSetup texture, ScreenRectangle bounds) {
        this.quads = quads;
        this.from = from;
        this.to = to;
        this.pipeline = pipeline;
        this.texture = texture;
        this.bounds = bounds;
    }

    static PlayerSkin skin() {
        Minecraft mc = Minecraft.getInstance();
        if (skin == null) skin = mc.getSkinManager().createLookup(mc.getGameProfile(), false);
        return skin.get();
    }

    static void submit(GuiGraphicsExtractor g, List<Mesh.Quad> quads) {
        var tex = Minecraft.getInstance().getTextureManager().getTexture(skin().body().texturePath());
        TextureSetup skinTexture = TextureSetup.singleTexture(tex.getTextureView(), tex.getSampler());
        ScreenRectangle bounds = new ScreenRectangle(0, 0, g.guiWidth(), g.guiHeight());
        int start = 0;
        for (int i = 1; i <= quads.size(); i++) {
            if (i < quads.size() && quads.get(i).kind == quads.get(start).kind) continue;
            int kind = quads.get(start).kind;
            RenderPipeline p = kind == Mesh.SKIN ? RenderPipelines.GUI_TEXTURED : kind == Mesh.ADD ? RenderPipelines.GUI_TEXT_HIGHLIGHT : RenderPipelines.GUI;
            g.guiRenderState.addGuiElement(new SpaceMesh(quads, start, i, p, kind == Mesh.SKIN ? skinTexture : TextureSetup.noTexture(), bounds));
            start = i;
        }
    }

    @Override
    public void buildVertices(VertexConsumer out) {
        boolean textured = pipeline == RenderPipelines.GUI_TEXTURED;
        boolean additive = pipeline == RenderPipelines.GUI_TEXT_HIGHLIGHT;
        for (int i = from; i < to; i++) {
            Mesh.Quad q = quads.get(i);
            for (int v = 0; v < 4; v++) {
                VertexConsumer c = out.addVertex(q.xy[v * 2], q.xy[v * 2 + 1], 0);
                if (textured) c.setUv(q.uv[v * 2], q.uv[v * 2 + 1]);
                c.setColor(additive ? premultiply(q.color[v]) : q.color[v]);
            }
        }
    }

    /** Ekleyerek karışım alfayı yok sayar: renk baştan alfayla çarpılır */
    private static int premultiply(int argb) {
        int a = argb >>> 24;
        return 0xFF000000 | ((((argb >> 16) & 255) * a / 255) << 16) | ((((argb >> 8) & 255) * a / 255) << 8) | ((argb & 255) * a / 255);
    }

    @Override
    public RenderPipeline pipeline() { return pipeline; }

    @Override
    public TextureSetup textureSetup() { return texture; }

    @Override
    public ScreenRectangle scissorArea() { return null; }

    @Override
    public ScreenRectangle bounds() { return bounds; }
}
