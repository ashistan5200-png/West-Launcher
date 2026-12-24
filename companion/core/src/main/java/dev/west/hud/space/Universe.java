package dev.west.hud.space;

import java.util.HashMap;
import java.util.Map;
import org.joml.Matrix3f;
import org.joml.Vector3f;

/**
 * Sunucuların evrenleri. Her biri başka türden bir yer: sarmal gökada, halkalı dev, kara delik, kristal,
 * yüzen adalar, atarca ve parçalanan lav gezegeni. Yediden sonra türler başka renklerle yinelenir.
 */
final class Universe {
    static final int SPIRAL = 0, RINGED = 1, HOLE = 2, CRYSTAL = 3, ISLES = 4, PULSAR = 5, MOLTEN = 6;
    private static final int KINDS = 7;
    /** {derin, ana, vurgu} */
    private static final int[][] HUES = {
            { 0x2A1470, 0x8B6CFF, 0xFF8AD8 }, { 0x5E1238, 0xFF86B4, 0xFFE0A8 }, { 0x5A1404, 0xFF7A2E, 0xFFDCA0 }, { 0x06405E, 0x35D0FF, 0xC9A0FF },
            { 0x0B4A3A, 0x55E8A4, 0xE4FF9A }, { 0x14226E, 0x6E9AFF, 0xE4F2FF }, { 0x5A0E0E, 0xFF4E38, 0xFFC660 },
    };
    private static final int[][] TURNED = new int[KINDS * 3][];

    /** Görünen evren sayısı: kalabalıkta uzaktakiler daha az ayrıntıyla çizilir */
    static int crowd;

    private Universe() {}

    static int kind(int index) { return Math.floorMod(index, KINDS); }

    private static int turn(int index) { return Math.floorMod(index / KINDS, 3); }

    static int[] hue(int index) {
        int k = kind(index), t = turn(index), i = k * 3 + t;
        if (TURNED[i] == null) {
            TURNED[i] = HUES[k].clone();
            for (int j = 0; j < 3; j++) TURNED[i][j] = turned(HUES[k][j], t);
        }
        return TURNED[i];
    }

    /** Renk çemberinde üçte bir tur */
    private static int turned(int c, int t) {
        for (; t > 0; t--) c = (c & 255) << 16 | c >> 8 & 0xFFFF;
        return c;
    }

    /** Adın duracağı yükseklik (gezegenin yarı boyuna göre) */
    static float tall(int index) {
        return switch (kind(index)) {
            case CRYSTAL -> 1.62f;
            case ISLES -> 1.42f;
            case HOLE -> 1.62f;
            default -> 1.30f;
        };
    }

    // ───── yüzey: bir düzlemdeki halka; bir kez hesaplanır, arka ve ön yarısı ayrı ayrı çizilir ─────
    private interface Tone { int at(float u, float ang, float rad); }

    private static final class Sheet {
        private static final int R = 28, S = 96;
        final float[][][] p = new float[R + 1][S + 1][3];
        final int[][] c = new int[R + 1][S + 1];
        final boolean[] ok = new boolean[R + 1];
        int rings, seg;

        void build(Cam cam, Vector3f o, float r, float in, float out, float curve, int rings, int seg, Tone tone) {
            this.rings = rings;
            this.seg = seg;
            for (int k = 0; k <= rings; k++) {
                float u = k / (float) rings, rad = in + (out - in) * (float) Math.pow(u, curve);
                ok[k] = true;
                for (int i = 0; i <= seg; i++) {
                    float a = (i % seg) * 6.28319f / seg;
                    v.set(o).fma((float) Math.cos(a) * rad * r, x).fma((float) Math.sin(a) * rad * r, y);
                    ok[k] &= cam.project(v.x, v.y, v.z, p[k][i]);
                    c[k][i] = tone.at(u, a, rad);
                }
            }
        }

        void emit(Mesh mesh, float depth, boolean front, int kind) {
            for (int k = 1; k <= rings; k++) {
                if (!ok[k] || !ok[k - 1]) continue;
                float[][] a = p[k - 1], b = p[k];
                int[] ca = c[k - 1], cb = c[k];
                for (int i = 0; i < seg; i++) {
                    if ((a[i][2] + a[i + 1][2] + b[i][2] + b[i + 1][2]) / 4 < depth != front) continue;
                    if ((ca[i] >>> 24) + (ca[i + 1] >>> 24) + (cb[i] >>> 24) + (cb[i + 1] >>> 24) < 5) continue;
                    mesh.quad(a[i][0], a[i][1], b[i][0], b[i][1], b[i + 1][0], b[i + 1][1], a[i + 1][0], a[i + 1][1], ca[i], cb[i], cb[i + 1], ca[i + 1], kind);
                }
            }
        }
    }

    private static final Sheet sheet = new Sheet();
    private static final Vector3f x = new Vector3f(), y = new Vector3f(), n = new Vector3f(), v = new Vector3f(), w = new Vector3f(), key = new Vector3f();
    private static final float[] p = new float[3], q = new float[3];
    private static final Matrix3f m = new Matrix3f(), upright = new Matrix3f();

    /** Düzlem: kameraya tilt kadar açılmış, roll kadar yana yatmış */
    private static void plane(Cam cam, float tilt, float roll) {
        n.set(cam.u).mul((float) Math.cos(tilt)).fma(-(float) Math.sin(tilt), cam.f).fma((float) Math.sin(roll), cam.r).normalize();
        x.set(cam.r).fma(-cam.r.dot(n), n).normalize();
        n.cross(x, y);
        // sütunlar: x, normal, x×normal
        x.cross(n, w);
        upright.set(x, n, w);
    }

    /**
     * @param r    gezegenin yarı boyu
     * @param grow 1: olağan; içine dalınırken büyür
     * @param on   ışıkların gücü, lit: katı cisimlerin parlaklığı
     */
    static void draw(Mesh mesh, Body b, Vector3f c, float r, float grow, float clock, float on, float lit, float hover, Voxels.Light light, boolean low) {
        Cam cam = mesh.cam;
        float depth = cam.depthOf(c);
        if (depth < .3f || !cam.project(c.x, c.y, c.z, p)) return;
        int kind = kind(b.realm), id = b.seed & 1023;
        int[] hue = hue(b.realm);
        float unit = cam.scaleAt(p[2]), sx = p[0], sy = p[1], roll = -.30f + .60f * Voxels.hash(id, 1, 0, 51), power = on * (1 + .35f * hover);
        boolean small = low || r * unit < (crowd > 8 ? 34 : 9);
        mesh.object(depth + r * 4);
        nebula(mesh, sx, sy, r * unit * 4.1f * grow, hue, id, clock, (.52f + .22f * hover) * on, small);
        key.set(light.key);
        switch (kind) {
            case SPIRAL -> spiral(mesh, b, c, r, r * grow, hue, id, clock, power, lit, depth, sx, sy, unit, light, small, roll);
            case RINGED -> ringed(mesh, b, c, r, r * grow, hue, id, clock, power, lit, depth, sx, sy, unit, light, small, roll);
            case HOLE -> hole(mesh, c, r, r * grow, hue, id, clock, power, lit, depth, sx, sy, unit, light, small, roll);
            case CRYSTAL -> crystal(mesh, b, c, r, r * grow, hue, id, clock, power, lit, depth, sx, sy, unit, light, small, roll);
            case ISLES -> isles(mesh, b, c, r, r * grow, hue, id, clock, power, lit, depth, sx, sy, unit, light, small);
            case PULSAR -> pulsar(mesh, b, c, r, r * grow, hue, id, clock, power, lit, depth, sx, sy, unit, light, small);
            default -> molten(mesh, b, c, r, r * grow, hue, id, clock, power, lit, depth, sx, sy, unit, light, small, roll);
        }
    }

