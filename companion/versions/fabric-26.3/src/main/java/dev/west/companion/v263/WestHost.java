package dev.west.companion.v263;

import dev.west.hud.WestHud;
import dev.west.hud.screen.WestScreen;
import net.minecraft.client.gui.GuiGraphicsExtractor;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.screens.Screen;
import net.minecraft.client.input.CharacterEvent;
import net.minecraft.client.input.KeyEvent;
import net.minecraft.client.input.MouseButtonEvent;
import net.minecraft.network.chat.Component;

/** Sürümden bağımsız West ekranını 26.x Screen olarak taşır; olayları ona iletir. */
public final class WestHost extends Screen {
    private WestScreen inner;

    /** Şu an bir West ekranı açık mı (kare hızı sınırı için) */
    public static boolean isOpen() {
        return Minecraft.getInstance().gui.screen() instanceof WestHost;
    }
    private boolean modelDrag;

    public WestHost(WestScreen inner) {
        super(Component.literal("West"));
        this.inner = inner;
    }

    @Override
    public void extractRenderState(GuiGraphicsExtractor g, int mouseX, int mouseY, float delta) {
        WestHud.safe("screen", () -> inner.render(new Gfx263(g, d -> extractPanorama(g, d)), mouseX, mouseY, delta));
        WestScreen n = inner.next();
        if (n != null) inner = n;
    }

    /** 26.3'te harf olayları ancak ekran isteyince gelir; arama kutuları bunsuz yazı alamaz (ekran kapanınca oyun kendisi kapatır) */
    @Override
    protected void init() {
        minecraft.textInputManager().startTextInput(this);
    }

    /** Vanilla'nın karartma/bulanıklaştırma arka planı yerine kendi arka planımız çizilir. */
    @Override
    public void extractBackground(GuiGraphicsExtractor g, int mouseX, int mouseY, float delta) {}

    @Override
    public boolean mouseClicked(MouseButtonEvent e, boolean doubleClick) {
        var m = Gfx263.model;
        modelDrag = m != null && System.currentTimeMillis() - Gfx263.modelShown < 250 && m.isMouseOver(e.x(), e.y());
        if (modelDrag) {
            Gfx263.dragging = true;
            m.mouseClicked(e, doubleClick);
            return true;
        }
        WestHud.safe("click", () -> inner.mouseClicked(e.x(), e.y(), Input263.button(e.button())));
        return true;
    }

    @Override
    public boolean mouseReleased(MouseButtonEvent e) {
        if (modelDrag && Gfx263.model != null) Gfx263.model.mouseReleased(e);
        modelDrag = false;
        Gfx263.dragging = false;
        WestHud.safe("release", () -> inner.mouseReleased(e.x(), e.y(), Input263.button(e.button())));
        return true;
    }

    @Override
    public boolean mouseDragged(MouseButtonEvent e, double dx, double dy) {
        if (modelDrag && Gfx263.model != null) {
            Gfx263.model.mouseDragged(e, dx, dy);
            return true;
        }
        WestHud.safe("drag", () -> inner.mouseDragged(e.x(), e.y(), Input263.button(e.button())));
        return true;
    }

    @Override
    public boolean mouseScrolled(double x, double y, double h, double v) {
        WestHud.safe("scroll", () -> inner.mouseScrolled(x, y, v));
        return true;
    }

    @Override
    public boolean keyPressed(KeyEvent e) {
        int key = Input263.key(e.key());
        boolean[] used = { false };
        WestHud.safe("key", () -> used[0] = inner.keyPressed(key));
        if (used[0]) return true;
        // Esc ya da menü tuşu: bir geri git, yoksa kapat
        if (key == 256 || WestMod.MENU.matches(e)) {
            WestScreen next = inner.escape();
            if (next == null) onClose();
            else inner = next;
            return true;
        }
        return super.keyPressed(e);
    }

    @Override
    public boolean charTyped(CharacterEvent e) {
        int cp = e.codepoint();
        if (cp >= 32 && cp < 0xFFFF) WestHud.safe("char", () -> inner.charTyped((char) cp));
        return true;
    }

    /** İçteki West ekranı */
    public WestScreen inner() {
        return inner;
    }

    @Override
    public void onFilesDrop(java.util.List<java.nio.file.Path> paths) {
        java.util.List<String> out = new java.util.ArrayList<>();
        for (var p : paths) out.add(p.toAbsolutePath().toString());
        WestHud.safe("drop", () -> inner.filesDropped(out));
    }

    @Override
    public void removed() {
        WestHud.safe("removed", inner::removed);
    }

    @Override
    public boolean isPauseScreen() {
        return inner.pausesGame();
    }
}
