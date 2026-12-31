package dev.west.hud.screen;

import dev.west.hud.Tr;
import dev.west.hud.WestHud;
import dev.west.hud.api.Game;
import dev.west.hud.api.Gfx;
import dev.west.hud.space.Body;
import dev.west.hud.space.Pace;
import dev.west.hud.space.SpaceScene;
import dev.west.hud.space.SpaceScene.Mode;
import dev.west.hud.ui.Icons.Icon;
import dev.west.hud.ui.Rota;
import dev.west.hud.ui.Rota.Kind;
import dev.west.hud.ui.Theme;
import dev.west.hud.ui.Ui;

import java.util.ArrayList;
import java.util.List;

/**
 * Uzayda geçen ana menü: solda her zamanki West menüsü; "Tek oyunculu"da kamera galaksiye açılır ve dünyalar
 * güneşin çevresinde küp gezegen olur. "Çok oyunculu"da portaldan geçilir; her sunucu kendi evrenindedir. Gezegene tıklayınca kart açılır, Oyna ile karakter uçar.
 */
public final class SpaceHome implements WestScreen {
    private static final int MAX = 30;

    private final SpaceScene scene = SpaceScene.get();
    private final SpaceMenu menu = new SpaceMenu(this);
    private final Ui ui = new Ui();
    private final Rota.Anim anim = new Rota.Anim();
    private final long opened = System.nanoTime();
    private final StringBuilder search = new StringBuilder();
    private int width, height, tick;
    private double lastDrag = Double.NaN;
    private boolean joined, unsupported;
    private Runnable pendingJoin;
    private final String[] signature = { "", "" };
    private double pressX, pressY;
    /** Çift tık: ilk tıklamanın gövdesi, yeri ve anı */
    private Body tapped;
    private double tapX, tapY;
    private long tapTime;
    private int waited, empty;
    /** Oyun boyunca tek ölçüm: ekran yeniden açılınca baştan başlamaz */
    private static final Pace PACE = new Pace();
    private long lastFrame;

    public SpaceHome() {
        if (scene.launching()) scene.reset();
        scene.arrived();
        scene.filter("");
        rebuild(Mode.WORLDS);
        rebuild(Mode.SERVERS);
    }

    @Override
    public WestScreen next() {
        return unsupported || menu.switched() ? new TitleHome() : null;
    }

    @Override
    public void render(Gfx g, int mx, int my, float delta) {
        Game game = WestHud.game;
        width = g.width();
        height = g.height();
        scene.arrived();
        scene.slim = game.slimSkin();
        long now = System.nanoTime();
        boolean was = PACE.low();
        scene.low = PACE.frame(lastFrame == 0 ? 0 : (now - lastFrame) / 1e9f) || WestHud.config.data.performanceMode;
        lastFrame = now;
        if (PACE.low() && !was) WestHud.LOG.info("Uzay menüsü yavaş çalışıyor; sahne sadeleştirildi");
        scene.animate = WestHud.config.data.animations;
        scene.pointer(mx * 2f / width - 1, 1 - my * 2f / height);
        if (++tick % 40 == 0 && !scene.launching() && !scene.warping()) rebuild(scene.mode() != Mode.HOME ? scene.galaxy() : tick % 80 == 0 ? Mode.WORLDS : Mode.SERVERS);
        boolean idle = scene.mode() == Mode.WORLDS || scene.mode() == Mode.SERVERS;
        if (idle) scene.hover(scene.pick(mx, my));
        else scene.hover(null);

        if (!g.mesh(scene.frame(width, height).finish())) {
            unsupported = true;
            return;
        }
        g.nextLayer();
        sounds();

        float time = (System.nanoTime() - opened) / 1e9f;
        anim.frame();
        ui.begin(g, WestHud.theme(), mx, my, time);
        ui.animate = scene.animate;

        switch (scene.mode()) {
            case HOME -> {
                float in = scene.menuIn();
                boolean live = in > .97f;
                if (in > 0) menu.render(g, live ? mx : -999, live ? my : -999, in);
            }
            case WORLDS, SERVERS -> {
                float out = scene.galaxy() == Mode.WORLDS ? scene.menuIn() : 0;
                if (out > 0) menu.render(g, -999, -999, out);
                galaxy(g, mx, my, scene.panelIn(.9f));
            }
            case WARP -> {
                float out = scene.menuIn();
                if (out > 0) menu.render(g, -999, -999, out);
            }
            case FOCUS -> card(g, mx, my, scene.panelIn(.55f));
            case LAUNCH, LOADING -> {
                float out = scene.menuIn();
                if (out > 0) menu.render(g, -999, -999, out);
                if (scene.launchDone() && !joined && pendingJoin != null) {
                    joined = true;
                    waited = 0;
                    pendingJoin.run();
                } else if (joined && ++waited > 40) {
                    // bağlantı kurulamadı ya da vazgeçildi: geri dön
                    joined = false;
                    pendingJoin = null;
                    scene.go(scene.galaxy());
                }
            }
        }
        ui.end();
    }