    /** Evrenin kendi göğü: arkasında ağır ağır kaynayan renkli gaz */
    private static void nebula(Mesh mesh, float cx, float cy, float R, int[] hue, int id, float clock, float alpha, boolean small) {
        if (alpha < .01f) return;
        int seg = small ? 20 : 36, rings = small ? 5 : 9;
        float[] ox = new float[seg + 1], oy = new float[seg + 1];
        int[] oc = new int[seg + 1];
        for (int k = 0; k <= rings; k++) {
            float u = k / (float) rings, px = 0, py = 0;
            int pc = 0;
            for (int i = 0; i <= seg; i++) {
                float a = (i % seg) * 6.28319f / seg, ca = (float) Math.cos(a), sa = (float) Math.sin(a);
                float g = .62f * Voxels.noise(ca * u * 2.1f + id, sa * u * 2.1f, clock * .05f, 711) + .38f * Voxels.noise(ca * u * 5.2f, sa * u * 5.2f + id, clock * .08f, 712), t = Voxels.noise(ca * u * 1.7f + 7, sa * u * 1.7f + id, clock * .04f, 713);
                float d = Motion.ease((g - .30f) / .42f) * (float) Math.pow(1 - u, 1.15);
                int col = Motion.argb(alpha * d, Motion.mix(Motion.mix(hue[0], hue[1], Motion.clamp(d * 1.5f)), hue[2], Motion.clamp((t - .52f) * 3)));
                float qx = cx + ca * u * R * 1.12f, qy = cy + sa * u * R * .86f;
                if (k > 0 && i > 0) mesh.quad(ox[i - 1], oy[i - 1], px, py, qx, qy, ox[i], oy[i], oc[i - 1], pc, col, oc[i], Mesh.ADD);
                if (i > 0) {
                    ox[i - 1] = px;
                    oy[i - 1] = py;
                    oc[i - 1] = pc;
                }
                px = qx;
                py = qy;
                pc = col;
            }
            ox[seg] = px;
            oy[seg] = py;
            oc[seg] = pc;
        }
    }

    // ───── sarmal gökada ─────
    private static void spiral(Mesh mesh, Body b, Vector3f c, float r, float R, int[] hue, int id, float clock, float on, float lit, float depth, float sx, float sy, float unit, Voxels.Light light, boolean small, float roll) {
        plane(mesh.cam, .62f, roll);
        float spin = clock * .09f + id, wind = 2.0f;
        sheet.build(mesh.cam, c, R, 1.12f, 4.0f, 1.15f, small ? 11 : 20, small ? 40 : 88, (u, ang, rad) -> {
            float a = ang + spin, wx = (float) Math.cos(a) * rad, wy = (float) Math.sin(a) * rad, ln = (float) Math.log(rad);
            float clump = Voxels.noise(wx * 1.3f + 9, wy * 1.3f, id, 701), fine = Voxels.noise(wx * 2.6f, wy * 2.6f + 5, id, 703);
            float wave = (float) Math.cos(3 * (a + wind * ln) + 2.0f * (clump - .5f)), arm = .5f + .5f * wave, core = (float) Math.pow(arm, 3);
            // kolun iç kenarında koyu toz yolu, dışında mavi-beyaz genç yıldızlar
            float lane = Motion.clamp(1 - 1.1f * (float) Math.exp(-Math.pow((wave - .45f) * 5, 2)) * fine);
            float a0 = (.10f + .16f * arm + .92f * core * (.30f + 1.0f * clump)) * lane * Motion.ease(u / .06f) * (float) Math.pow(1 - u, .85) * on;
            int col = Motion.mix(Motion.mix(0xFFF6E8, hue[1], Motion.clamp(.15f + u * 2.1f)), hue[0], Motion.clamp(u * 1.2f - .55f));
            return Motion.argb(a0, Motion.mix(col, hue[2], Motion.clamp((fine - .55f) * 5) * core));
        });
        mesh.object(depth + r * 2);
        mesh.glow(sx, sy, R * unit * 2.6f, R * unit * 2.0f, Motion.argb(.44f * on, Motion.mix(hue[1], 0xFFFFFF, .20f)));
        sheet.emit(mesh, depth, false, Mesh.ADD);
        dust(mesh, c, R, hue, id, clock, spin, wind, on, depth, false, small);
        planet(mesh, b, c, r, lit, on, depth, sx, sy, unit, light, hue[1], 0);
        mesh.object(depth - r * .02f);
        sheet.emit(mesh, depth, true, Mesh.ADD);
        dust(mesh, c, R, hue, id, clock, spin, wind, on, depth, true, small);
    }

    /** Kolların üstünde parlayan yıldızlar */
    private static void dust(Mesh mesh, Vector3f c, float r, int[] hue, int id, float clock, float spin, float wind, float on, float depth, boolean front, boolean small) {
        for (int i = 0; i < (small ? 40 : 170); i++) {
            float h = Voxels.hash(i, 5, id, 53), g = Voxels.hash(i, 6, id, 53) - .5f, k = Voxels.hash(i, 7, id, 53), rad = 1.2f + 2.8f * (float) Math.pow(h, .85);
            float a = (i % 3) * 2.0944f - wind * (float) Math.log(rad) + g * Math.abs(g) * 5 - spin;
            star(mesh, c, r, a, rad, .20f * (k - .5f), .010f + .028f * k * k * k, on * (.6f + .4f * Motion.noise(clock * 1.1f + i * 3.7f, i)) * (1.05f - .6f * h), k > .72f ? hue[2] : k > .35f ? 0xFFFFFF : Motion.mix(hue[1], 0xFFFFFF, .5f), k > .88f, depth, front);
        }
    }

    private static void star(Mesh mesh, Vector3f c, float r, float a, float rad, float lift, float size, float alpha, int rgb, boolean halo, float depth, boolean front) {
        v.set(c).fma((float) Math.cos(a) * rad * r, x).fma((float) Math.sin(a) * rad * r, y).fma(lift * r, n);
        if (!mesh.cam.project(v.x, v.y, v.z, q) || q[2] < depth != front) return;
        float s = r * size * mesh.cam.scaleAt(q[2]), al = Motion.clamp(alpha);
        mesh.rect(q[0] - s, q[1] - s, q[0] + s, q[1] + s, Motion.argb(al, rgb), Mesh.ADD);
        if (halo) mesh.glow(q[0], q[1], s * 4.5f, s * 4.5f, Motion.argb(.55f * al, rgb));
    }

    /** Havası olan küp gezegen */
    private static void planet(Mesh mesh, Body b, Vector3f c, float r, float lit, float on, float depth, float sx, float sy, float unit, Voxels.Light light, int air, int climate) {
        mesh.object(depth);
        float lx = light.key.dot(mesh.cam.r), ly = -light.key.dot(mesh.cam.u), sr = r * unit;
        mesh.limb(sx, sy, sr * .88f, lx, ly, Motion.argb(.95f * Motion.clamp(on), Motion.mix(air, 0xFFFFFF, .35f)));
        b.model(climate).draw(mesh, c, r * 1.18f, m.rotationZ(.32f).rotateY(b.spin).rotateX(.12f), light, lit, 1, 1.05f, Motion.span(sr, 9, 14));
    }

