package dev.west.hud.space;

import java.util.HashMap;
import java.util.Map;
import org.joml.Matrix3f;
import org.joml.Vector3f;

/** Gök cismi: dünya (küplerden gezegen), sunucu (zarının içinde bir evren) ya da "yeni ekle" artısı. */
public final class Body {
    public enum Kind { WORLD, SERVER, NEW_WORLD, NEW_SERVER }

    public final Kind kind;
    public final String key, name;
    public int index;
    public boolean hardcore;
    /** 16×16 dünya simgesi (yoksa null): gezegenin iklimi bundan seçilir */
    public int[] icon;
    /** Sunucu durumu: 0 sorgulanıyor, 1 çevrimiçi, 2 ulaşılamıyor, 3 uyumsuz */
    public int state;

    final int seed;
    float size = .8f, ring, angle, appearDelay;
    /** Evrenler arasındaki yeri (kameranın ekseninde) */
    float slotX, slotY, slotZ;
    boolean dying;
    final Motion.Spring appear = new Motion.Spring(), hover = new Motion.Spring();
    float dim = 1, spin;
    /** Kameranın yolundaki gezegen kenara çekilir: kadrajı kaplamasın */
    float near = 1, aside = 1, swell = 1;
    /** Yeni dünya kurulurken 0→1 */
    float formed = 1;
    final Vector3f pos = new Vector3f();
    float sx, sy, sr, depth;
    private Voxels model, fine;
    private int look = -1;

    private static final int N = 14, FINE = 24;
    // {derin su, sığ su, kıyı, kara, yüksek kara, doruk, hava rengi}
    private static final int[][] CLIMATES = {
            { 0x2456B8, 0x3A7BDA, 0xE2CF92, 0x6DB34A, 0x4C8E3C, 0xF2F6FA, 0x86B8FF }, // ova
            { 0x1B5590, 0x2C7DB4, 0xCDB87E, 0x3F8F42, 0x2A6E33, 0x9AA66E, 0x7FC6E8 }, // orman
            { 0x2F8DA6, 0x4FB4C2, 0xF0E0A8, 0xE4C274, 0xC99449, 0xF6EAC2, 0xFFD79A }, // çöl
            { 0x3F74B8, 0x7DAADC, 0xC9DBEA, 0xDCE8F2, 0xA9C0D8, 0xF4FAFF, 0xCFE4FF }, // kar
            { 0x7A3A26, 0xA6532F, 0xE09A54, 0xC7683A, 0x9B4728, 0xF0BE78, 0xFFB07A }, // çorak
            { 0x346AB8, 0x5A9ADA, 0xF7DDE4, 0xF3A9C8, 0x7FBF66, 0xFFE0EC, 0xFFC4DC }, // kiraz
            { 0x3E1418, 0xE8531F, 0x5C2024, 0x7A2A2E, 0x4A1A20, 0xB04040, 0xFF6A5A }, // zorlu mod (Nether)
    };

    private static final Map<Integer, Voxels> CACHE = new HashMap<>();
    private static Voxels plus;
    /** Evrenin zarı: gezegenin kaç katı; içine girilirken büyüyüp kamerayı da içine alır */
    static final float SHELL = 2.1f;
    float shell = 1, burst;

    public Body(Kind kind, String key, String name) {
        this.kind = kind;
        this.key = key;
        this.name = name;
        this.seed = (key + name).hashCode();
        this.spin = Math.floorMod(seed, 628) / 100f;
    }

    public boolean dying() { return dying; }

    boolean add() { return kind == Kind.NEW_WORLD || kind == Kind.NEW_SERVER; }

    private int climate() {
        if (look >= 0) return look;
        if (hardcore) return look = 6;
        if (icon == null) return look = Math.floorMod(seed, 6);
        // simgede gökyüzü dışındaki renklerin ortalamasına en yakın iklim
        float r = 0, g = 0, b = 0;
        int n = 0;
        for (int c : icon) {
            int x = (c >> 16) & 255, y = (c >> 8) & 255, z = c & 255;
            if (z > y + 12 && z > x + 25) continue;
            r += x;
            g += y;
            b += z;
            n++;
        }
        if (n < 24) return look = Math.floorMod(seed, 6);
        r /= n;
        g /= n;
        b /= n;
        float light = (r + g + b) / 3;
        if (light > 185) return look = 3;
        if (g > r * 1.12f) return look = Math.floorMod(seed, 2);
        if (r > b * 1.45f && light > 120) return look = 2;
        if (r > g * 1.25f) return look = b > g ? 5 : 4;
        return look = Math.floorMod(seed, 6);
    }

