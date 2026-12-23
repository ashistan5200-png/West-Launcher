package dev.west.hud.space;

import java.util.ArrayList;
import java.util.Comparator;
import java.util.List;

/**
 * Bir karenin ekran uzayındaki dörtgenleri. Derinlik tamponu yoktur: nesneler ({@link #object}) uzaktan yakına
 * sıralanır; nesne kendi yüzlerini zaten arkadan öne ekler.
 */
public final class Mesh {
    public static final int COLOR = 0, ADD = 1, SKIN = 2;

    public static final class Quad {
        public final float[] xy = new float[8], uv = new float[8];
        public final int[] color = new int[4];
        public int kind;
    }

    private static final class Group {
        final List<Quad> quads = new ArrayList<>();
        float depth;
    }

    private static final int FAN = 24;
    private static final float[] COS = new float[FAN + 1], SIN = new float[FAN + 1];
    /** Hale kademeleri: yarıçap ve parlaklık (Gauss eğrisi; tek kademede ortada belirgin bir disk görünürdü) */
    private static final float[] GLOW_R = { 0, .16f, .34f, .56f, .78f, 1 }, GLOW_A = { 1, .84f, .48f, .185f, .045f, 0 };

    static {
        for (int i = 0; i <= FAN; i++) {
            COS[i] = (float) Math.cos(i * Math.PI * 2 / FAN);
            SIN[i] = (float) Math.sin(i * Math.PI * 2 / FAN);
        }
    }

    private final List<Quad> pool = new ArrayList<>();
    private final List<Group> groups = new ArrayList<>(), groupPool = new ArrayList<>();
    private final List<Quad> out = new ArrayList<>();
    private int used, usedGroups;
    private Group current;
    Cam cam;
    private final float[][] p = new float[4][3];

    void begin(Cam cam) {
        this.cam = cam;
        used = 0;
        usedGroups = 0;
        groups.clear();
        out.clear();
        current = null;
    }

    /** Yeni nesne; içine eklenenler birlikte bu uzaklığa göre sıralanır */
    void object(float depth) {
        if (usedGroups == groupPool.size()) groupPool.add(new Group());
        current = groupPool.get(usedGroups++);
        current.quads.clear();
        current.depth = depth;
        groups.add(current);
    }

    Quad next(int kind) {
        if (used == pool.size()) pool.add(new Quad());
        Quad q = pool.get(used++);
        q.kind = kind;
        current.quads.add(q);
        return q;
    }

    /** GUI boru hattı ekranda saat yönünün tersini bekler */
    private static void wind(Quad q) {
        float area = 0;
        for (int i = 0; i < 4; i++) {
            int j = (i + 1) & 3;
            area += q.xy[i * 2] * q.xy[j * 2 + 1] - q.xy[j * 2] * q.xy[i * 2 + 1];
        }
        if (area <= 0) return;
        for (int i = 2; i < 4; i++) {
            float t = q.xy[i];
            q.xy[i] = q.xy[i + 4];
            q.xy[i + 4] = t;
            t = q.uv[i];
            q.uv[i] = q.uv[i + 4];
            q.uv[i + 4] = t;
        }
        int c = q.color[1];
        q.color[1] = q.color[3];
        q.color[3] = c;
    }

    /** Dünya uzayında yüz (12 sayı: sol üst, sol alt, sağ alt, sağ üst). Arkası dönük olanı çağıran eler. */
    void face(float[] v, int argb, int kind, float u0, float v0, float u1, float v1) {
        for (int i = 0; i < 4; i++) if (!cam.project(v[i * 3], v[i * 3 + 1], v[i * 3 + 2], p[i])) return;
        if (outside(p[0][0], p[1][0], p[2][0], p[3][0], cam.width) || outside(p[0][1], p[1][1], p[2][1], p[3][1], cam.height)) return;
        Quad q = next(kind);
        for (int i = 0; i < 4; i++) {
            q.xy[i * 2] = p[i][0];
            q.xy[i * 2 + 1] = p[i][1];
            q.color[i] = argb;
        }
        q.uv[0] = u0; q.uv[1] = v0; q.uv[2] = u0; q.uv[3] = v1; q.uv[4] = u1; q.uv[5] = v1; q.uv[6] = u1; q.uv[7] = v0;
        wind(q);
    }

    /** Sol kenarından (ilk iki köşe) sağ kenarına doğru sönen yüz */
    void fade(float[] v, int from, int to) {
        int n = current.quads.size();
        face(v, from, ADD, 0, 0, 0, 0);
        if (current.quads.size() == n) return;
        Quad q = current.quads.get(n);
        // wind ikinci ile dördüncü köşeyi değiştirmiş olabilir: rengi konumdan bul
        for (int i = 0; i < 4; i++) {
            float a = Math.abs(q.xy[i * 2] - p[0][0]) + Math.abs(q.xy[i * 2 + 1] - p[0][1]), b = Math.abs(q.xy[i * 2] - p[1][0]) + Math.abs(q.xy[i * 2 + 1] - p[1][1]);
            q.color[i] = a < 1e-3f || b < 1e-3f ? from : to;
        }
    }

    private static boolean outside(float a, float b, float c, float d, float max) {
        return (a < 0 && b < 0 && c < 0 && d < 0) || (a > max && b > max && c > max && d > max);
    }

