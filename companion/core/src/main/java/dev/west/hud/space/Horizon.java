package dev.west.hud.space;

import org.joml.Matrix3f;
import org.joml.Vector3f;

/**
 * Ana sayfanın ufku: karakterin altında dönen, küp sütunlardan dev bir gezegen. Güneş kenarının ardından doğar;
 * uzak kenar gündüz, kameraya yakın yarı gecedir ve orada köy ışıkları yanar. Kenarını ince bir hava tabakası sarar.
 */
final class Horizon {
    static final float R = 14, STEP = .085f;
    /** Uzaydaki yeri: tepesi karakterin epey altında, kadrajın sağına kaymış */
    private static final Vector3f AT = new Vector3f(-2.2f, -16.6f, -8.6f);

    /** Küp ızgaraya bölünmüş küre kabuğu: her karenin yüksekliği ve rengi var */
    private static final class Shell {
        final int n;
        final float[] cx, cy, cz, tx, ty, tz;
        final byte[] level;
        final int[] color;
        final float[] lamp;
        final int[] list, order, bucket = new int[513];
        final float[] dist;

        Shell(int n) {
            this.n = n;
            int c = 6 * (n + 1) * (n + 1), t = 6 * (n + 2) * (n + 2);
            cx = new float[c];
            cy = new float[c];
            cz = new float[c];
            tx = new float[t];
            ty = new float[t];
            tz = new float[t];
            level = new byte[t];
            color = new int[t];
            lamp = new float[t];
            list = new int[6 * n * n];
            order = new int[6 * n * n];
            dist = new float[6 * n * n];
            float[] d = new float[3];
            for (int f = 0; f < 6; f++) {
                for (int j = 0; j <= n; j++)
                    for (int i = 0; i <= n; i++) {
                        Sky.cube(f, i * 2f / n - 1, j * 2f / n - 1, d);
                        int k = corner(f, i, j);
                        cx[k] = d[0];
                        cy[k] = d[1];
                        cz[k] = d[2];
                    }
                for (int j = -1; j <= n; j++)
                    for (int i = -1; i <= n; i++) {
                        Sky.cube(f, (i + .5f) * 2f / n - 1, (j + .5f) * 2f / n - 1, d);
                        int k = tile(f, i, j);
                        tx[k] = d[0];
                        ty[k] = d[1];
                        tz[k] = d[2];
                    }
            }
        }

        int corner(int f, int i, int j) { return (f * (n + 1) + j) * (n + 1) + i; }

        int tile(int f, int i, int j) { return (f * (n + 2) + j + 1) * (n + 2) + i + 1; }
    }

    private static Shell ground, clouds, groundLow, cloudsLow;

    private static Shell ground(int n) {
        Shell s = new Shell(n);
        for (int k = 0; k < s.level.length; k++) {
            float x = s.tx[k], y = s.ty[k], z = s.tz[k];
            float wx = Sky.fbm(x * 2 + 4, y * 2, z * 2, 311) - .5f, wy = Sky.fbm(x * 2, y * 2 + 9, z * 2, 313) - .5f;
            float land = Sky.fbm(x * 2.5f + wx * 1.6f, y * 2.5f + wy * 1.6f, z * 2.5f + 3, 317), fine = Voxels.noise(x * 17, y * 17, z * 17, 331), dry = Sky.fbm(x * 1.9f + 7, y * 1.9f, z * 1.9f, 337);
            float tone = .93f + .14f * Voxels.hash(k, 3, 7, 5), h = land + .05f * (fine - .5f);
            int c, l;
            if (h < .50f) {
                l = 0;
                c = Motion.mix(0xFF123F86, 0xFF2F86CF, Motion.clamp((h - .30f) / .17f));
            } else if (h < .515f) {
                l = 1;
                c = 0xFFE3CF97;
            } else {
                float up = h - .515f;
                l = 1 + Math.min(6, (int) (up * 26 + fine * .9f));
                c = up > .215f ? 0xFFF1F6FB : up > .175f ? 0xFF8C8A92 : dry > .56f ? (fine > .6f ? 0xFFD2A65C : 0xFFE0BC74) : dry < .40f ? (fine > .55f ? 0xFF2F6E3A : 0xFF3C8545) : fine > .62f ? 0xFF4C9440 : 0xFF6BB04C;
                // köyler: kıyıya yakın düzlüklerde öbek öbek pencere ışığı
                float town = Voxels.noise(x * 7 + 3, y * 7, z * 7, 347);
                if (up < .085f && town > .60f && Voxels.hash(k, 11, 2, 9) > 1.36f - town) s.lamp[k] = .55f + .45f * Voxels.hash(k, 5, 1, 3);
            }
            if (Math.abs(x) > .90f + .05f * fine) {
                c = 0xFFEAF3FB;
                l = Math.max(l, 1);
                s.lamp[k] = 0;
            }
            s.level[k] = (byte) l;
            s.color[k] = l == 0 ? c : Motion.lit(c, tone, tone, tone);
        }
        return s;
    }