    private static Voxels planet(int climate, int seed, int n) {
        return CACHE.computeIfAbsent((n * 8 + climate) * 64 + Math.floorMod(seed, 64), k -> {
            int s = Math.floorMod(seed, 64) + climate * 97;
            int[] c = CLIMATES[climate];
            float h = n / 2f, unit = N / (float) n;
            return new Voxels(n, (x, y, z) -> {
                float px = (x + .5f - h) * unit, py = (y + .5f - h) * unit, pz = (z + .5f - h) * unit;
                // küre ile küp arası: köşeleri yuvarlanmış küp
                float p4 = (float) Math.sqrt(Math.sqrt(px * px * px * px + py * py * py * py + pz * pz * pz * pz));
                float r = .62f * p4 + .38f * (float) Math.sqrt(px * px + py * py + pz * pz);
                float l = (float) Math.sqrt(px * px + py * py + pz * pz) + 1e-4f, ux = px / l, uy = py / l, uz = pz / l;
                float land = .68f * Voxels.noise(ux * 1.7f + 9, uy * 1.7f + 3, uz * 1.7f + 5, s) + .32f * Voxels.noise(ux * 4.1f, uy * 4.1f, uz * 4.1f, s + 1);
                float sea = climate == 2 || climate == 4 ? .42f : .50f;
                float top = land > sea + .21f ? 5.95f : land > sea ? 5.15f : 4.75f;
                if (r <= top) {
                    float tone = .97f + .06f * Voxels.hash(x, y, z, s);
                    int col = land < sea - .10f ? c[0] : land < sea ? c[1] : land < sea + .035f ? c[2] : land < sea + .13f ? c[3] : land < sea + .22f ? c[4] : c[5];
                    if (Math.abs(uy) > .97f - .12f * land && climate != 6 && climate != 2) col = 0xF2F7FC;
                    if (climate == 6 && land < sea) return 0xFE000000 | (Voxels.hash(x, y, z, s + 3) > .45f ? 0xFF7A2A : 0xE24A1C);
                    return Motion.lit(0xFF000000 | col, tone, tone, tone);
                }
                // bulutlar: yüzeyin bir küp üstünde seyrek adacıklar
                float cloud = Voxels.noise(ux * 2.6f + 40, uy * 4.4f, uz * 2.6f, s + 7);
                return climate != 6 && r > 5.75f - .55f * (1 - unit) && r <= 5.75f + unit - .55f * (1 - unit) && cloud > .70f && Math.abs(uy) < .62f ? 0xFDDFE6F4 : 0;
            }, s);
        });
    }

    /** Ekranda büyüyünce küpleri incelir */
    private Voxels model(int climate) {
        if (sr > 17 && formed >= 1) return fine != null ? fine : (fine = planet(climate, seed, FINE));
        return model != null ? model : (model = planet(climate, seed, N));
    }

    private static Voxels plus() {
        if (plus == null) plus = new Voxels(9, (x, y, z) -> {
            int a = Math.abs(x - 4), b = Math.abs(y - 4), c = Math.abs(z - 4);
            return c <= 1 && (a <= 1 && b <= 4 || b <= 1 && a <= 4) ? 0xFE000000 | (a + b + c > 4 ? 0x7FF0B4 : 0xD8FFE8) : 0;
        }, 1);
        return plus;
    }

    /** Sunucunun evreninin renkleri */
    int[] hue() { return Multiverse.hue(kind == Kind.SERVER ? index * 3 : 4); }

    boolean reachable() { return state < 2; }

    int tint() {
        return switch (kind) {
            case SERVER -> hue()[1];
            case NEW_WORLD, NEW_SERVER -> 0x7FF0B4;
            default -> CLIMATES[climate()][6];
        };
    }

    float shown() { return Math.max(0, appear.x) * (1 + .10f * hover.x); }

    void step(float dt, boolean hovered, float wantDim, float want) {
        appearDelay -= dt;
        appear.step(dying || appearDelay > 0 ? 0 : want, 1.15f, .62f, dt);
        hover.step(hovered ? 1 : 0, 2.6f, .55f, dt);
        dim = Motion.follow(dim, wantDim, 3.2f, dt);
        spin += dt * (.16f + .05f * Math.floorMod(seed, 5) / 5f) * (1 + 1.5f * Math.max(0, hover.x));
    }