    // ───── galaksi ─────
    private void galaxy(Gfx g, int mx, int my, float in) {
        boolean worlds = scene.galaxy() == Mode.WORLDS;
        if (in <= 0) return;
        int drop = Math.round((1 - in) * -40);
        g.textBold(worlds ? Tr.t("Tek oyunculu") : Tr.t("Çoklu evren"), 14, 12 + drop, Rota.TEXT, true);
        long count = scene.bodies().stream().filter(b -> !b.add() && !b.dying()).count();
        String sub = count == 0 ? (worlds ? Tr.t("Henüz dünya yok") : Tr.t("Henüz sunucu yok"))
                : worlds ? Tr.t("{0} dünya", count) : Tr.t("{0} sunucu", count);
        g.text(sub, 14, 24 + drop, Rota.MUTED, true);

        int sw = Math.min(170, width / 3), sx = width - sw - 14, sy = 10 + drop;
        Ui.round(g, sx, sy, sw, 18, 9, 0xC8141230);
        Ui.outline(g, sx, sy, sw, 18, 9, search.length() > 0 ? 0x88FF8A4C : Rota.LINE_STRONG);
        String shown = search.length() == 0 ? (worlds ? Tr.t("Yazarak dünya ara") : Tr.t("Yazarak sunucu ara")) : search.toString();
        g.text(ui.fit(shown, sw - 22), sx + 10, sy + 5, search.length() == 0 ? Rota.FAINT : Rota.TEXT, false);
        if (search.length() > 0 && (tick / 10) % 2 == 0) g.fill(sx + 11 + g.textWidth(ui.fit(shown, sw - 22)), sy + 4, sx + 12 + g.textWidth(ui.fit(shown, sw - 22)), sy + 14, Rota.TEXT);

        Body h = scene.hovered();
        boolean all = scene.bodies().size() <= 13;
        // adlar kamera durulunca belirir; üst üste binenlerden kameraya yakın olan kalır
        float names = scene.panelIn(1.75f);
        if (!worlds) serverNames(g, h);
        else if (all && names > .02f) {
            List<Body> near = new ArrayList<>(scene.bodies());
            near.sort((a, b) -> Float.compare(scene.screenRadius(b), scene.screenRadius(a)));
            List<int[]> taken = new ArrayList<>();
            for (Body b : near) {
                if (b == h || scene.appear(b) < .9f || covered(b)) continue;
                String n = ui.fit(b.name, 80);
                int tw = g.textWidth(n), tx = Math.round(scene.screenX(b)) - tw / 2, ty = Math.round(scene.screenY(b) + scene.screenRadius(b)) + 5;
                if (ty > height - 40) ty = Math.round(scene.screenY(b) - scene.screenRadius(b)) - 12;
                if (scene.overStar(tx, ty + 4) || scene.overStar(tx + tw, ty + 4) || scene.overStar(tx + tw / 2f, ty + 4)) continue;
                boolean free = true;
                for (int[] o : taken) if (tx < o[0] + o[1] + 15 && o[0] < tx + tw + 15 && Math.abs(ty - o[2]) < 16) free = false;
                if (!free) continue;
                taken.add(new int[] { tx, tw, ty });
                Ui.round(g, tx - 6, ty - 3, tw + 12, 14, 7, Theme.alpha(0xFF141130, Math.round(0xA0 * names)));
                Ui.outline(g, tx - 6, ty - 3, tw + 12, 14, 7, Theme.alpha(0xFFFFFFFF, Math.round(0x22 * names)));
                g.text(n, tx, ty, Theme.alpha(0xFFFFFFFF, Math.round(0xE0 * names)), false);
            }
        }
        if (h != null && (worlds || h.kind != Body.Kind.SERVER)) label(g, h);

        int by = height - 28 - drop;
        int x = 14;
        x = chip("back", Tr.t("Geri"), Icon.BACK, Kind.GHOST, x, by, this::back);
        x = chip("list", Tr.t("Liste görünümü"), Icon.BOX, Kind.GHOST, x, by,
                () -> WestHud.game.open(worlds ? Game.Target.SINGLEPLAYER : Game.Target.MULTIPLAYER));
        if (worlds) chip("new", Tr.t("Yeni dünya"), Icon.PLUS, Kind.PRIMARY, x, by, () -> WestHud.game.open(Game.Target.CREATE_WORLD));
        else {
            x = chip("direct", Tr.t("Doğrudan bağlan"), Icon.CHEVRON_RIGHT, Kind.GHOST, x, by, () -> WestHud.game.directConnect());
            chip("add", Tr.t("Sunucu ekle"), Icon.PLUS, Kind.PRIMARY, x, by, () -> WestHud.game.addServer());
        }
    }

