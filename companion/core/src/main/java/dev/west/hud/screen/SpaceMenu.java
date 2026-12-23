package dev.west.hud.screen;

import dev.west.hud.Tr;
import dev.west.hud.WestHud;
import dev.west.hud.api.Game;
import dev.west.hud.api.Gfx;
import dev.west.hud.compat.ModCards;
import dev.west.hud.mods.ModBridge;
import dev.west.hud.space.SpaceScene;
import dev.west.hud.ui.Icons;
import dev.west.hud.ui.Icons.Icon;
import dev.west.hud.ui.Rota;
import dev.west.hud.ui.Theme;
import dev.west.hud.ui.Ui;

import java.util.ArrayList;
import java.util.List;

/**
 * Uzay menüsünün ana sayfası. Kutu yok, sahne önde: solda logo, kaldığın dünya ve büyük yazılı seçenekler; altta iki
 * ince cam şerit. Tek turuncu düğme oyunu başlatır. Üzerine gelinen seçeneğe sahne de tepki verir. Klavyeyle de gezilir.
 */
final class SpaceMenu {
    private record Item(String key, Icon icon, String label, String detail, boolean dot, SpaceScene.Mode hint, Runnable run) {}

    private final SpaceHome home;
    private final Ui ui = new Ui();
    private final Rota.Anim anim = new Rota.Anim();
    private final ModCards cards = new ModCards();
    private final long opened = System.nanoTime();
    private List<Game.ServerInfo> servers;
    private int tick, picked = -1, count, lastX, lastY;
    private boolean enter, switched;
    private float arrived;

    SpaceMenu(SpaceHome home) { this.home = home; }

    boolean switched() { return switched; }

    /** Parçalar sırayla gelir: delay 0–.4 */
    private float part(float delay) { return Math.max(0, Math.min(1, (arrived - delay) / .6f)); }

    /** @param arrived menünün ne kadarı yerinde (0–1) */
    void render(Gfx g, int mx, int my, float arrived) {
        this.arrived = arrived;
        Game game = WestHud.game;
        int sw = g.width(), sh = g.height();
        boolean small = sh < 270, live = arrived > .97f;
        anim.frame();
        ui.begin(g, WestHud.theme(), mx, my, (System.nanoTime() - opened) / 1e9f);
        if (servers == null || ++tick % 240 == 0) servers = game.servers(30);
        if (mx != lastX || my != lastY) picked = -1;
        lastX = mx;
        lastY = my;

        // yazıların altına soldan yumuşak karanlık
        int fade = Math.round(sw * .52f), steps = Math.max(16, fade / 3);
        for (int i = 0; i < steps; i++) {
            float f = 1 - (float) i / steps;
            g.fill(fade * i / steps, 0, fade * (i + 1) / steps, sh, Theme.alpha(0xFF080616, Math.round(0xA8 * arrived * f * f)));
        }

        int m = Rota.clamp(Math.round(sw * .055f), 14, 64), w = Rota.clamp(Math.round(sw * .35f), 186, 300);
        int stripH = small ? 22 : 26, stripY = sh - stripH - (small ? 7 : 12);
        logo(g, game, m, small ? 12 : Math.round(sh * .075f), Rota.clamp(Math.round(sw * .27f), 130, 250));

        List<Item> items = items(game);
        count = items.size();
        float scale = small ? 1.25f : sh < 400 ? 1.5f : 1.75f;
        int row = Math.round(8 * scale) + (small ? 8 : 12), cardH = small ? 38 : 46, gap = small ? 6 : 12;
        int y = stripY - (small ? 8 : 16) - count * row - gap - cardH;
        resume(g, game, m, y, w, cardH);
        y += cardH + gap;

        SpaceScene.Mode hint = null;
        for (int i = 0; i < count; i++) if (item(g, items.get(i), i, m, y + i * row, w, row, scale)) hint = items.get(i).hint;
        SpaceScene.get().hint(live ? hint : null);

        strips(g, game, m, stripY, stripH, sw);
        cards.showHub = false;
        g.push();
        g.translate(0, (1 - part(.4f)) * 90);
        int cw = Rota.clamp(Math.round(sw * .22f), 150, 200);
        cards.render(g, sw - cw - m, stripY - 8, cw, mx, my, false);
        g.pop();
        enter = false;
        ui.end();
    }

