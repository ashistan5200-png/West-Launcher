package dev.west.hud.space;

import java.util.Arrays;
import org.joml.Matrix3f;
import org.joml.Vector3f;

/**
 * Silinen gövdenin sonu. Dünyalar ve katı evrenler küplerine ayrılır, yıldızlı gökada süpernovayla,
 * nötron yıldızı ile kara delik hipernovayla patlar.
 */
final class Boom {
    static final int SHATTER = 0, SUPER = 1, HYPER = 2;

    final Body body;
    final int style;
    final Vector3f pos;
    /** Patlamaya kadar geçen gerilim ve toplam süre */
    final float fuse, length;
    float t;
    boolean blown;
    private final float size;
    private final int[] hue;
    private final Voxels model;
    private final Matrix3f rot;
    private final float drop;
    private final int[] cells;
    private final int id;

    Boom(Body b, Vector3f pos) {
        body = b;
        this.pos = pos;
        int k = b.kind == Body.Kind.SERVER ? Universe.kind(b.realm) : -1;
        style = k == Universe.SPIRAL ? SUPER : k == Universe.HOLE || k == Universe.PULSAR ? HYPER : SHATTER;
        fuse = style == HYPER ? 1.75f : style == SUPER ? 1.35f : 1.05f;
        length = fuse + (style == HYPER ? 4.6f : style == SUPER ? 3.9f : 3.1f);
        id = b.seed & 1023;
        hue = k < 0 ? new int[] { 0xC23A12, 0xFF8A3A, 0xFFE0A0 } : b.hue();
        model = k < 0 ? b.rubble() : style == SHATTER ? Universe.rubble(b) : null;
        size = b.size * (k < 0 ? 1.18f : k == Universe.RINGED ? 1.24f : k == Universe.CRYSTAL ? 2.0f : k == Universe.ISLES ? 1.62f : 1.26f);
        rot = new Matrix3f().rotateZ(.28f).rotateY(b.spin).rotateX(.12f);
        drop = k == Universe.ISLES ? 1.1f : 0;
        if (model == null) cells = new int[0];
        else {
            int n = 0;
            int[] all = new int[model.color.length];
            for (int i = 0; i < all.length; i++) if (model.color[i] != 0 && model.open(i)) all[n++] = i;
            // çok parçalı modelde her birkaç küpten biri yeter
            int step = Math.max(1, Math.round(n / 1300f)), c = 0;
            for (int i = 0; i < n; i += step) all[c++] = all[i];
            cells = Arrays.copyOf(all, c);
        }
    }

    boolean over() { return t > length; }

    /** Patlamadan önce 0→1 */
    float strain() { return Motion.clamp(t / fuse); }

    /** Gövdenin patlamadan önceki boyu: yıldızlar içine çöker, katılar şişip titrer */
    float swell() {
        float s = strain();
        return style == SHATTER ? 1 + .07f * s * s + .02f * (float) Math.sin(t * 60) * s : Motion.lerp(1 + .10f * Motion.bump(s * 1.6f), style == HYPER ? .06f : .16f, Motion.in(s));
    }

    float shake() { return blown ? (style == HYPER ? 3.6f : style == SUPER ? 2.4f : 1.5f) * (float) Math.exp(-(t - fuse) * (style == HYPER ? 1.5f : 2.3f)) : (style == HYPER ? .8f : .4f) * strain() * strain(); }

    /** Şok dalgası komşuyu ne kadar iter */
    void push(Vector3f at, Vector3f out) {
        if (!blown) return;
        float d = at.distance(pos), R = (t - fuse) * 9, k = Motion.bump(Motion.clamp((R - d + 1) / 9)) * (style == HYPER ? 1.5f : style == SUPER ? .95f : .45f) / (1 + d * .12f);
        if (d > .01f) out.add((at.x - pos.x) / d * k, (at.y - pos.y) / d * k, (at.z - pos.z) / d * k);
    }