    /** Sunucu adları evrenlerin üstünde, hep açık; üstüne gelinen büyüyüp oyuncu sayısını da gösterir */
    private void serverNames(Gfx g, Body hovered) {
        List<Body> order = new ArrayList<>(scene.bodies());
        List<int[]> placed = new ArrayList<>();
        order.sort((a, b) -> a == hovered ? 1 : b == hovered ? -1 : a.add() != b.add() ? a.add() ? 1 : -1 : Float.compare(scene.screenRadius(a), scene.screenRadius(b)));
        for (Body b : order) {
            float in = Math.min(1, (scene.appear(b) - .55f) / .4f);
            if (in <= 0 || b.dying()) continue;
            boolean on = b == hovered, add = b.kind != Body.Kind.SERVER;
            float r = scene.screenRadius(b);
            int room = Math.max(72, Math.round(r * 5.2f));
            String name = on ? b.name : ui.fit(b.name, room), info = on ? info(b) : "";
            int dot = add ? 0 : 8, w = Math.max((on ? g.textBoldWidth(name) : g.textWidth(name)) + dot, info.isEmpty() ? 0 : Rota.smallWidth(g, info)) + 14, h = info.isEmpty() ? 15 : 27;
            int x = Rota.clamp(Math.round(scene.screenX(b)) - w / 2, 4, width - w - 4), top = Math.round((add ? scene.screenY(b) - r * 1.1f : scene.labelY(b)) - h - 1 + (1 - in) * 6);
            int y = Math.max(38, top);
            // iki etiket üst üste binmesin: üstte yer yoksa evrenin altına, orası da doluysa kenara çekil.
            // Bulduğu yerde kalır; yukarı ancak orası bolca boşalınca döner, yoksa etiket zıplayıp durur
            if (!on) {
                int under = Math.round(scene.screenY(b) + r * 1.45f), side = Math.round(scene.screenX(b)), was = spots.getOrDefault(b, 0);
                int[][] all = { { x, y }, { x, under }, { side + Math.round(r * 1.3f), y + 8 }, { side - Math.round(r * 1.3f) - w, y + 8 }, { x, y - h - 3 } };
                int pick = top >= (was == 0 ? 36 : 42) && open(placed, b, x, y, w, h, was == 0 ? 0 : 5) ? 0 : -1;
                if (pick < 0 && was > 0 && fits(placed, b, all[was], w, h)) pick = was;
                for (int k = 1; pick < 0 && k < all.length; k++) if (fits(placed, b, all[k], w, h)) pick = k;
                if (pick < 0) pick = 0;
                spots.put(b, pick);
                x = all[pick][0];
                y = all[pick][1];
            }
            for (int k = 0; on && k < 14 && crossing(placed, x, y, w, h); k++) y++;
            placed.add(new int[] { x, y, w, h });
            if (on) g.nextLayer();
            Ui.round(g, x, y, w, h, 7, Theme.alpha(0xFF141130, Math.round((on ? 0xEE : 0xB8) * in)));
            Ui.outline(g, x, y, w, h, 7, on ? Theme.alpha(0xFFFF8A4C, Math.round(0xAA * in)) : Theme.alpha(0xFFFFFFFF, Math.round(0x2A * in)));
            if (!add) Ui.round(g, x + 6, y + 6, 4, 4, 2, Theme.alpha(b.state == 1 ? 0xFF6DFFB0 : b.state == 0 ? 0xFFA9B4FF : b.state == 3 ? 0xFFFFC552 : 0xFFFF6B7A, Math.round(255 * in)));
            int color = Theme.alpha(0xFFFFFFFF, Math.round((on ? 255 : 0xE6) * in));
            if (on) g.textBold(name, x + 7 + dot, y + 4, color, false);
            else g.text(name, x + 7 + dot, y + 4, color, false);
            if (!info.isEmpty()) Rota.small(g, info, x + 7, y + 16, Rota.MUTED);
        }
    }