    private void logo(Gfx g, Game game, int x, int y, int w) {
        float in = part(0);
        int a = Math.round(255 * in), h = Math.round(w * 44f / 256f);
        if (a < 6) return;
        g.push();
        g.translate(0, (1 - in) * -26);
        if (!g.texture("minecraft:textures/gui/title/minecraft.png", x, y, w, h, 0, 0, 256, 44, 256, 64, Theme.alpha(0xFFFFFFFF, a))) g.textBold("MINECRAFT", x, y + 4, Rota.TEXT, true);
        int ty = y + h + 5;
        if (!g.texture("west_companion:textures/gui/west_mark.png", x + 1, ty - 2, 13, 13, 0, 0, 256, 256, 256, 256, Theme.alpha(0xFFFFFFFF, a)))
            Icons.draw(g, Icon.LOGO, x + 1, ty - 2, 13, Theme.alpha(ui.t.accent, a));
        g.textBold("West Client", x + 19, ty, Theme.alpha(Rota.TEXT, a), true);
        g.text(game.minecraftVersion(), x + 25 + g.textBoldWidth("West Client"), ty, Theme.alpha(Rota.MUTED, a), true);
        g.pop();
    }

    /** Kaldığın dünya: resmi, adı ve ekrandaki tek turuncu düğme. Kartın her yeri tıklanır. */
    private void resume(Gfx g, Game game, int x, int y, int w, int h) {
        float in = part(.08f);
        if (in <= 0) return;
        List<Game.WorldInfo> worlds = game.worlds(1);
        Game.WorldInfo world = worlds.isEmpty() ? null : worlds.get(0);
        boolean hv = ui.hover(x, y, w, h) || picked == 0;
        float k = anim.get("resume", hv);
        int acc = ui.t.accent | 0xFF000000, r = Math.min(16, h / 2);
        g.push();
        g.translate(-(1 - in) * (x + w + 20), 0);
        Ui.round(g, x - 2, y, w + 4, h + 4, r + 2, Theme.alpha(acc, Math.round(0x10 + 0x22 * k)));
        Ui.round(g, x, y, w, h, r, Theme.mix(0xC4130F30, 0xDC1D1846, k));
        Ui.outline(g, x, y, w, h, r, Theme.mix(0x30FFFFFF, Theme.alpha(acc, 0xB0), k));
        int pad = (h - Math.min(32, h - 12)) / 2, s = h - 2 * pad, ix = x + pad + 1, iy = y + pad;
        String name, sub;
        if (world != null) {
            if (!g.worldIcon(world.id(), world.iconPath(), ix, iy, s)) tileIcon(g, Icon.WORLD, ix, iy, s);
            name = world.name();
            sub = SpaceHome.mode(world.mode()) + (world.hardcore() ? " · " + Tr.t("Zorlu") : "") + " · " + TitleHome.ago(world.lastPlayed());
        } else {
            tileIcon(g, Icon.PLUS, ix, iy, s);
            name = Tr.t("Henüz dünya yok");
            sub = Tr.t("İlk maceranı başlat");
        }
        int d = Math.min(28, h - 14), bx = x + w - d - (h - d) / 2, by = y + (h - d) / 2, tx = ix + s + 9, room = bx - tx - 8;
        // düğme üzerine gelince nefes alır gibi genişler
        int grow = Math.round(2 * k);
        Ui.round(g, bx - 3 - grow, by - 3 - grow, d + 6 + 2 * grow, d + 6 + 2 * grow, d / 2 + 3 + grow, Theme.alpha(acc, Math.round(0x22 + 0x30 * k)));
        Ui.round(g, bx, by, d, d, d / 2, Theme.mix(acc, 0xFFFFFFFF, .16f * k));
        int p = d * 11 / 28;
        Icons.draw(g, world != null ? Icon.PLAY : Icon.PLUS, bx + (d - p) / 2 + (world != null ? 1 : 0), by + (d - p) / 2, p, ui.t.onAccent);
        boolean three = h >= 44;
        int ty = y + (three ? 8 : 9);
        if (three) {
            Rota.small(g, Tr.t("Kaldığın yerden"), tx, ty, Theme.mix(0xFFFFB48A, 0xFFFFD0B0, k));
            ty += 10;
        }
        g.textBold(ui.fit(name, room), tx, ty, Rota.TEXT, false);
        Rota.smallFit(ui, sub, tx, ty + 11, room, Rota.MUTED);
        g.pop();
        if (ui.clicked(x, y, w, h) || enter && picked == 0) {
            game.click();
            if (world != null) home.play(world);
            else game.open(Game.Target.CREATE_WORLD);
        }
    }

