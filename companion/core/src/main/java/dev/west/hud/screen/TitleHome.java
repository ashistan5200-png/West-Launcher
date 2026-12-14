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

    private int cardH() {
        return compact ? 52 : 58;
    }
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
        boolean roomy = sh >= 300;
        compact = sh < 270;
        boolean hasServer = roomy && servers != null && !servers.isEmpty();

        // ── yerleşim: ortada tek sütun (logo, "kaldığın yerden" kartı, iki sıra gezinme), altta dock ──
        int cw = Rota.clamp(Math.round(sw * 0.4f), 210, 300);
        int pad = compact ? 8 : 12, inner = cw - pad * 2;
        int logoW = compact ? Rota.clamp(Math.round(sw * 0.28f), 100, 160) : Rota.clamp(Math.round(sw * 0.36f), 150, 250), logoH = Math.round(logoW * 44f / 256f);
        int contH = (roomy ? 11 : 0) + cardH() + (hasServer ? 4 + 26 : 0);
        int rowH = compact ? 18 : 22, gap = compact ? 4 : 6;
        int panelH = pad * 2 + contH + (compact ? 6 : 10) + rowH * 2 + gap;
        int tagH = compact ? 0 : 12;
        int total = logoH + 4 + tagH + (compact ? 6 : 10) + panelH;
        int dockH = compact ? 22 : 26, dockY = sh - (compact ? 6 : 12) - dockH;
        int top = Math.max(8, Math.min((sh - total) / 2 - Math.round(sh * 0.02f), dockY - 8 - total));
        int lift = Math.round((1 - in) * 14);

        int cx = sw / 2;
        int y = top + lift;
        int lx = cx - logoW / 2;
        if (!g.texture("minecraft:textures/gui/title/minecraft.png", lx, y, logoW, logoH, 0, 0, 256, 44, 256, 64, Theme.alpha(0xFFFFFFFF, Math.round(255 * in)))) {
            g.textBold("MINECRAFT", cx - g.textBoldWidth("MINECRAFT") / 2, y + 4, Rota.TEXT, true);
        }
        y += logoH + 4;
        if (!compact) {
            String tag = Tr.t("West Client · {0} {1}", game.loaderName(), game.minecraftVersion());
            g.text(tag, cx - g.textWidth(tag) / 2, y + 1, Theme.alpha(0xFFFFFFFF, Math.round(230 * in)), true);
        }
        y += tagH + (compact ? 6 : 10);

        // ── cam panel ──
        int px = cx - cw / 2;
        Ui.round(g, px - 1, y + 2, cw + 2, panelH + 1, Rota.RADIUS + 4, 0x30000000);
        Ui.round(g, px, y, cw, panelH, Rota.RADIUS + 3, Rota.PANEL);
        Ui.outline(g, px, y, cw, panelH, Rota.RADIUS + 3, Rota.LINE_STRONG);
        g.fill(px + Rota.RADIUS + 3, y + 1, px + cw - Rota.RADIUS - 3, y + 2, 0x18FFFFFF);
        int x = px + pad, yy = y + pad;
        yy = continueBlock(g, game, worlds, x, yy, inner, roomy);
        yy += compact ? 6 : 10;
        int half = (inner - gap) / 2;
        if (Rota.button(ui, anim, "sp", Tr.t("Tek oyunculu"), Icon.USER, Kind.GHOST, x, yy, half, rowH, true)) {
            game.click();
            game.open(Game.Target.SINGLEPLAYER);
        }
        if (Rota.button(ui, anim, "mp", Tr.t("Çok oyunculu"), Icon.USERS, Kind.GHOST, x + half + gap, yy, half, rowH, true)) {
            game.click();
            game.open(Game.Target.MULTIPLAYER);
        }
        yy += rowH + gap;
        ModBridge hub = ModBridge.INSTANCE;
        boolean hubOn = hub.available();
        if (hubOn) hub.ensureLoaded();
        if (hubOn) {
            if (Rota.button(ui, anim, "hub", Tr.t("Mod Merkezi"), Icon.BOX, Kind.QUIET, x, yy, half, rowH, true)) {
                game.click();
                game.openModHub();
            }
            if (!hub.pending.isEmpty()) Ui.round(g, x + half - 9, yy + 8, 5, 5, 2, Rota.WARN);
        }
        int wx = hubOn ? x + half + gap : x, ww = hubOn ? half : inner;
        if (Rota.button(ui, anim, "west", Tr.t("West menüsü"), Icon.HUD, Kind.QUIET, wx, yy, ww, rowH, true)) {
            game.click();
            game.openWestScreenPage(0);
        }

        // ── alt dock: ayarlar, dil, skin, tam ekran, klasik menü | çıkış ──
        Object[][] icons = {
            { Icon.GEAR, Tr.t("Ayarlar"), (Runnable) () -> game.open(Game.Target.OPTIONS) },
            { Icon.GLOBE, Tr.t("Dil"), (Runnable) () -> game.open(Game.Target.LANGUAGE) },
            { Icon.USER, Tr.t("Skin ayarları"), (Runnable) () -> game.open(Game.Target.WARDROBE) },
            { Icon.FULLSCREEN, Tr.t("Tam ekran"), (Runnable) game::toggleFullscreen },
            { Icon.BACK, Tr.t("Klasik Minecraft menüsü"), (Runnable) game::openVanillaTitle },
        };
        int step = 22, dw = icons.length * step + 8 + 18 + 12;
        int dx = cx - dw / 2, dy = dockY + Math.round((1 - in) * 20);
        int ib = (dockH - 18) / 2;
        Ui.round(g, dx, dy, dw, dockH, dockH / 2, Rota.PANEL);
        Ui.outline(g, dx, dy, dw, dockH, dockH / 2, Rota.LINE_STRONG);
        String tip = null;
        for (int i = 0; i < icons.length; i++) {
            int ix = dx + 8 + i * step;
            if (ui.hover(ix, dy + ib, 18, 18)) tip = (String) icons[i][1];
            if (Rota.iconButton(ui, anim, "i" + i, (Icon) icons[i][0], ix, dy + ib, 18, 0)) {
                game.click();
                ((Runnable) icons[i][2]).run();
            }
        }
        int qx = dx + dw - 8 - 18;
        g.fill(qx - 5, dy + 7, qx - 4, dy + dockH - 7, Rota.LINE);
        if (Rota.iconButton(ui, anim, "quit", Icon.EXIT, qx, dy + ib, 18, Rota.DANGER)) {
            game.click();
            game.open(Game.Target.QUIT);
        }
        if (ui.hover(qx, dy + ib, 18, 18)) tip = Tr.t("Oyundan çık");

        // ── sol alt: oyuncu ve mod sayısı (mod sayısına tıklayınca West menüsü → Yüklü modlar) ──
        String pn = ui.fit(game.playerName(), Math.max(40, dx - 12 - 56));
        String mods = Tr.t("{0} mod yüklü", game.mods().size());
        int chipW = 34 + Math.max(g.textBoldWidth(pn), Rota.smallWidth(g, mods)) + 10, ph = 26, py = sh - (compact ? 6 : 12) - ph;
        Ui.round(g, 8, py, chipW, ph, ph / 2, Rota.PANEL);
        Ui.outline(g, 8, py, chipW, ph, ph / 2, Rota.LINE_STRONG);
        g.playerFace(14, py + 5, 16);
        g.textBold(pn, 36, py + 4, Rota.TEXT, false);
        boolean mh = ui.hover(36, py + 14, Rota.smallWidth(g, mods) + 2, 10);
        Rota.small(g, mods, 36, py + 15, mh ? Rota.TEXT : Rota.MUTED);
        if (ui.clicked(36, py + 14, Rota.smallWidth(g, mods) + 2, 10)) {
            game.click();
            game.openWestScreenPage(4);
        }
        if (tip != null) tooltip(g, tip, Math.max(4, Math.min(mx + 10, sw - g.textWidth(tip) - 16)), my - 18);

        brand(g, sw, in);

        // ── sağ alt: Essential / Flashback ──
        cards.showHub = false;
        int cdw = Rota.clamp(Math.round(sw * 0.24f), 150, 210);
        cards.render(g, sw - cdw - 12, sh - 12, cdw, mx, my, false);
        ui.end();
    }

    /** Kaldığın dünya (birincil düğmeyle) ve varsa son sunucu; bloğun altını döner */
    private int continueBlock(Gfx g, Game game, List<Game.WorldInfo> worlds, int x, int y, int w, boolean roomy) {
        Game.WorldInfo wo = worlds.isEmpty() ? null : worlds.get(0);
        if (roomy) {
            Rota.section(g, Tr.t("Kaldığın yerden"), x + 2, y);
            y += 11;
        }
        int h = cardH();
        boolean hv = ui.hover(x, y, w, h);
        Rota.card(g, x, y, w, h, anim.get("cont", hv));
        if (wo != null) {
            if (!g.worldIcon(wo.id(), wo.iconPath(), x + 6, y + 6, 20)) {
                Ui.round(g, x + 6, y + 6, 20, 20, Rota.RADIUS_SM, 0xFF2A2660);
                Icons.draw(g, Icon.WORLD, x + 11, y + 11, 10, Rota.MUTED);
            }
            g.textBold(ui.fit(wo.name(), w - 40), x + 32, y + 7, Rota.TEXT, false);
            String sub = MODES[Math.max(0, Math.min(3, wo.mode()))] + (wo.hardcore() ? " · " + Tr.t("Zorlu") : "") + " · " + ago(wo.lastPlayed());
            Rota.smallFit(ui, sub, x + 32, y + 18, w - 40, Rota.MUTED);
            if (Rota.button(ui, anim, "play", Tr.t("Dünyaya gir"), Icon.PLAY, Kind.PRIMARY, x + 6, y + h - 22, w - 12, 16, true)) {
                game.click();
                game.joinWorld(wo.id());
            }
        } else {
            g.textBold(Tr.t("Henüz dünya yok"), x + 8, y + 7, Rota.TEXT, false);
            Rota.smallFit(ui, Tr.t("İlk maceranı başlat"), x + 8, y + 18, w - 16, Rota.MUTED);
            if (Rota.button(ui, anim, "new", Tr.t("Yeni dünya oluştur"), Icon.PLUS, Kind.PRIMARY, x + 6, y + h - 22, w - 12, 16, true)) {
                game.click();
                game.open(Game.Target.CREATE_WORLD);
            }
        }
        y += h;
        Game.ServerInfo s = servers == null || servers.isEmpty() ? null : servers.get(0);
        if (s != null && roomy) {
            y += 4;
            int rh = 26;
            boolean sh = ui.hover(x, y, w, rh);
            Rota.card(g, x, y, w, rh, anim.get("srv", sh));
            Icons.draw(g, Icon.SERVER, x + 8, y + 8, 10, Rota.MUTED);
            Game.ServerStatus st = game.serverStatus(s.address());
            boolean up = st != null && st.state() == 1;
            String sub = st == null || st.state() == 0 ? Tr.t("Bağlanılıyor…")
                    : up ? Tr.t("{0}/{1} çevrimiçi · {2} ms", st.online(), st.max(), st.ping())
                    : st.state() == 3 ? Tr.t("Uyumsuz sürüm") : Tr.t("Ulaşılamıyor");
            g.text(ui.fit(s.name(), w - 40), x + 24, y + 4, Rota.TEXT, false);
            Rota.smallFit(ui, sub, x + 24, y + 15, w - 40, up ? 0xFF8BE3B0 : Rota.FAINT);
            Icons.draw(g, Icon.CHEVRON_RIGHT, x + w - 14, y + 9, 8, sh ? Rota.TEXT : Rota.FAINT);
            if (ui.clicked(x, y, w, rh)) {
                game.click();
                game.joinServer(0);
            }
            y += rh;
        }
        return y;
    }

    /** Sağ üst köşe: West Client pusula işareti ve altında adı (manzaranın üstünde, gölgeli) */
    private void brand(Gfx g, int sw, float in) {
        Brand.draw(g, sw, in);
    }

    private boolean nav(Icon icon, String label, int x, int y, int w, int badge, boolean warn) {
        float hv = anim.get("n" + label, ui.hover(x, y, w, 18));
        if (Rota.nav(ui, icon, label, x + 6, y, w - 6, false, hv, badge, warn)) {
            WestHud.game.click();
            return true;
        }
        return false;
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
