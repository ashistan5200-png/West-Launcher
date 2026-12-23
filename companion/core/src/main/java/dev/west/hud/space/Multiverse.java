package dev.west.hud.space;

import java.util.List;
import java.util.Random;
import org.joml.Matrix3f;
import org.joml.Vector3f;

/**
 * Evrenler arası: küplerden portal, evrenleri birbirine bağlayan tünel, sunucu evrenlerinin zarı ve arkada
 * sonsuza uzanan öteki evrenler. Zamanı ve kamerayı {@link SpaceScene} yönetir, burası çizer.
 */
final class Multiverse {
    /** Evrenlerin renkleri: {derin, ana, vurgu} */
    static final int[][] HUES = {
            { 0x2A1470, 0x8B6CFF, 0xFF8AD8 }, { 0x06405E, 0x35C8FF, 0x9CFFE6 }, { 0x5E1238, 0xFF5E9C, 0xFFC07A }, { 0x5A2A08, 0xFF9A4A, 0xFFE59A },
            { 0x0B4A3A, 0x3FE0A0, 0xD6FF8E }, { 0x18246E, 0x5A86FF, 0xB8E2FF }, { 0x4A1060, 0xD86CFF, 0x8CC8FF }, { 0x5A1414, 0xFF6A5A, 0xFFD08A },
    };
    private static final int RIM = 40, SWIRL = 32;
    /** Tünel: halka aralığı ve görülen halka sayısı */
    private static final float GAP = 1.7f, RADIUS = 3.3f;
    private static final int RINGS = 30;

    private final float[][] far = new float[90][6];
    private final float[][] streaks = new float[150][4];
    private final Voxels.Light light = new Voxels.Light();
    private final Matrix3f m = new Matrix3f();
    private final Vector3f v = new Vector3f(), a = new Vector3f(), b = new Vector3f();
    private final float[] p = new float[3], q = new float[3];

    Multiverse() {
        Random r = new Random(11);
        for (float[] f : far) {
            // yarım küre kabuğu: sahnenin arkasında kat kat
            f[0] = (r.nextFloat() - .5f) * 2.5f;
            f[1] = (r.nextFloat() - .5f) * 1.5f;
            f[2] = 26 + 62 * (float) Math.sqrt(r.nextFloat());
            f[3] = .7f + 1.9f * r.nextFloat() * r.nextFloat();
            f[4] = r.nextInt(HUES.length);
            f[5] = r.nextFloat() * 40;
        }
        for (float[] s : streaks) {
            s[0] = r.nextFloat() * 6.2832f;
            s[1] = 1.7f + r.nextFloat() * 1.3f;
            s[2] = r.nextFloat() * RINGS * GAP;
            s[3] = r.nextFloat();
        }
    }

    static int[] hue(int seed) { return HUES[Math.floorMod(seed, HUES.length)]; }

