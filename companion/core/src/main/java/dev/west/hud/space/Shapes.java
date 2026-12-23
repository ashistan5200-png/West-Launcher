package dev.west.hud.space;

import org.joml.Matrix3f;
import org.joml.Vector3f;

/** Küp gezegen, güneş, artı gezegeni ve tek küpler (hepsi kodla boyanır). */
final class Shapes {
    private Shapes() {}

    private static final int[][][] F = {
            { { -1, 1, 1 }, { -1, -1, 1 }, { 1, -1, 1 }, { 1, 1, 1 } },
            { { 1, 1, -1 }, { 1, -1, -1 }, { -1, -1, -1 }, { -1, 1, -1 } },
            { { -1, 1, -1 }, { -1, -1, -1 }, { -1, -1, 1 }, { -1, 1, 1 } },
            { { 1, 1, 1 }, { 1, -1, 1 }, { 1, -1, -1 }, { 1, 1, -1 } },
            { { -1, 1, -1 }, { -1, 1, 1 }, { 1, 1, 1 }, { 1, 1, -1 } },
            { { -1, -1, 1 }, { -1, -1, -1 }, { 1, -1, -1 }, { 1, -1, 1 } } };
    private static final int[][] N = { { 0, 0, 1 }, { 0, 0, -1 }, { -1, 0, 0 }, { 1, 0, 0 }, { 0, 1, 0 }, { 0, -1, 0 } };

    /** Tek renkli (ya da tek skin pikselli) kutu; ışık yönüne göre gölgelenir */
    static void box(Mesh mesh, Vector3f c, float hx, float hy, float hz, Matrix3f rot, int argb, int kind, float u, float v, Vector3f light) {
        for (int f = 0; f < 6; f++) {
            Vector3f n = new Vector3f(N[f][0], N[f][1], N[f][2]);
            if (rot != null) rot.transform(n);
            float k = light == null ? 1f : .55f + .5f * Math.max(0, n.dot(light));
            Vector3f[] p = new Vector3f[4];
            for (int i = 0; i < 4; i++) {
                p[i] = new Vector3f(F[f][i][0] * hx, F[f][i][1] * hy, F[f][i][2] * hz);
                if (rot != null) rot.transform(p[i]);
                p[i].add(c);
            }
            mesh.face(p[0], p[1], p[2], p[3], Ease.shade(argb, k), kind, u, v, u, v);
        }
    }

    interface Paint {
        /** x, y, z: küp yüzeyindeki nokta (-1…1) */
        int color(float x, float y, float z);
    }

    /** Her yüzü n×n hücreye bölünmüş, hücreleri boyanan küp */
    static void cells(Mesh mesh, Cam cam, Vector3f c, float half, Matrix3f rot, int n, Paint paint, Vector3f light, float ambient) {
        Vector3f nv = new Vector3f(), mid = new Vector3f();
        for (int f = 0; f < 6; f++) {
            nv.set(N[f][0], N[f][1], N[f][2]);
            rot.transform(nv);
            mid.set(nv).mul(half).add(c);
            if (nv.dot(cam.eye.x - mid.x, cam.eye.y - mid.y, cam.eye.z - mid.z) <= 0) continue;
            float k = light == null ? 1f : ambient + (1.15f - ambient) * Math.max(0, nv.dot(light));
            int[][] q = F[f];
            for (int iy = 0; iy < n; iy++)
                for (int ix = 0; ix < n; ix++) {
                    Vector3f[] p = new Vector3f[4];
                    float x0 = ix / (float) n, x1 = (ix + 1) / (float) n, y0 = iy / (float) n, y1 = (iy + 1) / (float) n;
                    p[0] = at(q, x0, y0);
                    p[1] = at(q, x0, y1);
                    p[2] = at(q, x1, y1);
                    p[3] = at(q, x1, y0);
                    Vector3f m = at(q, (x0 + x1) / 2, (y0 + y1) / 2);
                    int col = paint.color(m.x, m.y, m.z);
                    for (Vector3f v : p) rot.transform(v.mul(half)).add(c);
                    mesh.face(p[0], p[1], p[2], p[3], Ease.shade(col, k), Mesh.COLOR, 0, 0, 0, 0);
                }
        }
    }

    private static Vector3f at(int[][] q, float fx, float fy) {
        Vector3f v = new Vector3f();
        for (int a = 0; a < 3; a++) v.setComponent(a, q[0][a] + (q[3][a] - q[0][a]) * fx + (q[1][a] - q[0][a]) * fy);
        return v;
    }

    private static float hash(int x, int y, int z, int seed) {
        int h = x * 374761393 + y * 668265263 + z * 1440662683 + seed * 1274126177;
        h = (h ^ (h >>> 13)) * 1103515245;
        return ((h ^ (h >>> 16)) & 0xFFFF) / 65535f;
    }

    static float noise(float x, float y, float z, int seed) {
        int ix = (int) Math.floor(x), iy = (int) Math.floor(y), iz = (int) Math.floor(z);
        float fx = x - ix, fy = y - iy, fz = z - iz;
        fx = fx * fx * (3 - 2 * fx);
        fy = fy * fy * (3 - 2 * fy);
        fz = fz * fz * (3 - 2 * fz);
        float a = Ease.lerp(hash(ix, iy, iz, seed), hash(ix + 1, iy, iz, seed), fx), b = Ease.lerp(hash(ix, iy + 1, iz, seed), hash(ix + 1, iy + 1, iz, seed), fx);
        float c = Ease.lerp(hash(ix, iy, iz + 1, seed), hash(ix + 1, iy, iz + 1, seed), fx), d = Ease.lerp(hash(ix, iy + 1, iz + 1, seed), hash(ix + 1, iy + 1, iz + 1, seed), fx);
        return Ease.lerp(Ease.lerp(a, b, fy), Ease.lerp(c, d, fy), fz);
    }
}
