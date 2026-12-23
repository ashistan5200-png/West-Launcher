package dev.west.hud.space;

import org.joml.Matrix3f;
import org.joml.Vector3f;

/**
 * Gök Saati: ayarların yeri. Uzayda asılı dev bir dişli makine; parçaları karakter gelirken boşluktan toplanıp yerine
 * kilitlenir, sonra birbirini çevirerek döner. Ortada, arkada iç içe halkaların içinde küçük bir yıldız yanar.
 */
final class Clockwork {
    /** Dişli: makine düzleminde yeri (sağa, yukarı, kameraya doğru), diş sayısı. Yarıçap dişten çıkar, böylece dişler oturur. */
    private record Gear(float x, float y, float z, int teeth, int spokes, float late) {
        float radius() { return teeth * PITCH; }
    }

    private static final float PITCH = 1 / 6f;
    private static final Gear[] GEARS = chain();

    /** Her dişli bir öncekine verilen yönde değer */
    private static Gear[] chain() {
        float[][] c = { { 24, 6, 0, 0 }, { 13, 4, 1.02f, .28f }, { 18, 5, .16f, .56f }, { 24, 6, .12f, .84f } };
        Gear[] g = new Gear[c.length];
        float x = -7.7f, y = -2.7f;
        for (int i = 0; i < c.length; i++) {
            if (i > 0) {
                float d = (c[i - 1][0] + c[i][0]) * PITCH;
                x += d * (float) Math.cos(c[i][2]);
                y += d * (float) Math.sin(c[i][2]);
            }
            g[i] = new Gear(x, y, 0, (int) c[i][0], (int) c[i][1], c[i][3]);
        }
        return g;
    }

    /** Bütün parçaların yerine oturduğu an (saniye) */
    static final float DONE = 2.7f;
    private final Vector3f c = new Vector3f(), X = new Vector3f(), Y = new Vector3f(0, 1, 0), Z = new Vector3f();
    private final Vector3f at = new Vector3f(), t = new Vector3f(), r = new Vector3f(), n = new Vector3f(), nv = new Vector3f(), core = new Vector3f();
    private final float[] v = new float[12], p = new float[3];
    private final Matrix3f m = new Matrix3f();
    private float angle, speed, contact;
    /** 0 dağınık … DONE toplanmış */
    float built;

    /** Makinenin ortası ve baktığı yön */
    Clockwork(Vector3f center, float yaw) {
        c.set(center);
        Z.set((float) Math.sin(yaw), 0, (float) Math.cos(yaw));
        X.set(Z.z, 0, -Z.x);
        core.set(c).fma(-5.5f, Z).fma(-.35f, Y);
    }

    Vector3f heart() { return core; }

    /** @param crank karakterin elindeki çarkın dönüşü: makineyi hızlandırır */
    void step(float h, boolean on, float crank, Fx fx) {
        float was = built;
        built = Motion.clamp(built + h * (on ? 1 : -1.9f), 0, DONE);
        speed = Motion.follow(speed, on && built > 1.5f ? .16f + Math.min(1.1f, Math.abs(crank) * .30f) : 0, 2.2f, h);
        angle += speed * h;
        if (built <= 0) return;
        // dişli yerine kilitlenince değme noktasından kıvılcım saçılır; çalışırken arada bir
        contact += h * (on && built > 2 ? .8f + 9 * speed : 0);
        for (int i = 1; i < GEARS.length; i++) {
            float lock = GEARS[i].late + 1.35f;
            boolean clack = on && was < lock && built >= lock;
            if (!clack && (contact < 1 || (int) (angle * 7) % (GEARS.length - 1) != i - 1)) continue;
            if (!clack) contact = 0;
            touch(i);
            for (int k = 0; k < (clack ? 26 : 5); k++) {
                float a = fx.random.nextFloat() * 6.2832f, s = (clack ? 2.2f : 1.1f) * (.3f + fx.random.nextFloat());
                t.set(X).mul((float) Math.cos(a) * s).fma((float) Math.sin(a) * s, Y).fma(s * .5f, Z);
                fx.bit(at.x, at.y, at.z, t.x, t.y, t.z, .014f + .03f * fx.random.nextFloat(), .4f + .6f * fx.random.nextFloat(), 0xFFFFD08A, true, 2.4f);
            }
        }
    }

