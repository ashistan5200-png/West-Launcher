package dev.west.hud.space;

import org.joml.Matrix3f;
import org.joml.Vector3f;

/**
 * Bir sunucunun evreni: kendi renginde, eğik duran ve ağır ağır dönen sarmal gökada. Ortasında gezegen durur;
 * diskin arka yarısı gezegenden önce, ön yarısı sonra çizilir.
 */
final class Galaxy {
    /** Diskin iç ve dış yarıçapı (gezegenin boyuna göre) */
    static final float IN = 1.28f, OUT = 3.35f;
    private static final int SEG = 60, RINGS = 11;
    private static final float[][] A = new float[SEG + 1][3], B = new float[SEG + 1][3];
    private static final float[] LA = new float[SEG + 1], LB = new float[SEG + 1];
    private static final int[] CA = new int[SEG + 1], CB = new int[SEG + 1];
    private static final Vector3f x = new Vector3f(), y = new Vector3f(), n = new Vector3f(), v = new Vector3f();
    private static final float[] p = new float[3], q = new float[3];

    private Galaxy() {}

    /** Diskin düzlemi: kameradan bakınca eğik bir elips; her evrenin yatışı farklı */
    private static void plane(Cam cam, int seed) {
        float roll = -.42f + .84f * Voxels.hash(seed, 1, 0, 51), tilt = .42f + .22f * Voxels.hash(seed, 2, 0, 51);
        n.set(cam.u).mul((float) Math.cos(tilt)).fma(-(float) Math.sin(tilt), cam.f);
        x.set(cam.r);
        n.fma((float) Math.sin(roll), cam.r).normalize();
        x.fma(-x.dot(n), n).normalize();
        n.cross(x, y);
    }

