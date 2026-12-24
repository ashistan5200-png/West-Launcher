package dev.west.hud.space;

import org.joml.Matrix3f;
import org.joml.Vector3f;

/**
 * Yükleme sırasında gövdenin içinden geçiş: karakter katmanları birer birer delip çekirdeğe iner. Her tür başka
 * bir yoldur: dünyalarda gökten toprağa, taşa ve lava inen kuyu; evrenlerde yıldız kolları, gaz kuşakları, olay
 * ufku, kristal geçit, bulut katları, manyetik alan ya da çatlak kabuk. Yol -z yönünde akar, karakter yerinde durur.
 */
final class Passage {
    static final int LAYERS = 5;
    private static final float SIGHT = 32, BACK = 5, CELL = .62f, WALL = 3.42f;
    private static final int SIDE = 11;
    /** Evren türlerinden sonra gelen: dünya */
    private static final int WORLD = 7;

    /** Kuyunun katları: {duvar, duvar, koyu, cevher, cevher}; ilki yüzeyin altındaki toprak */
    private static final int[][][] ROCK = {
            { { 0x8A6040, 0x7A5436, 0x5E4028, 0xB89468, 0x9A8064 }, { 0x85858C, 0x76767E, 0x5C5C64, 0xE8B48A, 0x34343A }, { 0x4C4C56, 0x40404A, 0x2E2E38, 0x6FF2EE, 0xFF3A30 } }, // ova
            { { 0x6A5636, 0x56702E, 0x43582A, 0x8FC04A, 0x9A8064 }, { 0x74807A, 0x5E7A52, 0x4C5850, 0xE8B48A, 0x8FE060 }, { 0x44504E, 0x384644, 0x283432, 0x50F09A, 0xFFD84A } }, // orman
            { { 0xE6D29C, 0xDCC488, 0xC4A868, 0xF6EAC2, 0xB08A50 }, { 0xCE9A58, 0xBE8848, 0x966632, 0xFFD24A, 0x4AD8D0 }, { 0x8A5A34, 0x7A4C2C, 0x563420, 0xFFC040, 0x40E0D8 } }, // çöl
            { { 0xF0F6FF, 0xDCEAFA, 0xB4CCEA, 0xFFFFFF, 0x8CB4E8 }, { 0xA0C6F4, 0x88B2EA, 0x6490D4, 0xE4F6FF, 0x70F0FF }, { 0x4C78CC, 0x3E66B8, 0x2A4890, 0xB8F4FF, 0x8AB0FF } }, // kar
            { { 0xC06A3C, 0xD8944E, 0x8E4628, 0xE8CCA4, 0xF0BE78 }, { 0xA4502E, 0xE0C09A, 0x74381F, 0xFFD24A, 0x5E8AC0 }, { 0x6A3428, 0x5A2A22, 0x3E1C18, 0xFFC040, 0xFF7A3A } }, // çorak
            { { 0x8A6040, 0xB07A80, 0x5E4028, 0xFFB4D4, 0xF0A0C4 }, { 0xE2DEDA, 0xD0CAC8, 0xA8A2A4, 0xE090FF, 0xB06CF0 }, { 0x7C54B4, 0x6A449E, 0x482C74, 0xF0C0FF, 0xC880FF } }, // kiraz
            { { 0x7E3030, 0x6C2626, 0x4C1818, 0xF0F0E8, 0xFFB43C }, { 0x5A4636, 0x4C3A2C, 0x34281E, 0x52E8F0, 0x36B8E0 }, { 0x4E4A54, 0x403C48, 0x28242E, 0xFFC23C, 0xFF6A2A } }, // zorlu mod
            { { 0x4A3436, 0x5C3C38, 0x2E2024, 0xFF9A3A, 0xFFC860 }, { 0x3A2A30, 0x6E2A20, 0x241A20, 0xFF6A2A, 0xFFB040 }, { 0x2A2030, 0x3A2438, 0x18121E, 0xFF4A3A, 0xFFD070 } }, // lav gezegeni
    };
    /** Gök, sonra dört kat: sis rengi */
    private static final int[][] FOG = {
            { 0x7CB8F4, 0x2A1C14, 0x1A1C26, 0x0E101C, 0x7A2408 }, { 0x86C4DC, 0x1A2412, 0x141E1C, 0x0A1614, 0x7A3408 }, { 0xF4C88C, 0x5A4224, 0x3E2414, 0x24120C, 0x8A2C08 }, { 0xBCD8F6, 0x54749C, 0x24488C, 0x122656, 0x2E6CC8 },
            { 0xF0A070, 0x4A2212, 0x34160C, 0x1E0C0A, 0x8A2408 }, { 0xF6C0DC, 0x34202A, 0x4A3C50, 0x24123E, 0x8A2C90 }, { 0x6A1A18, 0x300C0C, 0x102A34, 0x1C1420, 0x9A2C06 }, { 0x6A1E22, 0x260E10, 0x3A0E0A, 0x140A14, 0xA0340A },
    };
    private static final int[][] SKIES = { { 0xFFB890, 0x6FB6F6, 0xF0C070, 0x9A5AA8, 0x141A48 }, { 0xF6A0C0, 0x7A90F0, 0xB8E0A0, 0x3A8AA0, 0x101E3C }, { 0xC0E890, 0x58C8D0, 0xF8A880, 0x5A58B8, 0x1C1444 } };

    private static final String[][] NAMES = {
            { "Dış kol", "Yıldız tarlası", "Bulutsu", "Gökada kalbi", "Çekirdek" }, { "Buz halkaları", "Bulut kuşakları", "Fırtına gözü", "Sıvı hidrojen", "Çekirdek" },
            { "Yığılma diski", "Foton halkası", "Olay ufku", "Uzay-zaman", "Tekillik" }, { "Kutup ışığı", "Buz kristali", "Ametist geçidi", "Prizma", "Çekirdek" },
            { "Şafak", "Bulut katı", "Altın gök", "Alacakaranlık", "Yıldızlar" }, { "Manyetik alan", "Plazma", "Şok dalgası", "Nötron kabuğu", "Çekirdek" },
            { "Kopan parçalar", "Çatlak kabuk", "Magma", "Obsidyen", "Çekirdek" }, { "Atmosfer", "Toprak", "Taş", "Derin kaya", "Çekirdek" },
    };

    private int kind, look, turn;
    private int[] hue = Multiverse.HUES[0];
    private Body body;
    float travel, speed, time;
    /** Katın karaktere vuran ışığı */
    int glow = 0xFFFFFF;
    private final float[] edge = new float[LAYERS - 1], hit = new float[LAYERS - 1];
    private int placed, layer;
    private float since, back;
    private final float[] fog = new float[3];
    private int fogged;
    private boolean low;

    private Mesh mesh;
    private Cam cam;
    private float clock;
    private final Vector3f at = new Vector3f();
    private final Voxels.Light light = new Voxels.Light();
    private final Matrix3f m = new Matrix3f();
    private final float[] p = new float[3], v = new float[12];

    void enter(Body b, int climate, Vector3f where) {
        body = b;
        kind = b.kind == Body.Kind.SERVER ? Universe.kind(b.realm) : WORLD;
        look = kind == WORLD ? climate : 7;
        turn = kind == WORLD ? 0 : Math.floorMod(b.realm / 7, 3);
        hue = kind == WORLD ? new int[] { ROCK[look][2][2], ROCK[look][1][0], ROCK[look][2][3] } : b.hue();
        at.set(where);
        travel = 0;
        speed = 24;
        time = since = 0;
        placed = layer = 0;
        java.util.Arrays.fill(hit, -1);
        java.util.Arrays.fill(edge, 1e9f);
        int f = fogOf(0);
        for (int i = 0; i < 3; i++) fog[i] = f >> 16 - 8 * i & 255;
        plan(SIGHT * .80f);
    }

    int layer() { return layer; }

    String name() { return NAMES[kind][layer]; }

    /** Kattan kata sesi: 0 taş, 1 cam, 2 bulut, 3 enerji */
    int voice() { return kind == WORLD ? layer < 1 ? 2 : 0 : kind == Universe.MOLTEN ? 0 : kind == Universe.CRYSTAL ? 1 : kind == Universe.ISLES ? 2 : 3; }

    private boolean solid() { return kind == WORLD || kind == Universe.MOLTEN; }

    private void plan(float ahead) {
        if (placed >= edge.length) return;
        edge[placed] = Math.max(travel + ahead, placed > 0 ? edge[placed - 1] + 8 : 0);
        placed++;
        since = 0;
    }