    // ───── halkalı dev ─────
    private static void ringed(Mesh mesh, Body b, Vector3f c, float r, float R, int[] hue, int id, float clock, float on, float lit, float depth, float sx, float sy, float unit, Voxels.Light light, boolean small, float roll) {
        plane(mesh.cam, .36f, roll * .8f + (roll < 0 ? -.18f : .18f));
        float kx = key.dot(x), ky = key.dot(y), kn = key.dot(n), solid = Motion.clamp(on);
        sheet.build(mesh.cam, c, R, 1.36f, 3.25f, 1, small ? 14 : 28, small ? 40 : 72, (u, ang, rad) -> {
            float band = .55f * Voxels.noise(rad * 5.5f, id, 0, 721) + .45f * Voxels.noise(rad * 13, id, 3, 722), edge = Motion.ease(u / .05f) * Motion.ease((1 - u) / .06f);
            float gap = Math.min(Motion.span(Math.abs(rad - 2.46f), .035f, .07f), Motion.span(Math.abs(rad - 1.80f), .01f, .05f) * .5f + .5f);
            // gezegenin gölgesi halkanın üstüne düşer
            float ca = (float) Math.cos(ang) * rad, sa = (float) Math.sin(ang) * rad, t = ca * kx + sa * ky, away = (float) Math.sqrt(Math.max(0, rad * rad - t * t));
            float shade = t < 0 ? Motion.lerp(.22f, 1, Motion.span(away + Math.abs(kn) * -t * .3f, .82f, .3f)) : 1, bright = (.55f + .75f * band) * shade * Math.max(.4f, lit);
            int col = Motion.lit(0xFF000000 | Motion.mix(Motion.mix(hue[1], 0xFFFFFF, .25f), hue[2], Motion.clamp(band * 1.9f - .4f)) & 0xFFFFFF, bright, bright, bright);
            return Motion.argb((.18f + .80f * Motion.ease((band - .18f) / .45f)) * edge * gap * solid, col);
        });
        mesh.object(depth + r * 2);
        mesh.glow(sx, sy, r * unit * 2.2f, r * unit * 2.2f, Motion.argb(.42f * on, hue[1]));
        sheet.emit(mesh, depth, false, Mesh.COLOR);
        chunks(mesh, c, R, hue, id, clock, lit * solid, light, small ? 14 : 44, 2.55f, 3.5f, .07f, .10f);
        mesh.object(depth);
        mesh.limb(sx, sy, r * unit * .90f, light.key.dot(mesh.cam.r), -light.key.dot(mesh.cam.u), Motion.argb(.9f * solid, Motion.mix(hue[2], 0xFFFFFF, .2f)));
        giant(b, hue).draw(mesh, c, r * 1.24f, m.set(upright).rotateY(b.spin * 1.4f), light, lit, 1, 1, 1);
        mesh.object(depth - r * .02f);
        sheet.emit(mesh, depth, true, Mesh.COLOR);
    }

    /** Düzlemde dolanan küp parçaları; her biri kendi uzaklığına göre sıralanır */
    private static void chunks(Mesh mesh, Vector3f c, float r, int[] hue, int id, float clock, float lit, Voxels.Light light, int count, float in, float out, float speed, float thick) {
        for (int i = 0; i < count; i++) {
            float h = Voxels.hash(i, 1, id, 57), g = Voxels.hash(i, 2, id, 57), k = Voxels.hash(i, 3, id, 57), rad = in + (out - in) * h, a = i * 2.39996f + clock * speed * 4 / rad;
            v.set(c).fma((float) Math.cos(a) * rad * r, x).fma((float) Math.sin(a) * rad * r, y).fma(thick * (g - .5f) * 2 * r, n);
            float d = mesh.cam.depthOf(v);
            if (d < .4f || lit < .03f) continue;
            mesh.object(d);
            Voxels.cube(mesh, v.x, v.y, v.z, r * (.022f + .060f * k * k), m.rotationY(a * 2 + clock * g).rotateX(i + clock * .4f), light, Motion.lit(0xFF000000 | Motion.mix(0xD8D2E4, hue[i % 2 + 1], .5f) & 0xFFFFFF, lit, lit, lit), false);
        }
    }

    // ───── kara delik ─────
    private static void hole(Mesh mesh, Vector3f c, float r, float R, int[] hue, int id, float clock, float on, float lit, float depth, float sx, float sy, float unit, Voxels.Light light, boolean small, float roll) {
        plane(mesh.cam, .23f, roll);
        float s = R * unit, solid = Motion.clamp(on);
        sheet.build(mesh.cam, c, R, 1.24f, 4.0f, 1.25f, small ? 10 : 18, small ? 40 : 96, (u, ang, rad) -> {
            float a = ang + clock * .55f, wx = (float) Math.cos(a + 1.4f * (float) Math.log(rad)), wy = (float) Math.sin(a + 1.4f * (float) Math.log(rad));
            float streak = .55f * Voxels.noise(wx * 2.2f, wy * 2.2f, rad * 5.5f + id, 731) + .45f * Voxels.noise(wx * 5.5f, wy * 5.5f, rad * 11, 732);
            // bize doğru dönen yanı daha parlak
            float beam = 1 - .52f * (float) Math.cos(ang), a0 = (.10f + 1.55f * Motion.ease((streak - .28f) / .5f)) * Motion.ease(u / .05f) * (float) Math.pow(1 - u, 1.5) * beam * on;
            int col = u < .30f ? Motion.mix(0xFFF8E6, hue[2], u / .30f) : Motion.mix(Motion.mix(hue[2], hue[1], Motion.clamp((u - .30f) / .25f)), hue[0], Motion.clamp((u - .55f) / .4f));
            return Motion.argb(a0, col);
        });
        mesh.object(depth + r * 2);
        mesh.glow(sx, sy, s * 3.0f, s * 2.6f, Motion.argb(.50f * on, hue[1]));
        sheet.emit(mesh, depth, false, Mesh.ADD);
        mesh.object(depth);
        // olay ufku ve arkadaki diskin ışığının bükülüp üstünden aşan yayı
        int seg = small ? 30 : 60, dark = Motion.argb(solid, 0x040108);
        float cr = n.dot(mesh.cam.r), cu = n.dot(mesh.cam.u), l = (float) Math.sqrt(cr * cr + cu * cu), hx = cr / l, hy = -cu / l;
        for (int i = 0; i < seg; i++) {
            float a0 = i * 6.28319f / seg, a1 = (i + 1) * 6.28319f / seg;
            mesh.quad(sx, sy, sx + (float) Math.cos(a0) * s, sy + (float) Math.sin(a0) * s, sx + (float) Math.cos(a1) * s, sy + (float) Math.sin(a1) * s, sx, sy, dark, dark, dark, dark, Mesh.COLOR);
        }
        float[] rad = new float[5], was = new float[5];
        int[] tone = new int[5], old = new int[5];
        float pc = 0, ps = 0;
        for (int i = 0; i <= seg; i++) {
            float a = (i % seg) * 6.28319f / seg, ca = (float) Math.cos(a), sa = (float) Math.sin(a), up = .5f + .5f * (ca * hx + sa * hy), over = Motion.ease(up * 1.35f - .15f);
            float g = Voxels.noise(ca * 3.2f + clock * .5f, sa * 3.2f, id, 733), beam = 1 - .42f * (ca * -hy + sa * hx), k = (.55f + .75f * g) * beam * on;
            rad[0] = .985f;
            rad[1] = 1.035f;
            rad[2] = 1.075f + .05f * over;
            rad[3] = 1.12f + .24f * over;
            rad[4] = 1.20f + .74f * over;
            tone[0] = Motion.argb(0, 0xFFF4DC);
            tone[1] = Motion.argb(.95f * on, 0xFFF6E2);
            tone[2] = Motion.argb((.28f + .30f * over) * k, hue[2]);
            tone[3] = Motion.argb((.12f + .80f * over) * k, hue[2]);
            tone[4] = Motion.argb(0, hue[1]);
            if (i > 0) for (int j = 1; j < 5; j++)
                mesh.quad(sx + pc * was[j - 1] * s, sy + ps * was[j - 1] * s, sx + pc * was[j] * s, sy + ps * was[j] * s, sx + ca * rad[j] * s, sy + sa * rad[j] * s, sx + ca * rad[j - 1] * s, sy + sa * rad[j - 1] * s, old[j - 1], old[j], tone[j], tone[j - 1], Mesh.ADD);
            System.arraycopy(rad, 0, was, 0, 5);
            System.arraycopy(tone, 0, old, 0, 5);
            pc = ca;
            ps = sa;
        }
        mesh.object(depth - r * .02f);
        sheet.emit(mesh, depth, true, Mesh.ADD);
        // çekime kapılıp sarmal çizerek düşen küpler: yaklaştıkça akkor
        for (int i = 0; i < (small ? 10 : 30); i++) {
            float h = Voxels.hash(i, 1, id, 58), life = (clock * (.05f + .05f * h) + Voxels.hash(i, 2, id, 58)) % 1, far = 1.25f + 2.9f * (float) Math.pow(1 - life, 1.3), a = i * 2.4f - clock * .2f - 5.5f / far, hot = Motion.clamp(life * 1.6f - .5f);
            v.set(c).fma((float) Math.cos(a) * far * R, x).fma((float) Math.sin(a) * far * R, y).fma(R * .22f * (h - .5f) * (1 - life), n);
            float d = mesh.cam.depthOf(v), size = r * (.028f + .06f * h * h) * Math.min(1, life * 8) * (1 - .7f * hot) * solid;
            if (d < .4f || size < .002f) continue;
            mesh.object(d);
            Voxels.cube(mesh, v.x, v.y, v.z, size, m.rotationY(a * 2).rotateX(i + clock), light, Motion.lit(0xFF000000 | Motion.mix(0x6A5A70, hue[2], hot) & 0xFFFFFF, lit, lit, lit), hot > .5f);
        }
    }