    // ───── portal ─────
    /**
     * @param n    karaktere bakan yön
     * @param open 0 kapalı … 1 tam açık (açılırken hafifçe taşar)
     */
    void gate(Mesh mesh, Vector3f c, Vector3f n, float radius, float open, float clock, int[] from, int[] to) {
        if (open <= .01f || !mesh.cam.project(c.x, c.y, c.z, p)) return;
        n.cross(0, 1, 0, a).normalize();
        a.cross(n, b).normalize();
        float R = radius * open, depth = p[2], unit = mesh.cam.scaleAt(depth), cx = p[0], cy = p[1];
        mesh.object(depth + .3f);
        float gl = Math.min(R * unit, mesh.cam.height * 1.2f);
        mesh.glow(cx, cy, gl * 2.5f, gl * 2.5f, Motion.argb(.60f * Math.min(1, open), to[1]));
        // içi: sarmal dönen, ortasına doğru parlayan ışık
        int bands = 7;
        float[][] prev = null;
        int[] was = null;
        for (int k = 0; k <= bands; k++) {
            float t = k / (float) bands, r = R * .95f * t;
            float[][] now = new float[SWIRL + 1][2];
            int[] col = new int[SWIRL + 1];
            boolean seen = true;
            for (int i = 0; i <= SWIRL; i++) {
                float ang = i * 6.2832f / SWIRL;
                point(c, ang, r, v);
                if (!mesh.cam.project(v.x, v.y, v.z, q)) { seen = false; break; }
                now[i][0] = q[0];
                now[i][1] = q[1];
                float s = .5f + .5f * (float) Math.sin(ang * 3 + t * 7.5f - clock * 5.2f), z = .5f + .5f * (float) Math.sin(ang * 2 - t * 5 + clock * 3.1f);
                int base = Motion.mix(0xFF000000 | to[0], 0xFF000000 | to[1], .15f + .75f * s * s);
                base = Motion.mix(base, 0xFF000000 | to[2], .55f * z * z * s);
                col[i] = Motion.mix(0xFFFFF8F0, base, Motion.ease(t * 1.7f)) | 0xFF000000;
            }
            if (!seen) return;
            if (prev != null) {
                if (k == 1) mesh.object(depth + .2f);
                for (int i = 0; i < SWIRL; i++)
                    mesh.quad(prev[i][0], prev[i][1], now[i][0], now[i][1], now[i + 1][0], now[i + 1][1], prev[i + 1][0], prev[i + 1][1], was[i], col[i], col[i + 1], was[i + 1], Mesh.COLOR);
            }
            prev = now;
            was = col;
        }
        // çerçeve: ters yöne dönen iki küp halkası
        light.key.set(mesh.cam.u).fma(-.4f, mesh.cam.f).normalize();
        light.fill.set(mesh.cam.f).negate();
        light.ambient = .45f;
        light.keyPower = .6f;
        light.fillPower = .3f;
        for (int ring = 0; ring < 2; ring++) {
            int count = ring == 0 ? 34 : 22;
            for (int i = 0; i < count; i++) {
                float ang = i * 6.2832f / count + clock * (ring == 0 ? .55f : -.9f), wob = Motion.noise(clock * .9f + i * 2.3f, i + ring * 50);
                // açılırken küpler dışarıdan savrularak yerine oturur
                float r = R * (ring == 0 ? 1.02f : 1.20f) + .10f * wob + (1 - Math.min(1, open)) * (1.3f + (i % 5) * .35f);
                point(c, ang, r, v).fma(.12f * wob, n);
                if (!mesh.cam.project(v.x, v.y, v.z, q)) continue;
                mesh.object(q[2] - .05f);
                boolean lamp = i % 3 == 0;
                float half = radius * (ring == 0 ? .088f : .045f) * (.8f + .3f * wob) * Math.min(1, open * 1.4f);
                Voxels.cube(mesh, v.x, v.y, v.z, half, m.rotationZ(ang).rotateY(clock * (1 + i % 4 * .3f) + i), light, 0xFF000000 | (lamp ? Motion.mix(to[1], 0xFFFFFF, .45f) : ring == 0 ? 0x3A3478 : to[2]) & 0xFFFFFF, lamp || ring == 1);
                if (lamp) mesh.glow(q[0], q[1], half * 6 * mesh.cam.scaleAt(q[2]), half * 6 * mesh.cam.scaleAt(q[2]), Motion.argb(.30f, to[1]));
            }
        }
    }

    private Vector3f point(Vector3f c, float ang, float r, Vector3f out) {
        return out.set(c).fma((float) Math.cos(ang) * r, a).fma((float) Math.sin(ang) * r, b);
    }

    // ───── tünel ─────
    /** Tünelin ekseni: yakında düz, uzaklaştıkça kıvrılır */
    private static void bend(float z, float travel, Vector3f out) {
        float k = z * z * .0052f;
        out.set(k * Motion.noise(travel * .020f, 5) * 1.5f, k * Motion.noise(travel * .017f + 9, 6), -z);
    }