    /**
     * @param progress 0–1 yükleme; bilinmiyorsa 0 kalır ve katlar zamanla geçilir
     * @param left     dalışın bitmesine kalan saniye; dalış başlamadıysa negatif
     * @return bu adımda bir kat delindi mi
     */
    boolean step(float h, float progress, float left, Fx fx) {
        time += h;
        since += h;
        for (int i = 0; i < 3; i++) fog[i] = Motion.follow(fog[i], fogOf(layerAt(travel + 1.5f)) >> 16 - 8 * i & 255, 5, h);
        fogged = Math.round(fog[0]) << 16 | Math.round(fog[1]) << 8 | Math.round(fog[2]);
        glow = kind == WORLD || kind == Universe.MOLTEN ? layer == 0 ? 0xFFF2D8 : layer == 4 ? 0xFFA050 : Motion.mix(ROCK[look][layer - 1][3], 0xFFE0B0, .5f) & 0xFFFFFF : Motion.mix(tint(layer), 0xFFFFFF, .3f) & 0xFFFFFF;
        if (left >= 0) {
            while (placed < edge.length) plan(9);
            float rest = edge[edge.length - 1] + 6 - travel;
            speed = Motion.follow(speed, Motion.clamp(rest / Math.max(.10f, left - .12f), 14, 95), 9, h);
        } else {
            speed = Motion.follow(speed, 13 + 2.5f * Motion.noise(time * .5f, 21), 1.6f, h);
            // yükleme ilerledikçe, yerinde sayıyorsa da zamanla: hep yeni bir kat gelir
            if (placed < edge.length && layer == placed && since > .35f && (progress > (placed + .6f) / LAYERS || since > 1.5f)) plan(progress > (placed + 1.6f) / LAYERS ? 15 : SIGHT * .86f);
        }
        travel += speed * h;
        if (layer < placed && travel >= edge[layer] - .5f) {
            hit[layer] = time;
            int c = solid() ? 0xFF000000 | (layer == 0 ? ground(3, 1) : ROCK[look][Math.min(2, layer)][0]) : 0xFF000000 | Motion.mix(tint(layer + 1), 0xFFFFFF, .35f);
            for (int i = 0; i < 64; i++) {
                float a = fx.random.nextFloat() * 6.2832f, r = .3f + 1.5f * fx.random.nextFloat(), k = 2 + 5 * fx.random.nextFloat(), x = (float) Math.cos(a), y = (float) Math.sin(a);
                fx.bit(at.x + x * r, at.y + y * r, at.z - .8f, x * k, y * k, 6 * fx.random.nextFloat() - 13, (solid() ? 1 : .4f) * (.035f + .085f * fx.random.nextFloat()), .7f + .8f * fx.random.nextFloat(), c, !solid() || i % 5 == 0, .7f);
            }
            layer++;
            since = 0;
            return true;
        }
        return false;
    }

    private int layerAt(float pos) {
        int n = 0;
        while (n < placed && edge[n] <= pos) n++;
        return n;
    }

    private int fogOf(int l) {
        if (solid()) return FOG[look][l];
        if (kind == Universe.ISLES) return SKIES[turn][l];
        if (kind == Universe.RINGED) return l == 0 ? 0x120A24 : Motion.mix(Motion.mix(hue[0], tint(l), .42f), 0x000000, .10f) & 0xFFFFFF;
        return Motion.mix(0x05030E, tint(l), kind == Universe.HOLE ? .05f : l == 4 ? .34f : .15f) & 0xFFFFFF;
    }

    /** Katın ana rengi */
    int tint(int l) {
        l = Math.min(4, l);
        return switch (kind) {
            case Universe.HOLE -> new int[] { hue[1], hue[2], 0xFFFFFF, Motion.mix(0x6A9AFF, hue[1], .1f), 0xB080FF }[l] & 0xFFFFFF;
            case Universe.CRYSTAL -> new int[] { hue[1], Motion.mix(hue[1], 0xFFFFFF, .4f), hue[2], Motion.mix(hue[2], hue[1], .5f), 0xFFFFFF }[l] & 0xFFFFFF;
            case Universe.RINGED -> new int[] { hue[2], hue[1], hue[2], Motion.mix(hue[0], hue[1], .6f), 0xFFF0D0 }[l] & 0xFFFFFF;
            case Universe.PULSAR -> new int[] { hue[1], 0x9A70FF, hue[2], 0x50E0FF, 0xFFFFFF }[l] & 0xFFFFFF;
            case Universe.ISLES -> SKIES[turn][l];
            case WORLD, Universe.MOLTEN -> l == 0 ? FOG[look][0] : l == 4 ? 0xFF8A3A : ROCK[look][l - 1][3];
            default -> new int[] { hue[1], 0x5AA8FF, hue[2], 0xFFC070, 0xFFF4DC }[l] & 0xFFFFFF;
        };
    }

    // ───── çizim ─────
    void draw(Mesh mesh, float clock, boolean low, float rush) {
        this.mesh = mesh;
        this.cam = mesh.cam;
        this.clock = clock;
        this.low = low;
        back = BACK;
        light.key.set(.35f, .55f, .76f).normalize();
        light.fill.set(-.6f, -.3f, .7f).normalize();
        light.ambient = .46f;
        light.keyPower = .62f;
        light.fillPower = .25f;
        mesh.object(1e5f);
        mesh.rect(0, 0, cam.width, cam.height, 0xFF000000 | fogged, Mesh.COLOR);
        // yolun ucundaki ışık: derine indikçe büyür
        if (cam.project(at.x, at.y, at.z - SIGHT, p)) {
            float deep = (layer + 1) / (float) LAYERS, r = cam.height * (.22f + .42f * deep + .5f * rush);
            int c = tint(layer + (layer < 4 ? 1 : 0));
            if (kind != Universe.HOLE || layer > 2) {
                mesh.glow(p[0], p[1], r * 2, r * 2, Motion.argb(.42f + .3f * rush, c));
                mesh.glow(p[0], p[1], r * .7f, r * .7f, Motion.argb(.30f * deep + .5f * rush, 0xFFFFFF));
            }
        }
        switch (kind) {
            case Universe.SPIRAL -> spiral();
            case Universe.RINGED -> ringed();
            case Universe.HOLE -> hole();
            case Universe.CRYSTAL -> crystal();
            case Universe.ISLES -> isles();
            case Universe.PULSAR -> pulsar();
            default -> shaft();
        }
    }

    private float z(float pos) { return at.z - (pos - travel); }

    /** Uzakta belirme: 0 görünmez … 1 */
    private static float near(float ahead) { return Motion.ease((SIGHT - ahead) / 9); }

    private int shade(int rgb, float lum, float ahead) {
        float f = Motion.clamp(Math.max(0, ahead) / SIGHT);
        return 0xFF000000 | Motion.mix(Motion.lit(0xFF000000 | rgb, lum, lum, lum), 0xFF000000 | fogged, (float) Math.pow(f, 1.4)) & 0xFFFFFF;
    }

    // ───── kuyu: küp duvarlar ─────
    private static float bulge(int side, int i, int row, int seed) {
        float n = Voxels.noise(i * .34f + side * 17, row * .27f, side * 5, seed);
        return n > .66f ? 2 : n > .50f ? 1 : 0;
    }

