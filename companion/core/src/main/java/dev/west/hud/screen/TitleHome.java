package dev.west.hud.screen;

import dev.west.hud.Tr;
import dev.west.hud.WestHud;
import dev.west.hud.api.Game;
import dev.west.hud.api.Gfx;
import dev.west.hud.mods.ModBridge;
import dev.west.hud.ui.Icons;
import dev.west.hud.ui.Icons.Icon;
import dev.west.hud.ui.Rota;
import dev.west.hud.ui.Rota.Kind;
import dev.west.hud.ui.Theme;
import dev.west.hud.ui.Ui;

import java.util.List;

/**
 * West ana menüsü ("Rota"). Minecraft'ın panoraması arka planda kalır; solda launcher'ın kenar çubuğuyla aynı
 * dilde bir panel vardır:
 * <ol>
 *   <li>Birincil eylem: kaldığın dünyaya ya da sunucuya tek tıkla dön (yoksa yeni dünya oluştur)</li>
 *   <li>Gezinme: Oyna (tek/çok oyunculu) ve West (Mod Merkezi, West menüsü)</li>
 *   <li>Altta: ayarlar, dil, skin, tam ekran; oyuncu; çıkış</li>
 * </ol>
 * Sağ altta yüklüyse Essential / Flashback kısayolları. Kısa ekranlarda bölüm başlıkları ve sunucu satırı düşer.
 */
public final class TitleHome implements WestScreen {
    private static final String[] MODES = { Tr.t("Hayatta kalma"), Tr.t("Yaratıcı"), Tr.t("Macera"), Tr.t("İzleyici") };

    private final Ui ui = new Ui();
    private final Rota.Anim anim = new Rota.Anim();
    private final long opened = System.nanoTime();
    private List<Game.ServerInfo> servers;
    private int tick;
    private boolean compact;

    private final dev.west.hud.compat.ModCards cards = new dev.west.hud.compat.ModCards();

