package dev.west.hud.space;

import java.util.Random;

/** Gökyüzü: küp ızgaraya boyanmış bulutsu kubbesi (tek kat, bu yüzden ucuz) ve yıldızlar. */
final class Sky {
    /** Küp kubbenin her yüzü G×G hücre */
    private static final int G = 44;
    private final float[][][] dir = new float[6][(G + 1) * (G + 1)][3];
    private final int[][] corner = new int[6][(G + 1) * (G + 1)];
    private final float[][] jitter = new float[6][G * G];
    private final float[][] sx = new float[(G + 1) * (G + 1)][3];
    private final boolean[] ok = new boolean[(G + 1) * (G + 1)];
    private final float[][] stars = new float[2600][6];

    /** @param multi evrenler arasının göğü: bulutsuların yerinde iç içe geçmiş renk akıntıları */
    Sky(boolean multi) {
        Random r = new Random(multi ? 8 : 5);
        for (int f = 0; f < 6; f++) {
            for (int j = 0; j <= G; j++)
                for (int i = 0; i <= G; i++) {
                    float[] d = new float[3];
                    cube(f, i * 2f / G - 1, j * 2f / G - 1, d);
                    int k = j * (G + 1) + i;
                    dir[f][k] = d;
                    corner[f][k] = multi ? currents(d[0], d[1], d[2]) : color(d[0], d[1], d[2]);
                }
            for (int i = 0; i < G * G; i++) jitter[f][i] = .985f + .03f * r.nextFloat();
        }
        for (float[] s : stars) {
            float z = r.nextFloat() * 2 - 1, a = r.nextFloat() * 6.2832f, h = (float) Math.sqrt(1 - z * z);
            s[0] = h * (float) Math.cos(a);
            s[1] = z;
            s[2] = h * (float) Math.sin(a);
            // yarıya yakını samanyolu kuşağına çekilir
            if (!multi && r.nextFloat() < .45f) {
                float off = (s[0] * BAND[0] + s[1] * BAND[1] + s[2] * BAND[2]) * (.75f + .2f * r.nextFloat()), l = 0;
                for (int i = 0; i < 3; i++) l += (s[i] -= BAND[i] * off) * s[i];
                for (int i = 0; i < 3; i++) s[i] /= (float) Math.sqrt(l);
            }
            s[3] = (float) Math.pow(r.nextFloat(), 4.2);
            s[4] = r.nextFloat();
            s[5] = r.nextFloat() * 40;
        }
    }

    /** Küp yüzündeki (a, b ∈ -1…1) noktanın yönü; eşit açılı, kareler her yerde aynı büyüklükte */
    static void cube(int f, float u, float w, float[] out) {
        float a = (float) Math.tan(u * Math.PI / 4), b = (float) Math.tan(w * Math.PI / 4), l = (float) Math.sqrt(a * a + b * b + 1);
        float x = 0, y = 0, z = 0;
        switch (f) {
            case 0 -> { x = a; y = b; z = 1; }
            case 1 -> { x = -a; y = b; z = -1; }
            case 2 -> { x = 1; y = b; z = -a; }
            case 3 -> { x = -1; y = b; z = a; }
            case 4 -> { x = a; y = 1; z = -b; }
            default -> { x = a; y = -1; z = b; }
        }
        out[0] = x / l;
        out[1] = y / l;
        out[2] = z / l;
    }

    static float fbm(float x, float y, float z, int seed) {
        return .55f * Voxels.noise(x, y, z, seed) + .29f * Voxels.noise(x * 2.1f + 9, y * 2.1f, z * 2.1f, seed + 1) + .16f * Voxels.noise(x * 4.3f, y * 4.3f + 5, z * 4.3f, seed + 2);
    }

    /** Samanyolu düzleminin normali ve ana sayfadan bakınca güneşin yönü */
    private static final float[] BAND = { .50f, .78f, .37f }, SUNWARD = { -.39f, -.06f, -.92f };