    private void shaft() {
        int first = (int) Math.floor((travel - back) / CELL), last = (int) Math.ceil((travel + SIGHT) / CELL);
        for (int row = last; row >= first; row--) {
            float pos = row * CELL, ahead = pos - travel;
            int l = layerAt(pos);
            if (l == 0) continue;
            float z0 = z(pos), z1 = z0 - CELL;
            mesh.object(z0Depth(z0 - CELL / 2));
            boolean core = l == 4;
            int[] rock = ROCK[look][Math.min(2, l - 1)];
            // karakterin taşıdığı ışık yakındaki duvarı aydınlatır
            float lamp = (.34f + .95f / (1 + ahead * ahead * .030f)) * (look == 3 || look == 2 || look == 5 ? .80f : 1), deep = l == 1 ? 1.05f : l == 2 ? 1 : .95f;
            boolean top = layerAt(pos - 2 * CELL) == 0;
            for (int side = 0; side < 4; side++) for (int i = 0; i < SIDE; i++) {
                float h = bulge(side, i, row, 801 + l), a = (i - SIDE / 2f) * CELL, w = WALL - h * CELL, was = layerAt(pos - CELL) == l ? bulge(side, i, row - 1, 801 + l) : 0;
                int salt = row * 4 + side, col;
                float r = Voxels.hash(i, salt, l, 811), lum = (.86f + .28f * Voxels.hash(i, salt, l, 812)) * deep * lamp, hot = 0;
                if (core) {
                    // eriyik: akan parlak damarlar
                    hot = Voxels.noise(i * .45f + side * 9, row * .30f + clock * 1.1f, side, 813);
                    col = hot > .56f ? Motion.mix(0xFF8A2A, 0xFFE890, (hot - .56f) * 5) : hot > .42f ? 0xD8441A : 0x5A1C14;
                    if (look == 3) col = hot > .56f ? Motion.mix(0x70C8FF, 0xFFFFFF, (hot - .56f) * 5) : hot > .42f ? 0x3A8AF0 : 0x1C3C84;
                    if (look == 5) col = hot > .56f ? Motion.mix(0xE080FF, 0xFFFFFF, (hot - .56f) * 5) : hot > .42f ? 0xA040D0 : 0x4A1C6A;
                    lum = hot > .42f ? 1.15f : .8f;
                } else {
                    col = top && l == 1 ? ground(3, 1) : r > .62f ? rock[1] : r < .12f ? rock[2] : rock[0];
                    if (look == 4 && l < 3) col = rock[Math.floorMod(row / 2, 4)];
                    if (look == 7) {
                        float crack = Math.abs(Voxels.noise(i * .30f + side * 13, row * .22f, side * 3, 814) - .5f);
                        if (crack < .035f) {
                            col = l == 2 ? 0xFFB040 : hue[1];
                            lum = 1.2f;
                        }
                    }
                }
                boolean ore = !core && r > .30f && Voxels.hash(i / 2, row / 2, side * 7 + l, 815) > (l == 1 ? .94f : .885f) && Voxels.hash(i, row, side, 816) > .34f;
                wall(side, a, w, z0, z1, shade(col, lum * SHADE[side], ahead));
                if (!core && ahead < (low ? 4 : 11)) grain(side, a, w, z0, col, lum * SHADE[side], ahead, salt * 31 + i);
                if (h > was) lip(side, a, w, WALL - was * CELL, z0, shade(col, lum * .62f, ahead));
                float l0 = i > 0 ? bulge(side, i - 1, row, 801 + l) : h, r0 = i < SIDE - 1 ? bulge(side, i + 1, row, 801 + l) : h;
                float eye = side < 2 ? cam.eye.x - at.x : cam.eye.y - at.y;
                if (h > l0 && eye < a) flank(side, a, w, WALL - l0 * CELL, z0, z1, shade(col, lum * .72f, ahead));
                if (h > r0 && eye > a + CELL) flank(side, a + CELL, w, WALL - r0 * CELL, z0, z1, shade(col, lum * .72f, ahead));
                if (ore) ore(side, a, w, z0, rock[Voxels.hash(i / 2, row / 2, side, 817) > .5f ? 3 : 4], ahead, l);
            }
        }
        for (int k = placed - 1; k >= 0; k--) {
            if (k == 0) land();
            else slab(k);
        }
        if (layerAt(travel) == 0 || hit[0] >= 0 && time - hit[0] < .6f) sky();
        // kuyuda dolanan kıvılcım ve toz
        for (int i = 0; i < (low ? 12 : 34); i++) motes(i, layer == 4 ? 0xFFC060 : ROCK[look][Math.max(0, Math.min(2, layer - 1))][3], layer == 0 ? 0 : .8f);
    }

    private static final float[] SHADE = { .80f, 1.06f, .92f, .92f };

    private float z0Depth(float z) { return (at.x - cam.eye.x) * cam.f.x + (at.y - cam.eye.y) * cam.f.y + (z - cam.eye.z) * cam.f.z; }

    /** Duvarın iç yüzünde nokta: yan, boyunca, duvarın eksene uzaklığı */
    private void put(int k, int side, float a, float w, float z) {
        v[k * 3] = at.x + (side == 0 ? a : side == 1 ? a : side == 2 ? -w : w);
        v[k * 3 + 1] = at.y + (side == 0 ? w : side == 1 ? -w : a);
        v[k * 3 + 2] = z;
    }

    private void wall(int side, float a, float w, float z0, float z1, int col) {
        put(0, side, a, w, z0);
        put(1, side, a, w, z1);
        put(2, side, a + CELL, w, z1);
        put(3, side, a + CELL, w, z0);
        mesh.face(v, col, Mesh.COLOR, 0, 0, 0, 0);
    }

    /** Yakındaki bloğun dokusu: birkaç açık ve koyu piksel */
    private void grain(int side, float a, float w, float z0, int col, float lum, float ahead, int salt) {
        float s = CELL / 5;
        for (int k = 0; k < 6; k++) {
            int c = (int) (Voxels.hash(salt, k, 1, 818) * 4.99f), d = (int) (Voxels.hash(salt, k, 2, 818) * 4.99f), wide = 1 + (k & 1);
            if (c + wide > 5) c = 5 - wide;
            float tone = lum * (k % 3 == 0 ? 1.13f : .86f);
            put(0, side, a + c * s, w - .004f, z0 - d * s);
            put(1, side, a + c * s, w - .004f, z0 - d * s - s);
            put(2, side, a + (c + wide) * s, w - .004f, z0 - d * s - s);
            put(3, side, a + (c + wide) * s, w - .004f, z0 - d * s);
            mesh.face(v, shade(col, Motion.lerp(tone, lum, Motion.ease(ahead / 11)), ahead), Mesh.COLOR, 0, 0, 0, 0);
        }
    }

    private void lip(int side, float a, float w, float out, float z, int col) {
        put(0, side, a, w, z);
        put(1, side, a, out, z);
        put(2, side, a + CELL, out, z);
        put(3, side, a + CELL, w, z);
        mesh.face(v, col, Mesh.COLOR, 0, 0, 0, 0);
    }

    private void flank(int side, float a, float w, float out, float z0, float z1, int col) {
        put(0, side, a, w, z0);
        put(1, side, a, w, z1);
        put(2, side, a, out, z1);
        put(3, side, a, out, z0);
        mesh.face(v, col, Mesh.COLOR, 0, 0, 0, 0);
    }

    /** Taşın yüzünde parlayan cevher taneleri */
    private void ore(int side, float a, float w, float z0, int rgb, float ahead, int l) {
        float s = CELL * .24f, in = w - .012f, pulse = .8f + .25f * Motion.noise(clock * .8f + a * 9, 31);
        for (int k = 0; k < 4; k++) {
            float da = CELL * (.10f + .50f * (k & 1) + .06f * k), dz = CELL * (.12f + .22f * k);
            put(0, side, a + da, in, z0 - dz);
            put(1, side, a + da, in, z0 - dz - s);
            put(2, side, a + da + s, in, z0 - dz - s);
            put(3, side, a + da + s, in, z0 - dz);
            mesh.face(v, shade(rgb, (l == 1 ? .8f : 1.15f) * pulse, ahead * .7f), Mesh.COLOR, 0, 0, 0, 0);
        }
        if (l < 2 || low) return;
        put(0, side, a + CELL / 2, in, z0 - CELL / 2);
        if (cam.project(v[0], v[1], v[2], p)) {
            float r = CELL * 1.7f * cam.scaleAt(p[2]);
            mesh.glow(p[0], p[1], r, r, Motion.argb(.30f * near(ahead) * pulse, rgb));
        }
    }

    /** Yüzeyin rengi: iklimin karası, kıyısı, suyu */
    private int ground(int what, float tone) {
        if (look == 7) return what < 2 ? 0xFF7A2A : what == 2 ? 0x6A3A30 : what == 3 ? 0x4A3438 : 0x5E464A;
        return Body.climate(look, what);
    }

    private static final int LAND = 30;