    private static Shell clouds(int n) {
        Shell s = new Shell(n);
        for (int k = 0; k < s.level.length; k++) {
            float x = s.tx[k], y = s.ty[k], z = s.tz[k];
            float w = Sky.fbm(x * 2.2f, y * 2.2f + 3, z * 2.2f, 401) - .5f, c = Sky.fbm(x * 5.2f + w * 4, y * 8.4f + w * 2, z * 5.2f, 409);
            s.level[k] = (byte) (c > .68f ? 3 : c > .635f ? 2 : c > .60f ? 1 : 0);
            s.color[k] = 0xFFF2F5FF;
        }
        return s;
    }

    private final Vector3f c = new Vector3f(), eye = new Vector3f(), sun = new Vector3f(), local = new Vector3f(), a = new Vector3f(), b = new Vector3f(), q = new Vector3f();
    private final Matrix3f rot = new Matrix3f(), rotCloud = new Matrix3f();
    private final float[] v = new float[12], p = new float[3];
    private final float[][] ring = new float[2 * 97][3];

    /** Merkez; sunk 0: yerinde, 1: kadrajın çok altında */
    private Vector3f centre(float sunk) { return c.set(AT).add(0, -20 * sunk, 0); }

    /** Bu yön (gözden) gezegenin kenarının ne kadar üstünde (radyan) */
    float above(Vector3f from, Vector3f point, float sunk) {
        centre(sunk);
        a.set(c).sub(from);
        float d = a.length();
        return (float) (a.angle(b.set(point).sub(from)) - Math.asin(Math.min(1, R / d)));
    }

    void draw(Mesh mesh, Vector3f sunAt, float clock, float sunk, boolean low) {
        if (sunk > .985f) return;
        Cam cam = mesh.cam;
        centre(sunk);
        eye.set(cam.eye).sub(c);
        float d = eye.length();
        if (d < R * 1.06f) return;
        sun.set(sunAt).sub(c).normalize();
        // ışık ufkun biraz ötesinden: kameranın altı alacakaranlıkta kalır, kenar aydınlanır
        sun.fma(-.46f, local.set(eye).div(d)).normalize();
        mesh.object((float) Math.sqrt(d * d - R * R));
        air(mesh, d, false);
        if (low) {
            if (groundLow == null) { groundLow = ground(56); cloudsLow = clouds(40); }
        } else if (ground == null) { ground = ground(112); clouds = clouds(76); }
        rot.identity().rotateZ(-.32f).rotateX(clock * .017f + 3.7f);
        shell(mesh, low ? groundLow : ground, rot, R, false, clock);
        rotCloud.identity().rotateZ(-.25f).rotateX(clock * .023f + .4f);
        shell(mesh, low ? cloudsLow : clouds, rotCloud, R + .20f, true, clock);
        air(mesh, d, true);
    }

    /** Hava: kenarın dışında eriyen, içinde yüzeyi örten ince ışık. Güneşe yakın yanı turuncu, uzağı mavi. */
    private void air(Mesh mesh, float d, boolean inside) {
        Cam cam = mesh.cam;
        Vector3f n = local.set(eye).div(d);
        a.set(n).cross(0, 1, 0).normalize();
        b.set(a).cross(n);
        // kenar dairesi: gözün küreye değdiği yer
        float back = R * R / d, wide = R * (float) Math.sqrt(1 - R * R / (d * d));
        float[] at = inside ? new float[] { .90f, .955f, .985f, 1.004f, 1.022f } : new float[] { .99f, 1.012f, 1.035f, 1.075f, 1.14f, 1.24f };
        float[] power = inside ? new float[] { 0, .10f, .34f, .62f, 0 } : new float[] { .95f, .72f, .42f, .19f, .06f, 0 };
        int seg = 96;
        float[] day = new float[seg + 1];
        int[] tone = new int[seg + 1];
        for (int i = 0; i <= seg; i++) {
            float t = i * 6.28319f / seg, x = (float) Math.cos(t), y = (float) Math.sin(t);
            q.set(a).mul(x).fma(y, b);
            float s = q.dot(sun), near = Motion.clamp((s - .30f) / .62f);
            day[i] = Motion.ease((s + .42f) / .95f);
            tone[i] = Motion.mix(Motion.mix(0xFF3B5BFF, 0xFF66B4FF, day[i]), 0xFFFF9A5C, near * near * .92f) & 0xFFFFFF;
        }
        for (int k = 0; k < at.length; k++) {
            boolean first = k == 0;
            for (int i = 0; i <= seg; i++) {
                float t = i * 6.28319f / seg;
                q.set(c).fma(back, n).fma((float) Math.cos(t) * wide * at[k], a).fma((float) Math.sin(t) * wide * at[k], b);
                float[] o = ring[(k & 1) * 97 + i];
                if (!cam.project(q.x, q.y, q.z, o)) o[2] = -1;
            }
            if (first) continue;
            for (int i = 0; i < seg; i++) {
                float[] o0 = ring[((k - 1) & 1) * 97 + i], o1 = ring[((k - 1) & 1) * 97 + i + 1], e0 = ring[(k & 1) * 97 + i], e1 = ring[(k & 1) * 97 + i + 1];
                if (o0[2] < 0 || o1[2] < 0 || e0[2] < 0 || e1[2] < 0 || day[i] + day[i + 1] < .01f) continue;
                mesh.quad(o0[0], o0[1], e0[0], e0[1], e1[0], e1[1], o1[0], o1[1],
                        Motion.argb(power[k - 1] * day[i], tone[i]), Motion.argb(power[k] * day[i], tone[i]), Motion.argb(power[k] * day[i + 1], tone[i + 1]), Motion.argb(power[k - 1] * day[i + 1], tone[i + 1]), Mesh.ADD);
            }
        }
    }