    void draw(Mesh mesh, Cam cam, Voxels.Light light, float clock) {
        float s = size * shown() * near * swell;
        float[] p = new float[3];
        sr = 0;
        if (s < .015f || !cam.project(pos.x, pos.y, pos.z, p)) return;
        sx = p[0];
        sy = p[1];
        depth = p[2];
        float unit = cam.scaleAt(depth);
        sr = s * 1.02f * unit;
        if (sx + sr * 4 < 0 || sx - sr * 4 > cam.width || sy + sr * 4 < 0 || sy - sr * 4 > cam.height) return;
        int tint = tint();
        float hv = Motion.clamp(hover.x);
        mesh.object(depth);
        Matrix3f rot = new Matrix3f().rotateZ(.28f + .1f * Math.floorMod(seed, 3)).rotateY(spin).rotateX(.12f);
        switch (kind) {
            case WORLD -> {
                // hava: gezegenin güneşe bakan yanına kaymış yumuşak hale
                float lx = light.key.dot(cam.r) * sr * .22f, ly = -light.key.dot(cam.u) * sr * .22f;
                float air = dim * Math.min(1, formed * 3);
                mesh.glow(sx + lx, sy + ly, sr * 1.65f, sr * 1.65f, Motion.argb((.26f + .30f * hv) * air, tint));
                mesh.limb(sx, sy, sr * .87f, lx, ly, Motion.argb((.80f + .2f * hv) * air, tint));
                model(climate()).draw(mesh, pos, s * 1.18f, rot, light, .30f + .70f * dim + .12f * hv, formed, 1.05f, Motion.span(sr, 9, 14));
                if (formed < 1) mesh.glow(sx, sy, sr * 2.4f, sr * 2.4f, Motion.argb(.42f * (1 - formed) * dim, 0xFF9A52));
            }
            case SERVER -> {
                // bir evren: zarın içinde kendi bulutsusu, gezegeni ve onu saran küpler; ulaşılamayan sönük durur
                int[] h = hue();
                float r = sr * SHELL * shell, live = reachable() ? 1 : Motion.lerp(.5f, 1, burst), on = dim * live * (1 - burst), lit = (.30f + .70f * dim + .12f * hv) * live;
                if (on > .01f) {
                    mesh.object(depth + s * SHELL);
                    Multiverse.inside(mesh, sx, sy, r, h, seed & 63, clock, on, hv);
                }
                if (burst > 0) mesh.glow(sx, sy, sr * 2.6f, sr * 2.6f, Motion.argb(.45f * burst * dim, h[1]));
                orbit(mesh, light, s * .92f, clock, h[2], true, lit);
                mesh.object(depth);
                model(Math.floorMod(seed, 6)).draw(mesh, pos, s * 1.05f, rot, light, lit, 1, 1.05f, Motion.span(sr, 9, 14));
                orbit(mesh, light, s * .92f, clock, h[2], false, lit);
                if (on > .01f) {
                    mesh.object(depth - s * SHELL * .9f);
                    Multiverse.membrane(mesh, sx, sy, r, h, seed & 63, clock, on, hv);
                }
            }
            default -> {
                mesh.glow(sx, sy, sr * 2.3f, sr * 2.3f, Motion.argb((.34f + .3f * hv) * dim, tint));
                rot.rotationY((float) Math.atan2(-cam.f.x, -cam.f.z) + (float) Math.sin(clock * .5f + seed) * .45f + hover.x * .35f).rotateZ(.12f * Motion.noise(clock * .3f, seed));
                plus().draw(mesh, pos, s * .82f, rot, light, .4f + .6f * dim, 1, .95f + .1f * hv, 1);
            }
        }
    }

    /** Sunucunun gezegeninin halkası: gezegenin arkasındakiler önce, önündekiler sonra çizilir */
    private void orbit(Mesh mesh, Voxels.Light light, float s, float clock, int tint, boolean behind, float dim) {
        Matrix3f tilt = new Matrix3f().rotateZ(.42f).rotateX(.35f), own = new Matrix3f();
        Vector3f q = new Vector3f();
        for (int i = 0; i < 28; i++) {
            float a = i * 6.2832f / 28 + spin * 2.2f, r = s * (1.72f + .05f * Motion.noise(clock * .4f + i * 3, i));
            tilt.transform(q.set((float) Math.cos(a) * r, 0, (float) Math.sin(a) * r)).add(pos);
            float d = mesh.cam.depthOf(q);
            if ((d > depth) != behind) continue;
            mesh.object(d);
            int c = Motion.mix(0xFF000000 | tint, 0xFFFFFFFF, i % 4 == 0 ? .7f : .2f);
            Voxels.cube(mesh, q.x, q.y, q.z, s * (i % 4 == 0 ? .085f : .048f), own.rotationY(a * 2).rotateX(a), light, Motion.lit(c, dim, dim, dim), i % 4 == 0);
        }
    }
}
