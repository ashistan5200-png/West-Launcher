package dev.west.hud.space;

/** Yumuşatma eğrileri ve yaylı takip. */
final class Ease {
    private Ease() {}

    static float clamp(float x) { return x < 0 ? 0 : x > 1 ? 1 : x; }

    /** t, [from, from+len] aralığında 0–1 */
    static float span(float t, float from, float len) { return clamp((t - from) / len); }

    static float outCubic(float x) { float i = 1 - x; return 1 - i * i * i; }

    static float outQuint(float x) { float i = 1 - x; return 1 - i * i * i * i * i; }

    static float inCubic(float x) { return x * x * x; }

    static float inOutCubic(float x) { return x < .5f ? 4 * x * x * x : 1 - (float) Math.pow(-2 * x + 2, 3) / 2; }

    static float inOutQuint(float x) { return x < .5f ? 16 * x * x * x * x * x : 1 - (float) Math.pow(-2 * x + 2, 5) / 2; }

    static float inOutSine(float x) { return (float) (-(Math.cos(Math.PI * x) - 1) / 2); }

    static float outBack(float x) {
        float c = 1.4f, i = x - 1;
        return 1 + (c + 1) * i * i * i + c * i * i;
    }

    static float lerp(float a, float b, float t) { return a + (b - a) * t; }

    /** Kare hızından bağımsız yumuşak takip */
    static float follow(float now, float goal, float speed, float dt) {
        return now + (goal - now) * (1 - (float) Math.exp(-speed * dt));
    }

    static int argb(int a, int rgb) { return (Math.max(0, Math.min(255, a)) << 24) | (rgb & 0xFFFFFF); }

    static int mix(int a, int b, float t) {
        int out = 0;
        for (int s = 0; s < 32; s += 8) out |= (Math.round(lerp((a >>> s) & 255, (b >>> s) & 255, clamp(t))) & 255) << s;
        return out;
    }

    static int shade(int argb, float k) {
        int r = Math.min(255, Math.round(((argb >> 16) & 255) * k)), g = Math.min(255, Math.round(((argb >> 8) & 255) * k)), b = Math.min(255, Math.round((argb & 255) * k));
        return (argb & 0xFF000000) | (r << 16) | (g << 8) | b;
    }
}