    private final java.util.Map<Body, Integer> spots = new java.util.WeakHashMap<>();

    private boolean fits(List<int[]> placed, Body b, int[] s, int w, int h) { return s[0] >= 4 && s[0] + w <= width - 4 && s[1] >= 38 && s[1] + h < height - 32 && open(placed, b, s[0], s[1], w, h, 0); }

    private boolean open(List<int[]> placed, Body b, int x, int y, int w, int h, int gap) { return !crossing(placed, x - gap, y - gap, w + gap * 2, h + gap * 2) && !hides(b, x, y, w, h); }

    /** Etiket başka bir evrenin gezegenini örter mi? */
    private boolean hides(Body self, int x, int y, int w, int h) {
        for (Body o : scene.bodies()) {
            if (o == self || o.dying()) continue;
            float r = scene.screenRadius(o), dx = scene.screenX(o) - Math.max(x, Math.min(x + w, scene.screenX(o))), dy = scene.screenY(o) - Math.max(y, Math.min(y + h, scene.screenY(o)));
            if (dx * dx + dy * dy < r * r) return true;
        }
        return false;
    }

    private static boolean crossing(List<int[]> placed, int x, int y, int w, int h) {
        for (int[] o : placed) if (x < o[0] + o[2] + 3 && o[0] < x + w + 3 && y < o[1] + o[3] + 2 && o[1] < y + h + 2) return true;
        return false;
    }

    private int chip(String key, String text, Icon icon, Kind kind, int x, int y, Runnable run) {
        int w = Rota.buttonWidth(ui.g, text, icon);
        if (Rota.button(ui, anim, key, text, icon, kind, x, y, w, 20, true)) {
            WestHud.game.click();
            run.run();
        }
        return x + w + 6;
    }

    /** Adı, öndeki bir gezegenin üstüne düşüyorsa yazma */
    private boolean covered(Body b) {
        float x = scene.screenX(b), y = scene.screenY(b) + scene.screenRadius(b) + 7;
        for (Body o : scene.bodies()) {
            if (o == b || scene.screenRadius(o) <= scene.screenRadius(b)) continue;
            float dx = x - scene.screenX(o), dy = y - scene.screenY(o), r = scene.screenRadius(o) * .8f;
            if (dx * dx + dy * dy < r * r) return true;
        }
        return false;
    }

    private void label(Gfx g, Body b) {
        String name = b.name, info = info(b);
        int w = Math.max(g.textBoldWidth(name), Rota.smallWidth(g, info)) + 16, h = info.isEmpty() ? 17 : 28;
        int x = Rota.clamp(Math.round(scene.screenX(b)) - w / 2, 4, width - w - 4);
        int y = Math.max(4, Math.round(scene.screenY(b) - scene.screenRadius(b)) - h - 7);
        g.nextLayer();
        Ui.round(g, x, y, w, h, 8, 0xE8161338);
        Ui.outline(g, x, y, w, h, 8, 0x66FF8A4C);
        g.textBold(name, x + 8, y + 5, Rota.TEXT, false);
        if (!info.isEmpty()) Rota.small(g, info, x + 8, y + 17, Rota.MUTED);
    }