    /**
     * Kamera +z'de durup -z'ye bakar; c karakterin yeri.
     * @param exit 0 → 1: çıkış ağzı karşıdan büyüyerek gelir
     */
    void tunnel(Mesh mesh, Vector3f c, float travel, float exit, int[] from, int[] to, float clock, boolean low) {
        light.key.set(.2f, .5f, -.8f).normalize();
        light.fill.set(0, 0, 1);
        light.ambient = .34f;
        light.keyPower = .75f;
        light.fillPower = .32f;
        // sondaki ışık
        bend(RINGS * GAP * .86f, travel, v);
        if (mesh.cam.project(c.x + v.x, c.y + v.y, c.z + v.z, p)) {
            float h = mesh.cam.height, r = h * (.20f + 1.5f * Motion.in(exit));
            mesh.object(5e5f);
            mesh.glow(p[0], p[1], h * 1.05f, h * 1.05f, Motion.argb(.55f, to[0]));
            mesh.glow(p[0], p[1], r * 2.1f, r * 2.1f, Motion.argb(.75f, to[1]));
            mesh.glow(p[0], p[1], r, r, Motion.argb(1, 0xFFF6E8));
        }
        float slide = travel % GAP;
        int first = (int) Math.floor(travel / GAP), per = low ? 12 : 20;
        for (int i = -3; i < RINGS; i++) {
            int id = first + i;
            float z = i * GAP - slide, k = Motion.clamp(z / (RINGS * GAP)), fade = 1 - Motion.ease((k - .62f) / .38f);
            bend(z, travel, v);
            float ox = v.x, oy = v.y;
            // her on halkada bir başka evrenin rengine geçilir
            float band = id / 9f;
            int[] h0 = HUES[Math.floorMod((int) Math.floor(band) * 3 + 1, HUES.length)], h1 = HUES[Math.floorMod((int) Math.floor(band) * 3 + 4, HUES.length)];
            float mix = Motion.ease((band - (float) Math.floor(band) - .5f) * 2);
            int main = Motion.mix(h0[1], h1[1], mix), deep = Motion.mix(h0[0], h1[0], mix), hot = Motion.mix(h0[2], h1[2], mix);
            boolean rib = Math.floorMod(id, 6) == 0;
            float turn = id * .19f + clock * .22f;
            for (int j = 0; j < per; j++) {
                float n1 = Voxels.hash(id, j, 3, 71), n2 = Voxels.hash(id, j, 5, 72);
                if (!rib && n1 < .20f) continue;
                float ang = j * 6.2832f / per + turn, r = RADIUS + (rib ? -.12f : (n2 - .35f) * 1.15f);
                float x = c.x + ox + (float) Math.cos(ang) * r, y = c.y + oy + (float) Math.sin(ang) * r, zz = c.z - z;
                if (!mesh.cam.project(x, y, zz, q) || q[2] < .55f) continue;
                boolean lamp = rib ? j % 2 == 0 : n1 > .90f;
                int col = lamp ? Motion.mix(hot, 0xFFFFFF, .35f) : Motion.mix(deep, main, .25f + .65f * n2);
                col = Motion.mix(to[1], col, .25f + .75f * fade) | 0xFF000000;
                float half = (rib ? .30f : .27f + .26f * n2) * (low ? 1.45f : 1) * Motion.ease((q[2] - .5f) / 1.4f);
                mesh.object(q[2]);
                Voxels.cube(mesh, x, y, zz, half, m.rotationZ(ang + (n1 - .5f) * .5f), light, col, lamp);
                if (lamp && k < .7f) {
                    float g = half * 4.2f * mesh.cam.scaleAt(q[2]);
                    mesh.glow(q[0], q[1], g, g, Motion.argb(.26f * fade, hot));
                }
            }
        }
        // duvar boyunca akan ışık çizgileri
        float span = RINGS * GAP;
        for (int i = 0; i < (low ? 60 : streaks.length); i++) {
            float[] s = streaks[i];
            float z = s[2] - travel * (1.25f + .5f * s[3]) % span;
            if (z < -4) z += span;
            float len = 1.6f + 2.6f * s[3];
            bend(z, travel, v);
            float ca = (float) Math.cos(s[0] + clock * .3f) * s[1], sa = (float) Math.sin(s[0] + clock * .3f) * s[1];
            if (!mesh.cam.project(c.x + v.x + ca, c.y + v.y + sa, c.z - z, p) || p[2] < .5f) continue;
            bend(z + len, travel, v);
            if (!mesh.cam.project(c.x + v.x + ca, c.y + v.y + sa, c.z - z - len, q)) continue;
            int[] h = HUES[(int) (s[3] * 7.99f)];
            float w = .028f * mesh.cam.scaleAt(p[2]), al = .75f * (1 - Motion.ease((z - span * .5f) / (span * .4f)));
            mesh.object(p[2]);
            mesh.line(p[0], p[1], q[0], q[1], w, w * .3f, Motion.argb(al, Motion.mix(h[2], 0xFFFFFF, .4f)), h[1] & 0xFFFFFF, Mesh.ADD);
        }
    }

