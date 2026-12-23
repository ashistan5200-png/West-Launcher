package dev.west.hud.space;

import org.joml.Vector3f;

/**
 * Dünyaya varış: beyazın içinden gökyüzü, gökten inen ışık, yere iniş, doğrulma; kamera karakterin çevresinden
 * dolanıp gözlerine girer. Tavanı alçak yerlerde (ev, mağara) karakter gökten inmek yerine ışıktan belirir.
 */
public final class Landing extends Cutscene {
    private static final float IMPACT = 1.75f, END = 5.35f;

    private final float sky;
    private final boolean inside;
    private final Vector3f from = new Vector3f(), velocity = new Vector3f(), old = new Vector3f();
    private boolean landed;

    public Landing(double x, double y, double z, float yaw, float pitch, float eye, float bright, boolean slim, Ray ray) {
        super(END, x, y, z, yaw, pitch, eye, bright, slim, ray);
        float open = ceiling(46);
        inside = open < 9;
        sky = inside ? Math.max(1.4f, open - .8f) : open;
        survey();
        polar(from, -118, inside ? 0 : 17, inside ? 0 : Math.min(38, sky));
        for (int i = 0; i < joint.length; i++) joint[i].x = inside ? Figure.TUCK[i] : Figure.FLY[i];
    }

    @Override
    void path(float t) {
        // iniş: yukarıdan, dolanarak yere yakın üç çeyrek plana
        float down = Motion.ease(t / 2.35f), turn = Motion.ease(t / 2.7f), round = Motion.ease((t - 2.75f) / 2.15f), in = Motion.ease((t - 3.7f) / 1.65f);
        float high = Math.min(inside ? 2.6f : 11, sky * .6f), far = inside ? 4.6f : 11.5f;
        float a = Motion.lerp(Motion.lerp(angle + (inside ? 58 : 96), angle, turn) - 5 * Motion.span(t, 2, 2), 180, round);
        float r = Motion.lerp(Motion.lerp(far, 2.95f, down), 2.6f, round) * (1 - in);
        float h = Motion.lerp(Motion.lerp(Motion.lerp(high, low, down), eye + .45f, round), eye, in);
        polar(eyeAt, a, r, h);
        // önce gökyüzündeki ışığa, sonra karaktere, en sonda onun baktığı yere
        // (bakış ışığın kısa bir ortalamasını izler: çarpma anında kamera birden durmaz)
        Vector3f c = new Vector3f();
        look.zero();
        for (int i = 0; i < 9; i++) {
            comet(t - .30f + i * .05f, c);
            look.add(c);
        }
        look.mul(inside ? 0 : (.42f + .32f * Motion.ease((t - .65f) / .95f)) / 9).add(0, Motion.lerp(.72f, 1.05f, Motion.ease((t - 2.2f) / .9f)), 0);
        float gaze = Motion.ease((t - 3.25f) / 1.75f);
        look.lerp(new Vector3f(ahead).mul(7).add(0, eye, 0), gaze);
    }

    private void comet(float t, Vector3f out) {
        float s = Motion.clamp(t / IMPACT), k = 1 - s * (.42f + .58f * s);
        // düz değil, kavisli bir iniş
        out.set(from.x * k * (.55f + .45f * k), from.y * k, from.z * k * (.55f + .45f * k));
    }

    @Override
    void act(float h) {
        float gone = time - IMPACT;
        if (gone < 0) {
            old.set(body);
            if (inside) body.set(0, .55f * (1 - Motion.in(time / IMPACT)), 0);
            else comet(time, body);
            velocity.set(body).sub(old).div(h);
            // son anda ayaklar öne gelir
            pose(inside ? Figure.TUCK : time > IMPACT - .42f ? Figure.BRAKE : Figure.FLY, 2.6f, .8f, h);
            place(body.y, false, inside ? 0 : 2.35f * (1 - Motion.ease((time - IMPACT + .5f) / .42f)));
            heat = 1;
            trail(h, inside ? 0 : 1, 1.4f, velocity);
            if (inside) gather(h);
            return;
        }
        body.zero();
        if (!landed) {
            landed = true;
            shake = inside ? .5f : 1.5f;
            burst(inside ? 26 : 60, inside ? 2.4f : 5.2f, inside ? 1.8f : 3.2f);
        }
        shake = Motion.follow(shake, 0, 5.5f, h);
        // çarpmanın ağırlığı: hızla çömelir, bekler, sonra doğrulur
        boolean up = gone > .72f;
        pose(up ? Figure.STAND : Figure.LAND, up ? 1.05f : 3.6f, up ? .86f : .62f, h);
        place(0, true, 0);
        heat = 1 - Motion.ease(gone / 1.05f);
        trail(h, 0, 1, velocity);
        if (heat > .15f && fx.random.nextFloat() < h * 26)
            fx.bit(fx.spread() * .35f, .3f + fx.random.nextFloat() * 1.2f, fx.spread() * .35f, fx.spread() * .4f, 2.6f, fx.spread() * .4f, .018f + .02f * fx.random.nextFloat(), .9f, 0xFFFFD9A0, true, .5f);
    }

    private float gathered;

    /** İçeride: ışık küpleri karakterin olacağı yere toplanır */
    private void gather(float h) {
        gathered += h * 42;
        while (gathered > 1) {
            gathered--;
            float a = fx.random.nextFloat() * 6.2832f, r = 1.5f + .6f * fx.random.nextFloat(), y = .2f + 1.5f * fx.random.nextFloat(), life = .55f;
            fx.bit((float) Math.cos(a) * r, y, (float) Math.sin(a) * r, (float) -Math.cos(a + .5f) * r / life, (1 - y) / life + 3, (float) -Math.sin(a + .5f) * r / life, .03f + .03f * fx.random.nextFloat(), life, 0xFFFFE2B0, true, .2f);
        }
    }

    @Override
    void lights(Mesh mesh, Cam cam) {
        float gone = time - IMPACT;
        if (gone < 0) return;
        float k = Motion.out(gone / .75f), fade = 1 - Motion.ease(gone / .8f), r = .4f + (inside ? 2 : 4.6f) * k;
        if (fade > 0) {
            ring(r * .62f, r, 0xFFC070, Motion.argb(.75f * fade, 0xFFC070), Mesh.ADD);
            ring(r, r * 1.12f, Motion.argb(.75f * fade, 0xFFC070), 0xFFC070, Mesh.ADD);
            ring(0, 1.9f, Motion.argb(.8f * fade, 0xFFB060), 0xFFB060, Mesh.ADD);
        }
        float flash = 1 - Motion.span(gone, 0, .32f);
        glow(new Vector3f(0, .5f, 0), 3.4f, Motion.argb(flash * flash, 0xFFE9C8));
    }

    @Override
    float white() { return 1 - Motion.ease(time / .75f); }
}