    // ───── kristal ─────
    private static void crystal(Mesh mesh, Body b, Vector3f c, float r, float R, int[] hue, int id, float clock, float on, float lit, float depth, float sx, float sy, float unit, Voxels.Light light, boolean small, float roll) {
        plane(mesh.cam, .30f, roll * .7f);
        mesh.object(depth + r * 2);
        mesh.glow(sx, sy, r * unit * 3.0f, r * unit * 3.0f, Motion.argb(.38f * on, hue[1]));
        curtain(mesh, c, R, hue, id, clock, on, depth, false, small);
        // çevrede dönen küçük kristaller
        for (int i = 0; i < (small ? 4 : 8); i++) {
            float h = Voxels.hash(i, 1, id, 59), rad = 2.0f + 1.1f * h, a = i * 2.4f + clock * (.16f + .08f * h);
            v.set(c).fma((float) Math.cos(a) * rad * R, x).fma((float) Math.sin(a) * rad * R, y).fma(R * (.9f * (Voxels.hash(i, 2, id, 59) - .5f) + .08f * Motion.noise(clock * .5f, i + 60)), n);
            w.set(v);
            float d = mesh.cam.depthOf(w);
            if (d < .4f) continue;
            mesh.object(d);
            if (mesh.cam.project(w.x, w.y, w.z, q)) mesh.glow(q[0], q[1], r * unit * .42f, r * unit * .42f, Motion.argb(.45f * on, hue[i % 2 + 1]));
            shard(b, hue).draw(mesh, w, r * (.20f + .16f * h), m.rotationZ(.5f * (h - .5f)).rotateY(clock * .7f + i).rotateX(.35f), light, lit * Motion.clamp(on * 1.4f), 1, 1.05f, 1);
        }
        mesh.object(depth);
        cluster(b, hue).draw(mesh, c, r * 2.0f, m.rotationZ(.18f).rotateY(b.spin * .8f).rotateX(.15f), light, lit * 1.08f, 1, .98f + .10f * Motion.noise(clock * .8f, id), 1);
        mesh.object(depth - r * .02f);
        mesh.glow(sx, sy, r * unit * 1.2f, r * unit * 1.2f, Motion.argb(.10f * on, 0xFFFFFF));
        curtain(mesh, c, R, hue, id, clock, on, depth, true, small);
        for (int i = 0; i < (small ? 16 : 46); i++) {
            float h = Voxels.hash(i, 5, id, 60), k = Voxels.hash(i, 6, id, 60);
            star(mesh, c, R, i * 2.4f + clock * .05f, 1.3f + 2.4f * h, 1.6f * (k - .5f), .012f + .022f * k * k, on * Motion.clamp(.35f + Motion.noise(clock * 1.7f + i * 5, i)), i % 3 == 0 ? hue[2] : 0xFFFFFF, k > .8f, 1e9f, true);
        }
    }

    /** Kutup ışığı: evreni saran dalgalı perde */
    private static void curtain(Mesh mesh, Vector3f c, float r, int[] hue, int id, float clock, float on, float depth, boolean front, boolean small) {
        int seg = small ? 40 : 90;
        for (int k = 0; k < 2; k++) {
            float ax = 0, ay = 0, bx = 0, by = 0, pd = 0, pa = 0;
            boolean open = false;
            for (int i = 0; i <= seg; i++) {
                float a = (i % seg) * 6.28319f / seg, ca = (float) Math.cos(a), sa = (float) Math.sin(a);
                float bend = Voxels.noise(ca * 1.6f + k * 9, sa * 1.6f, clock * .22f, 741) - .5f, rad = 2.15f + .75f * k + .75f * bend, fold = Voxels.noise(ca * 7 + clock * .3f, sa * 7, k * 5 + id, 742);
                float foot = -.45f + .5f * k + .7f * (Voxels.noise(ca * 1.9f, sa * 1.9f + 4, clock * .18f + k, 743) - .5f), tall = .75f + .9f * fold, al = Motion.clamp((.12f + 1.05f * Motion.ease((fold - .25f) / .5f)) * .44f * on);
                v.set(c).fma(ca * rad * r, x).fma(sa * rad * r, y).fma(foot * r, n);
                boolean ok = mesh.cam.project(v.x, v.y, v.z, q);
                float x0 = q[0], y0 = q[1], d = q[2];
                v.fma(tall * r, n);
                ok &= mesh.cam.project(v.x, v.y, v.z, q);
                if (ok && open && (d + pd) / 2 < depth == front) {
                    int low = hue[1], high = hue[2];
                    float mx0 = Motion.lerp(ax, bx, .25f), my0 = Motion.lerp(ay, by, .25f), mx1 = Motion.lerp(x0, q[0], .25f), my1 = Motion.lerp(y0, q[1], .25f);
                    mesh.quad(ax, ay, mx0, my0, mx1, my1, x0, y0, Motion.argb(0, low), Motion.argb(pa, low), Motion.argb(al, low), Motion.argb(0, low), Mesh.ADD);
                    mesh.quad(mx0, my0, bx, by, q[0], q[1], mx1, my1, Motion.argb(pa, low), Motion.argb(0, high), Motion.argb(0, high), Motion.argb(al, low), Mesh.ADD);
                }
                ax = x0;
                ay = y0;
                bx = q[0];
                by = q[1];
                pd = d;
                pa = al;
                open = ok;
            }
        }
    }