    /** Kameraya dönük küçük küp: üç yüz yerine ışık alan bir kare ve gölgeli yarısı yeter; uzaktaki toz için */
    void rect(float x0, float y0, float x1, float y1, int argb, int kind) {
        quad(x0, y0, x0, y1, x1, y1, x1, y0, argb, argb, argb, argb, kind);
    }

    void quad(float ax, float ay, float bx, float by, float cx, float cy, float dx, float dy, int ca, int cb, int cc, int cd, int kind) {
        if (outside(ax, bx, cx, dx, cam.width) || outside(ay, by, cy, dy, cam.height)) return;
        Quad q = next(kind);
        q.xy[0] = ax; q.xy[1] = ay; q.xy[2] = bx; q.xy[3] = by; q.xy[4] = cx; q.xy[5] = cy; q.xy[6] = dx; q.xy[7] = dy;
        q.color[0] = ca; q.color[1] = cb; q.color[2] = cc; q.color[3] = cd;
        wind(q);
    }

    /** Yumuşak ışık halesi (ekleyerek karışır): ortada argb, kenarda sıfır */
    void glow(float x, float y, float rx, float ry, int argb) {
        int a = argb >>> 24, rgb = argb & 0xFFFFFF;
        if (a == 0 || rx < .3f || x + rx < 0 || y + ry < 0 || x - rx > cam.width || y - ry > cam.height) return;
        int step = rx > 40 ? 1 : 2, first = rx > 12 ? 1 : 2;
        for (int ring = first; ring < GLOW_R.length; ring++) {
            int inner = ring == first ? 0 : ring - 1;
            float r0 = GLOW_R[inner], r1 = GLOW_R[ring];
            int c0 = (Math.round(a * GLOW_A[inner]) << 24) | rgb, c1 = (Math.round(a * GLOW_A[ring]) << 24) | rgb;
            for (int i = 0; i < FAN; i += step) {
                int j = i + step;
                quad(x + COS[i] * rx * r0, y + SIN[i] * ry * r0, x + COS[i] * rx * r1, y + SIN[i] * ry * r1,
                        x + COS[j] * rx * r1, y + SIN[j] * ry * r1, x + COS[j] * rx * r0, y + SIN[j] * ry * r0, c0, c1, c1, c0, ADD);
            }
        }
    }

    private static final float[] LIMB_R = { .84f, 1.02f, 1.11f, 1.32f }, LIMB_A = { .55f, 1, .30f, 0 };

    /** Gezegenin havası: (lx, ly) yönündeki ışığa bakan yanında parlayan, gece yanında sönen ince halka */
    void limb(float x, float y, float r, float lx, float ly, int argb) {
        int a = argb >>> 24, rgb = argb & 0xFFFFFF, step = r > 14 ? 1 : 2;
        if (a == 0 || r < 2 || x + r * 1.4f < 0 || y + r * 1.4f < 0 || x - r * 1.4f > cam.width || y - r * 1.4f > cam.height) return;
        float l = Math.max(1e-3f, (float) Math.sqrt(lx * lx + ly * ly));
        for (int i = 0; i < FAN; i += step) {
            int j = i + step;
            float d0 = Motion.ease(.42f + .62f * (COS[i] * lx + SIN[i] * ly) / l) * a, d1 = Motion.ease(.42f + .62f * (COS[j] * lx + SIN[j] * ly) / l) * a;
            if (d0 + d1 < 2) continue;
            for (int k = 1; k < LIMB_R.length; k++) {
                float r0 = r * LIMB_R[k - 1], r1 = r * LIMB_R[k];
                quad(x + COS[i] * r0, y + SIN[i] * r0, x + COS[i] * r1, y + SIN[i] * r1, x + COS[j] * r1, y + SIN[j] * r1, x + COS[j] * r0, y + SIN[j] * r0,
                        Math.round(d0 * LIMB_A[k - 1]) << 24 | rgb, Math.round(d0 * LIMB_A[k]) << 24 | rgb, Math.round(d1 * LIMB_A[k]) << 24 | rgb, Math.round(d1 * LIMB_A[k - 1]) << 24 | rgb, ADD);
            }
        }
    }

    /** Ekranda iki nokta arasında, ucu ve kuyruğu ayrı renkte çizgi */
    void line(float ax, float ay, float bx, float by, float wa, float wb, int ca, int cb, int kind) {
        float dx = bx - ax, dy = by - ay, l = (float) Math.sqrt(dx * dx + dy * dy);
        if (l < 1e-3f) return;
        float nx = -dy / l / 2, ny = dx / l / 2;
        quad(ax + nx * wa, ay + ny * wa, ax - nx * wa, ay - ny * wa, bx - nx * wb, by - ny * wb, bx + nx * wb, by + ny * wb, ca, ca, cb, cb, kind);
    }

    /** Bütün ekranı kaplayan tek renk */
    void cover(int argb) {
        if ((argb >>> 24) == 0) return;
        object(-1e6f);
        rect(0, 0, cam.width, cam.height, argb, COLOR);
    }

    public List<Quad> finish() {
        if (!out.isEmpty()) return out;
        groups.sort(Comparator.comparingDouble((Group g) -> -g.depth));
        for (Group g : groups) out.addAll(g.quads);
        return out;
    }
}