    private String info(Body b) {
        if (b.kind == Body.Kind.WORLD) {
            for (Game.WorldInfo w : WestHud.game.worlds(MAX))
                if (w.id().equals(b.key)) return mode(w.mode()) + (w.hardcore() ? " · " + Tr.t("Zorlu") : "");
        } else if (b.kind == Body.Kind.SERVER) {
            List<Game.ServerInfo> l = WestHud.game.servers(MAX);
            if (b.index < l.size()) return status(l.get(b.index).address());
        }
        return "";
    }

    static String mode(int m) {
        return switch (Math.max(0, Math.min(3, m))) {
            case 1 -> Tr.t("Yaratıcı");
            case 2 -> Tr.t("Macera");
            case 3 -> Tr.t("İzleyici");
            default -> Tr.t("Hayatta kalma");
        };
    }

    private String status(String address) {
        Game.ServerStatus st = WestHud.game.serverStatus(address);
        if (st == null || st.state() == 0) return Tr.t("Bağlanılıyor…");
        if (st.state() == 1) return Tr.t("{0}/{1} çevrimiçi · {2} ms", st.online(), st.max(), st.ping());
        return st.state() == 3 ? Tr.t("Uyumsuz sürüm") : Tr.t("Ulaşılamıyor");
    }

    // ───── seçili gezegen kartı ─────
    private void card(Gfx g, int mx, int my, float in) {
        Body b = scene.focused();
        if (b == null) {
            scene.go(scene.galaxy());
            return;
        }
        boolean world = b.kind == Body.Kind.WORLD;
        int w = Rota.clamp(Math.round(width * .34f), 170, 240), h = 126;
        int x = 14 - Math.round((1 - in) * (w + 30)), y = (height - h) / 2;
        Ui.round(g, x, y, w, h, 14, 0xE4141130);
        Ui.outline(g, x, y, w, h, 14, Rota.LINE_STRONG);
        g.textBold(ui.fit(b.name, w - 24), x + 12, y + 12, Rota.TEXT, false);
        Rota.smallFit(ui, info(b), x + 12, y + 25, w - 24, Rota.MUTED);
        int by = y + 40;
        if (Rota.button(ui, anim, "cplay", world ? Tr.t("Oyna") : Tr.t("Katıl"), Icon.PLAY, Kind.PRIMARY, x + 10, by, w - 20, 24, true)) {
            WestHud.game.click();
            start(b);
        }
        by += 30;
        {
            int half = (w - 26) / 2;
            if (Rota.button(ui, anim, "cedit", Tr.t("Düzenle"), Icon.GEAR, Kind.GHOST, x + 10, by, half, 20, true)) {
                WestHud.game.click();
                if (world) WestHud.game.editWorld(b.key);
                else WestHud.game.editServer(b.index);
            }
            if (Rota.button(ui, anim, "cdel", Tr.t("Sil"), Icon.EXIT, Kind.DANGER, x + 16 + half, by, half, 20, true)) {
                WestHud.game.click();
                if (world) WestHud.game.deleteWorld(b.key, b.name);
                else WestHud.game.deleteServer(b.index, b.name);
            }
            by += 26;
        }
        if (Rota.button(ui, anim, "cback", Tr.t("Geri"), Icon.BACK, Kind.QUIET, x + 10, by, w - 20, 20, true)) {
            WestHud.game.click();
            back();
        }
    }

    // ───── eylemler ─────
    private void start(Body b) {
        joined = false;
        if (b.kind == Body.Kind.SERVER) {
            int i = b.index;
            pendingJoin = () -> WestHud.game.joinServer(i);
        } else {
            String id = b.key;
            pendingJoin = () -> WestHud.game.joinWorld(id);
        }
        scene.launch(b);
        WestHud.game.playSound("entity.ender_eye.launch", .7f, 1f);
    }

