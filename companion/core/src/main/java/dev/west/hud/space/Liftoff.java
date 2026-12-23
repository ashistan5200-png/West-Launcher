package dev.west.hud.space;

import org.joml.Vector3f;

/** Dünyadan ayrılış: kamera gözlerden çıkıp öne dolanır; karakter çömelir, göğe fırlar, ekran beyaza boğulur. */
public final class Liftoff extends Cutscene {
    private static final float JUMP = 1.45f, END = 2.65f;
    private final Vector3f velocity = new Vector3f();
    private boolean gone;

    public Liftoff(double x, double y, double z, float yaw, float pitch, float eye, float bright, boolean slim, Ray ray) {
        super(END, x, y, z, yaw, pitch, eye, bright, slim, ray);
        heart = .8f;
        survey();
        place(0, true, 0);
    }

    private static float height(float t) {
        float u = Math.max(0, t - JUMP);
        return 2.5f * u + 19 * u * u;
    }

    @Override
    void path(float t) {
        float back = Motion.ease((t + .06f) / 1.15f), round = Motion.ease((t - .08f) / 1.45f), sink = Motion.ease((t - .3f) / 1.15f);
        polar(eyeAt, Motion.lerp(180, angle, round), 3.5f * back, Motion.lerp(eye + .35f * back, low, sink) + .10f * height(t - .1f));
        // karakter fırlayınca bakış biraz gecikerek peşinden kalkar
        look.set(ahead).mul(7).add(0, eye, 0).lerp(new Vector3f(0, .95f, 0), Motion.ease(t / 1.05f));
        look.y += .92f * height(t - .07f);
    }

    @Override
    void act(float h) {
        float t = time - JUMP;
        if (t < 0) {
            boolean down = time > .74f;
            pose(down ? Figure.SQUAT : Figure.STAND, down ? 1.7f : 2, .8f, h);
            place(0, true, 0);
            heat = .75f * Motion.ease((time - .9f) / .6f);
            trail(h, 0, 1, velocity);
            shake = .35f * Motion.ease((time - .9f) / .55f);
            return;
        }
        if (!gone) {
            gone = true;
            shake = 1.3f;
            burst(52, 4.6f, 3);
        }
        shake = Motion.follow(shake, .25f, 5, h);
        pose(Figure.RISE, 3.4f, .66f, h);
        body.y = height(time);
        velocity.set(0, 2.5f + 38 * t, 0);
        place(body.y, false, 0);
        heat = .75f;
        trail(h, 1, 1.4f, velocity);
    }

    @Override
    void lights(Mesh mesh, Cam cam) {
        float t = time - JUMP;
        if (t < 0) {
            float k = Motion.ease((time - .95f) / .6f);
            ring(0, 1.5f, Motion.argb(.55f * k, 0xFFB060), 0xFFB060, Mesh.ADD);
            return;
        }
        float k = Motion.out(t / .7f), fade = 1 - Motion.ease(t / .75f), r = .4f + 4 * k;
        if (fade <= 0) return;
        ring(r * .62f, r, 0xFFC070, Motion.argb(.75f * fade, 0xFFC070), Mesh.ADD);
        ring(r, r * 1.12f, Motion.argb(.75f * fade, 0xFFC070), 0xFFC070, Mesh.ADD);
        ring(0, 1.8f, Motion.argb(.75f * fade, 0xFFB060), 0xFFB060, Mesh.ADD);
    }

    @Override
    float white() { return Motion.ease((time - 1.9f) / .7f); }
}
