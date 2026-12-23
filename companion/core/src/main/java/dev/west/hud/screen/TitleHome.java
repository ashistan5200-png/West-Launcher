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

    /** Uzay menüsü kullanırken: arka planı o çizer, gezinme düğmeleri sahneyi yönlendirir */
    interface Nav {
        void singleplayer();

        void multiplayer();

        void play(Game.WorldInfo world);

        void join(int server);
    }

    private final Nav nav;

    public TitleHome() {
        this(null);
    }

    /** Uzay menüsünde: menünün ne kadarı yerinde (0–1) */
    float arrived = 1;

    private float part(float delay) {
        return Math.max(0, Math.min(1, (arrived - delay) / (1 - .25f)));
    }

    TitleHome(Nav nav) {
        this.nav = nav;
    }

    private boolean switched;

    /** Uzay menüsü ile sade ana sayfa arasında geçiş; seçim kaydedilir */
    private void switchMenu() {
        WestHud.config.data.spaceMenu = nav == null;
        WestHud.save();
        switched = true;
    }

    /** Uzay menüsünün içindeyken geçişi {@link SpaceHome} yapar */
    boolean switched() { return switched; }

    @Override
    public WestScreen next() {
        return switched && nav == null ? new SpaceHome() : null;
    }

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

        if (nav == null) g.panorama(delta);
        float in = ease(nav == null ? time * 3f : 1);
        compact = sh < 270;

        // ── sahne: solda koyu geçiş (okunaklılık), sağda ayakta duran karakter ──
        int barH = compact ? 22 : 26;
        int fade = Math.round(sw * (nav == null ? 0.62f : 0.5f)), steps = Math.max(16, fade / 2);
        for (int i = 0; i < steps; i++) {
            int x1 = fade * i / steps, x2 = fade * (i + 1) / steps;
            float f = 1f - (float) i / steps;
            g.fill(x1, 0, x2, sh - barH, Theme.alpha(0xFF0D0B22, Math.round((nav == null ? 0xD0 : 0x90 * arrived) * f * f)));
        }
        g.push();
        g.translate(0, (1 - part(.25f)) * (barH + 4));
        g.gradient(0, sh - barH - 24, sw, sh - barH, 0x00000000, 0x50000000);
        g.fill(0, sh - barH, sw, sh, 0xD00F0D26);
        g.fill(0, sh - barH, sw, sh - barH + 1, 0x22FFFFFF);
        g.pop();
        int figH = Math.round(sh * (compact ? 0.62f : 0.66f));
        int colW = Rota.clamp(Math.round(sw * 0.4f), 190, 300);
        int m0 = Rota.clamp(Math.round(sw * 0.07f), 14, 64);
        int figW = Math.round(figH * 0.62f);
        int figX = Math.max(Math.round(sw * 0.72f), m0 + colW + figW / 2 + 10);
        boolean showFig = nav == null && figX + figW / 2 <= sw - 6 && sw >= 330;
        float yaw = Math.max(-40f, Math.min(40f, (mx - figX) * 0.25f)) + (ui.animate ? (float) Math.sin(time * 0.6) * 4f : 0f);
        if (showFig) g.playerStanding(figX, sh - barH - 10, Math.round(figH * in), yaw);
        g.nextLayer();

        ModBridge hub = ModBridge.INSTANCE;
        boolean hubOn = hub.available();
        if (hubOn) hub.ensureLoaded();
        Game.ServerInfo s = servers == null || servers.isEmpty() ? null : servers.get(0);
        boolean hasServer = s != null && !compact;
        int logoW = Rota.clamp(Math.round(sw * 0.3f), 120, 230), logoH = Math.round(logoW * 44f / 256f);
        int heroH = compact ? 56 : 72, tileH = compact ? 20 : 28, gap = 4;
        int tileRows = hubOn ? 2 : 2;
        int total = logoH + 4 + (compact ? 6 : 12 + 8) + heroH + (hasServer ? 4 + 16 : 0) + 6 + tileRows * tileH + gap;
        int top = Math.max(8, (sh - barH - total) / 2 - 2);
        int slide = Math.round((1 - in) * -16);
        int x = m0 + slide, y = top;

        // parçalar sırayla gelir: önce logo ve kart, ardından karolar, en son alt çubuk
        g.push();
        g.translate(-(1 - part(0)) * (m0 + colW + 24), 0);
        if (!g.texture("minecraft:textures/gui/title/minecraft.png", x, y, logoW, logoH, 0, 0, 256, 44, 256, 64, Theme.alpha(0xFFFFFFFF, Math.round(255 * in)))) {
            g.textBold("MINECRAFT", x, y + 4, Rota.TEXT, true);
        }
        y += logoH + 4;
        if (!compact) {
            String tag = Tr.t("West Client · {0} {1}", game.loaderName(), game.minecraftVersion());
            g.text(tag, x + 2, y + 1, Theme.alpha(0xFFFFFFFF, Math.round(230 * in)), true);
            y += 12 + 8;
        } else y += 6;

        // ── kahraman kartı: kaldığın dünya ──
        Game.WorldInfo wo = worlds.isEmpty() ? null : worlds.get(0);
        int acc = t.accent | 0xFF000000;
        Ui.round(g, x - 1, y + 2, colW + 2, heroH + 1, Rota.RADIUS + 4, Theme.alpha(acc, 0x22));
        Ui.round(g, x, y, colW, heroH, Rota.RADIUS + 3, 0xE0181536);
        Ui.round(g, x, y, colW, heroH, Rota.RADIUS + 3, Theme.alpha(acc, 0x14));
        Ui.outline(g, x, y, colW, heroH, Rota.RADIUS + 3, Theme.alpha(acc, 0x66));
        int ic = compact ? 24 : 30;
        int ix = x + 9, iy = y + 8;
        String name, sub;
        if (wo != null) {
            if (!g.worldIcon(wo.id(), wo.iconPath(), ix, iy, ic)) {
                Ui.round(g, ix, iy, ic, ic, Rota.RADIUS_SM, 0xFF2A2660);
                Icons.draw(g, Icon.WORLD, ix + (ic - 12) / 2, iy + (ic - 12) / 2, 12, Rota.MUTED);
            }
            name = wo.name();
            sub = MODES[Math.max(0, Math.min(3, wo.mode()))] + (wo.hardcore() ? " · " + Tr.t("Zorlu") : "") + " · " + ago(wo.lastPlayed());
        } else {
            Ui.round(g, ix, iy, ic, ic, Rota.RADIUS_SM, 0xFF2A2660);
            Icons.draw(g, Icon.PLUS, ix + (ic - 12) / 2, iy + (ic - 12) / 2, 12, Rota.MUTED);
            name = Tr.t("Henüz dünya yok");
            sub = Tr.t("İlk maceranı başlat");
        }
        int tx0 = ix + ic + 8, tw0 = colW - (tx0 - x) - 10;
        int ny = y + 8;
        if (!compact) {
            Rota.section(g, Tr.t("Kaldığın yerden"), tx0, y + 7);
            ny = y + 18;
        }
        g.textBold(ui.fit(name, tw0), tx0, ny, Rota.TEXT, false);
        Rota.smallFit(ui, sub, tx0, ny + 11, tw0, Rota.MUTED);
        int btnH = 18, btnY = y + heroH - btnH - 7;
        if (!compact) btnY = y + heroH - btnH - 8;
        if (Rota.button(ui, anim, "play", wo != null ? Tr.t("Dünyaya gir") : Tr.t("Yeni dünya oluştur"), wo != null ? Icon.PLAY : Icon.PLUS, Kind.PRIMARY, x + 8, btnY, colW - 16, btnH, true)) {
            game.click();
            if (wo != null && nav != null) nav.play(wo);
            else if (wo != null) game.joinWorld(wo.id());
            else game.open(Game.Target.CREATE_WORLD);
        }
        y += heroH;
        if (hasServer) {
            y += 4;
            Game.ServerStatus st = game.serverStatus(s.address());
            boolean up = st != null && st.state() == 1;
            String ss = st == null || st.state() == 0 ? Tr.t("Bağlanılıyor…")
                    : up ? Tr.t("{0}/{1} çevrimiçi · {2} ms", st.online(), st.max(), st.ping())
                    : st.state() == 3 ? Tr.t("Uyumsuz sürüm") : Tr.t("Ulaşılamıyor");
            boolean sh2 = ui.hover(x, y, colW, 16);
            Ui.round(g, x, y, colW, 16, 8, Theme.alpha(0xFF141230, sh2 ? 0xE0 : 0xB0));
            Ui.outline(g, x, y, colW, 16, 8, sh2 ? Rota.LINE_STRONG : Rota.LINE);
            Ui.round(g, x + 7, y + 6, 4, 4, 2, up ? Rota.OK : Rota.FAINT);
            String sl = s.name() + " · " + ss;
            Rota.smallFit(ui, sl, x + 16, y + 4, colW - 40, sh2 ? Rota.TEXT : Rota.MUTED);
            Icons.draw(g, Icon.CHEVRON_RIGHT, x + colW - 14, y + 4, 8, sh2 ? Rota.TEXT : Rota.FAINT);
            if (ui.clicked(x, y, colW, 16)) {
                game.click();
                if (nav != null) nav.join(0);
                else game.joinServer(0);
            }
            y += 16;
        }
        y += 6;
        g.pop();
        g.push();
        g.translate(-(1 - part(.16f)) * (m0 + colW + 24), 0);

        // ── karolar: 2 sütun ──
        int tw = (colW - gap) / 2;
        if (tile(g, "sp", Icon.USER, Tr.t("Tek oyunculu"), x, y, tw, tileH, false)) {
            game.click();
            if (nav != null) nav.singleplayer();
            else game.open(Game.Target.SINGLEPLAYER);
        }
        if (tile(g, "mp", Icon.USERS, Tr.t("Çok oyunculu"), x + tw + gap, y, tw, tileH, false)) {
            game.click();
            if (nav != null) nav.multiplayer();
            else game.open(Game.Target.MULTIPLAYER);
        }
        y += tileH + gap;
        if (hubOn) {
            if (tile(g, "hub", Icon.BOX, Tr.t("Mod Merkezi"), x, y, tw, tileH, !hub.pending.isEmpty())) {
                game.click();
                game.openModHub();
            }
            if (tile(g, "west", Icon.HUD, Tr.t("West menüsü"), x + tw + gap, y, tw, tileH, false)) {
                game.click();
                game.openWestScreenPage(0);
            }
        } else if (tile(g, "west", Icon.HUD, Tr.t("West menüsü"), x, y, colW, tileH, false)) {
            game.click();
            game.openWestScreenPage(0);
        }

        // ── alt çubuk: solda ayarlar/dil/skin/tam ekran/klasik menü; sağda mod sayısı, oyuncu, çıkış ──
        boolean canSwitch = game.supportsSpaceMenu();
        Object[][] icons = {
            { Icon.GEAR, Tr.t("Ayarlar"), (Runnable) () -> game.open(Game.Target.OPTIONS) },
            { Icon.GLOBE, Tr.t("Dil"), (Runnable) () -> game.open(Game.Target.LANGUAGE) },
            { Icon.USER, Tr.t("Skin ayarları"), (Runnable) () -> game.open(Game.Target.WARDROBE) },
            { Icon.FULLSCREEN, Tr.t("Tam ekran"), (Runnable) game::toggleFullscreen },
            { nav == null ? Icon.STAR : Icon.HUD, nav == null ? Tr.t("Uzay menüsüne geç") : Tr.t("Sade ana sayfaya geç"), (Runnable) this::switchMenu },
            { Icon.BACK, Tr.t("Klasik Minecraft menüsü"), (Runnable) game::openVanillaTitle },
        };
        g.pop();
        g.push();
        g.translate(0, (1 - part(.25f)) * (barH + 4));
        int by = sh - barH + (barH - 18) / 2;
        String tip = null;
        for (int i = 0, slot = 0; i < icons.length; i++) {
            if (i == 4 && !canSwitch) continue;
            int bx = m0 - 4 + slot++ * 22;
            if (ui.hover(bx, by, 18, 18)) tip = (String) icons[i][1];
            if (Rota.iconButton(ui, anim, "i" + i, (Icon) icons[i][0], bx, by, 18, 0)) {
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
        int ntw = Math.max(g.textBoldWidth(pn), Rota.smallWidth(g, mods));
        int tx = qx - 12 - ntw;
        g.playerFace(tx - 20, sh - barH + (barH - 16) / 2, 16);
        g.textBold(pn, tx, sh - barH + (compact ? 3 : 4), Rota.TEXT, false);
        boolean mh = ui.hover(tx, sh - barH + (compact ? 12 : 14), Rota.smallWidth(g, mods) + 2, 10);
        Rota.small(g, mods, tx, sh - barH + (compact ? 12 : 15), mh ? Rota.TEXT : Rota.MUTED);
        if (ui.clicked(tx, sh - barH + (compact ? 12 : 14), Rota.smallWidth(g, mods) + 2, 10)) {
            game.click();
            game.openWestScreenPage(4);
        }
        if (tip != null) tooltip(g, tip, Math.max(4, Math.min(mx + 10, sw - g.textWidth(tip) - 16)), sh - barH - 16);

        g.pop();
        g.push();
        g.translate(0, -(1 - part(.1f)) * 90);
        brand(g, sw, in);
        g.pop();
        g.push();
        g.translate(0, (1 - part(.25f)) * 90);

        // ── sağ alt: Essential / Flashback (çubuğun üstünde) ──
        cards.showHub = false;
        int cdw = Rota.clamp(Math.round(sw * 0.24f), 150, 210);
        cards.render(g, sw - cdw - 12, sh - barH - 10, cdw, mx, my, false);
        g.pop();
        ui.end();
    }

    /** Karo: simge ve başlık; üzerine gelince hafif yükselir, çerçevesi turuncuya döner */
    private boolean tile(Gfx g, String key, Icon icon, String title, int x, int y, int w, int h, boolean dot) {
        boolean hv = ui.hover(x, y, w, h);
        float k = anim.get(key, hv);
        int acc = ui.t.accent | 0xFF000000;
        int lift = Math.round(k * 1.5f);
        int yy = y - lift;
        int br = Math.min(h / 2, Rota.RADIUS_SM);
        Ui.round(g, x, yy, w, h, br, Theme.alpha(0xFF141230, 0xB8 + (int) (0x30 * k)));
        Ui.outline(g, x, yy, w, h, br, Theme.mix(Rota.LINE, Theme.alpha(acc, 0xAA), k));
        int is = Math.min(12, h - 10);
        Icons.draw(g, icon, x + 9, yy + (h - is) / 2, is, Theme.mix(Rota.MUTED, acc, k));
        g.text(ui.fit(title, w - is - 24), x + 9 + is + 7, yy + (h - 8) / 2, Theme.mix(0xFFE6E2F5, Rota.TEXT, k), false);
        if (dot) Ui.round(g, x + w - 11, yy + 6, 5, 5, 2, Rota.WARN);
        return ui.clicked(x, y, w, h);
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