    /** Yukarıdan görülen arazi: ortası karakter çarpınca saçılır, kalanı kuyunun ağzı olur */
    private void land() {
        float pos = edge[0], ahead = pos - travel, t = hit[0] >= 0 ? time - hit[0] : 0;
        if (ahead < -back - 2 || ahead > SIGHT) return;
        float s = 1.05f, show = near(ahead);
        mesh.object(z0Depth(z(pos)) + .4f);
        int half = low ? 11 : LAND / 2;
        for (int ring = half; ring >= 0; ring--) for (int i = -ring; i <= ring; i++) for (int q = 0; q < 4; q++) {
            if (q > 1 && Math.abs(i) == ring || ring == 0 && q > 0) continue;
            int x = q == 0 ? i : q == 1 ? i : q == 2 ? -ring : ring, y = q == 0 ? -ring : q == 1 ? ring : i;
            boolean mid = Math.max(Math.abs(x), Math.abs(y)) <= 3;
            if (mid && hit[0] >= 0) continue;
            float r = (float) Math.sqrt(x * x + y * y) / half, g = level(x, y);
            if (r > 1.05f) continue;
            float up = Math.max(0, g), haze = Math.max(1 - show, Motion.ease((r - .45f) / .55f));
            int what = g < -1.5f ? 0 : g < 0 ? 1 : g < .5f ? 2 : g < 2 ? 3 : g < 3 ? 4 : 5;
            float lum = .92f + .16f * Voxels.hash(x, y, what, 821);
            int col = Motion.mix(Motion.lit(0xFF000000 | ground(what, 1), lum, lum, lum), 0xFF000000 | fogged, haze);
            top(x * s, y * s, s, z(pos) + up * .55f, col);
            if (ring > 0) {
                // ortaya bakan yan yüzler
                int nx = Math.abs(x) >= Math.abs(y) ? Integer.signum(x) : 0, ny = nx == 0 ? Integer.signum(y) : 0;
                float in = Math.max(0, level(x - nx, y - ny));
                if (up > in) edgeFace(x * s, y * s, s, nx, ny, z(pos) + up * .55f, z(pos) + in * .55f, Motion.mix(Motion.lit(0xFF000000 | (look == 7 ? 0x3A2428 : what == 3 ? ROCK[look][0][0] : ground(what, 1)), .62f, .62f, .62f), 0xFF000000 | fogged, haze));
            }
            if (what == 3 && !mid && look != 2 && look != 7 && Voxels.hash(x, y, 1, 822) > .90f && haze < .9f) {
                int leaf = look == 5 ? 0xF6A8CC : look == 3 ? 0xE8F2FA : look == 6 ? 0xC03028 : look == 4 ? 0x8A9A48 : 0x3E8E38;
                for (int k = 1; k <= 3; k++) top(x * s, y * s, s * (k == 3 ? .7f : k == 1 ? .4f : 1.5f), z(pos) + up * .55f + .55f * k, Motion.mix(Motion.lit(0xFF000000 | (k == 1 ? 0x6B4A2C : leaf), .8f + .12f * k, .8f + .12f * k, .8f + .12f * k), 0xFF000000 | fogged, haze));
            }
        }
        if (hit[0] >= 0) scatter(0, pos, t, s, 3);
    }

    /** Arazinin yüksekliği: ortası düz bir çayır, çevresi tepeler ve sular */
    private float level(int x, int y) {
        float n = Voxels.noise(x * .16f + 40, y * .16f + body.seed % 50, 2, 823) * .7f + Voxels.noise(x * .38f, y * .38f, 5, 824) * .3f, d = Math.max(Math.abs(x), Math.abs(y));
        float g = n < .40f ? (n - .40f) * 22 : n < .45f ? .3f : 1 + (int) ((n - .45f) * 13);
        return d <= 3 ? 1 : d <= 5 ? Math.max(.3f, Math.min(1, g)) : g;
    }

    private void top(float x, float y, float s, float z, int col) {
        for (int k = 0; k < 4; k++) {
            v[k * 3] = at.x + x + (k < 2 ? -s : s) / 2;
            v[k * 3 + 1] = at.y + y + (k == 0 || k == 3 ? s : -s) / 2;
            v[k * 3 + 2] = z;
        }
        mesh.face(v, col, Mesh.COLOR, 0, 0, 0, 0);
    }

    private void edgeFace(float x, float y, float s, int nx, int ny, float z0, float z1, int col) {
        float ex = x - nx * s / 2, ey = y - ny * s / 2, tx = ny * s / 2, ty = nx * s / 2;
        v[0] = at.x + ex - tx; v[1] = at.y + ey - ty; v[2] = z0;
        v[3] = v[0]; v[4] = v[1]; v[5] = z1;
        v[6] = at.x + ex + tx; v[7] = at.y + ey + ty; v[8] = z1;
        v[9] = v[6]; v[10] = v[7]; v[11] = z0;
        mesh.face(v, col, Mesh.COLOR, 0, 0, 0, 0);
    }

    /** Katı ara kat: küplerden kapak, çarpınca tuzla buz */
    private void slab(int k) {
        float pos = edge[k], ahead = pos - travel;
        if (hit[k] >= 0) {
            scatter(k, pos, time - hit[k], CELL, SIDE / 2);
            return;
        }
        if (ahead > SIGHT) return;
        mesh.object(z0Depth(z(pos)) - .1f);
        float lamp = .40f + .9f / (1 + ahead * ahead * .02f), show = near(ahead);
        for (int x = -5; x <= 5; x++) for (int y = -5; y <= 5; y++) {
            boolean lit = crack(k, x, y);
            int col = lit ? k == 3 ? 0xFFB84A : ROCK[look][k == 3 ? 2 : k][3] : plate(k, x, y);
            float lum = lit ? 1.1f : lamp * (.8f + .3f * Voxels.hash(x, y, k, 831)), rise = Voxels.hash(x, y, k, 832) > .7f ? .22f : 0;
            top(x * CELL, y * CELL, CELL, z(pos) + rise, Motion.mix(shade(col, lum, ahead), 0xFF000000 | fogged, 1 - show));
        }
        if (cam.project(at.x, at.y, z(pos), p)) mesh.glow(p[0], p[1], cam.scaleAt(p[2]) * 3, cam.scaleAt(p[2]) * 3, Motion.argb(.20f * show, tint(k + 1)));
    }

    /** Kapağın çatlakları: ortadan dışa dallanan parlak damarlar, yaklaştıkça uzar */
    private boolean crack(int k, int x, int y) {
        float reach = Motion.ease((14 - (edge[k] - travel)) / 12) * 7;
        return Math.max(Math.abs(x), Math.abs(y)) < reach && Math.abs(Voxels.noise(x * .42f + k * 7, y * .42f, 3, 833) - .5f) < .07f;
    }

    private int plate(int k, int x, int y) {
        int[] rock = ROCK[look][Math.min(2, k)];
        float h = Voxels.hash(x, y, k, 834);
        return h > .93f ? rock[3] : h > .6f ? rock[1] : h < .2f ? rock[2] : rock[0];
    }

    /** Kapağın saçılan küpleri: karakterle birlikte biraz sürüklenir, dışa savrulur */
    private void scatter(int k, float pos, float t, float s, int half) {
        if (t > 1.3f) return;
        for (int x = -half; x <= half; x++) for (int y = -half; y <= half; y++) for (int d = 0; d < 2; d++) {
            float h = Voxels.hash(x, y, d + k * 3, 841), g = Voxels.hash(x, y, d + k * 3, 842), o = (float) Math.sqrt(x * x + y * y) + .4f;
            float out = (1.2f + 4.2f * h) * t / (1 + .5f * o), run = speed * (.45f + .50f * g) * t, z = z(pos + run + d * s);
            float px = at.x + x * s + x / o * out * 2.2f, py = at.y + y * s + y / o * out * 2.2f, depth = z0Depth(z);
            float size = s * .47f * (1 - Motion.ease((t - .6f) / .6f)) * (.25f + .75f * h) * Motion.ease((depth - .9f) / 3.6f);
            if (size < .01f) continue;
            mesh.object(depth);
            int col = k == 0 ? d == 0 ? ground(3, 1) : ROCK[look][0][0] : plate(k, x + d * 5, y);
            boolean lit = k > 0 && h > .86f;
            Voxels.cube(mesh, px, py, z, size, m.rotationZ(h * 5 * t).rotateX(g * 8 * t).rotateY(h * 6 * t), light, 0xFF000000 | (lit ? tint(k + 1) : col), lit);
        }
    }

    /** Yanından yukarı akan bulutlar */
    private void sky() {
        if (kind == Universe.MOLTEN) {
            for (int i = 0; i < 26; i++) {
                float gap = SIGHT + back, pos = travel - back + ((i * 7.7f - travel) % gap + gap) % gap, h = Voxels.hash(i, 1, 0, 851), a = i * 2.4f, r = 2.4f + 4 * h;
                if (pos > edge[0]) continue;
                mesh.object(z0Depth(z(pos)));
                Voxels.cube(mesh, at.x + (float) Math.cos(a) * r, at.y + (float) Math.sin(a) * r, z(pos), (.12f + .5f * h * h) * near(pos - travel), m.rotationZ(a + clock * .5f).rotateX(clock * h), light, 0xFF000000 | (i % 4 == 0 ? hue[2] : 0x5A4044), i % 4 == 0);
            }
            return;
        }
        if (look == 6) return;
        for (int i = 0; i < (low ? 7 : 13); i++) {
            float gap = SIGHT + back, pos = travel - back + ((i * 3.1f - travel * .92f) % gap + gap) % gap, h = Voxels.hash(i, 1, 0, 852), a = i * 2.39996f, r = 3.1f + 5 * h;
            if (pos > edge[0] - 2) continue;
            puff((float) Math.cos(a) * r, (float) Math.sin(a) * r, pos, 1.1f + .9f * Voxels.hash(i, 2, 0, 852), a);
        }
    }

