package dev.west.hud.space;

import java.util.Random;

/** Gökyüzü: küp ızgaraya boyanmış bulutsu kubbesi (tek kat, bu yüzden ucuz) ve yıldızlar. */
final class Sky {
    /** Küp kubbenin her yüzü G×G hücre */
    private static final int G = 26;
    private final float[][][] dir = new float[6][(G + 1) * (G + 1)][3];
    private final int[][] corner = new int[6][(G + 1) * (G + 1)];
    private final float[][] jitter = new float[6][G * G];
    private final float[][] sx = new float[(G + 1) * (G + 1)][3];
    private final boolean[] ok = new boolean[(G + 1) * (G + 1)];
    private final float[][] stars = new float[1500][6];

    /** @param multi evrenler arasının göğü: bulutsuların yerinde iç içe geçmiş renk akıntıları */
    Sky(boolean multi) {
        Random r = new Random(multi ? 8 : 5);
        for (int f = 0; f < 6; f++) {
            for (int j = 0; j <= G; j++)
                for (int i = 0; i <= G; i++) {
                    // eşit açılı küp ızgara
                    float a = (float) Math.tan((i * 2f / G - 1) * Math.PI / 4), b = (float) Math.tan((j * 2f / G - 1) * Math.PI / 4);
                    float x = 0, y = 0, z = 0;
                    switch (f) {
                        case 0 -> { x = a; y = b; z = 1; }
                        case 1 -> { x = -a; y = b; z = -1; }
                        case 2 -> { x = 1; y = b; z = -a; }
                        case 3 -> { x = -1; y = b; z = a; }
                        case 4 -> { x = a; y = 1; z = -b; }
                        default -> { x = a; y = -1; z = b; }
                    }
                    float l = (float) Math.sqrt(x * x + y * y + z * z);
                    int k = j * (G + 1) + i;
                    dir[f][k] = new float[] { x / l, y / l, z / l };
                    corner[f][k] = multi ? currents(x / l, y / l, z / l) : color(x / l, y / l, z / l);
                }
            for (int i = 0; i < G * G; i++) jitter[f][i] = .965f + .07f * r.nextFloat();
        }
        for (float[] s : stars) {
            float z = r.nextFloat() * 2 - 1, a = r.nextFloat() * 6.2832f, h = (float) Math.sqrt(1 - z * z);
            s[0] = h * (float) Math.cos(a);
            s[1] = z;
            s[2] = h * (float) Math.sin(a);
            s[3] = (float) Math.pow(r.nextFloat(), 3.2);
            s[4] = r.nextFloat();
            s[5] = r.nextFloat() * 40;
        }
    }

    private static float fbm(float x, float y, float z, int seed) {
        return .55f * Voxels.noise(x, y, z, seed) + .29f * Voxels.noise(x * 2.1f + 9, y * 2.1f, z * 2.1f, seed + 1) + .16f * Voxels.noise(x * 4.3f, y * 4.3f + 5, z * 4.3f, seed + 2);
    }

    /** Eğik bir samanyolu kuşağı: ortası mavi-mor, bir ucu gün batımı pembesi */
    private static int color(float x, float y, float z) {
        // kuşağın düzleminden uzaklık
        float band = x * .42f + y * .84f + z * .30f + .12f + .30f * (fbm(x * 1.4f + 3, y * 1.4f, z * 1.4f, 21) - .5f);
        float in = (float) Math.exp(-band * band * 6);
        float cloud = Motion.clamp((fbm(x * 2.2f, y * 2.2f + 7, z * 2.2f, 31) - .30f) * 2.1f);
        float dust = Motion.clamp((fbm(x * 3.1f + 5, y * 3.1f, z * 3.1f + 2, 47) - .50f) * 4);
        float m = .60f * in * (.40f + 1.05f * cloud) * (1 - .55f * dust);
        float warm = Motion.clamp(.5f - z * .35f + x * .45f + .5f * (fbm(x * 1.1f, y * 1.1f, z * 1.1f + 4, 57) - .5f));
        float r = 12 + m * Motion.lerp(36, 122, warm), g = 11 + m * Motion.lerp(70, 50, warm), b = 38 + m * Motion.lerp(158, 128, warm);
        float glow = in * in * m;
        r += glow * 40 * warm;
        g += glow * 26;
        b += glow * 34;
        return 0xFF000000 | (Math.min(255, (int) r) << 16) | (Math.min(255, (int) g) << 8) | Math.min(255, (int) b);
    }

    private static int currents(float x, float y, float z) {
        // akıntı: gürültüyle bükülmüş gürültü, bu yüzden girdap girdap
        float wx = fbm(x * 1.5f + 2, y * 1.5f, z * 1.5f, 61) - .5f, wy = fbm(x * 1.5f, y * 1.5f + 8, z * 1.5f, 67) - .5f;
        float a = fbm(x * 1.7f + 2.4f * wx, y * 2.4f + 2.4f * wy, z * 1.7f, 73), b = fbm(x * 1.3f + 1.8f * wy + 4, y * 1.6f, z * 1.3f + 1.8f * wx, 79);
        float vein = (float) Math.exp(-Math.pow((a - .5f) * 13, 2)), cloud = Motion.clamp((b - .36f) * 2.2f), cool = Motion.clamp((a - b) * 2.4f + .5f);
        float m = .16f + .62f * cloud * (.45f + .75f * a) + .30f * vein;
        float r = 11 + m * Motion.lerp(128, 26, cool) + vein * 26 * (1 - cool), g = 9 + m * Motion.lerp(34, 92, cool) + vein * 20, bl = 34 + m * Motion.lerp(122, 150, cool) + vein * 24;
        return 0xFF000000 | (Math.min(255, (int) r) << 16) | (Math.min(255, (int) g) << 8) | Math.min(255, (int) bl);
    }

    /** Göğün renk çarpanı: bir evrenin içine girilince o evrenin rengine döner */
    final float[] tint = { 1, 1, 1 };

    /** @param rush 0–1: ışık hızına yaklaşınca yıldızlar merkezden dışa uzar */
    void draw(Mesh mesh, Cam cam, float clock, boolean low, float bright, float rush, float rushX, float rushY) {
        mesh.object(1e6f);
        for (int f = 0; f < 6; f++) {
            for (int k = 0; k < sx.length; k++) {
                float[] d = dir[f][k];
                ok[k] = cam.projectDir(d[0], d[1], d[2], sx[k]);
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
