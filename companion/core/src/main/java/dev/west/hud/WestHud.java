package dev.west.hud;

import dev.west.hud.api.Game;
import dev.west.hud.api.Gfx;
import dev.west.hud.hud.Hud;
import dev.west.hud.screen.EditorScreen;
import dev.west.hud.screen.MenuScreen;
import dev.west.hud.screen.WestScreen;
import dev.west.hud.ui.Theme;
import org.slf4j.Logger;
import org.slf4j.LoggerFactory;

/**
 * West Companion çekirdeği. Sürüm adaptörü başlangıçta {@link #init} çağırır, ardından
 * her istemci tick'inde {@link #tick}, her HUD karesinde {@link #renderHud}.
 * Buradaki hiçbir şey Minecraft sınıflarına dokunmaz.
 */
public final class WestHud {
    public static final String VERSION = "2.0.0";
    public static final Logger LOG = LoggerFactory.getLogger("WestCompanion");

    public static Game game;
    public static final Hud HUD = new Hud();
    public static Config config;
    public static Stats stats;
    private static int ticks;
    private static Theme theme;
    /** Düzenleyici açıkken oyun HUD'u ayrıca çizilmez */
    public static boolean editorOpen;

    private WestHud() {}

    public static void init(Game g) {
        game = g;
        config = new Config(g.configDir().resolve("west-companion.json"));
        config.load(HUD);
        stats = new Stats(g.configDir().resolve("west-stats.json"));
        LOG.info("West Companion {} hazır ({} {})", VERSION, g.loaderName(), g.minecraftVersion());
    }

    private static String themeKey;
    private static int themeAccent;

    public static Theme theme() {
        Config.Data d = config.data;
        String key = d.theme;
        if (theme == null || !key.equals(themeKey) || (themeAccent & 0xFFFFFF) != (d.accent & 0xFFFFFF)) {
            theme = Theme.of(d.theme, d.accent);
            themeKey = key;
            themeAccent = d.accent;
        }
        return theme;
    }

    public static void save() {
        config.save(HUD);
    }

    private static final java.util.concurrent.ConcurrentLinkedQueue<Runnable> LATER = new java.util.concurrent.ConcurrentLinkedQueue<>();

    /** Arka plan iş parçacığından oyunun ana iş parçacığına iş aktar (bir sonraki tick'te çalışır) */
    public static void later(Runnable r) {
        LATER.add(r);
    }

    public static void tick() {
        for (Runnable r; (r = LATER.poll()) != null; ) {
            Runnable job = r;
            safe("later", job);
        }
        safe("handoff", () -> dev.west.hud.mods.Handoff.tick(game));
        safe("update-hint", () -> dev.west.hud.mods.UpdateHint.tick(game));
        // Launcher'ın yaptığı ayar değişikliklerini ~2 sn'de bir yakala
        if (++ticks % 40 == 0) safe("config", () -> config.reloadIfChanged(HUD));
        safe("stats", () -> stats.tick(game));
        // Dünyadan çıkınca bu oturumun performans ölçümü launcher'a gider
        if (!game.inWorld()) safe("perf", () -> dev.west.hud.mods.PerfRecorder.finish(game));
    }

    public static void renderHud(Gfx g) {
        if (game.inWorld()) safe("perf", () -> dev.west.hud.mods.PerfRecorder.frame(game));
        safe("handoff-overlay", () -> dev.west.hud.mods.Handoff.overlay(g));
        safe("update-hint", () -> dev.west.hud.mods.UpdateHint.overlay(g));
        if (config != null && !config.data.hudEnabled && !editorOpen) return;
        safe("hud", () -> HUD.render(g, game, theme(), editorOpen));
    }

    public static WestScreen menu() {
        return new MenuScreen();
    }

    /** West başlık ekranı (Minecraft'ın ana menüsünün yerine) */
    public static WestScreen home() {
        return config != null && config.data.spaceMenu && game != null && game.supportsSpaceMenu()
                ? new dev.west.hud.screen.SpaceHome() : new dev.west.hud.screen.TitleHome();
    }

    /** Uzay menüsü açık ve bu sürümde çalışıyor mu */
    public static boolean spaceMenu() {
        return customTitle() && config.data.spaceMenu && game != null && game.supportsSpaceMenu();
    }

    public static boolean customTitle() {
        return config != null && config.data.customTitle;
    }

    public static WestScreen editor(WestScreen back) {
        return new EditorScreen(back);
    }

    public static boolean fullbright() {
        return config != null && config.data.fullbright;
    }

    /** Bir HUD/menü hatası oyunu asla çökertmesin; hatayı bir kez günlüğe yaz. */
    private static final java.util.Set<String> reported = new java.util.HashSet<>();

    /** Bu oturumda hata veren parçalar (testler bunun boş kaldığını denetler) */
    public static java.util.Set<String> failures() {
        return java.util.Collections.unmodifiableSet(reported);
    }

    public static void safe(String where, Runnable r) {
        try {
            r.run();
        } catch (Throwable e) {
            if (reported.add(where)) LOG.error("West Companion ({}) hatası; bu özellik atlanıyor", where, e);
        }
    }
}