    @Override
    public void render(Gfx g, int mx, int my, float delta) {
        Theme t = WestHud.theme();
        float time = (System.nanoTime() - opened) / 1e9f;
        anim.frame();
        ui.begin(g, t, mx, my, time);
        ui.animate = WestHud.config.data.animations && !WestHud.config.data.performanceMode;
        Game game = WestHud.game;
        if (servers == null || ++tick % 240 == 0) servers = game.servers(4);
        List<Game.WorldInfo> worlds = game.worlds(1);
        int sw = g.width(), sh = g.height();

        g.panorama(delta);
        float in = ease(time * 3f);
        compact = sh < 270;

        // ── yerleşim: solda hizalı büyük satırlar (panorama sağda açık kalır), altta tam genişlikte çubuk ──
        int barH = compact ? 22 : 26;
        g.gradient(0, sh - barH - 18, sw, sh - barH, 0x00000000, 0x40000000);
        g.fill(0, sh - barH, sw, sh, 0xC00F0D26);
        g.fill(0, sh - barH, sw, sh - barH + 1, 0x22FFFFFF);

        int m0 = Rota.clamp(Math.round(sw * 0.07f), 14, 64);
        int colW = Rota.clamp(Math.round(sw * 0.3f), 170, 260);
        int rh = sh >= 300 ? 30 : sh >= 240 ? 24 : 20, gap = 4;
        ModBridge hub = ModBridge.INSTANCE;
        boolean hubOn = hub.available();
        if (hubOn) hub.ensureLoaded();
        int nRows = hubOn ? 5 : 4;
        int logoW = Rota.clamp(Math.round(sw * 0.26f), 110, 200), logoH = Math.round(logoW * 44f / 256f);
        int headH = logoH + 4 + 12 + (compact ? 6 : 12);
        int total = headH + nRows * rh + (nRows - 1) * gap;
        int top = Math.max(8, (sh - barH - total) / 2);
        int slide = Math.round((1 - in) * -16);
        int x = m0 + slide, y = top;

        if (!g.texture("minecraft:textures/gui/title/minecraft.png", x, y, logoW, logoH, 0, 0, 256, 44, 256, 64, Theme.alpha(0xFFFFFFFF, Math.round(255 * in)))) {
            g.textBold("MINECRAFT", x, y + 4, Rota.TEXT, true);
        }
        y += logoH + 4;
        String tag = Tr.t("West Client · {0} {1}", game.loaderName(), game.minecraftVersion());
        g.text(tag, x + 2, y + 1, Theme.alpha(0xFFFFFFFF, Math.round(230 * in)), true);
        y += 12 + (compact ? 6 : 12);

        Game.WorldInfo wo = worlds.isEmpty() ? null : worlds.get(0);
        boolean hasWorld = wo != null;
        String heroSub = hasWorld
                ? wo.name() + " · " + MODES[Math.max(0, Math.min(3, wo.mode()))] + " · " + ago(wo.lastPlayed())
                : Tr.t("İlk maceranı başlat");
        if (row(g, "play", Icon.PLAY, hasWorld ? Tr.t("Dünyaya gir") : Tr.t("Yeni dünya oluştur"), heroSub, x, y, colW, rh, true, false, in)) {
            game.click();
            if (hasWorld) game.joinWorld(wo.id());
            else game.open(Game.Target.CREATE_WORLD);
        }
        y += rh + gap;
        if (row(g, "sp", Icon.USER, Tr.t("Tek oyunculu"), Tr.t("Dünyalarını yönet"), x, y, colW, rh, false, false, in)) {
            game.click();
            game.open(Game.Target.SINGLEPLAYER);
        }
        y += rh + gap;
        Game.ServerInfo s = servers == null || servers.isEmpty() ? null : servers.get(0);
        String mpSub = Tr.t("Sunucular ve arkadaşlar");
        if (s != null) {
            Game.ServerStatus st = game.serverStatus(s.address());
            boolean up = st != null && st.state() == 1;
            mpSub = up ? s.name() + " · " + Tr.t("{0}/{1} çevrimiçi · {2} ms", st.online(), st.max(), st.ping()) : s.name();
        }
        if (row(g, "mp", Icon.USERS, Tr.t("Çok oyunculu"), mpSub, x, y, colW, rh, false, false, in)) {
            game.click();
            game.open(Game.Target.MULTIPLAYER);
        }
        y += rh + gap;
        if (hubOn) {
            if (row(g, "hub", Icon.BOX, Tr.t("Mod Merkezi"), Tr.t("Mod, paket ve gölgelendirici"), x, y, colW, rh, false, !hub.pending.isEmpty(), in)) {
                game.click();
                game.openModHub();
            }
            y += rh + gap;
        }
        if (row(g, "west", Icon.HUD, Tr.t("West menüsü"), Tr.t("HUD, modüller ve ayarlar"), x, y, colW, rh, false, false, in)) {
            game.click();
            game.openWestScreenPage(0);
        }

        // ── alt çubuk: solda ayarlar/dil/skin/tam ekran/klasik menü; sağda mod sayısı, oyuncu, çıkış ──
        Object[][] icons = {
            { Icon.GEAR, Tr.t("Ayarlar"), (Runnable) () -> game.open(Game.Target.OPTIONS) },
            { Icon.GLOBE, Tr.t("Dil"), (Runnable) () -> game.open(Game.Target.LANGUAGE) },
            { Icon.USER, Tr.t("Skin ayarları"), (Runnable) () -> game.open(Game.Target.WARDROBE) },
            { Icon.FULLSCREEN, Tr.t("Tam ekran"), (Runnable) game::toggleFullscreen },
            { Icon.BACK, Tr.t("Klasik Minecraft menüsü"), (Runnable) game::openVanillaTitle },
        };
        int by = sh - barH + (barH - 18) / 2;
        String tip = null;
        for (int i = 0; i < icons.length; i++) {
            int ix = m0 - 4 + i * 22;
            if (ui.hover(ix, by, 18, 18)) tip = (String) icons[i][1];
            if (Rota.iconButton(ui, anim, "i" + i, (Icon) icons[i][0], ix, by, 18, 0)) {
                game.click();
                ((Runnable) icons[i][2]).run();
            }
        }
        int qx = sw - 10 - 18;
        if (Rota.iconButton(ui, anim, "quit", Icon.EXIT, qx, by, 18, Rota.DANGER)) {
            game.click();
            game.open(Game.Target.QUIT);
        }
        if (ui.hover(qx, by, 18, 18)) tip = Tr.t("Oyundan çık");
        g.fill(qx - 5, sh - barH + 6, qx - 4, sh - 6, Rota.LINE);
        String mods = Tr.t("{0} mod yüklü", game.mods().size());
        String pn = ui.fit(game.playerName(), 90);
        int tw = Math.max(g.textBoldWidth(pn), Rota.smallWidth(g, mods));
        int tx = qx - 12 - tw;
        g.playerFace(tx - 20, sh - barH + (barH - 16) / 2, 16);
        g.textBold(pn, tx, sh - barH + (compact ? 3 : 4), Rota.TEXT, false);
        boolean mh = ui.hover(tx, sh - barH + (compact ? 12 : 14), Rota.smallWidth(g, mods) + 2, 10);
        Rota.small(g, mods, tx, sh - barH + (compact ? 12 : 15), mh ? Rota.TEXT : Rota.MUTED);
        if (ui.clicked(tx, sh - barH + (compact ? 12 : 14), Rota.smallWidth(g, mods) + 2, 10)) {
            game.click();
            game.openWestScreenPage(4);
        }
        if (tip != null) tooltip(g, tip, Math.max(4, Math.min(mx + 10, sw - g.textWidth(tip) - 16)), sh - barH - 16);

        brand(g, sw, in);

        // ── sağ alt: Essential / Flashback (çubuğun üstünde) ──
        cards.showHub = false;
        int cdw = Rota.clamp(Math.round(sw * 0.24f), 150, 210);
        cards.render(g, sw - cdw - 12, sh - barH - 10, cdw, mx, my, false);
        ui.end();
    }