    // ───── evrenlerin zarı ─────
    /** Zarın arkası: karanlık iç, bulutsu kıvrımlar, küçük yıldızlar */
    static void inside(Mesh mesh, float x, float y, float r, int[] hue, int seed, float clock, float alpha, float hover) {
        mesh.glow(x, y, r * 1.55f, r * 1.55f, Motion.argb((.30f + .22f * hover) * alpha, hue[1]));
        int core = Motion.argb(.62f * alpha, Motion.mix(hue[0], 0x0A0820, .35f)), edge = Motion.argb(.50f * alpha, hue[0]);
        float px = 0, py = 0;
        for (int i = 0; i <= RIM; i++) {
            float ang = i * 6.2832f / RIM, w = r * wobble(ang, clock, seed, hover), nx = x + (float) Math.cos(ang) * w, ny = y + (float) Math.sin(ang) * w;
            if (i > 0) mesh.quad(x, y, px, py, nx, ny, x, y, core, edge, edge, core, Mesh.COLOR);
            px = nx;
            py = ny;
        }
        for (int i = 0; i < 5; i++) {
            float ang = i * 1.2566f + clock * (.10f + .03f * (seed & 3)) + seed, d = r * (.34f + .12f * Motion.noise(clock * .2f + i, seed)), g = r * (.52f + .10f * (i & 1));
            mesh.glow(x + (float) Math.cos(ang) * d, y + (float) Math.sin(ang) * d * .8f, g, g * .8f, Motion.argb((.30f + .12f * hover) * alpha, i % 2 == 0 ? hue[1] : hue[2]));
        }
        float s = Math.max(.6f, r * .018f);
        for (int i = 0; i < 26; i++) {
            float ang = Voxels.hash(i, 1, 0, seed) * 6.2832f + clock * .05f, d = r * .92f * (float) Math.sqrt(Voxels.hash(i, 2, 0, seed));
            float sx = x + (float) Math.cos(ang) * d, sy = y + (float) Math.sin(ang) * d, tw = .55f + .45f * Motion.noise(clock * 1.3f + i, i);
            mesh.rect(sx - s, sy - s, sx + s, sy + s, Motion.argb(.85f * tw * alpha, 0xFFFFFF), Mesh.ADD);
        }
    }