    /** Bulut kümesi: yukarıdan görünür (yukarı = kamera) */
    private void puff(float x, float y, float pos, float s, float a) {
        float d = z0Depth(z(pos)), k = near(pos - travel) * Motion.ease((d - 1) / 2.4f);
        if (k < .05f) return;
        mesh.object(d);
        Universe.cloud(body).draw(mesh, w.set(at.x + x, at.y + y, z(pos)), s * k, m.rotationX(1.5708f).rotateY(a), light, 1.0f, 1, 1, 1);
    }

    private final Vector3f w = new Vector3f();

    /** Yolda asılı ışık tanesi */
    private void motes(int i, int rgb, float alpha) {
        float gap = SIGHT + back, pos = travel - back + ((i * 3.77f - travel) % gap + gap) % gap, a = i * 2.39996f + clock * .2f, r = 1.0f + 2.1f * Voxels.hash(i, 3, 0, 861);
        if (alpha <= 0 || !cam.project(at.x + (float) Math.cos(a) * r, at.y + (float) Math.sin(a) * r, z(pos), p)) return;
        float s = cam.scaleAt(p[2]) * (.016f + .03f * Voxels.hash(i, 4, 0, 861)), al = alpha * near(pos - travel) * Motion.ease((p[2] - .8f) / 2);
        mesh.object(p[2]);
        mesh.rect(p[0] - s, p[1] - s, p[0] + s, p[1] + s, Motion.argb(al, rgb), Mesh.ADD);
        mesh.glow(p[0], p[1], s * 5, s * 5, Motion.argb(.4f * al, rgb));
    }

    // ───── boru ve perde: evrenlerin ortak yüzeyleri ─────
    private interface Tone { int at(float a, float pos, float ahead); }

    private interface Wide { float at(float a, float pos, float ahead); }

    private void tube(int rows, int seg, float from, float to, Wide wide, Tone tone, int style) {
        if (low) seg = seg * 2 / 3;
        float gap = (SIGHT + back) / rows;
        int first = (int) Math.floor((travel - back) / gap);
        float[][] now = new float[seg + 1][3], was = new float[seg + 1][3];
        int[] cn = new int[seg + 1], cw = new int[seg + 1];
        boolean[] on = new boolean[seg + 1], had = new boolean[seg + 1];
        for (int k = first + rows; k >= first; k--) {
            float pos = k * gap, ahead = pos - travel;
            boolean ok = pos >= from && pos <= to;
            for (int i = 0; i <= seg; i++) {
                float a = (i % seg) * 6.28319f / seg, r = wide.at(a, pos, ahead);
                on[i] = ok && cam.project(at.x + (float) Math.cos(a) * r, at.y + (float) Math.sin(a) * r, z(pos), now[i]);
                if (on[i]) cn[i] = tone.at(a, pos, ahead);
            }
            if (ok) {
                mesh.object(z0Depth(z(pos)) + 3);
                for (int i = 0; i < seg; i++) if (on[i] && on[i + 1] && had[i] && had[i + 1]) mesh.quad(was[i][0], was[i][1], now[i][0], now[i][1], now[i + 1][0], now[i + 1][1], was[i + 1][0], was[i + 1][1], cw[i], cn[i], cn[i + 1], cw[i + 1], style);
            }
            boolean[] o = on;
            on = had;
            had = o;
            float[][] t = now;
            now = was;
            was = t;
            int[] c = cn;
            cn = cw;
            cw = c;
        }
    }

    private interface Face { int at(float u, float a); }

    /** Yola dik disk ya da halka; delinince genişleyip söner. t: delineli kaç saniye (delinmediyse negatif) */
    private void disc(int k, float in, float out, int rings, int seg, Face face, int style) {
        float pos = edge[k], ahead = pos - travel, t = hit[k] >= 0 ? time - hit[k] : 0, grow = 1 + 3.4f * t;
        if (ahead > SIGHT || ahead < -back || t > .8f) return;
        if (low) seg = seg * 2 / 3;
        float[][] now = new float[seg + 1][3], was = new float[seg + 1][3];
        int[] cn = new int[seg + 1], cw = new int[seg + 1];
        // kara ufuk delinmez: içine dalınır, karanlık dağılır
        boolean dark = in == 0;
        float fade = near(ahead) * (1 - Motion.ease(t / (dark ? .38f : .6f)));
        // delik ortadan açılır
        float bore = t > 0 && !dark ? in + (out - in) * Motion.out(t / .4f) * .55f : in;
        mesh.object(z0Depth(z(pos)));
        for (int j = 0; j <= rings; j++) {
            float u = j / (float) rings, r = (bore + (out - bore) * u) * grow;
            boolean ok = true;
            for (int i = 0; i <= seg; i++) {
                float a = (i % seg) * 6.28319f / seg;
                ok &= cam.project(at.x + (float) Math.cos(a) * r, at.y + (float) Math.sin(a) * r, z(pos), now[i]);
                int c = face.at((bore + (out - bore) * u - in) / (out - in), a);
                cn[i] = Math.round((c >>> 24) * fade) << 24 | c & 0xFFFFFF;
            }
            if (!ok) return;
            if (j > 0) for (int i = 0; i < seg; i++) mesh.quad(was[i][0], was[i][1], now[i][0], now[i][1], now[i + 1][0], now[i + 1][1], was[i + 1][0], was[i + 1][1], cw[i], cn[i], cn[i + 1], cw[i + 1], style);
            float[][] s = now;
            now = was;
            was = s;
            int[] c = cn;
            cn = cw;
            cw = c;
        }
    }

    /** Yol boyunca kıvrılan ışık şeridi */
    private void ribbon(float phase, float twist, float radius, float wide, int rgb, float alpha, float flow) {
        float ox = 0, oy = 0, ow = 0;
        int oc = 0;
        boolean open = false;
        for (int i = 44; i >= 0; i--) {
            float ahead = -back + (SIGHT + back) * i / 44, pos = travel + ahead, a = phase + pos * twist + .5f * Motion.noise(pos * .12f, 91);
            boolean ok = cam.project(at.x + (float) Math.cos(a) * radius, at.y + (float) Math.sin(a) * radius, z(pos), p) && p[2] > .7f;
            float s = ok ? wide * cam.scaleAt(p[2]) : 0, al = alpha * near(ahead) * (.35f + .65f * (float) Math.pow(.5f + .5f * Math.sin(pos * .8f + flow * clock + phase * 3), 3));
            int c = Motion.argb(al * Motion.ease((p[2] - .7f) / 2), rgb);
            if (ok && open) {
                mesh.object(p[2]);
                mesh.line(ox, oy, p[0], p[1], ow * 4, s * 4, Motion.argb((oc >>> 24) / 255f * .28f, rgb), Motion.argb((c >>> 24) / 255f * .28f, rgb), Mesh.ADD);
                mesh.line(ox, oy, p[0], p[1], ow, s, oc | 0x101010, c | 0x101010, Mesh.ADD);
            }
            ox = p[0];
            oy = p[1];
            ow = s;
            oc = c;
            open = ok;
        }
    }

    private void stars(int count, int rgb, float in, float out, float drag) {
        float gap = SIGHT + back;
        for (int i = 0; i < (low ? count / 2 : count); i++) {
            float pos = travel - back + ((i * 5.731f - travel * drag) % gap + gap) % gap, h = Voxels.hash(i, 1, 0, 871), k = Voxels.hash(i, 2, 0, 871), a = i * 2.39996f + pos * .05f, r = in + (out - in) * h;
            if (!cam.project(at.x + (float) Math.cos(a) * r, at.y + (float) Math.sin(a) * r, z(pos), p) || p[2] < .8f) continue;
            float s = cam.scaleAt(p[2]) * (.012f + .05f * k * k * k), al = near(pos - travel) * (.5f + .5f * k), x = p[0], y = p[1];
            int c = k > .7f ? rgb : 0xFFFFFF;
            mesh.object(p[2]);
            // hızla uzayan iz
            if (cam.project(at.x + (float) Math.cos(a) * r, at.y + (float) Math.sin(a) * r, z(pos + speed * .022f), p)) mesh.line(x, y, p[0], p[1], s * 1.8f, s * .5f, Motion.argb(al, c), Motion.argb(0, c), Mesh.ADD);
            if (k > .8f) mesh.glow(x, y, s * 5, s * 5, Motion.argb(.5f * al, c));
        }
    }