    // ───── yüzen adalar ─────
    private static void isles(Mesh mesh, Body b, Vector3f c, float r, float R, int[] hue, int id, float clock, float on, float lit, float depth, float sx, float sy, float unit, Voxels.Light light, boolean small) {
        plane(mesh.cam, .34f, .06f);
        float solid = Motion.clamp(on);
        mesh.object(depth + r * 3);
        mesh.glow(sx, sy, r * unit * 3.1f, r * unit * 2.5f, Motion.argb(.46f * on, hue[1]));
        mesh.glow(sx, sy + r * unit * .5f, r * unit * 1.9f, r * unit * 1.5f, Motion.argb(.40f * on, hue[2]));
        for (int i = 0; i < (small ? 3 : 6); i++) {
            float h = Voxels.hash(i, 1, id, 61), rad = 2.05f + 1.0f * h, a = i * 2.39996f + clock * .07f;
            w.set(c).fma((float) Math.cos(a) * rad * R, x).fma((float) Math.sin(a) * rad * R, y).fma(R * (.75f * (Voxels.hash(i, 2, id, 61) - .5f) + .07f * Motion.noise(clock * .45f, i + 70)), n);
            float d = mesh.cam.depthOf(w);
            if (d < .4f || solid < .05f) continue;
            mesh.object(d);
            islet(b, i % 3).draw(mesh, w, r * (.34f + .20f * h), m.set(upright).rotateY(i + clock * .12f), light, lit * solid, 1, 1, 1);
        }
        // bulutlar: adanın altında ve çevresinde küme küme
        for (int i = 0; i < (small ? 5 : 11); i++) {
            float h = Voxels.hash(i, 3, id, 61), rad = 1.55f + 1.7f * h, a = i * 2.39996f + 1 + clock * .045f;
            w.set(c).fma((float) Math.cos(a) * rad * R, x).fma((float) Math.sin(a) * rad * R, y).fma(R * (-.35f - .55f * Voxels.hash(i, 4, id, 61)), n);
            float d = mesh.cam.depthOf(w);
            if (d < .4f || solid < .3f) continue;
            mesh.object(d);
            cloud(b).draw(mesh, w, r * (.40f + .22f * h), m.set(upright).rotateY(a), light, Math.min(1.1f, lit * 1.15f), 1, 1, 1);
        }
        mesh.object(depth);
        w.set(c).fma(-.05f * r, n);
        isle(b).draw(mesh, w, r * 1.62f, m.set(upright).rotateY(b.spin * .7f), light, lit * 1.06f, 1, 1.05f, 1);
        mesh.object(depth - r);
        for (int i = 0; i < (small ? 12 : 34); i++) {
            float h = Voxels.hash(i, 5, id, 60), k = Voxels.hash(i, 6, id, 60), up = (clock * (.05f + .06f * h) + k) % 1;
            star(mesh, c, R, i * 2.4f, .7f + 2.2f * h, 1.9f * up - .7f, .014f + .014f * k, on * Motion.bump(up) * .9f, i % 2 == 0 ? hue[2] : hue[1], k > .6f, 1e9f, true);
        }
    }

    // ───── atarca ─────
    private static void pulsar(Mesh mesh, Body b, Vector3f c, float r, float R, int[] hue, int id, float clock, float on, float lit, float depth, float sx, float sy, float unit, Voxels.Light light, boolean small) {
        // eksen topaç gibi yalpalar
        float turn = clock * .42f + id;
        plane(mesh.cam, .34f + .26f * (float) Math.sin(turn), .52f + .18f * (float) Math.cos(turn));
        float beat = .5f + .5f * (float) Math.sin(clock * 4.2f), s = R * unit;
        float whirl = clock * .8f;
        sheet.build(mesh.cam, c, R, 1.5f, 3.3f, 1, small ? 7 : 12, small ? 36 : 72, (u, ang, rad) -> {
            float a = ang + whirl, g = Voxels.noise((float) Math.cos(a) * 2.4f, (float) Math.sin(a) * 2.4f, rad * 6 + id, 751);
            return Motion.argb((.06f + .60f * Motion.ease((g - .4f) / .4f)) * Motion.ease(u / .1f) * (1 - u) * on, Motion.mix(hue[2], hue[1], Motion.clamp(u * 1.6f)));
        });
        mesh.object(depth + r * 2);
        mesh.glow(sx, sy, s * 3.4f, s * 3.4f, Motion.argb(.42f * on, hue[1]));
        sheet.emit(mesh, depth, false, Mesh.ADD);
        field(mesh, c, R, hue, clock, on, depth, false, small);
        for (int side = -1; side <= 1; side += 2) {
            float d = mesh.cam.depthOf(w.set(c).fma(2.2f * R * side, n));
            mesh.object(d < depth ? depth - r * .03f : depth + r);
            jet(mesh, c, R, side, hue, clock, on, beat);
        }
        mesh.object(depth);
        mesh.glow(sx, sy, s * (1.9f + .3f * beat), s * (1.9f + .3f * beat), Motion.argb(.55f * on, Motion.mix(hue[1], 0xFFFFFF, .25f)));
        spark(b, hue).draw(mesh, c, r * .92f, m.set(upright).rotateY(clock * 1.6f), light, Math.max(.5f, lit), 1, .84f + .12f * beat, 1);
        mesh.glow(sx, sy, s * 1.5f, s * 1.5f, Motion.argb((.12f + .12f * beat) * on, hue[2]));
        mesh.object(depth - r * .04f);
        field(mesh, c, R, hue, clock, on, depth, true, small);
        sheet.emit(mesh, depth, true, Mesh.ADD);
        // dört kollu ışıltı
        for (int i = 0; i < 4; i++) {
            float a = i * 1.5708f, len = s * (i % 2 == 0 ? 3.0f : 1.7f) * (.85f + .25f * beat);
            mesh.line(sx, sy, sx + (float) Math.cos(a) * len, sy + (float) Math.sin(a) * len, s * .07f, 0, Motion.argb(.5f * on, 0xFFFFFF), hue[1], Mesh.ADD);
        }
    }