    /** Zarın önü: kenara doğru yoğunlaşan, renk değiştiren sabun köpüğü */
    static void membrane(Mesh mesh, float x, float y, float r, int[] hue, int seed, float clock, float alpha, float hover) {
        float[] at = { .70f, .88f, .97f, 1.0f, 1.05f }, al = { 0, .13f, .62f, .90f, 0 };
        for (int i = 0; i < RIM; i++) {
            float a0 = i * 6.2832f / RIM, a1 = (i + 1) * 6.2832f / RIM, w0 = r * wobble(a0, clock, seed, hover), w1 = r * wobble(a1, clock, seed, hover);
            float c0 = (float) Math.cos(a0) * w0, s0 = (float) Math.sin(a0) * w0, c1 = (float) Math.cos(a1) * w1, s1 = (float) Math.sin(a1) * w1;
            int k0 = film(a0, clock, hue, seed), k1 = film(a1, clock, hue, seed);
            // sol üstten gelen ışık zarı orada daha parlak gösterir
            float b0 = (.55f + .45f * (float) Math.cos(a0 + 2.35f)) * alpha * (1 + .5f * hover), b1 = (.55f + .45f * (float) Math.cos(a1 + 2.35f)) * alpha * (1 + .5f * hover);
            for (int k = 0; k + 1 < at.length; k++)
                mesh.quad(x + c0 * at[k], y + s0 * at[k], x + c0 * at[k + 1], y + s0 * at[k + 1], x + c1 * at[k + 1], y + s1 * at[k + 1], x + c1 * at[k], y + s1 * at[k],
                        Motion.argb(al[k] * b0, k0), Motion.argb(al[k + 1] * b0, k0), Motion.argb(al[k + 1] * b1, k1), Motion.argb(al[k] * b1, k1), Mesh.ADD);
        }
        // camdaki yansıma: üstte yay, karşısında küçük bir iz
        for (int i = 0; i < 9; i++) {
            float t0 = -2.75f + i * .10f, t1 = t0 + .10f, f0 = Motion.bump(i / 9f), f1 = Motion.bump((i + 1) / 9f);
            arc(mesh, x, y, r * .82f, t0, t1, r * .055f * f0, r * .055f * f1, Motion.argb(.50f * alpha, 0xFFFFFF));
            arc(mesh, x, y, r * .86f, t0 + 3.35f, t1 + 3.35f, r * .022f * f0, r * .022f * f1, Motion.argb(.35f * alpha, 0xFFFFFF));
        }
    }

    private static void arc(Mesh mesh, float x, float y, float r, float t0, float t1, float w0, float w1, int col) {
        float c0 = (float) Math.cos(t0), s0 = (float) Math.sin(t0), c1 = (float) Math.cos(t1), s1 = (float) Math.sin(t1);
        mesh.quad(x + c0 * (r - w0), y + s0 * (r - w0), x + c0 * (r + w0), y + s0 * (r + w0), x + c1 * (r + w1), y + s1 * (r + w1), x + c1 * (r - w1), y + s1 * (r - w1), col, col, col, col, Mesh.ADD);
    }

    private static int film(float ang, float clock, int[] hue, int seed) {
        float t = .5f + .5f * (float) Math.sin(ang * 2 + clock * .6f + seed), s = .5f + .5f * (float) Math.sin(ang * 3 - clock * .4f + seed * 2);
        return Motion.mix(Motion.mix(hue[1], hue[2], t), 0xD8F4FF, .45f * s * s) & 0xFFFFFF;
    }

    /** Zarın hafifçe dalgalanan kenarı */
    private static float wobble(float ang, float clock, int seed, float hover) {
        float k = .012f + .014f * hover;
        return 1 + k * (float) Math.sin(ang * 3 + clock * 1.4f + seed) + k * .7f * (float) Math.sin(ang * 5 - clock * 1.9f + seed);
    }

