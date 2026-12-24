package dev.west.hud.screen;

import dev.west.hud.Tr;
import dev.west.hud.WestHud;
import dev.west.hud.api.Game;
import dev.west.hud.api.Gfx;
import dev.west.hud.space.Cutscene;
import dev.west.hud.space.Landing;
import dev.west.hud.space.Liftoff;
import dev.west.hud.space.Motion;
import dev.west.hud.space.SpaceScene;
import dev.west.hud.ui.Theme;

/**
 * Dünyanın içinde oynayan sahneler: varış (uzaydan gezegene dalış ve yere iniş) ile ayrılış (göğe fırlama).
 * Oyunda yalnızca kamera değişir. Herhangi bir tuş ya da tıklama atlar.
 */
public final class Cinema implements WestScreen {
    private final Runnable then;
    private final boolean leaving, film;
    private final Motion.Clock clock = new Motion.Clock();
    private Cutscene scene;
    private boolean diving, fading, done;
    private float fade, bars;
    private int blind;

    private Cinema(boolean leaving, boolean film, Runnable then) {
        this.leaving = leaving;
        this.film = film;
        this.then = then;
        diving = !leaving && SpaceScene.get().launching();
        if (diving) SpaceScene.get().dive();
    }

    /** Yükleme bitti. film: iniş sahnesi açık; değilse yalnızca gezegene dalıp dünyaya açılır. */
    public static Cinema arrival(boolean film) { return new Cinema(false, film, null); }

    /** Dünyadan çıkılıyor; sahne bitince (ya da atlanınca) then çalışır. */
    public static Cinema departure(Runnable then) { return new Cinema(true, true, then); }

    /** Kamera her karede, dünya çizilmeden önce burayı çağırır; null: oyunun kendi kamerası */
    public Cutscene advance() {
        Game game = WestHud.game;
        if (done || fading || !film || !game.inWorld()) return null;
        blind = 0;
        if (scene == null) {
            Cutscene.Ray ray = game::clip;
            scene = leaving ? new Liftoff(game.x(), game.y(), game.z(), game.yaw(), game.pitch(), game.eyeHeight(), game.brightness(), game.slimSkin(), game.perspective(), ray)
                    : new Landing(game.x(), game.y(), game.z(), game.yaw(), game.pitch(), game.eyeHeight(), game.brightness(), game.slimSkin(), game.perspective(), ray);
        }
        // uzaydan dalış sürerken film ilk karesinde bekler: o sırada arazi yüklenir
        float dt = clock.tick();
        scene.advance(diving ? 0 : dt);
        return scene;
    }

    /** Karakteri sahne çiziyor: oyunun kendi karakteri aynı yerde ikinci kez görünmesin */
    public boolean staged() { return film && !done && !fading; }

    @Override
    public void render(Gfx g, int mx, int my, float delta) {
        int w = g.width(), h = g.height();
        if (done) {
            // çıkış işlenene kadarki kareler: beyaz kesilmesin
            if (leaving) g.fill(0, 0, w, h, 0xFFFFFFFF);
            return;
        }
        if (diving) {
            SpaceScene space = SpaceScene.get();
            SpaceHome.sounds();
            boolean drawn = g.mesh(space.frame(w, h).finish());
            if (!drawn || space.diveDone()) {
                space.reset();
                diving = false;
                fading = !film;
                clock.tick();
            }
            if (drawn) {
                if (diving) {
                    g.nextLayer();
                    SpaceHome.layers(g, space);
                }
                return;
            }
        }
        if (fading) {
            fade += clock.tick();
            float k = Math.max(0, 1 - fade / .7f);
            g.fill(0, 0, w, h, Theme.alpha(0xFFFFFFFF, Math.round(255 * k * k * (3 - 2 * k))));
            if (k <= 0) finish();
            return;
        }
        // kamera bağlanamadıysa (başka mod engelliyorsa) ya da oyuncu hasar aldıysa sahneyi bırak
        if (++blind > 3 || scene == null || !leaving && WestHud.game.hurt() || scene.over()) {
            if (blind > 3 || scene != null) finish();
            if (leaving) g.fill(0, 0, w, h, 0xFFFFFFFF);
            return;
        }
        g.mesh(scene.frame(w, h, WestHud.game.fov()).finish());
        g.nextLayer();
        float t = scene.time(), left = scene.end() - t;
        bars = smooth((leaving ? t - .1f : t) / .7f) * smooth(left / (leaving ? .55f : .8f));
        int bar = Math.round(h * .11f * bars);
        g.fill(0, 0, w, bar, 0xFF000000);
        g.fill(0, h - bar, w, h, 0xFF000000);
        float hint = smooth((t - .8f) / .5f) * smooth((left - 1.2f) / .5f);
        if (hint > .05f && !leaving) {
            String s = Tr.t("Atlamak için bir tuşa bas");
            g.text(s, w - g.textWidth(s) - 10, h - bar + (bar - 8) / 2, Theme.alpha(0xFFFFFFFF, Math.round(150 * hint)), false);
        }
    }

    private static float smooth(float x) {
        x = Math.max(0, Math.min(1, x));
        return x * x * (3 - 2 * x);
    }

    private void finish() {
        if (done) return;
        done = true;
        if (then != null) then.run();
        else WestHud.game.closeScreen();
    }

    private void skip() {
        if (diving || scene == null || scene.time() < .3f) return;
        finish();
    }

    /** Dünya bu sahne sürerken durur mu */
    public boolean leaving() { return leaving; }

    @Override
    public void mouseClicked(double x, double y, int button) { skip(); }

    @Override
    public boolean keyPressed(int key) {
        skip();
        return true;
    }

    @Override
    public void removed() {
        done = true;
        if (diving) SpaceScene.get().reset();
    }
}