    private void rebuild(Mode kind) {
        Game game = WestHud.game;
        List<Body> list = new ArrayList<>();
        StringBuilder sig = new StringBuilder(kind.name());
        if (kind == Mode.SERVERS) {
            List<Game.ServerInfo> servers = game.servers(MAX);
            for (Game.ServerInfo s : servers) {
                Body b = new Body(Body.Kind.SERVER, s.address(), s.name());
                Game.ServerStatus st = game.serverStatus(s.address());
                b.state = st == null ? 0 : st.state();
                list.add(b);
                sig.append('|').append(s.address()).append(s.name()).append(b.state);
            }
            list.add(new Body(Body.Kind.NEW_SERVER, "#server", Tr.t("Sunucu ekle")));
        } else {
            List<Game.WorldInfo> worlds = game.worlds(MAX);
            // liste diskten yeniden okunurken bir an boş gelir: gezegenler kaybolup geri gelmesin
            if (worlds.isEmpty() && ++empty < 4 && scene.worlds().size() > 1) return;
            if (!worlds.isEmpty()) empty = 0;
            for (Game.WorldInfo w : worlds) {
                Body b = body(w);
                list.add(b);
                sig.append('|').append(w.id()).append(w.name()).append(w.hardcore());
            }
            list.add(new Body(Body.Kind.NEW_WORLD, "#new", Tr.t("Yeni dünya")));
        }
        int at = kind == Mode.SERVERS ? 1 : 0;
        if (sig.toString().equals(signature[at])) return;
        signature[at] = sig.toString();
        scene.setBodies(kind, list);
    }

    private static Body body(Game.WorldInfo w) {
        Body b = new Body(Body.Kind.WORLD, w.id(), w.name());
        b.hardcore = w.hardcore();
        b.icon = WestHud.game.iconColors(w.iconPath());
        return b;
    }

    private void open(Mode kind) {
        search.setLength(0);
        scene.filter("");
        rebuild(kind);
        scene.go(kind);
        if (scene.warping()) portalSound();
        else WestHud.game.playSound("item.elytra.flying", .25f, 1.6f);
    }

    private static void portalSound() {
        WestHud.game.playSound("block.end_portal.spawn", .22f, 1.7f);
        WestHud.game.playSound("block.portal.travel", .14f, 1.8f);
    }

    void singleplayer() {
        open(Mode.WORLDS);
    }

    void multiplayer() {
        open(Mode.SERVERS);
    }

    void play(Game.WorldInfo world) {
        Body b = body(world);
        for (Body o : scene.worlds()) if (o.key.equals(b.key)) b = o;
        joined = false;
        pendingJoin = () -> WestHud.game.joinWorld(world.id());
        scene.launchInto(b);
        WestHud.game.playSound("entity.ender_eye.launch", .7f, 1f);
    }

    private void back() {
        if (scene.mode() == Mode.FOCUS) scene.go(scene.galaxy());
        else if (scene.mode() == Mode.WORLDS || scene.mode() == Mode.SERVERS) {
            scene.go(Mode.HOME);
            if (scene.warping()) portalSound();
        }
    }

    // ───── girdi ─────
    @Override
    public void mouseClicked(double x, double y, int button) {
        lastDrag = x;
        pressX = x;
        pressY = y;
        if (button != 0) return;
        switch (scene.mode()) {
            case HOME -> {
                if (scene.menuIn() > .97f) menu.mouseClicked(x, y, button);
            }
            case WORLDS, SERVERS -> {
                ui.click((int) x, (int) y, button);
                if (y < 36 || y > height - 34) return;
                Body b = scene.pick((float) x, (float) y);
                if (b == null) return;
                WestHud.game.click();
                if (b.kind == Body.Kind.NEW_WORLD) WestHud.game.open(Game.Target.CREATE_WORLD);
                else if (b.kind == Body.Kind.NEW_SERVER) WestHud.game.addServer();
                else {
                    tapped = b;
                    tapX = x;
                    tapY = y;
                    tapTime = System.nanoTime();
                    scene.focus(b);
                }
            }
            case FOCUS -> {
                // çift tık: kart açılmadan doğrudan içeri
                if (tapped != null && tapped == scene.focused() && System.nanoTime() - tapTime < 450_000_000L && Math.hypot(x - tapX, y - tapY) < 8) {
                    tapped = null;
                    WestHud.game.click();
                    start(scene.focused());
                    return;
                }
                ui.click((int) x, (int) y, button);
                // odaktaki gezegene bir daha tıklamak da oynatır
                Body b = scene.pick((float) x, (float) y);
                if (b != null && b == scene.focused() && x > width * .4 && scene.modeTime() > .8f) start(b);
            }
            default -> {}
        }
    }