    /** Büyük gezinme satırı: simge, başlık, alt başlık; üzerine gelince hafif kayar ve solda çizgi çıkar */
    private boolean row(Gfx g, String key, Icon icon, String title, String sub, int x, int y, int w, int h, boolean primary, boolean dot, float in) {
        boolean hv = ui.hover(x, y, w, h);
        float k = anim.get(key, hv);
        int acc = ui.t.accent | 0xFF000000;
        int off = Math.round(k * 3);
        x += off;
        w -= off;
        int br = Math.min(h / 2, Rota.RADIUS_SM);
        int fg, fg2;
        if (primary) {
            Ui.round(g, x - 1, y + 1, w + 2, h + 1, br + 1, Theme.alpha(acc, (int) (0x22 + 0x20 * k)));
            Ui.round(g, x, y, w, h, br, Theme.mix(acc, Theme.mix(acc, 0xFFFFFFFF, 0.14f), k));
            g.fill(x + br, y + 1, x + w - br, y + 2, 0x44FFFFFF);
            fg = ui.t.onAccent;
            fg2 = Theme.alpha(fg, 0xB0);
        } else {
            Ui.round(g, x, y, w, h, br, Theme.alpha(0xFF141230, 0xB0 + (int) (0x30 * k)));
            Ui.outline(g, x, y, w, h, br, Theme.mix(Rota.LINE, Rota.LINE_STRONG, k));
            if (k > 0.02f) Ui.round(g, x, y + 4, 2, h - 8, 1, Theme.alpha(acc, (int) (255 * k)));
            fg = Theme.mix(0xFFE6E2F5, Rota.TEXT, k);
            fg2 = Rota.MUTED;
        }
        int ic = Math.min(12, h - 10);
        Icons.draw(g, icon, x + 9, y + (h - ic) / 2, ic, fg);
        int tx = x + 9 + ic + 7, avail = w - (tx - x) - 18;
        boolean two = h >= 24;
        if (two) {
            g.textBold(ui.fit(title, avail), tx, y + 5, fg, false);
            Rota.smallFit(ui, sub, tx, y + h - 11, avail, fg2);
        } else {
            g.text(ui.fit(title, avail), tx, y + (h - 8) / 2, fg, false);
        }
        if (!primary) Icons.draw(g, Icon.CHEVRON_RIGHT, x + w - 14, y + (h - 8) / 2, 8, Theme.mix(Rota.FAINT, Rota.TEXT, k));
        if (dot) Ui.round(g, x + w - 24, y + (h - 5) / 2, 5, 5, 2, Rota.WARN);
        return ui.clicked(x - off, y, w + off, h);
    }

    /** Sağ üst köşe: West Client pusula işareti ve altında adı (manzaranın üstünde, gölgeli) */
    private void brand(Gfx g, int sw, float in) {
        Brand.draw(g, sw, in);
    }

    private void tooltip(Gfx g, String s, int x, int y) {
        g.nextLayer();
        int w = g.textWidth(s) + 10;
        Ui.round(g, x, y, w, 13, Rota.RADIUS_SM, 0xF0191640);
        Ui.outline(g, x, y, w, 13, Rota.RADIUS_SM, Rota.LINE_STRONG);
        g.text(s, x + 5, y + 3, Rota.TEXT, false);
    }

    private float ease(float x) {
        if (!ui.animate) return 1f;
        float c = Math.max(0f, Math.min(1f, x));
        return 1 - (float) Math.pow(1 - c, 3);
    }

    private static String ago(long ms) {
        long s = Math.max(0, (System.currentTimeMillis() - ms) / 1000);
        if (s < 60) return Tr.t("az önce");
        if (s < 3600) return Tr.t("{0} dk önce", s / 60);
        if (s < 86400) return Tr.t("{0} sa önce", s / 3600);
        return Tr.t("{0} gün önce", s / 86400);
    }

    @Override
    public void mouseClicked(double x, double y, int button) {
        if (button == 0 && cards.click(x, y)) return;
        ui.click((int) x, (int) y, button);
    }

    /** Başlık ekranında Esc hiçbir şey yapmaz (vanilla gibi) */
    @Override
    public WestScreen escape() {
        return this;
    }
}