    /**
     * Bulutsu: gürültü iki kez gürültüyle bükülür (q, sonra r); renk ara değerlerden gelir. Böylece düz lekeler yerine
     * iplik iplik gaz ve koyu toz yolları çıkar. Güneş yönü sıcak, karşısı soğuk.
     */
    private static int color(float x, float y, float z) {
        float qx = fbm(x * 1.5f, y * 1.5f, z * 1.5f, 21) - .5f, qy = fbm(x * 1.5f + 5.2f, y * 1.5f + 1.3f, z * 1.5f, 23) - .5f, qz = fbm(x * 1.5f, y * 1.5f + 2.7f, z * 1.5f + 6.1f, 25) - .5f;
        float px = x * 1.9f + 3.2f * qx, py = y * 1.9f + 3.2f * qy, pz = z * 1.9f + 3.2f * qz;
        float rx = fbm(px + 1.7f, py + 9.2f, pz, 31) - .5f, ry = fbm(px + 8.3f, py + 2.8f, pz, 33) - .5f;
        float f = fbm(x * 1.9f + 3.4f * rx, y * 1.9f + 3.4f * ry, z * 1.9f + 2.2f * rx, 37);
        float band = x * BAND[0] + y * BAND[1] + z * BAND[2] + .34f * qy, in = (float) Math.exp(-band * band * 5.5f);
        float gas = Motion.clamp((f - .33f) * 2.5f), wisp = (float) Math.exp(-Math.pow((f - .52f) * 11, 2));
        float dust = Motion.clamp((fbm(x * 3.4f + 2.6f * ry + 5, y * 3.4f + 2.6f * rx, z * 3.4f, 47) - .47f) * 5) * in;
        float sun = Motion.clamp(x * SUNWARD[0] + y * SUNWARD[1] + z * SUNWARD[2]), near = (float) Math.pow(sun, 14), wide = sun * sun;
        float m = (.12f + .88f * in) * (.06f + .74f * gas * gas + .46f * wisp) * (1 - .72f * dust);
        // mor gaz → r'ye göre camgöbeği ya da pembe → güneşe doğru turuncu
        float cool = Motion.clamp(.5f + ry * 3.4f - wide * .35f), hot = Motion.clamp(.04f + rx * 3.4f + wide * .16f);
        float r = Motion.lerp(Motion.lerp(70, 16, cool), 178, hot * (1 - cool * .7f)), g = Motion.lerp(Motion.lerp(46, 104, cool), 54, hot * (1 - cool * .7f)), b = Motion.lerp(Motion.lerp(196, 190, cool), 158, hot * (1 - cool * .7f));
        r = Motion.lerp(r, 255, near * .75f);
        g = Motion.lerp(g, 128, near * .75f);
        b = Motion.lerp(b, 92, near * .75f);
        float core = in * in * wisp * gas * (1 - dust);
        r = 7 + r * m + 70 * core + 46 * near + 10 * wide;
        g = 7 + g * m + 52 * core + 17 * near + 2 * wide;
        b = 24 + b * m + 66 * core + 16 * near + 14 * wide;
        // yumuşak omuz: parlak yerler düz beyaza yapışmaz
        return 0xFF000000 | tone(r) << 16 | tone(g) << 8 | tone(b);
    }

    private static int tone(float v) { return Math.min(255, (int) (255 * (1 - Math.exp(-v / 190)))); }

    /** Evrenler arası: simsiyaha yakın boşlukta kozmik ağ; bakılan yönde altın-pembe bir çekirdek ışır */
    private static final float[] CORE = { -.26f, -.16f, -.95f };

    private static int currents(float x, float y, float z) {
        float qx = fbm(x * 1.3f + 2, y * 1.3f, z * 1.3f, 61) - .5f, qy = fbm(x * 1.3f, y * 1.3f + 8, z * 1.3f, 67) - .5f, qz = fbm(x * 1.3f + 4, y * 1.3f + 3, z * 1.3f, 69) - .5f;
        float px = x * 2.1f + 2.8f * qx, py = y * 2.1f + 2.8f * qy, pz = z * 2.1f + 2.8f * qz;
        float f = fbm(px, py, pz, 73), g = fbm(px * 1.7f + 4, py * 1.7f, pz * 1.7f, 79);
        // ağın iplikleri: gürültünün orta çizgisi parlar
        float web = (float) Math.exp(-Math.pow((f - .5f) * 15, 2)), thin = (float) Math.exp(-Math.pow((g - .5f) * 19, 2)), gas = Motion.clamp((f - .44f) * 3);
        float core = Motion.clamp(x * CORE[0] + y * CORE[1] + z * CORE[2]), near = (float) Math.pow(core, 26), wide = (float) Math.pow(core, 5), cool = Motion.clamp(.5f + qy * 3.2f);
        float m = .10f + .34f * gas * gas + .42f * web * (.4f + .6f * wide) + .14f * thin;
        float r = 5 + m * Motion.lerp(150, 22, cool) + 74 * near + 18 * wide + 30 * web * thin, gr = 5 + m * Motion.lerp(36, 96, cool) + 34 * near + 4 * wide + 24 * web * thin, b = 18 + m * Motion.lerp(150, 168, cool) + 52 * near + 24 * wide + 34 * web * thin;
        return 0xFF000000 | tone(r) << 16 | tone(gr) << 8 | tone(b);
    }