    // ───── sarmal gökada: yıldız kollarının içinden ─────
    private void spiral() {
        tube(low ? 22 : 34, 48, travel - back, travel + SIGHT, (a, pos, ahead) -> 4.4f + 1.2f * Voxels.noise(a * 2, pos * .2f, 1, 881), (a, pos, ahead) -> {
            int l = layerAt(pos);
            float ca = (float) Math.cos(a) * 1.5f, sa = (float) Math.sin(a) * 1.5f, arm = (float) Math.pow(.5f + .5f * Math.cos(3 * (a - pos * .16f - clock * .15f)), 3), n = Voxels.noise(ca * 2, sa * 2, pos * .45f, 882), f = Voxels.noise(ca * 5, sa * 5, pos * 1.1f, 883);
            return Motion.argb((.05f + .85f * arm * Motion.ease((n - .22f) / .5f) * (.5f + f)) * near(ahead) * Motion.ease((ahead + 4.6f) / 4), Motion.mix(tint(l), l % 2 == 0 ? hue[2] : hue[1], Motion.clamp(f * 1.6f - .5f)));
        }, Mesh.ADD);
        for (int i = 0; i < 3; i++) ribbon(i * 2.0944f + clock * .15f, .16f, 2.9f, .035f, Motion.mix(tint(layer), 0xFFFFFF, .4f) & 0xFFFFFF, .8f, 5);
        stars(240, tint(layer), 1.3f, 5.5f, 1);
        for (int k = placed - 1; k >= 0; k--) {
            int l = k, c = tint(l + 1);
            disc(k, .05f, 6.5f, low ? 9 : 16, 72, (u, a) -> {
                float ln = (float) Math.log(.06f + u), arm = (float) Math.pow(.5f + .5f * Math.cos(2 * (a + 1.9f * ln) + clock * .8f), 2.4), n = Voxels.noise((float) Math.cos(a) * u * 7, (float) Math.sin(a) * u * 7, l, 884);
                return Motion.argb((1.3f * (float) Math.exp(-u * 9) + arm * (.35f + n) * .85f) * (float) Math.pow(1 - u, .8), Motion.mix(0xFFFFFF, c, Motion.clamp(u * 4)));
            }, Mesh.ADD);
        }
    }

    // ───── halkalı dev: buz halkaları, sonra gaz kuşakları ve fırtına gözü ─────
    private void ringed() {
        float from = placed > 0 ? edge[0] : 1e9f;
        tube(low ? 26 : 44, 54, from, travel + SIGHT, (a, pos, ahead) -> 3.7f + 1.3f * Voxels.noise((float) Math.cos(a) * 1.6f, (float) Math.sin(a) * 1.6f, pos * .28f, 891), (a, pos, ahead) -> {
            int l = layerAt(pos);
            float ca = (float) Math.cos(a - pos * .05f), sa = (float) Math.sin(a - pos * .05f), warp = Voxels.noise(ca * 2.2f, sa * 2.2f, pos * .35f, 892), band = Voxels.noise(pos * .55f + 2.4f * warp, l * 4, 0, 893), f = Voxels.noise(ca * 5, sa * 5, pos * .9f, 894);
            int c = band < .38f ? Motion.mix(hue[0], hue[1], .5f) : band < .55f ? tint(l) : band < .70f ? Motion.mix(hue[1], hue[2], .5f) : Motion.mix(hue[2], 0xFFFFFF, .4f);
            // bulutların içinde çakan şimşek
            float bolt = l < 2 ? 0 : (float) Math.pow(Math.max(0, Motion.noise(clock * 1.9f + (int) (a * 1.2f) * 3 + (int) (pos / 9) * 5, 32)), 8);
            float lum = .34f + .42f * f + .30f / (1 + ahead * ahead * .04f) + .6f * bolt;
            return 0xFF000000 | Motion.mix(shade(c & 0xFFFFFF, lum, ahead), 0xFF000000 | fogged, 1 - near(ahead)) & 0xFFFFFF;
        }, Mesh.COLOR);
        if (layerAt(travel - 3) == 0) {
            stars(120, hue[2], 3, 9, .3f);
            for (int i = 0; i < (low ? 30 : 80); i++) {
                float gap = SIGHT + back, pos = travel - back + ((i * 4.37f - travel) % gap + gap) % gap, h = Voxels.hash(i, 1, 0, 895), g = Voxels.hash(i, 2, 0, 895), a = i * 2.39996f, r = 1.9f + 4.6f * h, s = (.05f + .42f * g * g * g) * near(pos - travel) * Motion.ease((z0Depth(z(pos)) - .8f) / 2);
                if (pos > from || s < .01f) continue;
                mesh.object(z0Depth(z(pos)));
                Voxels.cube(mesh, at.x + (float) Math.cos(a) * r, at.y + (float) Math.sin(a) * r, z(pos), s, m.rotationZ(a + clock * g).rotateX(clock * h + i), light, 0xFF000000 | Motion.mix(0xE8F0FF, hue[i % 2 + 1], .4f) & 0xFFFFFF, false);
            }
        }
        for (int k = placed - 1; k >= 0; k--) {
            int l = k;
            if (k == 0) disc(k, 1.5f, 12, low ? 14 : 26, 60, (u, a) -> {
                float band = .6f * Voxels.noise(u * 16, 3, 0, 896) + .4f * Voxels.noise(u * 40, 5, 0, 897);
                return Motion.argb((.25f + .8f * Motion.ease((band - .25f) / .4f)) * Motion.ease(u / .06f) * Motion.ease((1 - u) / .3f), Motion.mix(Motion.mix(hue[1], 0xFFFFFF, .25f), hue[2], Motion.clamp(band * 1.8f - .4f)));
            }, Mesh.COLOR);
            else disc(k, .12f, 5.4f, low ? 9 : 16, 54, (u, a) -> {
                // dönen fırtına: ortasında göz
                float s = a + 2.6f * (float) Math.log(.08f + u) - clock * 1.4f, n = Voxels.noise((float) Math.cos(s) * 2.2f, (float) Math.sin(s) * 2.2f, u * 4 + l * 5, 898), f = Voxels.noise((float) Math.cos(s) * 5, (float) Math.sin(s) * 5, u * 8, 899);
                float lum = .30f + .75f * n + .25f * f;
                return Motion.argb(Motion.ease((u - .02f) / .12f), Motion.lit(0xFF000000 | Motion.mix(tint(l + 1), n > .5f ? Motion.mix(hue[2], 0xFFFFFF, .5f) : hue[0], Math.abs(n - .5f) * 1.8f) & 0xFFFFFF, lum, lum, lum));
            }, Mesh.COLOR);
        }
        for (int i = 0; i < 18; i++) motes(i, 0xFFFFFF, .5f);
    }

    // ───── kara delik: diskten ufka, ufkun ötesine ─────
    private void hole() {
        stars(layer < 2 ? 160 : 70, tint(layer), 3.4f, 9, .8f);
        // uzay-zaman ağı: ileride daralan huni
        float squeeze = .55f + .1f * layer;
        Wide funnel = (a, pos, ahead) -> 4.3f * (1 - squeeze * Motion.ease(Math.max(0, ahead) / SIGHT)) + .15f * Motion.noise(pos * .3f + a, 41);
        tube(low ? 24 : 38, 60, travel - back, travel + SIGHT, funnel, (a, pos, ahead) -> {
            int l = layerAt(pos);
            float s = a + pos * .22f + clock * (1.2f + .5f * l), n = Voxels.noise((float) Math.cos(s) * 4.5f, (float) Math.sin(s) * 4.5f, pos * .22f, 901), f = Voxels.noise((float) Math.cos(s) * 11, (float) Math.sin(s) * 11, pos * .30f, 902), beam = 1 + .6f * (float) Math.cos(a - 2.4f);
            return Motion.argb((.03f + 1.1f * Motion.ease((n - .40f) / .42f) * (.35f + f)) * beam * near(ahead) * (l == 3 ? .5f : 1), Motion.mix(tint(l), 0xFFFFFF, Motion.clamp(f * 1.7f - .8f)));
        }, Mesh.ADD);
        if (layer >= 2) for (int i = 0; i < 14; i++) grid(i * 6.28319f / 14, funnel);
        for (int i = 0; i < 9; i++) {
            float gap = SIGHT / 8, pos = (float) Math.floor(travel / gap + i) * gap;
            if (layerAt(pos) >= 2) hoop(pos, funnel.at(0, pos, pos - travel) * .98f, .030f, Motion.mix(tint(layerAt(pos)), 0xFFFFFF, .3f), .55f);
        }
        for (int k = placed - 1; k >= 0; k--) {
            int c = tint(k + 1);
            // simsiyah ufuk ve çevresindeki ışık halkası
            disc(k, 0, 1.7f + .25f * k, 2, 48, (u, a) -> 0xFF020006, Mesh.COLOR);
            disc(k, 1.6f + .25f * k, 4.6f, low ? 7 : 12, 72, (u, a) -> {
                float n = Voxels.noise((float) Math.cos(a + clock * 2) * 3, (float) Math.sin(a + clock * 2) * 3, u * 9, 903), beam = 1 + .55f * (float) Math.cos(a - 2.4f);
                return Motion.argb((1.5f * (float) Math.exp(-Math.pow((u - .05f) * 16, 2)) + (float) Math.pow(1 - u, 2.2) * (.15f + n) * .9f) * beam, Motion.mix(0xFFFFFF, c, Motion.clamp(u * 5 - .2f)));
            }, Mesh.ADD);
        }
    }