    void draw(Mesh mesh, Voxels.Light light, float clock, boolean low) {
        Cam cam = mesh.cam;
        float[] p = new float[3];
        if (!cam.project(pos.x, pos.y, pos.z, p)) return;
        float x = p[0], y = p[1], depth = p[2], unit = cam.scaleAt(depth), r = size * unit, s = strain(), a = t - fuse;
        if (!blown) {
            // gerilim: çatlaklardan sızan ışık, içeri çekilen küpler
            mesh.object(depth - size * 1.1f);
            float g = style == SHATTER ? r * (1.1f + .5f * s) : r * (.6f + 1.6f * s);
            mesh.glow(x, y, g, g, Motion.argb(.75f * s * s, style == SHATTER ? hue[1] : 0xFFFFFF));
            for (int i = 0; i < (style == SHATTER ? 14 : 34); i++) {
                float h = Voxels.hash(i, 1, id, 951), ang = i * 2.39996f, k = style == SHATTER ? 1 : 1 - (t * (.8f + h) + h) % 1, len = r * (style == SHATTER ? .4f + 1.5f * s * h : .5f), in = r * (style == SHATTER ? .55f : .3f + 3.4f * k);
                float c = (float) Math.cos(ang), d = (float) Math.sin(ang);
                mesh.line(x + c * in, y + d * in, x + c * (in + len), y + d * (in + len), r * .10f * s, 0, Motion.argb((style == SHATTER ? .8f * s * s : .6f * s * (1 - k)), hue[i % 2 + 1]), hue[1], Mesh.ADD);
            }
            return;
        }
        float flash = (float) Math.exp(-a * (style == HYPER ? 2.6f : 4.2f)), H = cam.height;
        if (style == SHATTER) {
            rubble(mesh, light, a);
            mesh.object(depth);
            float g = r * (1.6f + 2.2f * Motion.out(a / .8f));
            mesh.glow(x, y, g, g, Motion.argb(.9f * (float) Math.exp(-a * 1.9f), hue[1]));
            mesh.glow(x, y, g * .5f, g * .5f, Motion.argb((float) Math.exp(-a * 2.6f), 0xFFF4D8));
            ring(mesh, x, y, r * (1 + 6.5f * Motion.out(a / 1.5f)), r * .30f, .26f, -.18f, Motion.argb(.75f * (1 - Motion.ease(a / 1.4f)), hue[2]));
            if (flash > .02f) mesh.glow(x, y, H * .8f * flash, H * .8f * flash, Motion.argb(.7f * flash, hue[2]));
            return;
        }
        boolean hyper = style == HYPER;
        float R = r * (hyper ? 7.5f : 5.4f) * Motion.out(a / (hyper ? 3.6f : 3.2f)), fade = 1 - Motion.ease((a - (hyper ? 2.0f : 1.5f)) / 2.3f);
        mesh.object(depth + 1);
        mesh.glow(x, y, R * 1.5f, R * 1.5f, Motion.argb(.5f * fade, hue[1]));
        remnant(mesh, x, y, R, a, fade, clock, low);
        if (hyper) {
            // kutuplardan fışkıran iki dev ışın
            float ang = -1.15f + .6f * Voxels.hash(id, 1, 1, 952), len = H * 2.4f * Motion.out(a / .45f), power = (float) Math.exp(-Math.max(0, a - .9f) * 1.5f) * Motion.ease(a / .06f);
            for (int side = -1; side <= 1; side += 2) for (int k = 0; k < 4; k++) {
                float c = (float) Math.cos(ang) * side, d = (float) Math.sin(ang) * side, wide = r * (k == 0 ? 3.6f : k == 1 ? 1.7f : k == 2 ? .7f : .26f) * (.55f + .45f * power);
                int col = k < 2 ? hue[k + 1] : 0xFFFFFF;
                beam(mesh, x, y, x + c * len, y + d * len, wide * .18f, wide, Motion.argb((k == 0 ? .35f : k == 1 ? .55f : .95f) * power, col), col);
            }
            ring(mesh, x, y, r * 10 * Motion.out(a / 1.9f), r * .55f, .30f, ang + 1.5708f, Motion.argb(.95f * (1 - Motion.ease(a / 1.9f)), 0xFFFFFF));
        }
        ring(mesh, x, y, r * (hyper ? 14 : 9) * Motion.out(a / 2.0f), r * .42f, hyper ? 1 : .34f, .22f, Motion.argb(.75f * (1 - Motion.ease(a / 1.8f)), hue[2]));
        // geriye kalan minik çekirdek
        float ember = Motion.ease(a / .4f) * fade;
        mesh.glow(x, y, r * (1.5f + .3f * (float) Math.sin(t * 14)), r * 1.5f, Motion.argb(.8f * ember, 0xFFFFFF));
        for (int i = 0; i < 8; i++) {
            float ang = i * .7854f + .2f, k = (i & 1) == 0 ? 1 : .5f, len = H * (hyper ? 1.5f : 1.0f) * k * (flash + .06f * ember);
            mesh.line(x, y, x + (float) Math.cos(ang) * len, y + (float) Math.sin(ang) * len, r * (.10f + .5f * flash), 0, Motion.argb(Math.max(flash, .5f * ember), 0xFFFFFF), hue[2], Mesh.ADD);
        }
        mesh.glow(x, y, H * 1.7f * flash, H * 1.7f * flash, Motion.argb(flash, Motion.mix(hue[2], 0xFFFFFF, .6f)));
    }

