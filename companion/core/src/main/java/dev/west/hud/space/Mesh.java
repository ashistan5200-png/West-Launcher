package dev.west.hud.space;

import java.util.ArrayList;
import java.util.Comparator;
import java.util.List;
import org.joml.Vector3f;

/**
 * Bir karenin ekran uzayındaki dörtgenleri. Derinlik tamponu yoktur: nesneler uzaktan yakına,
 * bir nesnenin yüzleri de kendi içinde uzaktan yakına sıralanır (ressam yöntemi).
 */
public final class Mesh {
    public static final int COLOR = 0, ADD = 1, SKIN = 2;

    public static final class Quad {
        public final float[] xy = new float[8], uv = new float[8];
        public final int[] color = new int[4];
        public int kind;
        float depth;
    }

    private static final class Group {
        final List<Quad> quads = new ArrayList<>();
        float depth;
    }

    private final List<Quad> pool = new ArrayList<>();
    private final List<Group> groups = new ArrayList<>(), groupPool = new ArrayList<>();
    private final List<Quad> out = new ArrayList<>();
    private int used, usedGroups;
    private Group current, flat;
    private Cam cam;
    private final float[][] p = new float[4][3];

    void begin(Cam cam) {
        this.cam = cam;
        used = 0;
        usedGroups = 0;
        groups.clear();
        out.clear();
        current = null;
        flat = null;
    }

    /** Yeni nesne: içine eklenen yüzler birlikte, bu derinliğe göre sıralanır */
    void object(float depth) {
        if (usedGroups == groupPool.size()) groupPool.add(new Group());
        current = groupPool.get(usedGroups++);
        current.quads.clear();
        current.depth = depth;
        groups.add(current);
    }

    private Quad next(int kind, float depth) {
        if (used == pool.size()) pool.add(new Quad());
        Quad q = pool.get(used++);
        q.kind = kind;
        q.depth = depth;
        current.quads.add(q);
        return q;
    }

    /** Ekran uzayında köşeler; GUI boru hattı saat yönünün tersini bekler */
    private static void wind(Quad q) {
        float area = 0;
        for (int i = 0; i < 4; i++) {
            int j = (i + 1) % 4;
            area += q.xy[i * 2] * q.xy[j * 2 + 1] - q.xy[j * 2] * q.xy[i * 2 + 1];
        }
        if (area <= 0) return;
        swap(q.xy, 2, 6);
        swap(q.xy, 3, 7);
        swap(q.uv, 2, 6);
        swap(q.uv, 3, 7);
        int c = q.color[1];
        q.color[1] = q.color[3];
        q.color[3] = c;
    }

    private static void swap(float[] a, int i, int j) {
        float t = a[i];
        a[i] = a[j];
        a[j] = t;
    }

    /** Dünya uzayında yüz. Arkası dönükse atlanır. Köşeler dışarıdan bakınca: sol üst, sol alt, sağ alt, sağ üst. */
    void face(Vector3f a, Vector3f b, Vector3f c, Vector3f d, int argb, int kind, float u0, float v0, float u1, float v1) {
        float e1x = b.x - a.x, e1y = b.y - a.y, e1z = b.z - a.z, e2x = c.x - a.x, e2y = c.y - a.y, e2z = c.z - a.z;
        float nx = e1y * e2z - e1z * e2y, ny = e1z * e2x - e1x * e2z, nz = e1x * e2y - e1y * e2x;
        if (nx * (cam.eye.x - a.x) + ny * (cam.eye.y - a.y) + nz * (cam.eye.z - a.z) <= 0) return;
        if (!cam.project(a.x, a.y, a.z, p[0]) || !cam.project(b.x, b.y, b.z, p[1])
                || !cam.project(c.x, c.y, c.z, p[2]) || !cam.project(d.x, d.y, d.z, p[3])) return;
        Quad q = next(kind, (p[0][2] + p[1][2] + p[2][2] + p[3][2]) / 4);
        for (int i = 0; i < 4; i++) {
            q.xy[i * 2] = p[i][0];
            q.xy[i * 2 + 1] = p[i][1];
            q.color[i] = argb;
        }
        q.uv[0] = u0; q.uv[1] = v0; q.uv[2] = u0; q.uv[3] = v1; q.uv[4] = u1; q.uv[5] = v1; q.uv[6] = u1; q.uv[7] = v0;
        wind(q);
    }

    /** Ekran uzayında düz dikdörtgen */
    void rect(float x0, float y0, float x1, float y1, int argb, int kind) {
        quad(x0, y0, x0, y1, x1, y1, x1, y0, argb, argb, argb, argb, kind);
    }

    void quad(float ax, float ay, float bx, float by, float cx, float cy, float dx, float dy, int ca, int cb, int cc, int cd, int kind) {
        Quad q = next(kind, -current.quads.size());
        q.xy[0] = ax; q.xy[1] = ay; q.xy[2] = bx; q.xy[3] = by; q.xy[4] = cx; q.xy[5] = cy; q.xy[6] = dx; q.xy[7] = dy;
        q.color[0] = ca; q.color[1] = cb; q.color[2] = cc; q.color[3] = cd;
        wind(q);
    }

    /** Merkezde verilen renk, kenarda saydam yumuşak ışık halesi (ekleyerek karışır) */
    void glow(float x, float y, float rx, float ry, int argb) {
        if ((argb >>> 24) == 0) return;
        int mid = Ease.argb(Math.round((argb >>> 24) * 0.35f), argb), edge = argb & 0xFFFFFF;
        int n = 20;
        for (int i = 0; i < n; i++) {
            float a = (float) (i * Math.PI * 2 / n), b = (float) ((i + 1) * Math.PI * 2 / n);
            float ca = (float) Math.cos(a), sa = (float) Math.sin(a), cb = (float) Math.cos(b), sb = (float) Math.sin(b);
            float ix = rx * .45f, iy = ry * .45f;
            quad(x, y, x + ca * ix, y + sa * iy, x + cb * ix, y + sb * iy, x, y, argb, mid, mid, argb, ADD);
            quad(x + ca * ix, y + sa * iy, x + ca * rx, y + sa * ry, x + cb * rx, y + sb * ry, x + cb * ix, y + sb * iy, mid, edge, edge, mid, ADD);
        }
    }

    /** İnce ışık halkası */
    void ring(float x, float y, float r, float width, int argb) {
        int n = 40;
        for (int i = 0; i < n; i++) {
            float a = (float) (i * Math.PI * 2 / n), b = (float) ((i + 1) * Math.PI * 2 / n);
            float ca = (float) Math.cos(a), sa = (float) Math.sin(a), cb = (float) Math.cos(b), sb = (float) Math.sin(b);
            quad(x + ca * r, y + sa * r, x + ca * (r + width), y + sa * (r + width), x + cb * (r + width), y + sb * (r + width), x + cb * r, y + sb * r,
                    argb, argb, argb, argb, COLOR);
        }
    }

    /** Nesneler eklenme sırasıyla önce gelsin (arka plan): depth = çok büyük değer kullan. */
    public List<Quad> finish() {
        if (!out.isEmpty()) return out;
        groups.sort(Comparator.comparingDouble((Group g) -> -g.depth));
        for (Group g : groups) {
            g.quads.sort(Comparator.comparingDouble((Quad q) -> -q.depth));
            out.addAll(g.quads);
        }
        return out;
    }
}