    private void grid(float a, Wide wide) {
        float ox = 0, oy = 0;
        boolean open = false;
        for (int i = 26; i >= 0; i--) {
            float ahead = -back + (SIGHT + back) * i / 26, pos = travel + ahead, r = wide.at(a, pos, ahead) * .98f, b = a + pos * .06f;
            boolean ok = cam.project(at.x + (float) Math.cos(b) * r, at.y + (float) Math.sin(b) * r, z(pos), p);
            if (ok && open && layerAt(pos) >= 2) {
                mesh.object(p[2] + 1);
                float s = .022f * cam.scaleAt(p[2]);
                int c = Motion.argb(.5f * near(ahead), tint(layerAt(pos)));
                mesh.line(ox, oy, p[0], p[1], s, s, c, c, Mesh.ADD);
            }
            ox = p[0];
            oy = p[1];
            open = ok;
        }
    }

    /** Yola dik ışık çemberi */
    private void hoop(float pos, float r, float wide, int rgb, float alpha) {
        float ox = 0, oy = 0, ahead = pos - travel, al = alpha * near(ahead) * Motion.ease((ahead + back) / 2);
        if (al < .01f) return;
        boolean open = false;
        mesh.object(z0Depth(z(pos)) + .5f);
        for (int i = 0; i <= 40; i++) {
            float a = (i % 40) * 6.28319f / 40;
            boolean ok = cam.project(at.x + (float) Math.cos(a) * r, at.y + (float) Math.sin(a) * r, z(pos), p);
            if (ok && open) {
                float s = wide * cam.scaleAt(p[2]);
                int c = Motion.argb(al, rgb), g = Motion.argb(al * .22f, rgb);
                mesh.line(ox, oy, p[0], p[1], s * 5, s * 5, g, g, Mesh.ADD);
                mesh.line(ox, oy, p[0], p[1], s, s, c, c, Mesh.ADD);
            }
            ox = p[0];
            oy = p[1];
            open = ok;
        }
    }

    // ───── kristal geçit ─────
    private void crystal() {
        tube(low ? 18 : 28, 30, travel - back, travel + SIGHT, (a, pos, ahead) -> 5.0f, (a, pos, ahead) -> {
            float n = Voxels.noise((float) Math.cos(a) * 2.4f, (float) Math.sin(a) * 2.4f, pos * .3f + clock * .15f, 911);
            return 0xFF000000 | Motion.mix(shade(Motion.mix(hue[0], tint(layerAt(pos)), .10f + .55f * n) & 0xFFFFFF, .35f + .55f * n + .3f / (1 + ahead * ahead * .05f), ahead), 0xFF000000 | fogged, 1 - near(ahead)) & 0xFFFFFF;
        }, Mesh.COLOR);
        float gap = low ? 1.7f : 1.15f;
        int first = (int) Math.floor((travel - back) / gap), last = (int) Math.ceil((travel + SIGHT) / gap);
        for (int row = last; row >= first; row--) for (int i = 0; i < 11; i++) {
            float h = Voxels.hash(i, row, 0, 912), g = Voxels.hash(i, row, 1, 912), pos = (row + g) * gap, ahead = pos - travel, a = (i + .8f * h) * 6.28319f / 11 + row * .37f;
            float tip = 4.9f - (1.0f + 1.9f * h * h + .5f * (layerAt(pos) == 2 ? 1 : 0)), wide = .20f + .26f * g;
            spike(a, pos, tip, wide, (h - .3f) * 1.5f, tint(layerAt(pos)), ahead, .75f + .35f * Motion.noise(clock * .7f + i * 3 + row, 42));
        }
        for (int i = 0; i < 26; i++) motes(i, i % 2 == 0 ? hue[2] : 0xFFFFFF, .9f);
        for (int k = placed - 1; k >= 0; k--) pane(k);
    }

    /** Duvardan içeri uzanan, dört yüzlü sivri kristal */
    private void spike(float a, float pos, float tip, float wide, float lean, int rgb, float ahead, float shine) {
        float ca = (float) Math.cos(a), sa = (float) Math.sin(a), d = z0Depth(z(pos));
        float seen = near(ahead) * Motion.ease((d - 1.1f) / 1.2f);
        if (seen < .03f) return;
        float[] t = new float[3];
        if (!cam.project(at.x + ca * tip, at.y + sa * tip, z(pos - lean), t)) return;
        float[][] c = new float[4][3];
        for (int k = 0; k < 4; k++) {
            float s = k == 0 ? -wide : k == 2 ? wide : 0, dz = k == 1 ? -wide * 1.3f : k == 3 ? wide * 1.3f : 0;
            if (!cam.project(at.x + ca * 5.05f - sa * s, at.y + sa * 5.05f + ca * s, z(pos + dz), c[k])) return;
        }
        mesh.object(d);
        float lamp = .55f + .8f / (1 + ahead * ahead * .03f);
        int hot = shade(Motion.mix(rgb, 0xFFFFFF, .65f) & 0xFFFFFF, 1.05f * shine + .2f, ahead * .8f);
        for (int k : new int[] { 1, 2, 3, 0 }) {
            int o = k + 1 & 3;
            float lum = (k == 0 ? 1.0f : k == 1 ? .62f : k == 2 ? .50f : .84f) * lamp;
            int base = shade(Motion.mix(rgb, hue[0], .35f) & 0xFFFFFF, lum, ahead);
            int al = Math.round(255 * seen) << 24;
            mesh.quad(c[k][0], c[k][1], c[o][0], c[o][1], t[0], t[1], t[0], t[1], base & 0xFFFFFF | al, base & 0xFFFFFF | al, hot & 0xFFFFFF | al, hot & 0xFFFFFF | al, Mesh.COLOR);
        }
        if (shine > .9f) mesh.glow(t[0], t[1], cam.scaleAt(t[2]) * .30f, cam.scaleAt(t[2]) * .30f, Motion.argb(.5f * seen * (shine - .6f) * 2, 0xFFFFFF));
    }

    /** Kristal cam: ışınsal kırıklarla bölünmüş; delinince parçaları dönerek saçılır */
    private void pane(int k) {
        float pos = edge[k], ahead = pos - travel, t = hit[k] >= 0 ? time - hit[k] : 0;
        if (ahead > SIGHT || t > 1.2f) return;
        int c = tint(k + 1);
        float show = near(ahead) * (1 - Motion.ease((t - .5f) / .7f));
        float[] ring = { 0, 1.1f, 2.5f, 4.9f };
        float[][] q = new float[4][3];
        for (int r = 0; r < 3; r++) for (int i = 0; i < 14; i++) {
            float h = Voxels.hash(i, r, k, 921), g = Voxels.hash(i, r, k, 922), a0 = jag(i, r, k), a1 = jag(i + 1, r, k), mid = (a0 + a1) / 2, mr = (ring[r] + ring[r + 1]) / 2;
            float out = (2 + 5 * h) * t, run = speed * (.35f + .5f * g) * t, tumble = (h - .5f) * 9 * t, roll = (g - .5f) * 8 * t;
            float mx = (float) Math.cos(mid) * mr, my = (float) Math.sin(mid) * mr, ct = (float) Math.cos(tumble), st = (float) Math.sin(tumble), cr = (float) Math.cos(roll), sr = (float) Math.sin(roll);
            boolean ok = true;
            for (int j = 0; j < 4; j++) {
                float a = j < 2 ? a0 : a1, rr = j == 0 || j == 3 ? ring[r] : ring[r + 1], dx = (float) Math.cos(a) * rr - mx, dy = (float) Math.sin(a) * rr - my;
                float ex = dx * cr - dy * sr, ey = dx * sr + dy * cr;
                ok &= cam.project(at.x + mx * (1 + out / mr * .5f) + ex * ct, at.y + my * (1 + out / mr * .5f) + ey, z(pos + run) + ex * st, q[j]);
            }
            if (!ok) continue;
            mesh.object(z0Depth(z(pos + run)));
            float shine = .5f + .5f * Motion.noise(h * 40 + clock * .8f + t * 6, 43);
            int body = Motion.argb((.20f + .34f * shine) * show, Motion.mix(c, 0xFFFFFF, .3f * shine)), rim = Motion.argb(.85f * show, Motion.mix(c, 0xFFFFFF, .6f));
            mesh.quad(q[0][0], q[0][1], q[1][0], q[1][1], q[2][0], q[2][1], q[3][0], q[3][1], body, Motion.argb(.10f * show, c), body, rim & 0x60FFFFFF, Mesh.ADD);
            float s = .022f * cam.scaleAt(q[0][2]);
            for (int j = 0; j < 3; j++) mesh.line(q[j][0], q[j][1], q[j + 1][0], q[j + 1][1], s, s, rim, rim, Mesh.ADD);
        }
    }

