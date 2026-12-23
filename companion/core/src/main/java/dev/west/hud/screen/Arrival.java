package dev.west.hud.screen;

import dev.west.hud.Tr;
import dev.west.hud.WestHud;
import dev.west.hud.api.Game;
import dev.west.hud.api.Gfx;
import dev.west.hud.space.Assembly;
import dev.west.hud.ui.Theme;

/**
 * Dünyaya giriş sahnesi: beyazdan açılır, kamera araziyi dolaşır, gökten inen küpler oyuncuyu oluşturur,
 * sonra kamera gözlerine süzülür. Herhangi bir tuş ya da tıklama atlar. Yalnızca kamera değişir.
 */
public final class Arrival implements WestScreen {
    /** Adaptörün kamerayı oturtacağı yer */
    public static final class CameraPose {
        public double x, y, z;
        public float yaw, pitch, fov;
        /** true iken oyuncunun gerçek modeli çizilir */
        public boolean showPlayer;
    }

    private static final float END = 5.6f;

    private final CameraPose pose = new CameraPose();
    private final Assembly assembly = new Assembly();
    private float time;
    private long last;
    private double px, py, pz;
    private float yaw0, pitch0;
    private boolean started, done;
    private int framesWithoutCamera;

    /** Kamera her karede, dünya çizilmeden önce burayı çağırır */
    public CameraPose advance() {
        Game game = WestHud.game;
        if (done || !game.inWorld()) return null;
        framesWithoutCamera = 0;
        long now = System.nanoTime();
        float dt = last == 0 ? 0 : Math.min(.05f, (now - last) / 1e9f);
        last = now;
        if (!started) {
            started = true;
            px = game.x();
            py = game.y();
            pz = game.z();
            yaw0 = game.yaw();
            pitch0 = game.pitch();
            assembly.build(yaw0, game.slimSkin());
        }
        time += dt;

        float eye = game.eyeHeight();
        float a, radius, height, lx, ly, lz;
        float e1 = inOutSine(span(time, 0, 3.6f));
        a = yaw0 + lerp(155, 28, e1);
        radius = lerp(10, 4.2f, e1);
        height = lerp(6.5f, 1.8f, e1);
        lx = 0;
        ly = lerp(.4f, 1.1f, e1);
        lz = 0;
        float e2 = inOutQuint(span(time, 3.7f, 1.8f));
        if (e2 > 0) {
            a = lerp(a, yaw0 + 180, e2);
            radius = lerp(radius, 0, e2);
            height = lerp(height, eye, e2);
        }
        double[] dir = dir(a);
        float cx = (float) (dir[0] * radius), cy = height, cz = (float) (dir[2] * radius);
        // arazi kamerayı kapatıyorsa yaklaş
        if (radius > .5f) {
            float k = game.clip(px, py + 1.2, pz, px + cx, py + cy, pz + cz);
            if (k < 1) {
                float f = Math.max(.15f, k * .9f);
                cx *= f;
                cz *= f;
                cy = 1.2f + (cy - 1.2f) * f;
            }
        }
        float tx = lx - cx, ty = ly - cy, tz = lz - cz;
        float len = (float) Math.sqrt(tx * tx + ty * ty + tz * tz);
        float lookYaw = len < 1e-3f ? yaw0 : (float) Math.toDegrees(Math.atan2(-tx, tz));
        float lookPitch = len < 1e-3f ? pitch0 : (float) -Math.toDegrees(Math.asin(ty / len));
        float settle = e2 * e2;
        pose.x = px + cx;
        pose.y = py + cy;
        pose.z = pz + cz;
        pose.yaw = lookYaw + wrap(yaw0 - lookYaw) * settle;
        pose.pitch = lerp(lookPitch, pitch0, settle);
        pose.fov = game.fov();
        double near = Math.sqrt(cx * cx + (cy - eye) * (cy - eye) + cz * cz);
        pose.showPlayer = time >= Assembly.DONE && near > 1.1;
        return pose;
    }

    private static double[] dir(float yaw) {
        double r = Math.toRadians(yaw);
        return new double[] { -Math.sin(r), 0, Math.cos(r) };
    }

    @Override
    public void render(Gfx g, int mx, int my, float delta) {
        int w = g.width(), h = g.height();
        // kamera bağlanamadıysa (başka mod engelliyorsa) sahneyi bırak
        if (++framesWithoutCamera > 3 || WestHud.game.hurt() || time > END) {
            finish();
            return;
        }
        if (started) g.mesh(assembly.frame(w, h, time, (float) (pose.x - px), (float) (pose.y - py), (float) (pose.z - pz), pose.yaw, pose.pitch, pose.fov).finish());
        g.nextLayer();
        int bar = Math.round(h * .11f * outCubic(span(time, 0, .5f)) * (1 - inCubic(span(time, END - .35f, .35f))));
        g.fill(0, 0, w, bar, 0xFF000000);
        g.fill(0, h - bar, w, h, 0xFF000000);
        float white = 1 - span(time, .05f, .75f);
        if (white > 0) g.fill(0, 0, w, h, Theme.alpha(0xFFFFFFFF, Math.round(255 * white * white)));
        float hint = span(time, 1f, .4f) * (1 - span(time, 3.5f, .4f));
        if (hint > .05f) {
            String s = Tr.t("Atlamak için bir tuşa bas");
            g.text(s, w - g.textWidth(s) - 10, h - bar + (bar - 8) / 2, Theme.alpha(0xFFFFFFFF, Math.round(150 * hint)), false);
        }
    }

    private void finish() {
        if (done) return;
        done = true;
        WestHud.game.closeScreen();
    }

    public boolean done() {
        return done;
    }

    @Override
    public void mouseClicked(double x, double y, int button) {
        if (time > .3f) finish();
    }

    @Override
    public boolean keyPressed(int key) {
        if (time > .3f) finish();
        return true;
    }

    @Override
    public void removed() {
        done = true;
    }

    private static float span(float t, float from, float len) {
        return Math.max(0, Math.min(1, (t - from) / len));
    }

    private static float lerp(float a, float b, float t) { return a + (b - a) * t; }

    private static float inOutSine(float x) { return (float) (-(Math.cos(Math.PI * x) - 1) / 2); }

    private static float inOutQuint(float x) { return x < .5f ? 16 * x * x * x * x * x : 1 - (float) Math.pow(-2 * x + 2, 5) / 2; }

    private static float outCubic(float x) { return 1 - (1 - x) * (1 - x) * (1 - x); }

    private static float inCubic(float x) { return x * x * x; }

    private static float wrap(float deg) {
        float d = deg % 360;
        return d > 180 ? d - 360 : d < -180 ? d + 360 : d;
    }
}