    private static void tileIcon(Gfx g, Icon icon, int x, int y, int s) {
        Ui.round(g, x, y, s, s, Rota.RADIUS_SM, 0xFF2A2660);
        Icons.draw(g, icon, x + (s - 12) / 2, y + (s - 12) / 2, 12, Rota.MUTED);
    }

    private List<Item> items(Game game) {
        List<Item> l = new ArrayList<>();
        int worlds = game.worlds(30).size(), n = servers.size();
        l.add(new Item("sp", Icon.USER, Tr.t("Tek oyunculu"), worlds == 0 ? Tr.t("Henüz dünya yok") : Tr.t("{0} dünya", worlds), false, SpaceScene.Mode.WORLDS, home::singleplayer));
        l.add(new Item("mp", Icon.USERS, Tr.t("Çok oyunculu"), n == 0 ? Tr.t("Henüz sunucu yok") : Tr.t("{0} sunucu", n), false, SpaceScene.Mode.SERVERS, home::multiplayer));
        ModBridge hub = ModBridge.INSTANCE;
        if (hub.available()) {
            hub.ensureLoaded();
            l.add(new Item("hub", Icon.BOX, Tr.t("Mod Merkezi"), Tr.t("{0} mod yüklü", game.mods().size()), !hub.pending.isEmpty(), null, game::openModHub));
        }
        l.add(new Item("west", Icon.HUD, Tr.t("West menüsü"), "", false, null, () -> game.openWestScreenPage(0)));
        return l;
    }

    /** Büyük yazılı seçenek; üzerine gelince ışık soldan süzülür, yazı kayar, ayrıntısı belirir */
    private boolean item(Gfx g, Item it, int i, int x, int y, int w, int h, float scale) {
        float in = part(.14f + .055f * i);
        boolean hv = ui.hover(x - 8, y, w + 8, h) || picked == i + 1;
        float k = anim.get(it.key, hv);
        if (in <= 0) return false;
        int acc = ui.t.accent | 0xFF000000;
        g.push();
        g.translate(-(1 - in) * (x + w + 20), 0);
        if (k > .01f) {
            int reach = Math.round(w * (.35f + .65f * k)), steps = 28;
            for (int s = 0; s < steps; s++) {
                float f = 1 - (float) s / steps;
                g.fill(x - 8 + reach * s / steps, y + 1, x - 8 + reach * (s + 1) / steps, y + h - 1, Theme.alpha(acc, Math.round(0x46 * k * f * f)));
            }
            int bar = Math.round((h - 6) * k);
            Ui.round(g, x - 9, y + (h - bar) / 2, 3, Math.max(3, bar), 1, acc);
        }
        int is = Math.round(8 * scale), shift = Math.round(7 * k);
        Icons.draw(g, it.icon, x + shift, y + (h - is) / 2, is, Theme.mix(0xFFB9B2DC, acc, k));
        int tx = x + shift + is + 9;
        g.push();
        g.translate(tx, y + (h - 8 * scale) / 2f);
        g.scale(scale);
        g.textBold(it.label, 0, 0, Theme.mix(0xFFE9E5F8, 0xFFFFFFFF, k), true);
        g.pop();
        int end = tx + Math.round(g.textBoldWidth(it.label) * scale);
        if (it.dot) Ui.round(g, end + 5, y + h / 2 - 5, 5, 5, 2, Rota.WARN);
        if (k > .05f && !it.detail.isEmpty() && end + 14 + Rota.smallWidth(g, it.detail) < x + w + 40)
            Rota.small(g, it.detail, end + 12 + Math.round((1 - k) * -6), y + (h - 6) / 2, Theme.alpha(0xFFD9D3F0, Math.round(255 * k)));
        g.pop();
        if (ui.clicked(x - 8, y, w + 8, h) || enter && picked == i + 1) {
            WestHud.game.click();
            it.run.run();
        }
        return hv;
    }