    private static float jag(int i, int r, int k) { return i % 14 * 6.28319f / 14 + (i == 14 ? 6.28319f : 0) + .22f * (Voxels.hash(i % 14, r / 2, k, 923) - .5f); }

    // ───── yüzen adalar: bulut katlarından aşağı ─────
    private void isles() {
        if (layer >= 3) stars(130, 0xFFF0C8, 3, 11, .15f);
        float gap = SIGHT + back + 4;
        for (int i = 0; i < (low ? 5 : 9); i++) {
            float pos = travel - back - 4 + ((i * 4.3f - travel) % gap + gap) % gap, h = Voxels.hash(i, 1, 0, 931), a = i * 2.39996f + .4f, r = 3.7f + 2.6f * h, x = (float) Math.cos(a) * r, y = (float) Math.sin(a) * r, d = z0Depth(z(pos)), s = near(pos - travel) * Motion.ease((d - 1.2f) / 2);
            if (s < .05f) continue;
            mesh.object(d);
            // ada yukarıdan görünür: çimeni kameraya bakar
            m.rotationX(1.5708f).rotateY(a + clock * .12f);
            if (i % 4 == 0) Universe.isle(body).draw(mesh, w.set(at.x + x, at.y + y, z(pos)), 1.7f * s, m, light, 1.02f, 1, 1, 1);
            else Universe.islet(body, i % 3).draw(mesh, w.set(at.x + x, at.y + y, z(pos)), (.75f + .5f * h) * s, m, light, 1.02f, 1, 1, 1);
            // kenarından boşluğa dökülen su
            if (i % 3 == 0) for (int k = 0; k < 3; k++) if (cam.project(at.x + x * .80f + k * .10f, at.y + y * .80f, z(pos + .3f), p)) {
                float ax = p[0], ay = p[1], wa = .11f * cam.scaleAt(p[2]);
                if (cam.project(at.x + x * .80f + k * .10f, at.y + y * .80f, z(pos + 5), p)) mesh.line(ax, ay, p[0], p[1], wa, wa * .4f, Motion.argb(.8f * s, k == 1 ? 0xD8F2FF : 0x7CC4FF), 0x7CC4FF, Mesh.COLOR);
            }
        }
        for (int i = 0; i < (low ? 5 : 10); i++) {
            float pos = travel - back + ((i * 5.9f - travel * .95f) % gap + gap) % gap, a = i * 2.1f, r = 2.9f + 5 * Voxels.hash(i, 2, 0, 932);
            puff((float) Math.cos(a) * r, (float) Math.sin(a) * r, pos, .8f + .8f * Voxels.hash(i, 3, 0, 932), a);
        }
        for (int k = placed - 1; k >= 0; k--) {
            float ahead = edge[k] - travel, t = hit[k] >= 0 ? time - hit[k] : 0;
            if (ahead > SIGHT || t > 1) continue;
            // bulut tavanı: ortası karakterin rüzgârıyla dağılır
            for (int i = low ? 16 : 30; i >= 0; i--) {
                float r = .55f * (float) Math.sqrt(i) * 1.75f, a = i * 2.39996f, push = (4.5f * t) / (.6f + r * .4f), g = Voxels.hash(i, k, 0, 933);
                puff((float) Math.cos(a) * (r + push), (float) Math.sin(a) * (r + push), edge[k] + g * 1.1f + speed * .25f * t, (1.0f + .7f * g) * (1 - .7f * t), a + g);
            }
        }
        for (int i = 0; i < 24; i++) motes(i, layer >= 3 ? 0xFFE8A0 : 0xFFFFFF, .7f);
    }

    // ───── atarca: manyetik alanın ve şok dalgalarının içinden ─────
    private void pulsar() {
        stars(130, tint(layer), 1.6f, 6.5f, 1);
        tube(low ? 22 : 34, 48, travel - back, travel + SIGHT, (a, pos, ahead) -> 4.2f + .5f * (float) Math.sin(pos * .7f - clock * 9), (a, pos, ahead) -> {
            int l = layerAt(pos);
            float ca = (float) Math.cos(a + pos * .10f), sa = (float) Math.sin(a + pos * .10f), n = Math.abs(Voxels.noise(ca * 3, sa * 3, pos * .35f - clock * .8f, 941) - .5f), wave = (float) Math.pow(.5f + .5f * Math.sin(pos * .7f - clock * 9), 6);
            return Motion.argb((.9f * (float) Math.exp(-n * 26) + .10f + .42f * wave) * near(ahead) * Motion.ease((ahead + 4.6f) / 4), Motion.mix(tint(l), 0xFFFFFF, (float) Math.exp(-n * 60) * .8f));
        }, Mesh.ADD);
        for (int i = 0; i < 8; i++) ribbon(i * .7854f, (i & 1) == 0 ? .11f : -.11f, 2.7f + .5f * (i & 1), .030f, Motion.mix(tint(layer), 0xFFFFFF, .35f) & 0xFFFFFF, .95f, -9);
        // duvardan duvara atlayan ark
        for (int i = 0; i < 4; i++) {
            int beat = (int) Math.floor(clock * 7 + i * .37f);
            float h = Voxels.hash(beat, i, 0, 942), g = Voxels.hash(beat, i, 1, 942), pos = travel + 3 + 16 * h, a = g * 6.28f, b = a + 1.2f + 2 * h, life = 1 - (clock * 7 + i * .37f - beat);
            if (h > .72f) continue;
            float ox = 0, oy = 0;
            boolean open = false;
            for (int k = 0; k <= 9; k++) {
                float u = k / 9f, ang = Motion.lerp(a, b, u), r = 3.9f - 1.6f * (float) Math.sin(u * 3.1416f) + (k % 9 == 0 ? 0 : .7f * (Voxels.hash(beat, k, i, 943) - .5f));
                boolean ok = cam.project(at.x + (float) Math.cos(ang) * r, at.y + (float) Math.sin(ang) * r, z(pos), p);
                if (ok && open) {
                    float s = cam.scaleAt(p[2]);
                    mesh.object(p[2]);
                    mesh.line(ox, oy, p[0], p[1], s * .20f, s * .20f, Motion.argb(.3f * life, tint(layer)), Motion.argb(.3f * life, tint(layer)), Mesh.ADD);
                    mesh.line(ox, oy, p[0], p[1], s * .04f, s * .04f, Motion.argb(life, 0xFFFFFF), Motion.argb(life, 0xFFFFFF), Mesh.ADD);
                }
                ox = p[0];
                oy = p[1];
                open = ok;
            }
        }
        for (int k = placed - 1; k >= 0; k--) {
            int c = tint(k + 1);
            disc(k, .02f, 5.2f, low ? 14 : 26, 60, (u, a) -> {
                // merkezden yayılan şok halkaları ve kıvılcım damarları
                float wave = (float) Math.pow(.5f + .5f * Math.sin(u * 26 - clock * 11), 5), n = Math.abs(Voxels.noise((float) Math.cos(a) * 3, (float) Math.sin(a) * 3, u * 3 + clock, 944) - .5f), rim = (float) Math.exp(-Math.pow((u - .92f) * 14, 2));
                return Motion.argb((.10f + .55f * wave + .8f * (float) Math.exp(-n * 30) + .9f * (float) Math.exp(-u * 9) + rim) * Motion.ease((1 - u) / .06f), Motion.mix(0xFFFFFF, c, Motion.clamp(u * 2.4f + .15f)));
            }, Mesh.ADD);
        }
    }
}