    /** Kutuptan fışkıran ışın: iç içe koniler ve içinde koşan düğümler */
    private static void jet(Mesh mesh, Vector3f c, float r, int side, int[] hue, float clock, float on, float beat) {
        float[][] cone = { { .70f, 2.60f, .22f, 3.9f }, { .42f, 1.20f, .42f, 4.3f }, { .20f, .42f, .90f, 4.7f } };
        for (int k = 0; k < 3; k++) {
            float ox = 0, oy = 0, ol = 0, ot = 0, or = 0, os = 0;
            int oc = 0;
            boolean open = false;
            // ışının ekrandaki yönü baştan sona aynı: ek yeri görünmeyen tek şerit
            if (!mesh.cam.project(w.set(c).fma(3 * r * side, n).x, w.y, w.z, q)) return;
            float ex = q[0], ey = q[1];
            if (!mesh.cam.project(c.x, c.y, c.z, q)) return;
            float dx = ex - q[0], dy = ey - q[1], dl = Math.max(1e-3f, (float) Math.sqrt(dx * dx + dy * dy)), nx = -dy / dl, ny = dx / dl;
            for (int i = 0; i <= 14; i++) {
                float t = i / 14f, h = .55f + (cone[k][3] - .55f) * t;
                v.set(c).fma(h * r * side, n).fma(.10f * t * r * Motion.noise(clock * 1.3f - t * 4, 80 + side), x);
                if (!mesh.cam.project(v.x, v.y, v.z, q)) break;
                float wide = r * Motion.lerp(cone[k][0], cone[k][1], t) * mesh.cam.scaleAt(q[2]), flow = .72f + .55f * Motion.noise(t * 7 - clock * 5, 83 + k);
                int col = Motion.argb(cone[k][2] * (float) Math.pow(1 - t, 1.3) * flow * on, Motion.mix(k == 2 ? 0xFFFFFF : hue[2], hue[1], t));
                float lx = q[0] + nx * wide / 2, ly = q[1] + ny * wide / 2, rx = q[0] - nx * wide / 2, ry = q[1] - ny * wide / 2;
                if (open) {
                    mesh.quad(ol, ot, ox, oy, q[0], q[1], lx, ly, oc & 0xFFFFFF, oc, col, col & 0xFFFFFF, Mesh.ADD);
                    mesh.quad(ox, oy, or, os, rx, ry, q[0], q[1], oc, oc & 0xFFFFFF, col & 0xFFFFFF, col, Mesh.ADD);
                }
                ox = q[0];
                oy = q[1];
                ol = lx;
                ot = ly;
                or = rx;
                os = ry;
                oc = col;
                open = true;
            }
        }
        for (int i = 0; i < 4; i++) {
            float t = (clock * .55f + i * .25f) % 1;
            v.set(c).fma((.7f + 3.6f * t) * r * side, n);
            if (!mesh.cam.project(v.x, v.y, v.z, q)) continue;
            float s = r * (.24f + .40f * t) * mesh.cam.scaleAt(q[2]);
            mesh.glow(q[0], q[1], s, s, Motion.argb(.75f * (1 - t) * Math.min(1, t * 6) * on, hue[2]));
        }
    }

    /** Mıknatıs alanı: kutuptan kutuba uzanan ışık yayları */
    private static void field(Mesh mesh, Vector3f c, float r, int[] hue, float clock, float on, float depth, boolean front, boolean small) {
        int arcs = small ? 6 : 10;
        for (int k = 0; k < arcs; k++) {
            float a = k * 6.28319f / arcs + clock * .5f, ca = (float) Math.cos(a), sa = (float) Math.sin(a), size = k % 2 == 0 ? 2.05f : 2.85f, ox = 0, oy = 0, od = 0, op = 0;
            boolean open = false;
            for (int i = 0; i <= 26; i++) {
                float t = .30f + (3.14159f - .60f) * i / 26, st = (float) Math.sin(t), rad = size * st * st;
                v.set(c).fma(ca * st * rad * r, x).fma(sa * st * rad * r, y).fma((float) Math.cos(t) * rad * r, n);
                boolean ok = rad > .55f && mesh.cam.project(v.x, v.y, v.z, q);
                float pulse = (float) Math.pow(.5f + .5f * Math.sin(t * 5 - clock * 3.4f + k * 1.9f), 6), power = (.16f + .84f * pulse) * on, wide = r * .030f * unitAt(mesh, ok);
                if (ok && open && (od + q[2]) / 2 < depth == front) {
                    mesh.line(ox, oy, q[0], q[1], wide * 4.5f, wide * 4.5f, Motion.argb(.20f * op, hue[1]), Motion.argb(.20f * power, hue[1]), Mesh.ADD);
                    mesh.line(ox, oy, q[0], q[1], wide, wide, Motion.argb(.9f * op, hue[2]), Motion.argb(.9f * power, hue[2]), Mesh.ADD);
                }
                ox = q[0];
                oy = q[1];
                od = q[2];
                op = power;
                open = ok;
            }
        }
    }

    private static float unitAt(Mesh mesh, boolean ok) { return ok ? mesh.cam.scaleAt(q[2]) : 0; }

    // ───── parçalanan lav gezegeni ─────
    private static final Vector3f BITE = new Vector3f(.62f, .46f, .64f).normalize();

    private static void molten(Mesh mesh, Body b, Vector3f c, float r, float R, int[] hue, int id, float clock, float on, float lit, float depth, float sx, float sy, float unit, Voxels.Light light, boolean small, float roll) {
        plane(mesh.cam, .50f, roll);
        float s = r * unit, solid = Motion.clamp(on), whirl = clock * .12f;
        sheet.build(mesh.cam, c, R, 1.45f, 3.3f, 1, small ? 8 : 14, small ? 36 : 72, (u, ang, rad) -> {
            float a = ang + whirl, ca = (float) Math.cos(a) * rad, sa = (float) Math.sin(a) * rad, g = .6f * Voxels.noise(ca * 1.6f, sa * 1.6f, id, 761) + .4f * Voxels.noise(ca * 4.4f, sa * 4.4f, id, 762);
            return Motion.argb(1.1f * Motion.ease((g - .42f) / .34f) * Motion.ease(u / .15f) * (1 - u) * on, Motion.mix(hue[2], Motion.mix(hue[1], hue[0], Motion.clamp(u * 1.6f - .4f)), Motion.clamp(u * 2.2f)));
        });
        // gezegenin dönüşü ağır: kopan yanı hep görünür kalsın
        Matrix3f rot = new Matrix3f().rotationZ(.12f).rotateY(.55f * (float) Math.sin(clock * .16f + id)).rotateX(.10f);
        Vector3f mouth = rot.transform(new Vector3f(BITE));
        mesh.object(depth + r * 2);
        mesh.glow(sx, sy, s * 2.9f, s * 2.7f, Motion.argb(.55f * on, hue[1]));
        sheet.emit(mesh, depth, false, Mesh.ADD);
        mesh.object(depth);
        crust(b, hue).draw(mesh, c, r * 1.26f, rot, light, lit, 1, 1.0f + .12f * Motion.noise(clock * .9f, id), 1);
        w.set(c).fma(.55f * r, mouth);
        if (mesh.cam.project(w.x, w.y, w.z, q)) {
            float g = s * (1.15f + .08f * Motion.noise(clock * 1.4f, id + 1));
            mesh.glow(q[0], q[1], g, g, Motion.argb(.62f * on, hue[2]));
        }
        mesh.object(depth - r * .02f);
        sheet.emit(mesh, depth, true, Mesh.ADD);
        // kopan parçalar ağızdan dışarı saçılmış, usulca açılıp kapanır
        Vector3f side = new Vector3f(mouth).cross(0, 1, 0).normalize(), up = new Vector3f(side).cross(mouth);
        for (int i = 0; i < (small ? 14 : 48); i++) {
            float h = Voxels.hash(i, 1, id, 62), g = Voxels.hash(i, 2, id, 62), k = Voxels.hash(i, 3, id, 62), a = i * 2.39996f;
            float far = 1.05f + 1.75f * h * (1 + .06f * Motion.noise(clock * .3f, i)), open = (float) Math.sqrt(g) * (.30f + .42f * h) * far;
            v.set(c).fma(far * R, mouth).fma((float) Math.cos(a + clock * .03f) * open * R, side).fma((float) Math.sin(a + clock * .03f) * open * R, up);
            float d = mesh.cam.depthOf(v), size = r * (.030f + .135f * k * k * (1.25f - h));
            if (d < .4f || solid < .05f) continue;
            mesh.object(d);
            boolean hot = i % 3 == 0;
            if (hot && mesh.cam.project(v.x, v.y, v.z, q)) mesh.glow(q[0], q[1], size * unit * 4, size * unit * 4, Motion.argb(.5f * on, hue[1]));
            Voxels.cube(mesh, v.x, v.y, v.z, size, m.rotationZ(a + clock * .2f * (g - .5f)).rotateY(clock * .3f * (k - .3f) + i).rotateX(i), light, Motion.lit(0xFF000000 | (hot ? Motion.mix(hue[1], hue[2], .25f + .6f * (1 - h)) : Motion.mix(0x4A3436, hue[0], .3f)) & 0xFFFFFF, lit * solid, lit * solid, lit * solid), hot);
        }
        mesh.object(depth - r);
        for (int i = 0; i < (small ? 14 : 44); i++) {
            float h = Voxels.hash(i, 5, id, 60), k = Voxels.hash(i, 6, id, 60), life = (clock * (.08f + .10f * h) + k) % 1;
            star(mesh, c, R, i * 2.4f + clock * .06f, 1.0f + 2.1f * h, 1.7f * life - .6f, .012f + .016f * k, on * Motion.bump(life), i % 2 == 0 ? hue[2] : hue[1], k > .7f, 1e9f, true);
        }
    }

