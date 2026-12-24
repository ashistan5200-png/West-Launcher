package dev.west.hud.space;

import org.joml.Matrix3f;
import org.joml.Vector3f;

/**
 * Küplerden oluşan küçük model (gezegen, güneş, artı). Yalnızca açıkta kalan yüzler saklanır; çizerken küpler
 * göze göre uzaktan yakına dolaşılır, bu yüzden derinlik tamponu olmadan da doğru örtüşür.
 */
final class Voxels {
    /** Köşe sırası: dışarıdan bakınca sol üst, sol alt, sağ alt, sağ üst. Yüzler: +z -z -x +x +y -y */
    static final int[][][] F = {
            { { 0, 1, 1 }, { 0, 0, 1 }, { 1, 0, 1 }, { 1, 1, 1 } },
            { { 1, 1, 0 }, { 1, 0, 0 }, { 0, 0, 0 }, { 0, 1, 0 } },
            { { 0, 1, 0 }, { 0, 0, 0 }, { 0, 0, 1 }, { 0, 1, 1 } },
            { { 1, 1, 1 }, { 1, 0, 1 }, { 1, 0, 0 }, { 1, 1, 0 } },
            { { 0, 1, 0 }, { 0, 1, 1 }, { 1, 1, 1 }, { 1, 1, 0 } },
            { { 0, 0, 1 }, { 0, 0, 0 }, { 1, 0, 0 }, { 1, 0, 1 } } };
    static final int[][] N = { { 0, 0, 1 }, { 0, 0, -1 }, { -1, 0, 0 }, { 1, 0, 0 }, { 0, 1, 0 }, { 0, -1, 0 } };

    interface Fill {
        /** Boş küp için 0, dolu için ARGB. Alfa: 255 kaya, 254 kendi ışığıyla parlayan, 253 bulut */
        int at(int x, int y, int z);
    }

    /** Işık: güneşin yönü ve rengi, dolgu ışığının yönü, ortam */
    static final class Light {
        final Vector3f key = new Vector3f(0, 1, 0), fill = new Vector3f(0, 0, 1);
        float keyPower = 1, fillPower = .3f, ambient = .2f;
        /** Karakterin arkasından vuran kenar ışığı */
        final Vector3f rim = new Vector3f(0, 0, -1);
        float rimPower;
        int rimColor = 0xFFB070;
    }

    final int n;
    final int[] color;
    /** Oluşma sırası 0–1 (yeni dünya kurulurken küpler bu sırayla belirir) */
    final float[] order;
    private final byte[] faces;

    Voxels(int n, Fill fill, int seed) {
        this.n = n;
        color = new int[n * n * n];
        faces = new byte[n * n * n];
        order = new float[n * n * n];
        for (int x = 0; x < n; x++)
            for (int y = 0; y < n; y++)
                for (int z = 0; z < n; z++) color[id(x, y, z)] = fill.at(x, y, z);
        for (int x = 0; x < n; x++)
            for (int y = 0; y < n; y++)
                for (int z = 0; z < n; z++) {
                    int i = id(x, y, z);
                    if (color[i] == 0) continue;
                    order[i] = Motion.clamp(.55f * y / n + .45f * hash(x, y, z, seed));
                    for (int f = 0; f < 6; f++) {
                        int a = x + N[f][0], b = y + N[f][1], c = z + N[f][2];
                        if (a < 0 || b < 0 || c < 0 || a >= n || b >= n || c >= n || color[id(a, b, c)] == 0) faces[i] |= (byte) (1 << f);
                    }
                }
    }

    /** Küpün açıkta kalan yüzü var mı */
    boolean open(int i) { return faces[i] != 0; }

    private int id(int x, int y, int z) { return (x * n + y) * n + z; }

    static float hash(int x, int y, int z, int seed) {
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
        float a = Motion.lerp(hash(ix, iy, iz, seed), hash(ix + 1, iy, iz, seed), fx), b = Motion.lerp(hash(ix, iy + 1, iz, seed), hash(ix + 1, iy + 1, iz, seed), fx);
        float c = Motion.lerp(hash(ix, iy, iz + 1, seed), hash(ix + 1, iy, iz + 1, seed), fx), d = Motion.lerp(hash(ix, iy + 1, iz + 1, seed), hash(ix + 1, iy + 1, iz + 1, seed), fx);
        return Motion.lerp(Motion.lerp(a, b, fy), Motion.lerp(c, d, fy), fz);
    }

