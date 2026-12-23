package dev.west.companion.v121;

import dev.west.hud.screen.Cinema;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.GuiGraphics;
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
        var options = Minecraft.getInstance().options;
        if (!hidHud && !options.hideGui) {
            options.hideGui = true;
            hidHud = true;
        }
    }

    @Override
    public void render(GuiGraphics g, int mouseX, int mouseY, float delta) {
        cinema.render(new Gfx121(g), mouseX, mouseY, delta);
    }

    @Override
    public void renderBackground(GuiGraphics g, int mouseX, int mouseY, float delta) {}

    @Override
    public boolean keyPressed(KeyEvent event) {
        return cinema.keyPressed(event.key());
    }

    @Override
    public boolean mouseClicked(MouseButtonEvent event, boolean twice) {
        cinema.mouseClicked(event.x(), event.y(), event.button());
        return true;
    }

    @Override
    public void removed() {
        cinema.removed();
        if (hidHud) Minecraft.getInstance().options.hideGui = false;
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