    /** Patlayınca küplerine ayrılacak model */
    static Voxels rubble(Body b) {
        return switch (kind(b.realm)) {
            case RINGED -> giant(b, hue(b.realm));
            case CRYSTAL -> cluster(b, hue(b.realm));
            case ISLES -> isle(b);
            default -> crust(b, hue(b.realm));
        };
    }

    // ───── küp modeller (bir kez kurulur) ─────
    private static final Map<Integer, Voxels> MODELS = new HashMap<>();

    private static Voxels model(int what, int variant, int size, Voxels.Fill fill) { return MODELS.computeIfAbsent(what * 64 + variant, k -> new Voxels(size, fill, what)); }

    private static int tone(int rgb, int x, int y, int z, int seed, float spread) {
        float t = 1 - spread + 2 * spread * Voxels.hash(x, y, z, seed);
        return Motion.lit(0xFF000000 | rgb & 0xFFFFFF, t, t, t);
    }

    /** Kuşak kuşak gaz devi; bir yanında dev fırtına */
    static Voxels giant(Body b, int[] hue) {
        return model(1, turn(b.realm), 24, (x, y, z) -> {
            float px = x - 11.5f, py = y - 11.5f, pz = z - 11.5f, l = (float) Math.sqrt(px * px + py * py + pz * pz) + 1e-4f, p4 = (float) Math.sqrt(Math.sqrt(px * px * px * px + py * py * py * py + pz * pz * pz * pz));
            if (.55f * p4 + .45f * l > 9.1f) return 0;
            float ux = px / l, uy = py / l, uz = pz / l, wave = uy + .07f * (Voxels.noise(ux * 2.5f + 3, uy * 6, uz * 2.5f, 771) - .5f) * 2, band = Voxels.noise(wave * 6.5f + 20, 0, 0, 772);
            int col = band < .36f ? Motion.mix(hue[0], hue[1], .55f) : band < .50f ? hue[1] : band < .66f ? Motion.mix(hue[1], hue[2], .6f) : Motion.mix(hue[2], 0xFFFFFF, .35f);
            float sx = (ux - .55f) * 1.4f, sy = (uy + .28f) * 2.4f, sz = (uz - .78f) * 1.4f, storm = sx * sx + sy * sy + sz * sz;
            if (storm < .10f) col = storm < .03f ? Motion.mix(hue[2], 0xFFFFFF, .7f) : Motion.mix(hue[0], hue[1], .35f);
            return tone(col, x, y, z, 5, .035f);
        });
    }

    static Voxels cluster(Body b, int[] hue) {
        float[][] dir = new float[14][5];
        for (int i = 0; i < dir.length; i++) {
            float yy = 1 - 2 * (i + .5f) / dir.length, rr = (float) Math.sqrt(1 - yy * yy), a = i * 2.39996f;
            dir[i] = new float[] { (float) Math.cos(a) * rr, yy, (float) Math.sin(a) * rr, 8.0f + 5.6f * Voxels.hash(i, 1, 0, 64), 1.35f + 1.15f * Voxels.hash(i, 2, 0, 64) };
        }
        return model(2, turn(b.realm), 29, (x, y, z) -> {
            float px = x - 14, py = y - 14, pz = z - 14, l = (float) Math.sqrt(px * px + py * py + pz * pz);
            for (float[] d : dir) {
                float t = px * d[0] + py * d[1] + pz * d[2], o = (float) Math.sqrt(Math.max(0, l * l - t * t)), u = t / d[3];
                if (t < 3 || u > 1 || o > d[4] * Math.min(1, (1 - u) * 2.2f) + .30f) continue;
                if (u > .88f) return 0xFE000000 | Motion.mix(hue[2], 0xFFFFFF, .55f) & 0xFFFFFF;
                return tone(Motion.mix(Motion.mix(hue[0], hue[1], Motion.clamp(u * 1.25f - .10f)), hue[2], Motion.clamp(u * 2.0f - .95f)), x, y, z, 6, .13f);
            }
            if (l > 4.2f) return 0;
            return Voxels.noise(x * .5f, y * .5f, z * .5f, 773) > .60f ? 0xFE000000 | Motion.mix(hue[1], 0xFFFFFF, .45f) & 0xFFFFFF : tone(Motion.mix(hue[0], hue[1], .30f), x, y, z, 6, .10f);
        });
    }

    private static Voxels shard(Body b, int[] hue) {
        return model(3, turn(b.realm), 9, (x, y, z) -> {
            float o = Math.abs(x - 4) + Math.abs(z - 4), h = Math.abs(y - 4) / 4.6f;
            return o > 2.3f * (1 - h) + .1f ? 0 : h > .6f ? 0xFE000000 | Motion.mix(hue[2], 0xFFFFFF, .5f) & 0xFFFFFF : tone(Motion.mix(hue[1], 0xFFFFFF, .15f), x, y, z, 7, .08f);
        });
    }

    private static Voxels spark(Body b, int[] hue) {
        return model(4, turn(b.realm), 13, (x, y, z) -> {
            float px = x - 6, py = y - 6, pz = z - 6, l = (float) Math.sqrt(px * px + py * py + pz * pz);
            return l > 5.6f ? 0 : 0xFE000000 | Motion.mix(Motion.mix(hue[1], hue[2], .20f), 0xFFFFFF, Motion.clamp(Voxels.noise(x * .6f, y * .6f, z * .6f, 774) * 2.8f - .9f)) & 0xFFFFFF;
        });
    }