    /**
     * @param half    modelin yarı boyu (dünya birimi)
     * @param dim     genel parlaklık
     * @param formed  0–1: ne kadarı oluştu (yeni oluşan küpler kor gibi parlar)
     * @param glow    parlayan küplerin gücü
     * @param puff    bulut küplerinin boyu (uzaktan küçülüp kaybolur)
     */
    void draw(Mesh mesh, Vector3f c, float half, Matrix3f rot, Light light, float dim, float formed, float glow, float puff) {
        Cam cam = mesh.cam;
        float cell = 2 * half / n;
        Vector3f eye = new Vector3f(cam.eye).sub(c);
        rot.transformTranspose(eye).div(cell).add(n / 2f, n / 2f, n / 2f);
        float[][] lum = new float[6][3];
        Vector3f nv = new Vector3f(), key = rot.transformTranspose(new Vector3f(light.key)), fill = rot.transformTranspose(new Vector3f(light.fill));
        float[] v = new float[12];
        float h = n / 2f;
        Matrix3f m = rot;
        for (int ax = 0; ax < n; ax++) {
            int x = slab(ax, eye.x);
            for (int ay = 0; ay < n; ay++) {
                int y = slab(ay, eye.y);
                for (int az = 0; az < n; az++) {
                    int z = slab(az, eye.z);
                    int i = id(x, y, z), open = faces[i];
                    if (open == 0 && formed >= 1) continue;
                    int argb = color[i];
                    if (argb == 0) continue;
                    boolean cloud = (argb >>> 24) == 253;
                    float hot = 0, size = cloud ? puff : 1;
                    if (size < .05f) continue;
                    argb |= cloud ? 0xFF000000 : 0;
                    if (formed < 1) {
                        float age = (formed * 1.12f - order[i]) / .12f;
                        if (age <= 0) continue;
                        size *= Motion.out(Math.min(1, age * 2));
                        hot = 1 - Motion.clamp(age);
                        open = 63;
                    }
                    boolean lamp = (argb >>> 24) == 254;
                    // yüzey yönü ile küp yüzü karışımı: hem köşeli hem küre gibi yumuşak dönen gölge
                    float rx = x + .5f - h, ry = y + .5f - h, rz = z + .5f - h, rl = (float) Math.sqrt(rx * rx + ry * ry + rz * rz) + 1e-3f;
                    float rk = (rx * key.x + ry * key.y + rz * key.z) / rl, rf = (rx * fill.x + ry * fill.y + rz * fill.z) / rl;
                    for (int f = 0; f < 6; f++) {
                        if ((open & (1 << f)) == 0) continue;
                        int[] nf = N[f];
                        float side = nf[0] != 0 ? (eye.x - x - (nf[0] > 0 ? 1 : 0)) * nf[0] : nf[1] != 0 ? (eye.y - y - (nf[1] > 0 ? 1 : 0)) * nf[1] : (eye.z - z - (nf[2] > 0 ? 1 : 0)) * nf[2];
                        if (side <= 0) continue;
                        for (int k = 0; k < 4; k++) {
                            float lx = (x + .5f + (F[f][k][0] - .5f) * size - h) * cell, ly = (y + .5f + (F[f][k][1] - .5f) * size - h) * cell, lz = (z + .5f + (F[f][k][2] - .5f) * size - h) * cell;
                            v[k * 3] = m.m00 * lx + m.m10 * ly + m.m20 * lz + c.x;
                            v[k * 3 + 1] = m.m01 * lx + m.m11 * ly + m.m21 * lz + c.y;
                            v[k * 3 + 2] = m.m02 * lx + m.m12 * ly + m.m22 * lz + c.z;
                        }
                        int col;
                        if (lamp) col = Motion.lit(argb | 0xFF000000, glow * dim, glow * dim, glow * dim);
                        else {
                            float fk = nf[0] * key.x + nf[1] * key.y + nf[2] * key.z, ff = nf[0] * fill.x + nf[1] * fill.y + nf[2] * fill.z;
                            float s = Motion.clamp(.42f * fk + .72f * rk + .12f) * light.keyPower, g = Motion.clamp(.5f * ff + .5f * rf) * light.fillPower;
                            col = Motion.lit(argb, (light.ambient * .82f + s + g * .85f) * dim, (light.ambient * .84f + s * .95f + g * .88f) * dim, (light.ambient * 1.25f + s * .84f + g * 1.1f) * dim);
                        }
                        if (hot > 0) col = Motion.mix(col, hot > .5f ? 0xFFFFE9B8 : 0xFFFF8A4C, Math.min(1, hot * 1.6f));
                        mesh.face(v, col, Mesh.COLOR, 0, 0, 0, 0);
                    }
                }
            }
        }
    }

    /** Göze uzak dilimden yakına: 0…n-1 sırasını iki uçtan gözün dilimine doğru dolaşır */
    private int slab(int i, float eye) {
        int e = Math.max(0, Math.min(n - 1, (int) Math.floor(eye)));
        return i < e ? i : n - 1 - (i - e);
    }

    /** Tek küp; ışığı kutu yüzlerinden alır */
    static void cube(Mesh mesh, float cx, float cy, float cz, float half, Matrix3f rot, Light light, int argb, boolean lamp) {
        Vector3f nv = new Vector3f(), p = new Vector3f();
        Cam cam = mesh.cam;
        float[] v = new float[12];
        for (int f = 0; f < 6; f++) {
            nv.set(N[f][0], N[f][1], N[f][2]);
            if (rot != null) rot.transform(nv);
            if ((cam.eye.x - cx - nv.x * half) * nv.x + (cam.eye.y - cy - nv.y * half) * nv.y + (cam.eye.z - cz - nv.z * half) * nv.z <= 0) continue;
            for (int k = 0; k < 4; k++) {
                p.set((F[f][k][0] * 2 - 1) * half, (F[f][k][1] * 2 - 1) * half, (F[f][k][2] * 2 - 1) * half);
                if (rot != null) rot.transform(p);
                v[k * 3] = p.x + cx;
                v[k * 3 + 1] = p.y + cy;
                v[k * 3 + 2] = p.z + cz;
            }
            float s = lamp ? .8f + .2f * Math.abs(nv.y) : light.ambient + light.keyPower * Math.max(0, nv.dot(light.key)) + light.fillPower * Math.max(0, nv.dot(light.fill));
            mesh.face(v, lamp ? Motion.lit(argb, s, s, s) : Motion.lit(argb, s, s * .97f, s + .06f), Mesh.COLOR, 0, 0, 0, 0);
        }
    }
}