    /**
     * @param r     gezegenin yarı boyu
     * @param grow  1: olağan; içine dalınırken büyür
     * @param front ön yarı mı (kameraya yakın)
     */
    static void disc(Mesh mesh, Vector3f c, float r, float grow, int[] hue, int seed, float clock, float alpha, float hover, boolean front, boolean low) {
        Cam cam = mesh.cam;
        float depth = cam.depthOf(c);
        if (alpha < .01f || depth < .3f) return;
        plane(cam, seed);
        int seg = low || r * cam.scaleAt(depth) < 7 ? 30 : SEG, arms = 2 + (Voxels.hash(seed, 3, 0, 51) > .55f ? 1 : 0);
        float spin = clock * (.10f + .05f * hover) + seed, wind = 3.4f + 1.4f * Voxels.hash(seed, 4, 0, 51);
        mesh.object(front ? depth - r * .02f - .01f : depth + r * OUT * .5f);
        if (!front) {
            // çekirdeğin ışığı ve diskin yumuşak parıltısı
            if (cam.project(c.x, c.y, c.z, p)) {
                float s = r * cam.scaleAt(p[2]);
                mesh.glow(p[0], p[1], s * 3.6f * grow, s * 2.5f * grow, Motion.argb((.20f + .10f * hover) * alpha, hue[1]));
                mesh.glow(p[0], p[1], s * 2.1f, s * 1.9f, Motion.argb((.52f + .2f * hover) * alpha, Motion.mix(hue[1], 0xFFFFFF, .30f)));
            }
        }
        float[][] was = A, now = B;
        float[] wasA = LA, nowA = LB;
        int[] wasC = CA, nowC = CB;
        boolean open = false;
        for (int k = 0; k <= RINGS; k++) {
            float u = k / (float) RINGS, rad = (IN + (OUT - IN) * (float) Math.pow(u, 1.15)) * grow, ln = (float) Math.log(IN + (OUT - IN) * u);
            float body = Motion.ease(u / .10f) * (float) Math.pow(1 - u, 1.25);
            boolean seen = true;
            for (int i = 0; i <= seg; i++) {
                float ang = i * 6.28319f / seg, ca = (float) Math.cos(ang), sa = (float) Math.sin(ang);
                v.set(c).fma(ca * rad * r, x).fma(sa * rad * r, y);
                seen &= cam.project(v.x, v.y, v.z, now[i]);
                float a = ang + spin, wx = (float) Math.cos(a), wy = (float) Math.sin(a);
                float clump = Voxels.noise(wx * rad * 1.5f / grow + 9, wy * rad * 1.5f / grow, seed, 701), fine = Voxels.noise(wx * rad * 4.2f / grow, wy * rad * 4.2f / grow + 5, seed, 703);
                float arm = .5f + .5f * (float) Math.cos(arms * (a + wind * ln) + 2.2f * (clump - .5f)), on = arm * arm * arm;
                float pink = Motion.clamp((fine - .60f) * 5) * on;
                nowA[i] = Motion.clamp((.10f + 1.25f * on * (.45f + .9f * clump) + .10f * fine) * body * 1.15f) * alpha * (1 + .35f * hover);
                int col = Motion.mix(Motion.mix(0xFFFFFF, hue[1], Motion.clamp(.45f + u * 1.5f)), hue[2], .75f * pink + .25f * (1 - arm));
                nowC[i] = Motion.mix(col, hue[0], Motion.clamp(u * .9f - .35f)) & 0xFFFFFF;
            }
            if (open && seen) for (int i = 0; i < seg; i++) {
                // yarımı kameraya yakınlığından belli olur
                boolean nearer = (was[i][2] + was[i + 1][2] + now[i][2] + now[i + 1][2]) / 4 < depth;
                if (nearer != front || wasA[i] + wasA[i + 1] + nowA[i] + nowA[i + 1] < .02f) continue;
                mesh.quad(was[i][0], was[i][1], now[i][0], now[i][1], now[i + 1][0], now[i + 1][1], was[i + 1][0], was[i + 1][1],
                        Motion.argb(Math.min(1, wasA[i]), wasC[i]), Motion.argb(Math.min(1, nowA[i]), nowC[i]), Motion.argb(Math.min(1, nowA[i + 1]), nowC[i + 1]), Motion.argb(Math.min(1, wasA[i + 1]), wasC[i + 1]), Mesh.ADD);
            }
            open = seen;
            float[][] f = was;
            was = now;
            now = f;
            float[] g = wasA;
            wasA = nowA;
            nowA = g;
            int[] h = wasC;
            wasC = nowC;
            nowC = h;
        }
        stars(mesh, c, r * grow, hue, seed, clock, spin, wind, arms, alpha * (1 + .4f * hover), depth, front, low);
    }

    /** Kolların üstünde parlayan yıldızlar ve birkaç küp kaya */
    private static void stars(Mesh mesh, Vector3f c, float r, int[] hue, int seed, float clock, float spin, float wind, int arms, float alpha, float depth, boolean front, boolean low) {
        Cam cam = mesh.cam;
        for (int i = 0; i < (low ? 30 : 110); i++) {
            float h = Voxels.hash(i, 5, seed, 53), g = Voxels.hash(i, 6, seed, 53), w = Voxels.hash(i, 7, seed, 53), u = (float) Math.pow(h, .8), rad = IN + .06f + (OUT * 1.06f - IN) * u;
            float a = (i % arms) * 6.28319f / arms - wind * (float) Math.log(IN + (OUT - IN) * u) + (g - .5f) * (g - .5f) * (g > .5f ? 3.4f : -3.4f) - spin;
            v.set(c).fma((float) Math.cos(a) * rad * r, x).fma((float) Math.sin(a) * rad * r, y).fma(r * .16f * (w - .5f), n);
            if (!cam.project(v.x, v.y, v.z, q) || q[2] < depth != front) continue;
            float tw = .60f + .40f * Motion.noise(clock * 1.1f + i * 3.7f, i), s = r * (.011f + .026f * w * w * w) * cam.scaleAt(q[2]), al = Math.min(1, tw * alpha * (1.05f - .55f * u));
            int col = w > .75f ? hue[2] : w > .35f ? 0xFFFFFF : Motion.mix(hue[1], 0xFFFFFF, .5f);
            mesh.rect(q[0] - s, q[1] - s, q[0] + s, q[1] + s, Motion.argb(al, col), Mesh.ADD);
            if (w > .88f) mesh.glow(q[0], q[1], s * 4.5f, s * 4.5f, Motion.argb(.55f * al, col));
        }
    }

