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
    private static final int RIM = 40;
    /** Tünelin yarıçapı */
    private static final float RADIUS = 3.3f;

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
            s[2] = r.nextFloat() * 50;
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
        float R = radius * open, depth = p[2], unit = mesh.cam.scaleAt(depth), cx = p[0], cy = p[1], on = Math.min(1, open), gl = Math.min(R * unit, mesh.cam.height * 1.2f);
        int hot = Motion.mix(to[1], 0xFFFFFF, .62f) & 0xFFFFFF;
        mesh.object(depth + R + .3f);
        mesh.glow(cx, cy, gl * 3.4f, gl * 3.4f, Motion.argb(.26f * on, to[1]));
        mesh.glow(cx, cy, gl * 1.9f, gl * 1.9f, Motion.argb(.50f * on, to[1]));
        wisps(mesh, c, R, clock, on, from, to);
        if (!throat(mesh, c, n, R, depth, clock, to, hot)) return;
        rim(mesh, c, R, clock, on, to, hot);
        arcs(mesh, c, n, R, clock, on, hot);
        debris(mesh, c, n, R, radius, open, clock, to);
    }

    private static final int THROAT = 84, DEEP = 26;
    private final float[][] ringA = new float[THROAT + 1][3], ringB = new float[THROAT + 1][3];
    private final int[] toneA = new int[THROAT + 1], toneB = new int[THROAT + 1];

    /** Solucan deliğinin içi: huni gibi geriye uzanır, duvarında bükülmüş gaz akar, dibinde öbür evrenin ışığı durur */
    private boolean throat(Mesh mesh, Vector3f c, Vector3f n, float R, float depth, float clock, int[] to, int hot) {
        float[][] was = ringA, now = ringB;
        int[] wasTone = toneA, nowTone = toneB;
        mesh.object(depth + .2f);
        for (int k = 0; k <= DEEP; k++) {
            // k=0 ağız, k=DEEP dip
            float d = k / (float) DEEP, r = R * (1 - .90f * (float) Math.pow(d, .80)), back = R * 1.5f * d * d;
            // dibe doğru hızlanan burulma: ışık içeri akıyor gibi görünür
            float twist = 2.6f * (float) Math.log(1 + 5 * d) + clock * .35f, flow = clock * .85f + 5.2f * (float) Math.log(1 + 3.2f * d);
            for (int i = 0; i <= THROAT; i++) {
                float ang = i * 6.28319f / THROAT;
                point(c, ang, r, v).fma(-back, n);
                if (!mesh.cam.project(v.x, v.y, v.z, now[i])) return false;
                float x = (float) Math.cos(ang + twist), y = (float) Math.sin(ang + twist);
                // gaz sarmal boyunca uzar: iplikler akış yönünde ipeksi, enine ince
                float w = Voxels.noise(x * 1.1f + 3, y * 1.1f, flow * .30f, 501) - .5f, g = .62f * Voxels.noise(x * 1.9f + 1.6f * w, y * 1.9f + 5, flow * .42f, 503) + .38f * Voxels.noise(x * 4.6f + 2.4f * w, y * 4.6f, flow * .55f + 2, 505);
                float arm = .5f + .5f * (float) Math.sin((ang + twist) * 3 + 4 * w), vein = (float) Math.exp(-Math.pow((g - .5f) * 10, 2)) * (.45f + .55f * arm), gas = Motion.ease((g - .22f) / .55f);
                // ağzın hemen içi koyu, dibi parlak: derinlik buradan okunur
                float lit = .42f + .30f * d + .62f * gas * (.5f + .5f * arm) + .35f * vein, core = (float) Math.pow(d, 5);
                int col = Motion.lit(Motion.mix(0xFF000000 | to[0], 0xFF000000 | to[1], Motion.clamp(.72f * gas * (.35f + .65f * arm) + .22f * d)), lit, lit, lit);
                col = Motion.mix(col, 0xFF000000 | to[2], .50f * vein * (1 - .6f * d));
                nowTone[i] = Motion.mix(col, 0xFF000000 | Motion.mix(hot, 0xFFFFFF, .5f) & 0xFFFFFF, Motion.clamp(core * 1.1f + .10f * d)) | 0xFF000000;
            }
            if (k > 0) for (int i = 0; i < THROAT; i++)
                mesh.quad(was[i][0], was[i][1], now[i][0], now[i][1], now[i + 1][0], now[i + 1][1], was[i + 1][0], was[i + 1][1], wasTone[i], nowTone[i], nowTone[i + 1], wasTone[i + 1], Mesh.COLOR);
            float[][] f = was;
            was = now;
            now = f;
            int[] g = wasTone;
            wasTone = nowTone;
            nowTone = g;
        }
        // dipteki ağız: öbür evren
        float mx = 0, my = 0;
        for (int i = 0; i < THROAT; i++) { mx += was[i][0]; my += was[i][1]; }
        mx /= THROAT;
        my /= THROAT;
        for (int i = 0; i < THROAT; i++) mesh.quad(mx, my, was[i][0], was[i][1], was[i + 1][0], was[i + 1][1], mx, my, 0xFFFFFFFF, wasTone[i], wasTone[i + 1], 0xFFFFFFFF, Mesh.COLOR);
        float s = R * mesh.cam.scaleAt(depth);
        mesh.glow(mx, my, s * .62f, s * .62f, Motion.argb(.55f, hot));
        // içeri uçan ışık zerreleri
        for (int i = 0; i < 34; i++) {
            float life = (clock * (.32f + .30f * Voxels.hash(i, 1, 0, 5)) + Voxels.hash(i, 2, 0, 5)) % 1, d = life * life;
            float ang = i * 2.4f + 2.6f * (float) Math.log(1 + 5 * d) * -1 - clock * .35f, r = R * .93f * (1 - .90f * (float) Math.pow(d, .80));
            if (!mesh.cam.project(point(c, ang, r, v).fma(-R * 1.5f * d * d, n).x, v.y, v.z, q)) continue;
            float d2 = Math.max(0, d - .05f), ang2 = i * 2.4f - 2.6f * (float) Math.log(1 + 5 * d2) - clock * .35f + .10f, r2 = R * .93f * (1 - .90f * (float) Math.pow(d2, .80));
            float hx = q[0], hy = q[1], size = R * .022f * mesh.cam.scaleAt(q[2]), al = Motion.bump(life) * .9f;
            point(c, ang2, r2, v).fma(-R * 1.5f * d2 * d2, n);
            if (mesh.cam.project(v.x, v.y, v.z, q)) mesh.line(hx, hy, q[0], q[1], size, 0, Motion.argb(al, 0xFFFFFF), to[1], Mesh.ADD);
        }
        return true;
    }

    /** Olay ufku: ince, kaynayan ışık halkası; dönen yanı daha parlaktır */
    private void rim(Mesh mesh, Vector3f c, float R, float clock, float on, int[] to, int hot) {
        int seg = 96;
        // {iç, dış} yarıçap ve güçler: dış hale, plazma, bembeyaz çekirdek
        float[][] band = { { .90f, 1.00f, 0, .55f }, { 1.00f, 1.20f, .55f, 0 }, { .965f, 1.00f, 0, 1 }, { 1.00f, 1.045f, 1, 0 } };
        for (int k = 0; k < band.length; k++) {
            float[] g = band[k];
            boolean core = k > 1;
            float px = 0, py = 0, qx = 0, qy = 0, pw = 0;
            for (int i = 0; i <= seg; i++) {
                float ang = i * 6.28319f / seg, x = (float) Math.cos(ang), y = (float) Math.sin(ang);
                float boil = Voxels.noise(x * 3.4f + 7, y * 3.4f, clock * 1.9f, 521) - .5f, fine = Voxels.noise(x * 9, y * 9 + 4, clock * 3.1f, 523) - .5f, wave = 1 + .030f * boil + .014f * fine;
                float turn = .62f + .38f * (float) Math.cos(ang - clock * .9f), w = Motion.clamp((core ? .55f : .30f) + .55f * turn + .9f * boil + .5f * fine) * on;
                float out = k == 1 ? 1 + (g[1] - 1) * (1 + 2.2f * Math.max(0, boil) + 1.2f * Math.max(0, fine)) : g[1];
                if (!mesh.cam.project(point(c, ang, R * g[0] * wave, v).x, v.y, v.z, q)) return;
                float ax = q[0], ay = q[1];
                if (!mesh.cam.project(point(c, ang, R * out * wave, v).x, v.y, v.z, q)) return;
                int tone = core ? Motion.mix(hot, 0xFFFFFF, .55f) & 0xFFFFFF : to[1];
                if (i > 0) mesh.quad(px, py, qx, qy, q[0], q[1], ax, ay, Motion.argb(g[2] * pw, tone), Motion.argb(g[3] * pw, tone), Motion.argb(g[3] * w, tone), Motion.argb(g[2] * w, tone), Mesh.ADD);
                px = ax;
                py = ay;
                qx = q[0];
                qy = q[1];
                pw = w;
            }
        }
    }

    /** Dışarıdan sarmal çizerek içeri süzülen gaz iplikleri */
    private void wisps(Mesh mesh, Vector3f c, float R, float clock, float on, int[] from, int[] to) {
        for (int i = 0; i < 64; i++) {
            float h = Voxels.hash(i, 3, 0, 9), life = (clock * (.12f + .16f * h) + Voxels.hash(i, 4, 0, 9)) % 1, base = i * 2.39996f, far = 1.02f + (.30f + .95f * h) * (float) Math.pow(1 - life, 1.3), wide = R * (.004f + .010f * Voxels.hash(i, 7, 0, 9));
            float ox = 0, oy = 0, op = 0;
            int tone = i % 4 == 0 ? to[2] : i % 4 == 1 ? 0xFFFFFF : i % 4 == 2 ? to[1] : from[1];
            for (int k = 0; k <= 12; k++) {
                float t = k / 12f, r = far + (.10f + .42f * h) * t, ang = base + clock * .35f + 3.0f / far - t * (.50f + .55f * h);
                if (!mesh.cam.project(point(c, ang, R * r * (1 + .02f * Motion.noise(clock * .7f + t * 3, i)), v).x, v.y, v.z, q)) break;
                float power = Motion.bump(life) * (1 - t) * Math.min(1, t * 6) * on * .75f, w = wide * mesh.cam.scaleAt(q[2]) * (1 - .6f * t);
                if (k > 0) mesh.line(ox, oy, q[0], q[1], w, w, Motion.argb(op, tone), Motion.argb(power, tone), Mesh.ADD);
                ox = q[0];
                oy = q[1];
                op = power;
            }
        }
    }

    /** Halkanın üstünde bir an çakıp sönen elektrik arkları */
    private void arcs(Mesh mesh, Vector3f c, Vector3f n, float R, float clock, float on, int hot) {
        for (int i = 0; i < 5; i++) {
            float speed = 1.5f + .45f * i, at = clock * speed + i * 3.7f;
            int beat = (int) Math.floor(at);
            float t = at - beat;
            if (t > .42f || Voxels.hash(beat, i, 0, 13) < .35f) continue;
            float power = (1 - t / .42f) * (.6f + .4f * Voxels.hash(beat, i, (int) (t * 40), 14)) * on, start = 6.2832f * Voxels.hash(beat, i, 1, 13), reach = .5f + .9f * Voxels.hash(beat, i, 2, 13), lift = .10f + .26f * Voxels.hash(beat, i, 3, 13);
            int shape = (int) (t * 18), steps = 14;
            float ox = 0, oy = 0;
            for (int k = 0; k <= steps; k++) {
                float u = k / (float) steps, bow = (float) Math.sin(u * Math.PI), j = (Voxels.hash(beat * 31 + k, i, shape, 15) - .5f) * .13f * bow;
                point(c, start + reach * u + j * .4f, R * (1.01f + lift * bow + j), v).fma(R * .25f * bow * lift, n);
                if (!mesh.cam.project(v.x, v.y, v.z, q)) break;
                if (k > 0) {
                    float w = R * .012f * mesh.cam.scaleAt(q[2]);
                    mesh.line(ox, oy, q[0], q[1], w * 5, w * 5, Motion.argb(.16f * power, hot), Motion.argb(.16f * power, hot), Mesh.ADD);
                    mesh.line(ox, oy, q[0], q[1], w, w, Motion.argb(power, 0xFFFFFF), Motion.argb(power, 0xFFFFFF), Mesh.ADD);
                }
                ox = q[0];
                oy = q[1];
            }
        }
    }

    /** Çekime kapılmış küpler: sarmal çizerek halkaya düşer, yaklaştıkça küçülüp akkorlaşır */
    private void debris(Mesh mesh, Vector3f c, Vector3f n, float R, float radius, float open, float clock, int[] to) {
        light.key.set(n).negate().fma(.3f, mesh.cam.u).normalize();
        light.fill.set(mesh.cam.f).negate();
        light.ambient = .34f;
        light.keyPower = .75f;
        light.fillPower = .32f;
        for (int i = 0; i < 46; i++) {
            float h = Voxels.hash(i, 5, 0, 17), g = Voxels.hash(i, 6, 0, 17), life = (clock * (.085f + .085f * h) + g) % 1;
            float r = 1.03f + (.42f + .85f * h) * (float) Math.pow(1 - life, 1.4) + (1 - Math.min(1, open)) * (1.1f + h), ang = i * 2.39996f + clock * .28f + 2.6f / r, near = Motion.clamp((life - .62f) / .38f);
            point(c, ang, R * r, v).fma(R * (.32f * (g - .5f) + .10f * Motion.noise(clock * .5f + i, i)) * (1 - life), n);
            if (!mesh.cam.project(v.x, v.y, v.z, q)) continue;
            float half = radius * (.018f + .050f * h * h) * Math.min(1, life * 6) * (1 - .75f * near) * Math.min(1, open * 1.4f);
            mesh.object(q[2] - .05f);
            int stone = i % 4 == 0 ? 0x6A5FA8 : i % 4 == 1 ? 0x2C2658 : i % 4 == 2 ? 0x473D86 : 0x8E86C8;
            Voxels.cube(mesh, v.x, v.y, v.z, half, m.rotationZ(ang).rotateY(clock * (.6f + h) + i).rotateX(clock * g), light, 0xFF000000 | Motion.mix(stone, to[1], near) & 0xFFFFFF, near > .5f);
            if (near > .1f) mesh.glow(q[0], q[1], half * 7 * mesh.cam.scaleAt(q[2]), half * 7 * mesh.cam.scaleAt(q[2]), Motion.argb(.45f * near, to[1]));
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

    private static final int TUBE = 64, HOOPS = 46;
    private final float[][] tubeA = new float[TUBE + 1][3], tubeB = new float[TUBE + 1][3];
    private final int[] tintA = new int[TUBE + 1], tintB = new int[TUBE + 1];
    /** Karakterin çevresindeki duvarın o anki rengi: karaktere vuran ışık */
    int glow = 0x8B6CFF;
    private int main, deep, hot;

    /** Tünel boyunca bir evrenin renginden ötekine yumuşak geçiş */
    private void hues(float at) {
        float band = at / 34f, u = band - (float) Math.floor(band);
        int k = (int) Math.floor(band) * 3;
        int[] h0 = HUES[Math.floorMod(k, HUES.length)], h1 = HUES[Math.floorMod(k + 3, HUES.length)];
        u = Motion.ease(u);
        main = Motion.mix(h0[1], h1[1], u) & 0xFFFFFF;
        deep = Motion.mix(h0[0], h1[0], u) & 0xFFFFFF;
        hot = Motion.mix(h0[2], h1[2], u) & 0xFFFFFF;
    }

    /** Halkalar yakında sık, uzakta seyrek: ayrıntı göze yakın yerde durur */
    private static float hoop(int k) {
        float u = k / (float) HOOPS;
        return -5.6f + 14 * u + 43 * u * u * u;
    }

    /**
     * Evrenler arası geçit: duvarı akan gazdan, yer yer yırtık bir boru; yırtıklardan yanından geçilen evrenler görünür.
     * Kamera +z'de durup -z'ye bakar; c karakterin yeri.
     * @param exit 0 → 1: çıkış ağzı karşıdan büyüyerek gelir
     */
    void tunnel(Mesh mesh, Vector3f c, float travel, float exit, int[] from, int[] to, float clock, boolean low) {
        Cam cam = mesh.cam;
        float end = hoop(HOOPS), h = cam.height;
        bend(end, travel, v);
        if (cam.project(c.x + v.x, c.y + v.y, c.z + v.z, p)) {
            mesh.object(5e5f);
            hues(travel + end);
            mesh.glow(p[0], p[1], h * 1.1f, h * 1.1f, Motion.argb(.50f, main));
            mesh.glow(p[0], p[1], h * .42f, h * .42f, Motion.argb(.75f, Motion.mix(main, 0xFFFFFF, .45f)));
            mesh.glow(p[0], p[1], h * .17f, h * .17f, Motion.argb(1, 0xFFF8F0));
        }
        passing(mesh, c, travel, clock);
        // gaz duvarı: uzaktan yakına
        float[][] was = tubeA, now = tubeB;
        int[] wasTone = tintA, nowTone = tintB;
        boolean open = false;
        int seg = low ? 32 : TUBE;
        for (int k = HOOPS; k >= 0; k--) {
            float z = hoop(k), at = z + travel, far = Motion.clamp(z / end), haze = Motion.ease((far - .30f) / .70f);
            bend(z, travel, v);
            float ox = c.x + v.x, oy = c.y + v.y;
            hues(at);
            if (z < 1 && z > -.6f) glow = Motion.mix(main, 0xFFFFFF, .25f) & 0xFFFFFF;
            boolean seen = true;
            float twist = at * .052f + clock * .10f;
            for (int i = 0; i <= seg; i++) {
                // örgü gazla birlikte burulur: iplikler kenarlara oturur, uzakta tırtıklanmaz
                float ang = i * 6.28319f / seg - twist, x = (float) Math.cos(ang + twist), y = (float) Math.sin(ang + twist);
                float w = Voxels.noise(x * 1.2f, y * 1.2f + 3, at * .055f, 601) - .5f, g = .60f * Voxels.noise(x * 2.4f + 2 * w, y * 2.4f, at * .085f, 603) + .40f * Voxels.noise(x * 6.2f + 3 * w, y * 6.2f + 7, at * .13f, 605);
                // duvar düz boru değil: gaz kabarır, içeri sarkar
                float r = RADIUS * (1.06f + .34f * (g - .5f) + .22f * w);
                seen &= cam.project(ox + (float) Math.cos(ang) * r, oy + (float) Math.sin(ang) * r, c.z - z, now[i]);
                float gas = Motion.ease((g - .26f) / .46f), vein = (float) Math.exp(-Math.pow((g - .53f) * 15, 2)), arm = .5f + .5f * (float) Math.sin((ang + twist) * 4 + 5 * w);
                float lit = .20f + .62f * gas * (.45f + .55f * arm) + .55f * vein;
                int col = Motion.lit(Motion.mix(0xFF000000 | deep, 0xFF000000 | main, Motion.clamp(gas * (.45f + .55f * arm))), lit, lit, lit);
                col = Motion.mix(col, 0xFF000000 | hot, .55f * vein);
                // uzakta duvar ışığın içinde erir
                col = Motion.mix(col, 0xFF000000 | Motion.mix(main, 0xFFFFFF, .30f + .55f * haze) & 0xFFFFFF, haze * .92f);
                nowTone[i] = Motion.argb(Motion.lerp(.30f + .68f * Motion.ease(gas * 1.5f + vein), 1, haze), col);
            }
            if (open && seen) {
                mesh.object(Math.max(.2f, cam.eye.z - c.z + (z + hoop(k + 1)) / 2));
                for (int i = 0; i < seg; i++)
                    mesh.quad(now[i][0], now[i][1], was[i][0], was[i][1], was[i + 1][0], was[i + 1][1], now[i + 1][0], now[i + 1][1], nowTone[i], wasTone[i], wasTone[i + 1], nowTone[i + 1], Mesh.COLOR);
            }
            open = seen;
            float[][] f = was;
            was = now;
            now = f;
            int[] n = wasTone;
            wasTone = nowTone;
            nowTone = n;
        }
        strands(mesh, c, travel, clock, end);
        waves(mesh, c, travel, clock, end);
        speed(mesh, c, travel, clock, low, end);
        stones(mesh, c, travel, clock, low);
        // çıkış ağzı: karşıdan büyüyerek gelen olay ufku
        if (exit > .01f) {
            float z = Motion.lerp(end, 1.2f, (float) Math.pow(exit, .62f)), R = RADIUS * (.75f + .35f * exit);
            bend(z, travel, v);
            aim.set(c.x + v.x, c.y + v.y, c.z - z);
            if (!cam.project(aim.x, aim.y, aim.z, p)) return;
            float s = R * cam.scaleAt(p[2]), x = p[0], y = p[1];
            mesh.object(p[2] + .1f);
            int rgb = Motion.mix(to[1], 0xFFFFFF, .72f) & 0xFFFFFF;
            for (int i = 0; i < 48; i++) {
                float a0 = i * 6.28319f / 48, a1 = (i + 1) * 6.28319f / 48;
                mesh.quad(x, y, x + (float) Math.cos(a0) * s, y + (float) Math.sin(a0) * s, x + (float) Math.cos(a1) * s, y + (float) Math.sin(a1) * s, x, y,
                        Motion.argb(1, 0xFFFFFF), Motion.argb(.88f, rgb), Motion.argb(.88f, rgb), Motion.argb(1, 0xFFFFFF), Mesh.COLOR);
            }
            mesh.glow(x, y, s * 1.9f, s * 1.9f, Motion.argb(.7f, to[1]));
            a.set(1, 0, 0);
            b.set(0, 1, 0);
            rim(mesh, aim, R, clock, 1, to, rgb);
        }
    }

    private final Vector3f aim = new Vector3f();

    /** Duvarın dışından geçip giden evrenler */
    private void passing(Mesh mesh, Vector3f c, float travel, float clock) {
        float gap = 17, slide = travel * .62f;
        int first = (int) Math.floor(slide / gap);
        for (int i = 3; i >= 0; i--) {
            int id = first + i;
            float z = i * gap - (slide - first * gap) + 1, ang = id * 2.4f, r = 6.4f + 1.6f * Voxels.hash(id, 1, 0, 31);
            bend(z, travel, v);
            if (z < 1.5f || !mesh.cam.project(c.x + v.x + (float) Math.cos(ang) * r, c.y + v.y + (float) Math.sin(ang) * r * .8f, c.z - z, q)) continue;
            float s = (1.7f + 1.2f * Voxels.hash(id, 2, 0, 31)) * mesh.cam.scaleAt(q[2]), on = Motion.clamp((58 - z) / 20) * Motion.clamp((z - 1.5f) / 3);
            int[] hue = hue(id * 3 + 1);
            mesh.object(q[2] + 60);
            inside(mesh, q[0], q[1], s, hue, id & 63, clock, on, 1);
            membrane(mesh, q[0], q[1], s, hue, id & 63, clock, on, 1);
        }
    }

    /** Duvara sarılı ışık damarları; içlerinden hızlı nabızlar geçer */
    private void strands(Mesh mesh, Vector3f c, float travel, float clock, float end) {
        for (int i = 0; i < 6; i++) {
            float ox = 0, oy = 0, op = 0, ow = 0;
            boolean open = false;
            for (int k = 0; k <= 54; k++) {
                float u = k / 54f, z = -2 + 8 * u + 40 * u * u, at = z + travel;
                bend(z, travel, v);
                float ang = i * 1.0472f + at * (i % 2 == 0 ? .085f : -.060f) + .5f * Motion.noise(at * .10f, i + 20), r = RADIUS * (.86f + .10f * Motion.noise(at * .13f, i + 40));
                boolean ok = mesh.cam.project(c.x + v.x + (float) Math.cos(ang) * r, c.y + v.y + (float) Math.sin(ang) * r, c.z - z, q) && q[2] > .4f;
                float pulse = (float) Math.pow(.5f + .5f * Math.sin(at * .42f + clock * 9 + i * 2), 5), power = (.16f + .84f * pulse) * (1 - u * u) * Motion.clamp((q[2] - .5f) / 1.5f), w = ok ? .030f * mesh.cam.scaleAt(q[2]) : 0;
                if (ok && open) {
                    hues(at);
                    mesh.object(q[2]);
                    mesh.line(ox, oy, q[0], q[1], ow * 5, w * 5, Motion.argb(.14f * op, hot), Motion.argb(.14f * power, hot), Mesh.ADD);
                    int white = Motion.mix(hot, 0xFFFFFF, .6f);
                    mesh.line(ox, oy, q[0], q[1], ow, w, Motion.argb(.85f * op, white), Motion.argb(.85f * power, white), Mesh.ADD);
                }
                ox = q[0];
                oy = q[1];
                op = power;
                ow = w;
                open = ok;
            }
        }
    }

    /** Karşıdan gelip yanından geçen ince şok halkaları */
    private void waves(Mesh mesh, Vector3f c, float travel, float clock, float end) {
        float gap = 13;
        int first = (int) Math.floor(travel / gap);
        for (int i = 0; i < 4; i++) {
            int id = first + i;
            float z = id * gap - travel;
            bend(z, travel, v);
            float on = Motion.clamp((44 - z) / 22);
            hues(id * gap);
            float ox = 0, oy = 0, px = 0, py = 0, pw = 0;
            boolean open = false;
            float x0 = c.x + v.x, y0 = c.y + v.y;
            for (int k = 0; k <= 64; k++) {
                float ang = k * 6.28319f / 64, n = Voxels.noise((float) Math.cos(ang) * 2.6f + id, (float) Math.sin(ang) * 2.6f, clock * 2.2f, 611) - .5f, r = RADIUS * (.93f + .07f * n), w = Motion.clamp(.45f + 1.5f * n) * on;
                boolean ok = mesh.cam.project(x0 + (float) Math.cos(ang) * r, y0 + (float) Math.sin(ang) * r, c.z - z, q) && q[2] > .3f;
                float ax = q[0], ay = q[1], bx = ax + (ax - mesh.cam.cx) * .03f, by = ay + (ay - mesh.cam.cy) * .03f;
                if (ok && open) {
                    mesh.object(q[2]);
                    int white = Motion.mix(main, 0xFFFFFF, .55f);
                    mesh.quad(ox, oy, px, py, bx, by, ax, ay, Motion.argb(pw, white), main, main, Motion.argb(w, white), Mesh.ADD);
                    mesh.quad(ox, oy, 2 * ox - px, 2 * oy - py, 2 * ax - bx, 2 * ay - by, ax, ay, Motion.argb(pw, white), main, main, Motion.argb(w, white), Mesh.ADD);
                }
                ox = ax;
                oy = ay;
                px = bx;
                py = by;
                pw = w;
                open = ok;
            }
        }
    }

    /** Akan ışık çizgileri: hız duygusu */
    private void speed(Mesh mesh, Vector3f c, float travel, float clock, boolean low, float end) {
        float span = 50;
        for (int i = 0; i < (low ? 60 : streaks.length); i++) {
            float[] s = streaks[i];
            float z = (s[2] - travel * (1.3f + .6f * s[3])) % span;
            if (z < -4) z += span;
            float len = 1.4f + 3.4f * s[3];
            bend(z, travel, v);
            float ca = (float) Math.cos(s[0] + clock * .3f) * s[1], sa = (float) Math.sin(s[0] + clock * .3f) * s[1];
            if (!mesh.cam.project(c.x + v.x + ca, c.y + v.y + sa, c.z - z, p) || p[2] < .5f) continue;
            bend(z + len, travel, v);
            if (!mesh.cam.project(c.x + v.x + ca, c.y + v.y + sa, c.z - z - len, q)) continue;
            hues(z + travel);
            float w = .016f * mesh.cam.scaleAt(p[2]), al = .85f * (1 - Motion.ease((z - span * .5f) / (span * .4f))) * Motion.clamp((p[2] - .5f) / 1.5f);
            mesh.object(p[2]);
            mesh.line(p[0], p[1], q[0], q[1], w, w * .3f, Motion.argb(al, Motion.mix(hot, 0xFFFFFF, .55f)), main, Mesh.ADD);
        }
    }

    /** Akıntıya kapılmış küp parçaları: yuvarlanarak ve arkalarında iz bırakarak geçer */
    private void stones(Mesh mesh, Vector3f c, float travel, float clock, boolean low) {
        light.key.set(.2f, .3f, -1).normalize();
        light.fill.set(0, 0, 1);
        light.ambient = .30f;
        light.keyPower = .85f;
        light.fillPower = .22f;
        float span = 46;
        for (int i = 0; i < (low ? 16 : 38); i++) {
            float n1 = Voxels.hash(i, 1, 0, 41), n2 = Voxels.hash(i, 2, 0, 41), z = (n1 * span - travel * (.72f + .3f * n2)) % span;
            if (z < -3) z += span;
            float ang = i * 2.39996f + clock * (.25f + .3f * n2), r = 1.7f + 1.2f * n2;
            bend(z, travel, v);
            float x = c.x + v.x + (float) Math.cos(ang) * r, y = c.y + v.y + (float) Math.sin(ang) * r;
            if (!mesh.cam.project(x, y, c.z - z, q) || q[2] < .6f) continue;
            float px = q[0], py = q[1], depth = q[2], half = (.035f + .13f * (float) Math.pow(Voxels.hash(i, 3, 0, 41), 2.5)) * Motion.ease((depth - .6f) / 1.6f) * Motion.clamp((span - 3 - z) / 8);
            hues(z + travel);
            if (mesh.cam.project(x, y, c.z - z - 1.5f, q)) {
                mesh.object(depth + .1f);
                float w = half * 1.5f * mesh.cam.scaleAt(depth);
                mesh.line(px, py, q[0], q[1], w, 0, Motion.argb(.34f, main), main, Mesh.ADD);
            }
            mesh.object(depth);
            Voxels.cube(mesh, x, y, c.z - z, half, m.rotationZ(ang * 2 + clock * n1).rotateY(clock * (1 + 2 * n2)).rotateX(i), light, 0xFF000000 | Motion.mix(0x6E68A0, main, .45f) & 0xFFFFFF, false);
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
