package dev.west.companion.v121;

import dev.west.hud.screen.Arrival;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.GuiGraphics;
import net.minecraft.client.gui.screens.Screen;
import net.minecraft.client.input.KeyEvent;
import net.minecraft.client.input.MouseButtonEvent;
import net.minecraft.network.chat.Component;

/** Dünyaya giriş sahnesinin ekranı: oyun durmaz, arayüz ve eldeki eşya gizlenir. */
public final class ArrivalHost extends Screen {
    public final Arrival arrival = new Arrival();
    private boolean hidHud;

    public ArrivalHost() {
        super(Component.literal("West"));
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
        arrival.render(new Gfx121(g), mouseX, mouseY, delta);
    }

    @Override
    public void renderBackground(GuiGraphics g, int mouseX, int mouseY, float delta) {}

    @Override
    public boolean keyPressed(KeyEvent event) {
        return arrival.keyPressed(event.key());
    }

    @Override
    public boolean mouseClicked(MouseButtonEvent event, boolean twice) {
        arrival.mouseClicked(event.x(), event.y(), event.button());
        return true;
    }

    @Override
    public void removed() {
        arrival.removed();
        if (hidHud) Minecraft.getInstance().options.hideGui = false;
        hidHud = false;
    }

    @Override
    public boolean isPauseScreen() {
        return false;
    }

    @Override
    public boolean shouldCloseOnEsc() {
        return false;
    }
}
