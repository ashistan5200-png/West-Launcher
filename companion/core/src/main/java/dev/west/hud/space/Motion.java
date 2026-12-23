package dev.west.hud.space;

import org.joml.Quaternionf;
import org.joml.Vector3f;

/**
 * Hareketin temeli. Sahnede hiçbir şey "A'dan B'ye lerp" ile gitmez:
 * <ul>
 *   <li>{@link Smooth}: hedefi yumuşak başlayıp uzun bir kuyrukla yakalar; yolun ortasında hedef değişse de hız sıçramaz</li>
 *   <li>{@link Spring}: hedefi geçip geri döner (uzuvların savrulması)</li>
 *   <li>{@link #quintic}: verilen konum ve hızdan başlayıp hedefte duran en az sarsıntılı yol</li>
 *   <li>{@link #noise}: sinüs gibi tekrar etmeyen, yavaş ve pürüzsüz salınım</li>
 * </ul>
 */
public final class Motion {
    private Motion() {}

    /** Simülasyon adımı: kare hızı ne olursa olsun yaylar aynı davranır */
    static final float STEP = 1f / 120f;

    /** Gerçek zaman adımı. Uzun donmalarda (dünya yüklenirken) sahne sıçramaz, kaldığı yerden sürer. */
    public static final class Clock {
        private long last;

        public float tick() {
            long now = System.nanoTime();
            float dt = last == 0 ? 0 : (now - last) / 1e9f;
            last = now;
            return dt > .25f ? 1f / 60f : dt;
        }
    }

    static float clamp(float x) { return x < 0 ? 0 : x > 1 ? 1 : x; }

    static float clamp(float x, float lo, float hi) { return x < lo ? lo : x > hi ? hi : x; }

    static float lerp(float a, float b, float t) { return a + (b - a) * t; }

    /** t'nin [from, from+len] aralığındaki yeri (0–1) */
    static float span(float t, float from, float len) { return clamp((t - from) / len); }

    /** En az sarsıntılı 0→1 (başta ve sonda hız ve ivme sıfır) */
    static float ease(float x) {
        x = clamp(x);
        return x * x * x * (10 + x * (6 * x - 15));
    }

    /** Hızlı başlayıp uzun uzun yavaşlayan */
    static float out(float x) {
        float i = 1 - clamp(x);
        return 1 - i * i * i;
    }

    /** Yavaş başlayıp hızlanan */
    static float in(float x) {
        x = clamp(x);
        return x * x * x;
    }

    /** 0→1→0 yumuşak tepe */
    static float bump(float x) {
        x = clamp(x);
        float s = 4 * x * (1 - x);
        return s * s * (3 - 2 * s);
    }

    /** Kare hızından bağımsız üstel yaklaşma */
    static float follow(float now, float goal, float speed, float dt) {
        return goal + (now - goal) * (float) Math.exp(-speed * dt);
    }

    static float wrap(float a) {
        a %= (float) (Math.PI * 2);
        return a > Math.PI ? a - (float) (Math.PI * 2) : a < -Math.PI ? a + (float) (Math.PI * 2) : a;
    }

    /** p0 noktasından v0 hızıyla başlayıp T saniye sonra p1'de duran beşinci derece yol; t anındaki konum */
    static float quintic(float p0, float v0, float p1, float T, float t) {
        if (t >= T) return p1;
        float d = p0 - p1, t2 = t * t, t3 = t2 * t, T2 = T * T, T3 = T2 * T;
        float c3 = -(20 * d + 12 * v0 * T) / (2 * T3), c4 = (30 * d + 16 * v0 * T) / (2 * T3 * T), c5 = -(12 * d + 6 * v0 * T) / (2 * T3 * T2);
        return p1 + d + v0 * t + c3 * t3 + c4 * t3 * t + c5 * t3 * t2;
    }

    private static float hash(int n, int seed) {
        int h = n * 374761393 + seed * 668265263;
        h = (h ^ (h >>> 13)) * 1274126177;
        return ((h ^ (h >>> 16)) & 0xFFFF) / 32767.5f - 1;
    }