    // ───── arka plan ─────
    /** Sonsuza uzanan öteki evrenler; bakış yönü view boyunca, kadrajın arkasında */
    void beyond(Mesh mesh, Vector3f c, float yaw, float clock, float alpha, boolean low) {
        float sy = (float) Math.sin(yaw), cy = (float) Math.cos(yaw);
        for (int i = 0; i < (low ? 40 : far.length); i++) {
            float[] f = far[i];
            float x = f[0] * f[2] * .75f + .8f * Motion.noise(clock * .06f, i), y = f[1] * f[2] * .62f + .8f * Motion.noise(clock * .05f + 7, i), z = -f[2];
            if (!mesh.cam.project(c.x + x * cy + z * sy, c.y + y, c.z - x * sy + z * cy, p)) continue;
            float r = f[3] * mesh.cam.scaleAt(p[2]), far = Motion.clamp(1.25f - f[2] / 100) * alpha;
            if (r < .8f || p[0] + r * 2 < 0 || p[0] - r * 2 > mesh.cam.width || p[1] + r * 2 < 0 || p[1] - r * 2 > mesh.cam.height) continue;
            int[] h = HUES[(int) f[4]];
            mesh.object(p[2] + 40);
            if (r < 1.6f) {
                mesh.rect(p[0] - r * .6f, p[1] - r * .6f, p[0] + r * .6f, p[1] + r * .6f, Motion.argb(.55f * far, h[2]), Mesh.ADD);
                continue;
            }
            if (r > 5) mesh.glow(p[0], p[1], r * 1.5f, r * 1.5f, Motion.argb(.34f * far, h[1]));
            mesh.glow(p[0] + r * .2f * (float) Math.sin(f[5]), p[1] + r * .2f * (float) Math.cos(f[5]), r * .55f, r * .45f, Motion.argb(.65f * far, h[2]));
            int n = r > 9 ? 24 : 14;
            for (int k = 0; k < n; k++) {
                float a0 = k * 6.2832f / n, a1 = (k + 1) * 6.2832f / n, c0 = (float) Math.cos(a0) * r, s0 = (float) Math.sin(a0) * r, c1 = (float) Math.cos(a1) * r, s1 = (float) Math.sin(a1) * r;
                int e0 = Motion.argb(far * (.30f + .28f * (float) Math.cos(a0 + 2.35f)), h[1]), e1 = Motion.argb(far * (.30f + .28f * (float) Math.cos(a1 + 2.35f)), h[1]);
                mesh.quad(p[0] + c0 * .72f, p[1] + s0 * .72f, p[0] + c0, p[1] + s0, p[0] + c1, p[1] + s1, p[0] + c1 * .72f, p[1] + s1 * .72f, h[1] & 0xFFFFFF, e0, e1, h[1] & 0xFFFFFF, Mesh.ADD);
            }
        }
    }

    /** Evrenleri birbirine bağlayan ışık ipleri; üstlerinde küçük ışıklar gidip gelir */
    void threads(Mesh mesh, List<Body> list, float clock, float alpha) {
        if (alpha < .02f) return;
        for (int i = 1; i < list.size(); i++) {
            Body to = list.get(i), from = null;
            float best = 1e9f;
            // her evren kendinden öncekilerin en yakınına bağlanır: tek parça bir ağ
            for (int j = 0; j < i; j++) {
                float d = list.get(j).pos.distance(to.pos);
                if (d < best && !list.get(j).dying) { best = d; from = list.get(j); }
            }
            if (from == null || to.dying) continue;
            float shown = alpha * Motion.clamp(Math.min(from.shown(), to.shown())) * Math.min(from.dim, to.dim);
            if (shown < .03f) continue;
            int steps = 14;
            boolean open = false;
            float ox = 0, oy = 0, pulse = (clock * .22f + i * .37f) % 1;
            for (int k = 0; k <= steps; k++) {
                float t = k / (float) steps, arch = 4 * t * (1 - t);
                v.set(from.pos).lerp(to.pos, t).add(0, arch * (.55f * Motion.noise(clock * .15f, i) - .35f), arch * .5f * Motion.noise(clock * .13f, i + 40));
                if (!mesh.cam.project(v.x, v.y, v.z, p)) { open = false; continue; }
                if (k == 0) mesh.object(Math.max(from.depth, to.depth) + 2.5f);
                float near = Motion.clamp(1 - Math.abs(t - pulse) * 6), w = mesh.cam.scaleAt(p[2]) * (.020f + .035f * near);
                int col = Motion.mix(from.hue()[1], to.hue()[1], t);
                if (open) mesh.line(ox, oy, p[0], p[1], w, w, Motion.argb(shown * (.38f + .6f * near), col), Motion.argb(shown * (.38f + .6f * near), col), Mesh.ADD);
                open = true;
                ox = p[0];
                oy = p[1];
            }
            v.set(from.pos).lerp(to.pos, pulse);
        }
    }
}