    /** Göğün renk çarpanı: bir evrenin içine girilince o evrenin rengine döner */
    final float[] tint = { 1, 1, 1 };

    /** Kütle çekimi merceği (ekranda x, y, yarıçap): ardındaki gök portalın çevresinde dışarı bükülür */
    final float[] lens = new float[3];

    private void bend(float[] s) {
        float dx = s[0] - lens[0], dy = s[1] - lens[1], d2 = dx * dx + dy * dy, r2 = lens[2] * lens[2];
        if (d2 > r2 * 16) return;
        float far = 1 - d2 / (r2 * 16), k = .55f * r2 / (d2 + r2 * .35f) * far * far;
        s[0] += dx * k;
        s[1] += dy * k;
    }

    /** @param rush 0–1: ışık hızına yaklaşınca yıldızlar merkezden dışa uzar */
    void draw(Mesh mesh, Cam cam, float clock, boolean low, float bright, float rush, float rushX, float rushY) {
        mesh.object(1e6f);
        for (int f = 0; f < 6; f++) {
            for (int k = 0; k < sx.length; k++) {
                float[] d = dir[f][k];
                ok[k] = cam.projectDir(d[0], d[1], d[2], sx[k]);
                if (ok[k] && lens[2] > 1) bend(sx[k]);
            }
            for (int j = 0; j < G; j++)
                for (int i = 0; i < G; i++) {
                    int a = j * (G + 1) + i, b = a + 1, c = a + G + 1, d = c + 1;
                    if (!ok[a] || !ok[b] || !ok[c] || !ok[d]) continue;
                    float s = jitter[f][j * G + i] * bright, sr = s * tint[0], sg = s * tint[1], sb = s * tint[2];
                    mesh.quad(sx[a][0], sx[a][1], sx[b][0], sx[b][1], sx[d][0], sx[d][1], sx[c][0], sx[c][1],
                            Motion.lit(corner[f][a], sr, sg, sb), Motion.lit(corner[f][b], sr, sg, sb), Motion.lit(corner[f][d], sr, sg, sb), Motion.lit(corner[f][c], sr, sg, sb), Mesh.COLOR);
                }
        }
        mesh.object(9e5f);
        float[] p = new float[3];
        int count = low ? 600 : stars.length;
        float unit = cam.height / 270f;
        for (int i = 0; i < count; i++) {
            float[] s = stars[i];
            if (!cam.projectDir(s[0], s[1], s[2], p)) continue;
            if (lens[2] > 1) bend(p);
            if (p[0] < -3 || p[0] > cam.width + 3 || p[1] < -3 || p[1] > cam.height + 3) continue;
            float tw = .78f + .22f * Motion.noise(clock * .9f + s[5], i);
            float size = (.45f + 1.25f * s[3]) * unit, a = (.30f + .70f * s[3]) * tw * bright;
            int col = s[4] > .82f ? 0xFFD2A6 : s[4] < .3f ? 0xB9CCFF : 0xFFFFFF;
            if (rush > .01f) {
                float dx = (p[0] - rushX) * rush * .16f, dy = (p[1] - rushY) * rush * .16f;
                mesh.line(p[0], p[1], p[0] + dx, p[1] + dy, size, size * .6f, Motion.argb(a, col), col, Mesh.ADD);
            }
            mesh.rect(p[0] - size / 2, p[1] - size / 2, p[0] + size / 2, p[1] + size / 2, Motion.argb(a, col), Mesh.ADD);
            if (s[3] > .72f) {
                float l = (5 + 7 * (s[3] - .72f) / .28f) * tw * unit;
                mesh.glow(p[0], p[1], l * .7f, l * .7f, Motion.argb(a * .4f, col));
                mesh.line(p[0], p[1], p[0] + l, p[1], .7f * unit, 0, Motion.argb(a * .55f, col), col, Mesh.ADD);
                mesh.line(p[0], p[1], p[0] - l, p[1], .7f * unit, 0, Motion.argb(a * .55f, col), col, Mesh.ADD);
                mesh.line(p[0], p[1], p[0], p[1] + l, .7f * unit, 0, Motion.argb(a * .55f, col), col, Mesh.ADD);
                mesh.line(p[0], p[1], p[0], p[1] - l, .7f * unit, 0, Motion.argb(a * .55f, col), col, Mesh.ADD);
            }
        }
    }
}