    @Override
    public void mouseDragged(double x, double y, int button) {
        if (!Double.isNaN(lastDrag) && !scene.launching()) scene.drag((float) (x - lastDrag));
        lastDrag = x;
    }

    @Override
    public void mouseReleased(double x, double y, int button) {
        lastDrag = Double.NaN;
        // karaktere tıklayınca takla atar
        if (button == 0 && scene.mode() == Mode.HOME && Math.hypot(x - pressX, y - pressY) < 3 && scene.onFigure((float) x, (float) y)) scene.poke();
    }

    @Override
    public boolean keyPressed(int key) {
        Mode m = scene.mode();
        if (m == Mode.HOME) return scene.menuIn() > .97f && menu.keyPressed(key);
        if (m == Mode.WORLDS || m == Mode.SERVERS) {
            if (key == 259 && search.length() > 0) {
                search.setLength(search.length() - 1);
                scene.filter(search.toString());
                return true;
            }
            if (key == 257 && search.length() > 0) {
                String q = search.toString().toLowerCase(java.util.Locale.ROOT);
                for (Body b : scene.bodies())
                    if ((b.kind == Body.Kind.WORLD || b.kind == Body.Kind.SERVER) && b.name.toLowerCase(java.util.Locale.ROOT).contains(q)) {
                        scene.focus(b);
                        return true;
                    }
            }
        }
        return false;
    }

    @Override
    public void charTyped(char c) {
        Mode m = scene.mode();
        if ((m == Mode.WORLDS || m == Mode.SERVERS) && search.length() < 40 && c >= 32) {
            search.append(c);
            scene.filter(search.toString());
        }
    }

    @Override
    public WestScreen escape() {
        if (search.length() > 0 && (scene.mode() == Mode.WORLDS || scene.mode() == Mode.SERVERS)) {
            search.setLength(0);
            scene.filter("");
        } else back();
        return this;
    }

    /** Uzay menüsü dışından (dünya oluşturma ekranı, Minecraft'ın listesi) bir dünya yükleniyor: gezegeni küp küp kurulur */
    public static void freshWorld() {
        var c = WestHud.config;
        SpaceScene scene = SpaceScene.get();
        if (c == null || !WestHud.spaceMenu() || scene.launching()) return;
        scene.slim = WestHud.game.slimSkin();
        scene.animate = c.data.animations;
        scene.launchNew(new Body(Body.Kind.WORLD, "#fresh" + System.nanoTime(), ""));
    }

    /** Dünya dışındaki Minecraft ekranlarının manzarası yerine uzay */
    public static boolean drawBackdrop(Gfx g) {
        var c = WestHud.config;
        if (c == null || !WestHud.spaceMenu()) return false;
        // yolculuk yarıda kaldı (bağlantı hatası, onay sorusu): karakter geri döner
        SpaceScene scene = SpaceScene.get();
        if (scene.launching()) scene.go(scene.galaxy());
        return g.mesh(SpaceScene.get().backdrop(g.width(), g.height()).finish());
    }

    /** Sahnenin patlama ve kat delme sesleri */
    static void sounds() {
        Game game = WestHud.game;
        int c = SpaceScene.get().crossed(), b = SpaceScene.get().banged();
        if (c == 1) game.playSound("block.deepslate.break", .9f, .7f);
        if (c == 2) game.playSound("block.amethyst_cluster.break", .9f, .8f);
        if (c == 3) game.playSound("entity.phantom.flap", .7f, .8f);
        if (c == 4) game.playSound("block.beacon.power_select", .5f, 1.5f);
        if (b > 0) game.playSound("entity.generic.explode", b == 1 ? .55f : .8f, b == 1 ? .8f : .55f);
        if (b == 1) game.playSound("block.deepslate.break", 1f, .5f);
        if (b == 2) game.playSound("entity.firework_rocket.large_blast_far", 1f, .5f);
        if (b == 3) game.playSound("entity.lightning_bolt.thunder", .8f, .6f);
    }