    private void shell(Mesh mesh, Shell s, Matrix3f rot, float base, boolean cloud, float clock) {
        Cam cam = mesh.cam;
        // her şey gezegenin kendi eksenlerinde: göz ve güneş oraya çevrilir
        Vector3f e = rot.transformTranspose(new Vector3f(eye)), l = rot.transformTranspose(new Vector3f(sun)), half = new Vector3f();
        int n = s.n, count = 0;
        float reach = e.length() + base, min = e.length() - base, span = 512 / Math.max(.01f, (float) Math.sqrt(e.lengthSquared() - base * base) + 2.5f - min);
        java.util.Arrays.fill(s.bucket, 0);
        float limit = base - (cloud ? .5f : .75f);
        for (int f = 0; f < 6; f++)
            for (int j = 0; j < n; j++)
                for (int i = 0; i < n; i++) {
                    int t = s.tile(f, i, j);
                    if (cloud && s.level[t] == 0) continue;
                    float x = s.tx[t], y = s.ty[t], z = s.tz[t];
                    if (x * e.x + y * e.y + z * e.z < limit) continue;
                    q.set(x * base, y * base, z * base);
                    rot.transform(q).add(c);
                    if (!cam.project(q.x, q.y, q.z, p)) continue;
                    float m = cam.scaleAt(p[2]) * .8f;
                    if (p[0] < -m || p[0] > cam.width + m || p[1] < -m || p[1] > cam.height + m) continue;
                    float dx = x * base - e.x, dy = y * base - e.y, dz = z * base - e.z, w = (float) Math.sqrt(dx * dx + dy * dy + dz * dz);
                    s.dist[count] = w;
                    s.list[count++] = f << 24 | j << 12 | i;
                    s.bucket[bin(w, min, span) + 1]++;
                }
        for (int i = 1; i < s.bucket.length; i++) s.bucket[i] += s.bucket[i - 1];
        for (int i = 0; i < count; i++) s.order[s.bucket[bin(s.dist[i], min, span)]++] = s.list[i];
        for (int o = 0; o < count; o++) {
            int id = s.order[o], f = id >> 24, j = id >> 12 & 4095, i = id & 4095, t = s.tile(f, i, j), lv = s.level[t];
            float x = s.tx[t], y = s.ty[t], z = s.tz[t], top = base + (cloud ? .05f + .06f * lv : lv * STEP);
            float ex = e.x - x * top, ey = e.y - y * top, ez = e.z - z * top, el = (float) Math.sqrt(ex * ex + ey * ey + ez * ez);
            float nv = Motion.clamp((x * ex + y * ey + z * ez) / el), nl = x * l.x + y * l.y + z * l.z;
            float day = Motion.ease((nl + .16f) / .52f), dusk = Motion.clamp(1 - Math.abs(nl - .07f) / .24f);
            // kenara doğru yüzey havanın içinde kaybolur
            float haze = (float) Math.pow(1 - nv, 3.2) * (.25f + .75f * day);
            float toSun = Motion.clamp(-(ex * l.x + ey * l.y + ez * l.z) / el), warm = toSun * toSun * toSun;
            int col = s.color[t];
            float kr = .115f + day * .98f + dusk * .30f, kg = .135f + day * .93f + dusk * .10f, kb = .27f + day * .86f + dusk * .06f;
            int lit = Motion.lit(col, kr, kg, kb);
            if (!cloud && lv == 0) {
                // denizde güneşin yolu
                half.set(ex, ey, ez).div(el).add(l).normalize();
                float g = Math.max(0, half.x * x + half.y * y + half.z * z), spec = (float) Math.pow(g, 38) * (.35f + .65f * day) * (.78f + .22f * Motion.noise(clock * 1.3f, t & 1023));
                lit = Motion.mix(lit, 0xFFFFD9A0, Motion.clamp(spec * 1.15f));
            }
            lit = Motion.mix(lit, Motion.mix(0xFF4C8FEA, 0xFFFFA66E, warm), Motion.clamp(haze * .92f));
            float lamp = s.lamp[t] * (1 - Motion.ease((nl + .10f) / .22f));
            if (lamp > .05f) lit = Motion.mix(lit, 0xFFFFC36B, lamp * (.80f + .20f * Motion.noise(clock * .8f, t & 511)));
            int c00 = s.corner(f, i, j), c10 = c00 + 1, c01 = c00 + n + 1, c11 = c01 + 1;
            face(mesh, s, rot, c00, c01, c11, c10, top, top, cloud ? Motion.argb(.90f, lit) : lit);
            // komşusu alçaksa ve o yüz bize dönükse duvarı da çizilir
            wall(mesh, s, rot, e, t, s.tile(f, i - 1, j), c00, c01, top, base, cloud, lit);
            wall(mesh, s, rot, e, t, s.tile(f, i + 1, j), c11, c10, top, base, cloud, lit);
            wall(mesh, s, rot, e, t, s.tile(f, i, j - 1), c10, c00, top, base, cloud, lit);
            wall(mesh, s, rot, e, t, s.tile(f, i, j + 1), c01, c11, top, base, cloud, lit);
            if (lamp > .75f && cam.project(q.x, q.y, q.z, p)) mesh.glow(p[0], p[1], cam.scaleAt(p[2]) * .30f, cam.scaleAt(p[2]) * .30f, Motion.argb(.34f * lamp, 0xFF9A45));
        }
    }