    /** İki dişlinin değdiği nokta → at */
    private void touch(int i) {
        Gear a = GEARS[i - 1], b = GEARS[i];
        float k = a.radius() / (a.radius() + b.radius());
        at.set(c).fma(Motion.lerp(a.x, b.x, k), X).fma(Motion.lerp(a.y, b.y, k), Y).fma(.35f, Z);
    }

    void draw(Mesh mesh, Voxels.Light light, float clock, boolean low) {
        if (built <= 0) return;
        float all = Motion.ease(built / DONE);
        Cam cam = mesh.cam;
        // kalp: arkada küçük bir yıldız ve çevresinde farklı eksenlerde dönen halkalar
        float lit = Motion.ease((built - .5f) / 1.6f);
        if (cam.project(core.x, core.y, core.z, p)) {
            float s = cam.scaleAt(p[2]), beat = 1 + .05f * Motion.noise(clock * .9f, 17);
            mesh.object(p[2] + 6);
            mesh.glow(p[0], p[1], s * 8.5f * beat, s * 6.5f * beat, Motion.argb(.26f * lit, 0x7A5CFF));
            mesh.glow(p[0], p[1], s * 3.6f * beat, s * 3.4f * beat, Motion.argb(.40f * lit, 0xFF7A46));
            mesh.object(p[2]);
            mesh.glow(p[0], p[1], s * 1.6f * beat, s * 1.6f * beat, Motion.argb(.8f * lit, 0xFFB56A));
            Voxels.cube(mesh, core.x, core.y, core.z, .42f * lit * beat, m.identity().rotateY(clock * .5f).rotateX(clock * .37f), light, 0xFFFFEBC0, true);
            Voxels.cube(mesh, core.x, core.y, core.z, .40f * lit * beat, m.identity().rotateY(-clock * .4f).rotateZ(.8f + clock * .3f), light, 0xFFFFF6DC, true);
        }
        for (int i = 0; i < 3; i++) {
            float rad = 1.75f + .85f * i, a = clock * (.34f - .07f * i) * (i == 1 ? -1 : 1) + angle * .6f + i;
            m.identity().rotateY(i * 1.1f + .35f * (float) Math.sin(clock * .13f + i)).rotateX(1.1f - .5f * i + a);
            ring(mesh, light, rad, low ? 28 : 44, i, a);
        }
        float turn = angle;
        for (int i = 0; i < GEARS.length; i++) {
            Gear g = GEARS[i];
            if (i > 0) {
                // diş dişe: komşunun dişi benim boşluğuma girer
                Gear b = GEARS[i - 1];
                float phi = (float) Math.atan2(g.y - b.y, g.x - b.x), u = (phi - turn) * b.teeth / 6.28319f;
                turn = phi + 3.14159f - (.5f - u) * 6.28319f / g.teeth;
            }
            gear(mesh, light, g, i, turn, clock);
        }
        if (all > .6f) for (int i = 1; i < GEARS.length; i++) {
            touch(i);
            if (!cam.project(at.x, at.y, at.z, p)) continue;
            float s = cam.scaleAt(p[2]) * (.5f + .25f * Motion.noise(clock * 6, i));
            mesh.object(p[2] - .4f);
            mesh.glow(p[0], p[1], s, s, Motion.argb((.18f + .4f * Math.min(1, speed)) * (all - .6f) * 2.5f, 0xFFA45A));
        }
    }

    /** Parçanın oturuşu: 0 uzakta, 1 yerinde */
    private float seat(float late, int id, int seed) {
        return Motion.clamp((built - late - .55f * Voxels.hash(id, seed, 1, 71)) / .95f);
    }