    /** Patlama anında bütün ekranı kaplayan ışık ve öncesindeki kararma */
    void veil(Mesh mesh) {
        if (style == SHATTER) return;
        float a = t - fuse, dark = blown ? .5f * (1 - Motion.ease(a / .5f)) : .5f * Motion.ease(strain());
        if (!blown && dark > 0) {
            mesh.object(5e3f);
            mesh.rect(0, 0, mesh.cam.width, mesh.cam.height, Motion.argb(dark, 0x04020C), Mesh.COLOR);
        }
        if (blown) mesh.cover(Motion.argb((style == HYPER ? .92f : .62f) * (1 - Motion.ease(a / (style == HYPER ? .75f : .42f))), Motion.mix(hue[2], 0xFFFFFF, .75f)));
    }

    private static void beam(Mesh mesh, float x0, float y0, float x1, float y1, float w0, float w1, int hot, int cool) {
        float dx = x1 - x0, dy = y1 - y0, l = (float) Math.sqrt(dx * dx + dy * dy);
        if (l < 1) return;
        float nx = -dy / l / 2, ny = dx / l / 2;
        for (int s = -1; s <= 1; s += 2) mesh.quad(x0, y0, x0 + nx * w0 * s, y0 + ny * w0 * s, x1 + nx * w1 * s, y1 + ny * w1 * s, x1, y1, hot, hot & 0xFFFFFF, cool & 0xFFFFFF, Motion.argb((hot >>> 24) / 255f * .25f, cool), Mesh.ADD);
    }

    /** Eğik düzlemde genişleyen şok halkası */
    private static void ring(Mesh mesh, float x, float y, float r, float wide, float flat, float tilt, int argb) {
        int a = argb >>> 24, rgb = argb & 0xFFFFFF, seg = 64;
        if (a < 3 || r < 1) return;
        float ct = (float) Math.cos(tilt), st = (float) Math.sin(tilt);
        float[] rad = { Math.max(0, r - wide * 3), r, r + wide * .5f };
        int[] col = { rgb, argb, rgb };
        for (int k = 1; k < 3; k++) for (int i = 0; i < seg; i++) {
            float[] q = new float[8];
            for (int j = 0; j < 4; j++) {
                float ang = (i + (j > 1 ? 1 : 0)) * 6.28319f / seg, rr = rad[j == 0 || j == 3 ? k - 1 : k], c = (float) Math.cos(ang) * rr, s = (float) Math.sin(ang) * rr * flat;
                q[j * 2] = x + c * ct - s * st;
                q[j * 2 + 1] = y + c * st + s * ct;
            }
            mesh.quad(q[0], q[1], q[2], q[3], q[4], q[5], q[6], q[7], col[k - 1], col[k], col[k], col[k - 1], Mesh.ADD);
        }
    }

