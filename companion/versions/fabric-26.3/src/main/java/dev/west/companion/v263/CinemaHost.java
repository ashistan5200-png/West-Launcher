package dev.west.companion.v263;

import dev.west.hud.screen.Cinema;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.GuiGraphicsExtractor;
import net.minecraft.client.gui.screens.Screen;
import net.minecraft.client.input.KeyEvent;
import net.minecraft.client.input.MouseButtonEvent;
import net.minecraft.network.chat.Component;

/** Dünyaya giriş ve çıkış sahnelerinin ekranı: arayüz ve eldeki eşya gizlenir; yalnızca çıkarken oyun durur. */
public final class CinemaHost extends Screen {
    public final Cinema cinema;
    private boolean hidHud;

    public CinemaHost(Cinema cinema) {
        super(Component.literal("West"));
        this.cinema = cinema;
    }

    @Override
    protected void init() {
        var hud = Minecraft.getInstance().gui.hud;
        if (!hidHud && !hud.isHidden()) {
            hud.toggle();
            hidHud = true;
        }
    }

    @Override
    public void extractRenderState(GuiGraphicsExtractor g, int mouseX, int mouseY, float delta) {
        cinema.render(new Gfx263(g), mouseX, mouseY, delta);
    }

    @Override
    public void extractBackground(GuiGraphicsExtractor g, int mouseX, int mouseY, float delta) {}

    @Override
    public boolean keyPressed(KeyEvent event) {
        return cinema.keyPressed(Input263.key(event.key()));
    }

    @Override
    public boolean mouseClicked(MouseButtonEvent event, boolean twice) {
        cinema.mouseClicked(event.x(), event.y(), Input263.button(event.button()));
        return true;
    }

    @Override
    public void removed() {
        cinema.removed();
        if (hidHud && Minecraft.getInstance().gui.hud.isHidden()) Minecraft.getInstance().gui.hud.toggle();
        hidHud = false;
    }

    @Override
    public boolean isPauseScreen() {
        return cinema.leaving();
    }

    @Override
    public boolean shouldCloseOnEsc() {
        return false;
    }
}