    /** -1…1 arası pürüzsüz gürültü; t birimi başına yaklaşık bir yön değişimi */
    static float noise(float t, int seed) {
        int i = (int) Math.floor(t);
        float f = t - i, u = f * f * f * (10 + f * (6 * f - 15));
        // eğimli gürültü: tam sayılarda durup beklemez
        float a = hash(i, seed) * f, b = hash(i + 1, seed) * (f - 1);
        return clamp(lerp(a, b, u) * 2.6f, -1, 1);
    }

    static int argb(float a, int rgb) { return (Math.round(clamp(a) * 255) << 24) | (rgb & 0xFFFFFF); }

    static int mix(int a, int b, float t) {
        t = clamp(t);
        int out = 0;
        for (int s = 0; s < 32; s += 8) out |= (Math.round(lerp((a >>> s) & 255, (b >>> s) & 255, t)) & 255) << s;
        return out;
    }

    /** Rengi kanal kanal ışıkla çarpar */
    static int lit(int argb, float r, float g, float b) {
        int x = Math.min(255, Math.round(((argb >> 16) & 255) * r)), y = Math.min(255, Math.round(((argb >> 8) & 255) * g)), z = Math.min(255, Math.round((argb & 255) * b));
        return (argb & 0xFF000000) | (x << 16) | (y << 8) | z;
    }

    /** Art arda iki kritik sönümlü takip: yumuşak kalkış, uzun iniş, hiç sekme */
    static final class Smooth {
        float x, v, y, w;

        Smooth() {}

        Smooth(float x) { snap(x); }

        void snap(float to) {
            x = y = to;
            v = w = 0;
        }

        /** Değeri d kadar öteler, hareketi bozmaz (açı sarması için) */
        void shift(float d) {
            x += d;
            y += d;
        }

        float step(float goal, float omega, float dt) {
            float e = (float) Math.exp(-omega * dt);
            float d = x - goal, t = (v + omega * d) * dt;
            v = (v - omega * t) * e;
            x = goal + (d + t) * e;
            d = y - x;
            t = (w + omega * d) * dt;
            w = (w - omega * t) * e;
            y = x + (d + t) * e;
            return y;
        }
    }

    /** Az sönümlü yay: hedefi hafifçe geçip oturur */
    static final class Spring {
        float x, v;

        float step(float goal, float hz, float damping, float dt) {
            float k = (float) (Math.PI * 2) * hz;
            v += ((goal - x) * k * k - v * 2 * damping * k) * dt;
            return x += v * dt;
        }
    }

    /** Yönelim yayı: hedef dönüşe en kısa yoldan döner, biraz geçer, oturur */
    static final class Turn {
        final Quaternionf q = new Quaternionf();
        final Vector3f w = new Vector3f();
        private final Quaternionf e = new Quaternionf();

        void step(Quaternionf goal, float hz, float damping, float dt) {
            goal.mul(e.set(q).conjugate(), e);
            if (e.w < 0) e.set(-e.x, -e.y, -e.z, -e.w);
            float s = (float) Math.sqrt(e.x * e.x + e.y * e.y + e.z * e.z);
            float a = 2 * (float) Math.atan2(s, e.w), n = s < 1e-5f ? 0 : a / s;
            float k = (float) (Math.PI * 2) * hz;
            w.x += (e.x * n * k * k - w.x * 2 * damping * k) * dt;
            w.y += (e.y * n * k * k - w.y * 2 * damping * k) * dt;
            w.z += (e.z * n * k * k - w.z * 2 * damping * k) * dt;
            float len = w.length() * dt;
            if (len > 1e-6f) {
                float si = (float) Math.sin(len / 2) / (len / dt);
                e.set(w.x * si, w.y * si, w.z * si, (float) Math.cos(len / 2));
                e.mul(q, q).normalize();
            }
        }
    }
}
