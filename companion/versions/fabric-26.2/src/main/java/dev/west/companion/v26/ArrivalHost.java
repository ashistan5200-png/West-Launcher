package dev.west.companion.v26;

import dev.west.hud.screen.Arrival;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.GuiGraphicsExtractor;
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
        var hud = Minecraft.getInstance().gui.hud;
        if (!hidHud && !hud.isHidden()) {
            hud.toggle();
            hidHud = true;
        }
    }

    @Override
    public void extractRenderState(GuiGraphicsExtractor g, int mouseX, int mouseY, float delta) {
        arrival.render(new Gfx26(g), mouseX, mouseY, delta);
    }

    @Override
    public void extractBackground(GuiGraphicsExtractor g, int mouseX, int mouseY, float delta) {}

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
        if (hidHud && Minecraft.getInstance().gui.hud.isHidden()) Minecraft.getInstance().gui.hud.toggle();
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
