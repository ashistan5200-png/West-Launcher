package dev.west.hud.space;

import org.joml.Matrix3f;
import org.joml.Vector3f;

/** Galaksideki bir gök cismi: dünya (küp gezegen), sunucu (yıldız) ya da "yeni ekle" artısı. */
public final class Body {
    public enum Kind { WORLD, SERVER, NEW_WORLD, NEW_SERVER }

    public final Kind kind;
    public final String key, name;
    public int index;
    public boolean hardcore;
    /** 16×16 dünya simgesi (yoksa null): gezegen yüzeyi bundan boyanır */
    public int[] icon;
    /** Sunucu durumu: 0 sorgulanıyor, 1 çevrimiçi, 2 ulaşılamıyor, 3 uyumsuz */
    public int state;

    final int seed, palette;
    float size = .62f, ring, angle;
    float appear, hover, dim = 1;
    final Vector3f pos = new Vector3f();
    float sx, sy, sr, depth;

    // {derin su, sığ su, kıyı, kara, yüksek, tepe}
    private static final int[][] PALETTES = {
            { 0x1E4E9C, 0x2F77C4, 0xD9C58B, 0x4F9E45, 0x2F6B33, 0xE8EEF2 }, // ova
            { 0x15426F, 0x1F6391, 0xC7B076, 0x2E7D32, 0x1B5E20, 0x8D9A6B }, // orman
            { 0x2A6F8F, 0x3E96A8, 0xE9D8A0, 0xD8B66A, 0xB8873F, 0xF1E2B8 }, // çöl
            { 0x3F6DA8, 0x7FA9D6, 0xDCE8F2, 0xEAF2F8, 0xB9CBDD, 0xFFFFFF }, // kar
            { 0x123D63, 0x1D5E86, 0xC8B57A, 0x2FA34A, 0x14702C, 0x6BD06A }, // cangıl
            { 0x5A2E22, 0x8A4630, 0xD98C4A, 0xB85C32, 0x8E3F24, 0xE8B36B }, // çorak
            { 0x2C5AA0, 0x4A86C8, 0xF3D7DF, 0xF2A6C4, 0x6FAE5A, 0xFFD9E8 }, // kiraz
            { 0x2B3C78, 0x3F5AA6, 0xB9A9C9, 0x8E6FA8, 0xB23A3A, 0xF2E8DC }, // mantar
    };

    public Body(Kind kind, String key, String name) {
        this.kind = kind;
        this.key = key;
        this.name = name;
        this.seed = (key + name).hashCode();
        this.palette = Math.floorMod(seed, PALETTES.length);
    }

    /** Yüzey rengi: simge varsa dünyanın kendi haritası, yoksa isimden üretilen biyom */
    private int surface(float x, float y, float z) {
        if (icon != null) {
            float ax = Math.abs(x), ay = Math.abs(y), az = Math.abs(z);
            float u, v;
            if (ax >= ay && ax >= az) { u = z; v = y; }
            else if (ay >= az) { u = x; v = z; }
            else { u = x; v = y; }
            int ix = Math.max(0, Math.min(15, (int) ((u + 1) * 8))), iy = Math.max(0, Math.min(15, (int) ((1 - v) * 8)));
            return 0xFF000000 | icon[iy * 16 + ix];
        }
        float h = .65f * Shapes.noise(x * 1.7f + 7, y * 1.7f + 3, z * 1.7f + 5, seed) + .35f * Shapes.noise(x * 4.3f, y * 4.3f, z * 4.3f, seed + 1);
        int[] p = PALETTES[palette];
        int c = h < .40f ? p[0] : h < .48f ? p[1] : h < .52f ? p[2] : h < .64f ? p[3] : h < .73f ? p[4] : p[5];
        return 0xFF000000 | c;
    }

    int glowColor() {
        return switch (kind) {
            case SERVER -> state == 1 ? 0x6DFFB0 : state == 0 ? 0xB8B4E0 : state == 3 ? 0xFFC552 : 0xFF6B7A;
            case NEW_WORLD, NEW_SERVER -> 0x8CFFB4;
            default -> hardcore ? 0xFF4A4A : icon != null ? 0x8FB8FF : PALETTES[palette][3];
        };
    }

    void draw(Mesh mesh, Cam cam, Vector3f light, float time, boolean low) {
        if (appear < .02f) return;
        float s = size * appear * (1 + .14f * hover);
        float depthNow = cam.depthOf(pos);
        float[] p = new float[3];
        if (!cam.project(pos.x, pos.y, pos.z, p)) return;
        sx = p[0];
        sy = p[1];
        depth = p[2];
        sr = s * 1.5f * cam.scaleAt(p[2]);
        mesh.object(depthNow);
        int glow = glowColor();
        float pulse = hardcore ? .75f + .25f * (float) Math.sin(time * 3.1f) : 1;
        if (kind == Kind.SERVER) pulse = .8f + .2f * (float) Math.sin(time * (state == 1 ? 2.4f : 5f) + seed);
        mesh.glow(sx, sy, sr * 2.1f, sr * 2.1f, Ease.argb(Math.round((55 + 70 * hover) * dim * pulse * Math.min(1, appear)), glow));
        Matrix3f rot = new Matrix3f().rotateZ(.35f).rotateY(time * (.35f + (seed & 7) * .03f) + seed).rotateX(.3f);
        if (kind == Kind.NEW_WORLD || kind == Kind.NEW_SERVER) {
            rot = new Matrix3f().rotateY((float) Math.sin(time * .9f) * .7f).rotateZ((float) Math.sin(time * .6f) * .2f);
            float a = s * .95f, b = s * .3f;
            int c = Ease.argb(255, Ease.mix(0xFF1B1840, 0xFFCFFFE0, .5f + .5f * dim));
            Shapes.box(mesh, pos, a, b, b, rot, c, Mesh.COLOR, 0, 0, light);
            Shapes.box(mesh, pos, b, a, b, rot, c, Mesh.COLOR, 0, 0, light);
            return;
        }
        if (kind == Kind.SERVER) {
            Shapes.cells(mesh, cam, pos, s * .62f, rot, low ? 2 : 4,
                    (x, y, z) -> Ease.mix(0xFF000000 | glow, 0xFFFFFFFF, .35f + .55f * Shapes.noise(x * 2 + time, y * 2, z * 2, seed)), null, 1);
            mesh.glow(sx, sy, sr * 2.8f, sr * .12f, Ease.argb(Math.round(110 * pulse * dim), glow));
            mesh.glow(sx, sy, sr * .12f, sr * 2.8f, Ease.argb(Math.round(110 * pulse * dim), glow));
            return;
        }
        int n = low || s * cam.scaleAt(depth) < 14 ? 5 : 9;
        float k = .25f + .75f * dim;
        Shapes.cells(mesh, cam, pos, s, rot, n, (x, y, z) -> Ease.shade(surface(x, y, z), k), light, .42f);
        if (hardcore) mesh.glow(sx, sy, sr, sr, Ease.argb(Math.round(70 * pulse * dim), 0xFF3030));
    }
}