    /** Lav damarlı kara kabuk; bir yanı kopmuş, içindeki kor çekirdek görünür */
    static Voxels crust(Body b, int[] hue) {
        return model(5, turn(b.realm), 24, (x, y, z) -> {
            float px = x - 11.5f, py = y - 11.5f, pz = z - 11.5f, l = (float) Math.sqrt(px * px + py * py + pz * pz) + 1e-4f, p4 = (float) Math.sqrt(Math.sqrt(px * px * px * px + py * py * py * py + pz * pz * pz * pz)), rad = .60f * p4 + .40f * l;
            float ux = px / l, uy = py / l, uz = pz / l, bite = ux * BITE.x + uy * BITE.y + uz * BITE.z + .22f * (Voxels.noise(ux * 4, uy * 4, uz * 4, 775) - .5f);
            float land = Voxels.noise(ux * 3 + 4, uy * 3, uz * 3 + 2, 776), top = bite > .66f ? 5.4f + 7.5f * Math.max(0, .80f - bite) : land > .6f ? 9.3f : 8.5f;
            if (rad > top) return 0;
            if (bite > .66f) return 0xFE000000 | (rad < 5.6f ? Motion.mix(hue[2], 0xFFFFFF, .45f) : Voxels.hash(x, y, z, 8) > .5f ? hue[2] : hue[1]) & 0xFFFFFF;
            float crack = Math.abs(Voxels.noise(ux * 2.7f + 11, uy * 2.7f, uz * 2.7f, 777) - .5f);
            if (crack < .034f && land <= .6f) return 0xFE000000 | Motion.mix(hue[1], hue[2], Voxels.hash(x, y, z, 9)) & 0xFFFFFF;
            if (crack < .062f) return tone(Motion.mix(0x5A3028, hue[1], .35f), x, y, z, 10, .10f);
            return tone(Motion.mix(land > .6f ? 0x6A5558 : 0x43343C, hue[0], .22f), x, y, z, 10, .12f);
        });
    }

    /** Ana ada: çimen, ağaçlar, ışıklı kulübe, gölden dökülen şelale ve altta sivrilen kaya */
    static Voxels isle(Body b) {
        return model(6, turn(b.realm), 27, (x, y, z) -> {
            float px = x - 13, pz = z - 13, d = (float) Math.sqrt(px * px + pz * pz) + 4.2f * (Voxels.noise(x * .28f, 0, z * .28f, 781) - .5f);
            // göl ve kenardan dökülen su
            float lake = (float) Math.sqrt((x - 18) * (x - 18) + (z - 9) * (z - 9) * 1.4f);
            boolean stream = Math.abs(z - 9) <= 1 && x >= 18 && x <= 23;
            if (y == 14 && (lake < 3.2f || stream)) return 0xFE000000 | (Voxels.hash(x, y, z, 11) > .75f ? 0xBDEBFF : 0x4FA8F0);
            if (x == 24 && Math.abs(z - 9) <= 1 && y >= 3 && y <= 14) return 0xFE000000 | (Voxels.hash(x, y, z, 12) > .62f ? 0xE2F6FF : 0x6CBCF6);
            if (y == 14 && d < 10.6f) return tone(Voxels.noise(x * .4f, 3, z * .4f, 782) > .58f ? 0x86CC50 : 0x66B443, x, y, z, 13, .07f);
            if (y < 14 && y > 0) {
                float depth = (14 - y) / 13f, rim = 10.4f * (float) Math.pow(1 - depth, .72) + 2.0f * (Voxels.noise(x * .45f, y * .45f, z * .45f, 783) - .5f);
                if (d < rim) {
                    if (y >= 12) return tone(y == 13 ? 0x9A6E46 : 0x82593A, x, y, z, 14, .08f);
                    float ore = Voxels.hash(x, y, z, 15);
                    if (ore > .972f) return 0xFE000000 | (ore > .988f ? 0x7FF2FF : 0xFFD76A);
                    return tone(Voxels.noise(x * .5f, y * .5f, z * .5f, 784) > .55f ? 0x8C8794 : 0x6E6A78, x, y, z, 16, .08f);
                }
            }
            if (y > 14) {
                int c = tree(x, y, z, 7, 9, 5, 0x3F9A3C, 0x5CB848);
                if (c == 0) c = tree(x, y, z, 9, 19, 4, 0xF08CC0, 0xFFC0DE);
                if (c == 0) c = tree(x, y, z, 18, 15, 3, 0x3F9A3C, 0x74C850);
                if (c != 0) return c;
                // kulübe
                if (x >= 11 && x <= 15 && z >= 11 && z <= 15) {
                    int h = y - 15;
                    boolean wall = x == 11 || x == 15 || z == 11 || z == 15;
                    if (h <= 2 && wall) return h == 1 && (x == 13 || z == 13) ? 0xFFFFD27A & 0xFFFFFF | 0xFE000000 : tone((x == 11 || x == 15) && (z == 11 || z == 15) ? 0x6B4A2C : 0xB88A54, x, y, z, 17, .06f);
                    if (h >= 3 && h <= 5 && Math.abs(x - 13) <= 5 - h) return tone(0xA8463A, x, y, z, 18, .08f);
                }
            }
            return 0;
        });
    }

    private static int tree(int x, int y, int z, int tx, int tz, int tall, int leaf, int light) {
        int h = y - 15, a = Math.abs(x - tx), c = Math.abs(z - tz);
        if (a == 0 && c == 0 && h < tall) return 0xFF6B4A2C;
        int wide = h == tall - 2 || h == tall - 1 ? 2 : h == tall ? 1 : -1;
        if (h == tall + 1 && a + c == 0) return 0xFF000000 | light;
        return a <= wide && c <= wide && a + c < wide * 2 + (wide == 1 ? 0 : 0) ? tone(Voxels.hash(x, y, z, 19) > .6f ? light : leaf, x, y, z, 20, .06f) : 0;
    }

    static Voxels islet(Body b, int variant) {
        return model(7 + variant, turn(b.realm), 13, (x, y, z) -> {
            float px = x - 6, pz = z - 6, d = (float) Math.sqrt(px * px + pz * pz) + 2.6f * (Voxels.noise(x * .4f + variant * 9, 0, z * .4f, 785) - .5f);
            if (y == 7 && d < 5.6f) return tone(variant == 1 ? 0xF2F6FC : variant == 2 ? 0xE6CC86 : 0x6CBB48, x, y, z, 21, .07f);
            if (y < 7 && y > 0 && d < 5.4f * (float) Math.pow(y / 6.5f, .8)) return tone(y == 6 ? variant == 2 ? 0xD0AC68 : 0x8A6040 : 0x7A7584, x, y, z, 22, .09f);
            if (y > 7 && variant != 2) {
                int h = y - 8, a = Math.abs(x - 6), c = Math.abs(z - 6);
                if (a + c == 0 && h < 3) return 0xFF6B4A2C;
                if (h >= 1 && h <= 3 && a + c <= 3 - h && a + c + h > 1) return tone(variant == 1 ? 0xD8E8F0 : 0x3F9A3C, x, y, z, 23, .08f);
            }
            return y > 7 && variant == 2 && y < 11 && x == 6 && z == 6 ? 0xFF4F9A3E : 0;
        });
    }

    static Voxels cloud(Body b) {
        return model(11, 0, 11, (x, y, z) -> {
            float px = (x - 5) / 5.2f, py = (y - 5) / 1.5f, pz = (z - 5) / 3.4f;
            return px * px + py * py + pz * pz < .72f + .75f * (Voxels.noise(x * .5f, y * .5f, z * .5f, 786) - .4f) ? 0xFFF1F6FF : 0;
        });
    }
}