    private static final Voxels.Light light = new Voxels.Light();
    private static final Matrix3f m = new Matrix3f();

    /** Gezegenin çevresinde dolanan uydular (küp) */
    static void moons(Mesh mesh, Vector3f c, float r, int[] hue, int seed, float clock, Voxels.Light from, float dim, boolean front) {
        Cam cam = mesh.cam;
        plane(cam, seed);
        float depth = cam.depthOf(c);
        int count = 1 + (int) (2.99f * Voxels.hash(seed, 8, 0, 51));
        for (int i = 0; i < count; i++) {
            float a = clock * (.42f - .10f * i) + i * 2.3f + seed, rad = 1.55f + .52f * i, size = r * (.135f - .030f * i);
            v.set(c).fma((float) Math.cos(a) * rad * r, x).fma((float) Math.sin(a) * rad * r, y).fma(r * .10f * (i - 1), n);
            float d = cam.depthOf(v);
            if (d < depth != front || d < .4f) continue;
            mesh.object(d);
            Voxels.cube(mesh, v.x, v.y, v.z, size, m.rotationY(a * 1.7f).rotateX(.5f + i), from, Motion.lit(0xFF000000 | Motion.mix(0xC9C4DA, hue[2], .35f) & 0xFFFFFF, dim, dim, dim), false);
        }
    }

    /** Çok uzaktaki gökada: eğik bir ışık elipsi, parlak çekirdeği ve iki kolu */
    static void distant(Mesh mesh, float px, float py, float r, float tilt, float roll, int[] hue, float alpha) {
        float c = (float) Math.cos(roll), s = (float) Math.sin(roll);
        for (int k = 0; k < 2; k++) {
            float big = r * (k == 0 ? 1 : .52f);
            int edge = (k == 0 ? hue[1] : Motion.mix(hue[2], 0xFFFFFF, .3f)) & 0xFFFFFF, core = Motion.argb((k == 0 ? .42f : .60f) * alpha, edge);
            int seg = r > 8 ? 20 : 10;
            float ox = 0, oy = 0;
            for (int i = 0; i <= seg; i++) {
                float a = i * 6.28319f / seg, ex = (float) Math.cos(a) * big, ey = (float) Math.sin(a) * big * tilt, nx = px + ex * c - ey * s, ny = py + ex * s + ey * c;
                if (i > 0) mesh.quad(px, py, ox, oy, nx, ny, px, py, core, edge, edge, core, Mesh.ADD);
                ox = nx;
                oy = ny;
            }
        }
        if (r > 4) for (int arm = 0; arm < 2; arm++) {
            float ox = 0, oy = 0;
            for (int i = 0; i <= 12; i++) {
                float t = i / 12f, a = arm * 3.14159f + t * 3.6f, d = r * (.12f + .78f * t), ex = (float) Math.cos(a) * d, ey = (float) Math.sin(a) * d * tilt, nx = px + ex * c - ey * s, ny = py + ex * s + ey * c;
                if (i > 0) mesh.line(ox, oy, nx, ny, r * .11f * (1 - t * .6f), r * .10f * (1 - t * .6f), Motion.argb(.42f * alpha * (1 - t), hue[2]), Motion.argb(.42f * alpha * (1 - t) * .9f, hue[2]), Mesh.ADD);
                ox = nx;
                oy = ny;
            }
        }
        mesh.glow(px, py, r * .30f, r * .24f, Motion.argb(.9f * alpha, 0xFFF4E4));
    }
}