    private void gear(Mesh mesh, Voxels.Light light, Gear g, int seed, float turn, float clock) {
        float R = g.radius(), w = 6.28319f / g.teeth, wide = R * w;
        at.set(c).fma(g.x, X).fma(g.y, Y);
        float gx = at.x, gy = at.y, gz = at.z;
        int id = 0;
        for (int i = 0; i < g.teeth; i++) {
            float a = turn + i * w;
            // diş: pirinç
            part(mesh, light, gx, gy, gz, a, R + .02f, 0, wide * .25f, .17f, .24f, brass(i, seed), false, seat(g.late, id++, seed), seed, i);
            for (int k = 0; k < 2; k++) {
                float b = a + (k - .5f) * w * .5f;
                part(mesh, light, gx, gy, gz, b, R - .32f, 0, wide * .245f, .19f, .30f, steel(i * 2 + k, seed), false, seat(g.late, id++, seed), seed, id);
                part(mesh, light, gx, gy, gz, b, R - .62f, .06f, wide * .225f, .11f, .20f, steel(i * 2 + k + 90, seed), false, seat(g.late, id++, seed), seed, id);
            }
            // çembere gömülü ışıklar: biri ötekinin peşinden yanar
            if (i % 3 == 0) {
                float run = (float) Math.pow(.5f + .5f * Math.sin(i * w * 2 - clock * 2.4f), 4), k = seat(g.late, id - 1, seed);
                part(mesh, light, gx, gy, gz, a, R - .33f, .31f, .075f, .075f, .03f, 0xFF000000 | Motion.mix(0x7A4030, 0xFFC27A, .25f + .75f * run * Math.min(1, speed * 5)), true, k, seed, id);
            }
        }
        // kollar ve göbek
        int blocks = Math.max(2, Math.round((R - 1.1f) / .42f));
        for (int s = 0; s < g.spokes; s++)
            for (int k = 0; k < blocks; k++) {
                float d = .45f + (R - 1.18f) * (k + .5f) / blocks;
                part(mesh, light, gx, gy, gz, turn + s * 6.28319f / g.spokes, d, 0, .15f + .05f * (k & 1), (R - 1.18f) / blocks * .5f, .16f, steel(s * 7 + k, seed + 5), false, seat(g.late + .1f, 200 + s * 9 + k, seed), seed, s + k);
            }
        for (int i = 0; i < 8; i++) part(mesh, light, gx, gy, gz, turn + i * .7854f, .36f, .10f, .15f, .13f, .30f, brass(i, seed + 3), false, seat(g.late, 300 + i, seed), seed, i);
        part(mesh, light, gx, gy, gz, turn, 0, .22f, .17f, .17f, .26f, 0xFFFFC07A, true, seat(g.late, 320, seed), seed, 3);
    }

    /** Kalbin çevresindeki halka; m dönüşünde */
    private void ring(Mesh mesh, Voxels.Light light, float rad, int count, int seed, float spin) {
        for (int i = 0; i < count; i++) {
            float a = i * 6.28319f / count, e = Motion.ease(seat(.35f + .2f * seed, i, 40 + seed));
            if (e <= .01f) continue;
            float ca = (float) Math.cos(a), sa = (float) Math.sin(a), out = rad + (1 - e) * (2.5f + 3 * Voxels.hash(i, seed, 4, 73));
            r.set(ca, sa, 0);
            t.set(-sa, ca, 0);
            n.set(0, 0, 1);
            m.transform(r);
            m.transform(t);
            m.transform(n);
            at.set(core).fma(out, r);
            boolean lamp = i % 11 == 0;
            box(mesh, light, rad * 3.0f / count * e, .07f * e, .15f * e, lamp ? 0xFFFFC98A : i % 2 == 0 ? 0xFF6E60B0 : 0xFF4E4488, lamp);
        }
    }

    private static int steel(int i, int seed) { return 0xFF000000 | Motion.mix(0x2B2752, 0x57508C, Voxels.hash(i, seed, 2, 77)) & 0xFFFFFF; }

    private static int brass(int i, int seed) { return 0xFF000000 | Motion.mix(0x9A5A36, 0xD08A50, Voxels.hash(i, seed, 3, 79)) & 0xFFFFFF; }

    /** Dişlinin bir parçası: a açısında, merkezden d uzakta; k ile dağınıktan yerine süzülür, otururken kor gibi parlar */
    private void part(Mesh mesh, Voxels.Light light, float gx, float gy, float gz, float a, float d, float z, float ht, float hr, float hn, int argb, boolean lamp, float k, int seed, int id) {
        if (k <= .01f) return;
        float e = Motion.ease(k), far = 1 - e, h1 = Voxels.hash(id, seed, 5, 83), h2 = Voxels.hash(id, seed, 6, 83);
        a += far * (1.1f + 1.4f * h1);
        d += far * (2.2f + 4.5f * h2);
        float ca = (float) Math.cos(a), sa = (float) Math.sin(a), roll = far * (3 + 4 * h1), cr = (float) Math.cos(roll), sr = (float) Math.sin(roll);
        r.set(X).mul(ca).fma(sa, Y);
        t.set(X).mul(-sa).fma(ca, Y);
        at.set(gx, gy, gz).fma(d, r).fma(z + far * (h1 - .3f) * 7, Z);
        n.set(Z).mul(cr).fma(sr, r);
        r.mul(cr).fma(-sr, Z);
        if (k < 1 && k > .72f && !lamp) argb = Motion.mix(argb, 0xFFFFD49A, .85f * Motion.bump((k - .72f) / .28f));
        float s = Math.min(1, k * 3);
        box(mesh, light, ht * s, hr * s, hn * s, argb, lamp);
    }