    private static int bin(float w, float min, float span) { return 511 - Math.max(0, Math.min(511, (int) ((w - min) * span))); }

    private void wall(Mesh mesh, Shell s, Matrix3f rot, Vector3f e, int t, int o, int ca, int cb, float top, float base, boolean cloud, int lit) {
        if (s.level[o] >= s.level[t]) return;
        float dx = s.tx[o] - s.tx[t], dy = s.ty[o] - s.ty[t], dz = s.tz[o] - s.tz[t];
        float mx = (s.cx[ca] + s.cx[cb]) * .5f * top, my = (s.cy[ca] + s.cy[cb]) * .5f * top, mz = (s.cz[ca] + s.cz[cb]) * .5f * top;
        if ((e.x - mx) * dx + (e.y - my) * dy + (e.z - mz) * dz <= 0) return;
        float low = cloud ? s.level[o] == 0 ? base : base + .05f + .06f * s.level[o] : base + s.level[o] * STEP;
        face(mesh, s, rot, ca, ca, cb, cb, top, low, cloud ? Motion.argb(.90f, Motion.lit(lit, .80f, .80f, .88f)) : Motion.lit(lit, .66f, .66f, .74f));
    }

    /** Kabuğun dört köşesi: üst yüzde hepsi aynı yükseklikte, duvarda ikisi yukarıda ikisi aşağıda */
    private void face(Mesh mesh, Shell s, Matrix3f rot, int k0, int k1, int k2, int k3, float top, float low, int argb) {
        boolean wall = k0 == k1;
        put(s, rot, k0, top, 0);
        put(s, rot, k1, wall ? low : top, 1);
        put(s, rot, k2, wall ? low : top, 2);
        put(s, rot, k3, top, 3);
        if (!wall) q.set((v[0] + v[6]) / 2, (v[1] + v[7]) / 2, (v[2] + v[8]) / 2);
        mesh.face(v, argb, Mesh.COLOR, 0, 0, 0, 0);
    }

    private void put(Shell s, Matrix3f m, int k, float r, int at) {
        float x = s.cx[k] * r, y = s.cy[k] * r, z = s.cz[k] * r;
        v[at * 3] = m.m00 * x + m.m10 * y + m.m20 * z + c.x;
        v[at * 3 + 1] = m.m01 * x + m.m11 * y + m.m21 * z + c.y;
        v[at * 3 + 2] = m.m02 * x + m.m12 * y + m.m22 * z + c.z;
    }
}
