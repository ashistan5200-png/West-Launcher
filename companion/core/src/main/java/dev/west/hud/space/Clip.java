package dev.west.hud.space;

import java.util.ArrayList;
import java.util.List;

/**
 * Elle kurgulanmış hareket: ana pozlar ve zamanları. Kanallar arası geçiş tekdüze eğridir (ana pozda yavaşlar, ara
 * pozdan akarak geçer, hedefi kendiliğinden aşmaz); aşma ve oturma pozların içindedir.
 * El ve ayaklar gövdeden biraz sonra gelir (örtüşen hareket).
 */
final class Clip {
    // poz kanalları: bel, baş (eğim, dönüş, yan), eller ve ayaklar (dışa, yukarı, öne; piksel) + dirsek/diz açıklığı, gövde kayması, gövde dönüşü
    static final int WX = 0, WY = 1, WZ = 2, HX = 3, HY = 4, HZ = 5, RH = 6, LH = 10, RF = 14, LF = 18, BX = 22, BY = 23, BZ = 24, TX = 25, TY = 26, TZ = 27, SIZE = 28;
    private static final float[] LAG = { 0, 0, 0, .05f, .03f, .05f, .06f, .06f, .06f, .03f, .075f, .075f, .075f, .04f, .05f, .05f, .05f, .03f, .085f, .085f, .085f, .05f, 0, 0, 0, 0, 0, 0 };

    private final List<float[]> poses = new ArrayList<>();
    private final List<Float> times = new ArrayList<>();
    private float[][] slope;
    private float[] at;
    /** Döngünün başladığı an (eksi: döngü yok) */
    private float loop = -1;
    /** Başın sahnedeki bakış noktasını izleme payı */
    float gaze = 1;
    /** Uzuvların savrulma payı */
    float loose = 1;
    float length;
    /** Ayaklar yere sabit; bu andan sonra serbest */
    float planted;

    Clip key(float t, float[] pose) {
        times.add(t);
        poses.add(pose);
        length = t;
        return this;
    }

    Clip loop(float from) {
        loop = from;
        return this;
    }

    Clip gaze(float g) {
        gaze = g;
        return this;
    }

    Clip loose(float l) {
        loose = l;
        return this;
    }

    Clip plant() {
        planted = 1e9f;
        return this;
    }

    Clip plant(float until) {
        planted = until;
        return this;
    }

    boolean loops() { return loop >= 0; }

    private void bake() {
        int n = poses.size();
        at = new float[n];
        for (int i = 0; i < n; i++) at[i] = times.get(i);
        int first = 0;
        if (loop >= 0) while (at[first] < loop - 1e-4f) first++;
        slope = new float[n][SIZE];
        for (int i = 0; i < n; i++)
            for (int c = 0; c < SIZE; c++) {
                boolean start = i == 0, stop = i == n - 1;
                if ((start || stop) && loop < 0 || start && first > 0) continue;
                // döngüde ilk ve son poz aynıdır: eğim öbür uçtan alınır
                float dl, sl, dr, sr;
                if (start) { dl = at[n - 1] - at[n - 2]; sl = (poses.get(n - 1)[c] - poses.get(n - 2)[c]) / dl; }
                else { dl = at[i] - at[i - 1]; sl = (poses.get(i)[c] - poses.get(i - 1)[c]) / dl; }
                if (stop) { dr = at[first + 1] - at[first]; sr = (poses.get(first + 1)[c] - poses.get(first)[c]) / dr; }
                else { dr = at[i + 1] - at[i]; sr = (poses.get(i + 1)[c] - poses.get(i)[c]) / dr; }
                if (sl * sr <= 0) continue;
                float w1 = 2 * dr + dl, w2 = dr + 2 * dl;
                slope[i][c] = (w1 + w2) / (w1 / sl + w2 / sr);
            }
        if (first > 0) slope[first] = slope[n - 1].clone();
    }

    private float wrap(float t) {
        if (loop >= 0 && t > length) return loop + (t - loop) % (length - loop);
        return Math.max(0, Math.min(length, t));
    }

    void sample(float time, float[] out) {
        if (slope == null) bake();
        int k = 0;
        float last = -1, u = 0, d = 1;
        for (int c = 0; c < SIZE; c++) {
            float t = wrap(Math.max(0, time - LAG[c]));
            if (t != last) {
                last = t;
                k = 0;
                while (k < at.length - 2 && t > at[k + 1]) k++;
                d = at[k + 1] - at[k];
                u = (t - at[k]) / d;
            }
            float u2 = u * u, u3 = u2 * u;
            out[c] = poses.get(k)[c] * (2 * u3 - 3 * u2 + 1) + slope[k][c] * d * (u3 - 2 * u2 + u) + poses.get(k + 1)[c] * (3 * u2 - 2 * u3) + slope[k + 1][c] * d * (u3 - u2);
        }
    }

    /**
     * Hareketi oynatır. Başka harekete geçerken poz ve hızı devralır, aradaki farkı pürüzsüzce eritir: hiçbir geçişte
     * duraksama ya da sıçrama olmaz.
     */
    static final class Player {
        final float[] pose = new float[SIZE];
        private final float[] target = new float[SIZE], prev = new float[SIZE], speed = new float[SIZE], off = new float[SIZE], offV = new float[SIZE];
        private float since = 1e9f, blend = .3f;
        Clip clip;
        float time;

        Player(Clip start) {
            clip = start;
            start.sample(0, pose);
            System.arraycopy(pose, 0, prev, 0, SIZE);
        }

        void play(Clip next, float blend) {
            if (next == clip) return;
            begin(next, 0, blend);
        }

        void begin(Clip next, float at, float blend) {
            clip = next;
            time = at;
            this.blend = blend;
            since = 0;
            next.sample(at, target);
            for (int i = 0; i < SIZE; i++) {
                float d = pose[i] - target[i];
                off[i] = i >= TX ? Motion.wrap(d) : d;
                // hız payı sınırlı: geçiş savrulup ters yöne dolanmasın
                float most = 1.5f * Math.abs(off[i]) / blend + (i >= RH && i < BX ? 14 : i >= BX && i < TX ? 6 : 1.2f);
                offV[i] = Motion.clamp(speed[i], -most, most);
            }
        }

        boolean over() { return !clip.loops() && time >= clip.length; }

        void step(float h) {
            time += h;
            since += h;
            System.arraycopy(pose, 0, prev, 0, SIZE);
            clip.sample(time, target);
            for (int i = 0; i < SIZE; i++) {
                pose[i] = target[i] + (since < blend ? Motion.quintic(off[i], offV[i], 0, blend, since) : 0);
                float d = pose[i] - prev[i];
                if (i >= TX) d = Motion.wrap(d);
                speed[i] = d / h;
            }
        }
    }
}