    /** Yayılan gaz kabuğu: lif lif, dışı parlak */
    private void remnant(Mesh mesh, float x, float y, float R, float a, float fade, float clock, boolean low) {
        int seg = low ? 48 : 96, rings = low ? 10 : 18;
        if (fade < .01f || R < 2) return;
        float[] ox = new float[seg + 1], oy = new float[seg + 1], nx = new float[seg + 1], ny = new float[seg + 1];
        int[] oc = new int[seg + 1], nc = new int[seg + 1];
        for (int k = 0; k <= rings; k++) {
            float u = k / (float) rings;
            for (int i = 0; i <= seg; i++) {
                float ang = (i % seg) * 6.28319f / seg, c = (float) Math.cos(ang), s = (float) Math.sin(ang), lump = 1 + .28f * (Voxels.noise(c * 2.2f + id, s * 2.2f, a * .12f, 961) - .5f);
                float f = Math.abs(Voxels.noise(c * 4 * (.5f + u), s * 4 * (.5f + u), u * 2.4f + id, 962) - .5f), g = Voxels.noise(c * 2 * u + 5, s * 2 * u + id, a * .2f, 963);
                float shell = (float) Math.exp(-Math.pow((u - .76f) * 6.5f, 2)), d = (shell * (.25f + 1.15f * (float) Math.exp(-f * 13)) + .34f * (1 - u) * (float) Math.exp(-f * 9)) * (.45f + g) * Motion.ease((1 - u) / .12f);
                nx[i] = x + c * R * u * lump;
                ny[i] = y + s * R * u * lump * .94f;
                nc[i] = Motion.argb(1.25f * d * fade, Motion.mix(Motion.mix(hue[2], 0xFFFFFF, .35f * (1 - Motion.clamp(a))), g > .5f ? hue[1] : hue[0], Motion.clamp((u - .45f) * 1.6f + (g - .5f))));
            }
            if (k > 0) for (int i = 0; i < seg; i++) mesh.quad(ox[i], oy[i], nx[i], ny[i], nx[i + 1], ny[i + 1], ox[i + 1], oy[i + 1], oc[i], nc[i], nc[i + 1], oc[i + 1], Mesh.ADD);
            System.arraycopy(nx, 0, ox, 0, seg + 1);
            System.arraycopy(ny, 0, oy, 0, seg + 1);
            System.arraycopy(nc, 0, oc, 0, seg + 1);
        }
    }

    /** Modelin küpleri: önce iri parçalar halinde ayrılır, sonra her parça kendi küplerine dağılır */
    private void rubble(Mesh mesh, Voxels.Light light, float a) {
        int n = model.n;
        float cell = 2 * size / n, half = n / 2f, slow = (1 - (float) Math.exp(-a * 1.15f)) / 1.15f, end = 1 - Motion.ease((a - 1.5f) / 1.5f);
        if (end < .02f) return;
        Vector3f q = new Vector3f(), dir = new Vector3f();
        Matrix3f turn = new Matrix3f();
        for (int i : cells) {
            int z = i % n, y = i / n % n, x = i / n / n;
            float rx = x + .5f - half, ry = y + .5f - half, rz = z + .5f - half, l = (float) Math.sqrt(rx * rx + ry * ry + rz * rz) + .01f;
            // aynı parçanın küpleri aynı yöne gider
            int px = (int) Math.floor(x * 3.4f / n), py = (int) Math.floor(y * 3.4f / n), pz = (int) Math.floor(z * 3.4f / n);
            float g = Voxels.hash(px, py, pz, 971), h = Voxels.hash(x, y, z, 972), k = Voxels.hash(x, y, z, 973);
            float mx = (px + .5f) / 3.4f * n - half, my = (py + .5f) / 3.4f * n - half, mz = (pz + .5f) / 3.4f * n - half, ml = (float) Math.sqrt(mx * mx + my * my + mz * mz) + .5f;
            float far = size * (1.6f + 2.6f * g) * slow, loose = size * (.25f + 1.9f * h * h) * Motion.ease(a / 1.4f) * slow;
            dir.set(mx / ml * far + rx / l * loose, my / ml * far + ry / l * loose, mz / ml * far + rz / l * loose);
            q.set(rx * cell, ry * cell, rz * cell).add(dir);
            rot.transform(q).add(pos).sub(0, drop * a * a * (.6f + .8f * h), 0);
            float d = mesh.cam.depthOf(q), s = cell * .5f * (1 + .25f * k) * end * Motion.ease((d - .5f) / 1.4f);
            if (s < .004f) continue;
            mesh.object(d);
            int c = model.color[i];
            boolean lamp = (c >>> 24) == 254;
            // patlamanın sıcağı içe bakan küpleri kor yapar, sonra soğur
            float hot = Motion.clamp((float) Math.exp(-a * (1.1f + h)) * (1.5f - l / half * .55f));
            Voxels.cube(mesh, q.x, q.y, q.z, s, turn.set(rot).rotateX(a * 5 * (h - .5f)).rotateY(a * 6 * (k - .5f)), light, 0xFF000000 | Motion.mix(c, hot > .5f ? hue[2] : hue[1], hot) & 0xFFFFFF, lamp || hot > .45f);
        }
    }
}