    /** Altta iki cam şerit: solda küçük araçlar, sağda oyuncu ve çıkış */
    private void strips(Gfx g, Game game, int x, int y, int h, int sw) {
        float in = part(.4f);
        if (in <= 0) return;
        g.push();
        g.translate(0, (1 - in) * (h + 20));
        Object[][] icons = {
            { Icon.GEAR, Tr.t("Ayarlar"), (Runnable) () -> game.open(Game.Target.OPTIONS) },
            { Icon.GLOBE, Tr.t("Dil"), (Runnable) () -> game.open(Game.Target.LANGUAGE) },
            { Icon.USER, Tr.t("Skin ayarları"), (Runnable) () -> game.open(Game.Target.WARDROBE) },
            { Icon.FULLSCREEN, Tr.t("Tam ekran"), (Runnable) game::toggleFullscreen },
            { Icon.HUD, Tr.t("Sade ana sayfaya geç"), (Runnable) this::plain },
            { Icon.BACK, Tr.t("Klasik Minecraft menüsü"), (Runnable) game::openVanillaTitle },
        };
        int b = h - 6, pitch = b + 4;
        String tip = null;
        int tipX = 0;
        glass(g, x - 4, y, icons.length * pitch + 2, h);
        for (int i = 0; i < icons.length; i++) {
            int bx = x - 1 + i * pitch;
            if (ui.hover(bx, y + 3, b, b)) { tip = (String) icons[i][1]; tipX = bx; }
            if (Rota.iconButton(ui, anim, "i" + i, (Icon) icons[i][0], bx, y + 3, b, 0)) {
                game.click();
                ((Runnable) icons[i][2]).run();
            }
        }
        String who = ui.fit(game.playerName(), 90);
        int nw = g.textBoldWidth(who), face = h - 10, right = sw - x + 4, w = 5 + face + 7 + nw + 8 + b + 3, px = right - w;
        glass(g, px, y, w, h);
        g.playerFace(px + 5, y + 5, face);
        g.textBold(who, px + 5 + face + 7, y + (h - 8) / 2, Rota.TEXT, false);
        int qx = right - b - 3;
        if (ui.hover(qx, y + 3, b, b)) { tip = Tr.t("Oyundan çık"); tipX = qx; }
        if (Rota.iconButton(ui, anim, "quit", Icon.EXIT, qx, y + 3, b, Rota.DANGER)) {
            game.click();
            game.open(Game.Target.QUIT);
        }
        if (tip != null) {
            int tw = g.textWidth(tip) + 12, at = Rota.clamp(tipX, 4, sw - tw - 4);
            g.nextLayer();
            Ui.round(g, at, y - 18, tw, 14, 7, 0xF0191640);
            Ui.outline(g, at, y - 18, tw, 14, 7, Rota.LINE_STRONG);
            g.text(tip, at + 6, y - 15, Rota.TEXT, false);
        }
        g.pop();
    }

    private static void glass(Gfx g, int x, int y, int w, int h) {
        Ui.round(g, x, y, w, h, h / 2, 0xA8100D28);
        Ui.outline(g, x, y, w, h, h / 2, 0x24FFFFFF);
    }

    private void plain() {
        WestHud.config.data.spaceMenu = false;
        WestHud.save();
        switched = true;
    }

    void mouseClicked(double x, double y, int button) {
        if (button == 0 && cards.click(x, y)) return;
        ui.click((int) x, (int) y, button);
    }

    /** Ok tuşları ve Enter: 0 kaldığın dünya, sonrası seçenekler */
    boolean keyPressed(int key) {
        if (key == 264 || key == 265) {
            picked = picked < 0 ? (key == 264 ? 0 : count) : Math.floorMod(picked + (key == 264 ? 1 : -1), count + 1);
            WestHud.game.click();
            return true;
        }
        if ((key == 257 || key == 335) && picked >= 0) return enter = true;
        return false;
    }
}