    // ───── yükleme ekranı ─────
    /** Geçilen katın adı ve beş katın göstergesi */
    static void layers(Gfx g, SpaceScene scene) {
        String name = scene.layerName();
        if (name == null || scene.layer() < 0) return;
        String s = Tr.t(name);
        int n = SpaceScene.layers(), w = n * 14 - 4, x = (g.width() - w) / 2, y = 14;
        int pw = Math.max(w, g.textBoldWidth(s)) + 20;
        Ui.round(g, (g.width() - pw) / 2, y - 6, pw, 28, 10, 0xB0141130);
        for (int i = 0; i < n; i++) Ui.round(g, x + i * 14, y, 10, 3, 1, i == scene.layer() ? 0xFFFF8A4C : i < scene.layer() ? 0xCCFFFFFF : 0x55FFFFFF);
        g.textBold(s, (g.width() - g.textBoldWidth(s)) / 2, y + 8, Rota.TEXT, true);
    }

    /** Minecraft'ın yükleme ekranının yerine: sahne sürer, altta çubuk dolar. progress < 0: yazıyı ekranın kendisi yazar */
    public static boolean drawLoading(Gfx g, float progress) {
        SpaceScene scene = SpaceScene.get();
        if (!scene.launching()) return false;
        scene.loading();
        scene.progress(progress);
        if (!g.mesh(scene.frame(g.width(), g.height()).finish())) return false;
        g.nextLayer();
        sounds();
        layers(g, scene);
        if (progress < 0) return true;
        String s = (scene.galaxy() == Mode.SERVERS ? Tr.t("Sunucuya giriliyor") : Tr.t("Dünyaya giriliyor")) + (progress > 0 ? "  " + Math.round(progress * 100) + "%" : "");
        g.textBold(s, (g.width() - g.textBoldWidth(s)) / 2, g.height() - 34, Rota.TEXT, true);
        int w = 140, x = (g.width() - w) / 2;
        Ui.round(g, x, g.height() - 19, w, 4, 2, 0x44FFFFFF);
        if (progress > .01f) Ui.round(g, x, g.height() - 19, Math.max(4, Math.round(w * progress)), 4, 2, 0xFFFF8A4C);
        return true;
    }

    /** Minecraft'ın kısa ileti ekranı ("hazırlanıyor", "kaydediliyor"): siyah kutu yerine sahnenin altında yazı */
    public static boolean drawMessage(Gfx g, String text) {
        SpaceScene scene = SpaceScene.get();
        if (scene.launching() || scene.returning() && scene.modeTime() < 4) return true;
        if (!WestHud.spaceMenu() || WestHud.game.inWorld()) return false;
        g.nextLayer();
        g.textBold(text, (g.width() - g.textBoldWidth(text)) / 2, g.height() - 34, Rota.TEXT, true);
        return true;
    }

    /**
     * Dünyadan ya da sunucudan ayrılınıyor: uzay menüsü ana sayfada değil, dünyaların ya da evrenlerin başında açılsın
     * @param film çıkış sahnesi oynadı; karakter gezegenden havalanarak döner
     */
    public static void leave(boolean singleplayer, boolean film) {
        SpaceScene scene = SpaceScene.get();
        if (!WestHud.spaceMenu() || scene.returning()) return;
        scene.slim = WestHud.game.slimSkin();
        scene.animate = WestHud.config.data.animations;
        scene.beginReturn(singleplayer ? Mode.WORLDS : Mode.SERVERS, film);
    }

    /** Dünyadan çıkılırken (kaydediliyor ekranının yerine) */
    public static boolean drawLeaving(Gfx g) {
        SpaceScene scene = SpaceScene.get();
        if (!scene.returning()) return false;
        if (!g.mesh(scene.frame(g.width(), g.height()).finish())) return false;
        return true;
    }
}