    /** at noktasında, t r n eksenlerinde kutu */
    private void box(Mesh mesh, Voxels.Light light, float ht, float hr, float hn, int argb, boolean lamp) {
        Cam cam = mesh.cam;
        float depth = cam.depthOf(at);
        if (depth < .8f) return;
        // yakından geçerken göze girmesin
        float near = Motion.clamp((depth - .8f) / 1.5f);
        ht *= near;
        hr *= near;
        hn *= near;
        mesh.object(depth);
        // uzaktaki parça boşluğun rengine karışır
        float haze = lamp ? 0 : .42f * Motion.ease((depth - 9) / 11);
        for (int f = 0; f < 6; f++) {
            int[] q = Voxels.N[f];
            nv.set(t).mul(q[0]).fma(q[1], r).fma(q[2], n);
            float half = q[0] != 0 ? ht : q[1] != 0 ? hr : hn;
            if ((cam.eye.x - at.x) * nv.x + (cam.eye.y - at.y) * nv.y + (cam.eye.z - at.z) * nv.z <= half) continue;
            for (int k = 0; k < 4; k++) {
                float a = (Voxels.F[f][k][0] * 2 - 1) * ht, b = (Voxels.F[f][k][1] * 2 - 1) * hr, d = (Voxels.F[f][k][2] * 2 - 1) * hn;
                v[k * 3] = at.x + t.x * a + r.x * b + n.x * d;
                v[k * 3 + 1] = at.y + t.y * a + r.y * b + n.y * d;
                v[k * 3 + 2] = at.z + t.z * a + r.z * b + n.z * d;
            }
            int col = argb;
            if (!lamp) {
                float s = light.ambient + light.keyPower * Math.max(0, nv.dot(light.key)) + light.fillPower * Math.max(0, nv.dot(light.fill)), rim = light.rimPower * (float) Math.pow(Math.max(0, nv.dot(light.rim)), 2);
                col = Motion.lit(argb, s + rim, s * .96f + rim * .66f, s * 1.10f + rim * .45f);
                if (haze > .01f) col = Motion.mix(col, 0xFF1B1840, haze);
            }
            mesh.face(v, col, Mesh.COLOR, 0, 0, 0, 0);
        }
    }

    // ───── karakterin çarkı ─────
    /** İki elin arasındaki küçük dümen: a ve b avuçlar */
    void wheel(Mesh mesh, Voxels.Light light, Vector3f a, Vector3f b, Vector3f facing, float scale, float show) {
        if (show < .02f) return;
        core2.set(a).add(b).mul(.5f);
        Vector3f x = side.set(a).sub(b);
        x.fma(-x.dot(facing), facing);
        if (x.lengthSquared() < 1e-5f) return;
        x.normalize();
        Vector3f y = up.set(facing).cross(x);
        float rad = .30f * scale;
        if (mesh.cam.project(core2.x, core2.y, core2.z, p)) {
            float s = mesh.cam.scaleAt(p[2]) * scale;
            mesh.object(p[2] + .05f);
            mesh.glow(p[0], p[1], s * .75f, s * .75f, Motion.argb(.35f * show, 0xFFA45A));
        }
        for (int i = 0; i < 12; i++) {
            float ang = i * .523599f, ca = (float) Math.cos(ang), sa = (float) Math.sin(ang), grow = show * scale;
            for (int k = 0; k < 2; k++) {
                if (k == 1 && i % 3 != 0) continue;
                r.set(x).mul(ca).fma(sa, y);
                t.set(x).mul(-sa).fma(ca, y);
                n.set(facing);
                at.set(core2).fma(k == 0 ? rad : rad * .5f, r);
                if (k == 0) box(mesh, light, .085f * grow, .045f * grow, .05f * grow, i % 3 == 0 ? 0xFFFFC98A : brass(i, 9), i % 3 == 0);
                else box(mesh, light, .03f * grow, .13f * grow, .03f * grow, steel(i, 9), false);
            }
        }
    }

    private final Vector3f core2 = new Vector3f(), side = new Vector3f(), up = new Vector3f();
}
