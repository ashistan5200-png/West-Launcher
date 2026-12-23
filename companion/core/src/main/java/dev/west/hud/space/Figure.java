package dev.west.hud.space;

import org.joml.Matrix4f;
import org.joml.Vector3f;

/**
 * Oyuncunun kendi skiniyle, dirsekleri, dizleri ve beli bükülen 3B modeli. 1 birim = 16 skin pikseli; +z'ye bakar.
 * Kollar ve bacaklar ortadan ikiye bölünür, kesit ortak bir gönye halkasında buluşur: bükülünce aralanma ya da
 * üst üste binme olmaz.
 */
final class Figure {
    /** Ağırlık merkezi: kök dönüşlerin ekseni (ayaktan piksel) */
    static final float CENTER = 14;
    private static final float U = 1f / 16;

    private static final class Part {
        /** Üst ve alt halkanın köşeleri: (-x,+z) (+x,+z) (+x,-z) (-x,-z); sonra katmanlı hâlleri */
        final Vector3f[] v = new Vector3f[16];
        final Vector3f center = new Vector3f();
        final Vector3f[] normal = new Vector3f[6];
        final float[] plane = new float[6];
        float w, h, d, u0, v0, u1, v1, texH, texFrom;
        boolean top, bottom;
        boolean done;

        Part() {
            for (int i = 0; i < 16; i++) v[i] = new Vector3f();
            for (int i = 0; i < 6; i++) normal[i] = new Vector3f();
        }
    }

    /** Yüzlerin köşeleri (üst halka 0–3, alt halka 4–7): ön, arka, sağ (-x), sol (+x), üst, alt */
    private static final int[][] FACES = { { 0, 4, 5, 1 }, { 2, 6, 7, 3 }, { 3, 7, 4, 0 }, { 1, 5, 6, 2 }, { 3, 0, 1, 2 }, { 4, 7, 6, 5 } };

    /** Kamera başın içine girerken beden silinir */
    float alpha = 1;

    private final Part[] parts = new Part[11];
    private final Matrix4f chest = new Matrix4f(), upper = new Matrix4f();
    private final float[] buf = new float[12];

    /** Omuz ve ayakların dünyadaki yeri (iz ve parıltı için) */
    final Vector3f feet = new Vector3f(), middle = new Vector3f(), rightHand = new Vector3f(), leftHand = new Vector3f();
    private final Matrix4f body = new Matrix4f(), still = new Matrix4f(), inverse = new Matrix4f();
    private final Vector3f reach = new Vector3f(), pole = new Vector3f(), bone = new Vector3f(), ax = new Vector3f(), az = new Vector3f();
    private float bend;

    Figure() {
        for (int i = 0; i < parts.length; i++) parts[i] = new Part();
    }

    private static void ring(Matrix4f m, Part p, int at, float cx, float y, float hw, float hd, float tilt, float grow, boolean cap) {
        for (int layer = 0; layer < 2; layer++) {
            float g = layer == 0 ? 0 : grow, yy = y + (cap ? (at == 0 ? g : -g) : 0);
            for (int i = 0; i < 4; i++) {
                float x = i == 1 || i == 2 ? hw + g : -hw - g, z = i < 2 ? hd + g : -hd - g;
                m.transformPosition(p.v[layer * 8 + at + i].set((cx + x) * U, (yy - z * tilt) * U, z * U));
            }
        }
    }

    private static void texture(Part p, float w, float h, float d, float u0, float v0, float u1, float v1, float texFrom, float texH, boolean top, boolean bottom) {
        p.w = w; p.h = h; p.d = d; p.u0 = u0; p.v0 = v0; p.u1 = u1; p.v1 = v1; p.texFrom = texFrom; p.texH = texH; p.top = top; p.bottom = bottom;
    }

    /**
     * Ters kinematik: el ya da ayağın yerinden omuz/kalça yönünü ve dirsek/diz bükümünü bulur; {@link #upper} üst parçanın
     * matrisi, {@link #bend} büküm olur. Dirsek kolun duruşuna göre doğal yana bakar: kol inikken arkaya, öndeyken aşağıya,
     * kalkıkken öne; open onu dışa açar.
     * @param s dışa bakan yön (-1 sağ, 1 sol), a ve b üst ve alt parçanın boyu
     */
    private void solve(Matrix4f base, float px, float py, float s, float a, float b, float open, boolean arm) {
        float len = reach.length();
        if (len < 1e-3f) { reach.set(0, -1, 0); len = 1; }
        reach.div(len);
        float least = (float) Math.sqrt(a * a + b * b + 2 * a * b * Math.cos(2.3f));
        // kısa mesafeler sertçe kesilmez, en kısa boya yumuşakça oturur
        float soft = len < least + 1.5f ? least + 1.5f * (float) Math.exp((len - least - 1.5f) / 1.5f) : len;
        float l = Math.min(soft, a + b - .02f), side = reach.x * reach.x;
        double o = Motion.clamp(open) * Math.PI / 2;
        float co = (float) Math.cos(o), so = (float) Math.sin(o);
        if (arm) pole.set(so * s, co * (-reach.z - .5f * side), co * (reach.y - .5f * side));
        else pole.set(so * s, co * reach.z, co * (-reach.y + .4f * side));
        pole.fma(-pole.dot(reach), reach);
        if (pole.lengthSquared() < 1e-6f) pole.set(0, arm ? -1 : 0, arm ? 0 : 1).fma(-reach.z, reach);
        pole.normalize();
        float cos = Motion.clamp((a * a + l * l - b * b) / (2 * a * l), -1, 1), sin = (float) Math.sqrt(1 - cos * cos);
        bone.set(reach).mul(cos).fma(sin, pole);
        // üst parça -y boyunca uzanır; alt parça kolda +z'ye, bacakta -z'ye katlanır
        az.set(pole).mul(arm ? -1 : 1);
        az.fma(-az.dot(bone), bone).normalize();
        bone.negate().cross(az, ax);
        bend = (float) (Math.PI - Math.acos(Motion.clamp((a * a + b * b - l * l) / (2 * a * b), -1, 1)));
        if (arm) bend = -bend;
        turn.set(ax.x, ax.y, ax.z, 0, bone.x, bone.y, bone.z, 0, az.x, az.y, az.z, 0, 0, 0, 0, 1);
        upper.set(base).translate(px * U, py * U, 0).mul(turn).translate(-px * U, -py * U, 0);
    }

    private final Matrix4f turn = new Matrix4f();

    private void limb(int at, float cx, float top, float w, float u0, float v0, float u1, float v1) {
        float tilt = (float) Math.tan(Motion.clamp(bend / 2, -1.12f, 1.12f)), mid = top - 6;
        Part a = parts[at], b = parts[at + 1];
        ring(upper, a, 0, cx, top, w / 2, 2, 0, .25f, true);
        ring(upper, a, 4, cx, mid, w / 2, 2, tilt, .25f, false);
        for (int i = 0; i < 4; i++) {
            b.v[i].set(a.v[4 + i]);
            b.v[8 + i].set(a.v[12 + i]);
        }
        upper.translate(0, mid * U, 0).rotateX(bend).translate(0, -mid * U, 0);
        ring(upper, b, 4, cx, mid - 6, w / 2, 2, 0, .25f, true);
        texture(a, w, 12, 4, u0, v0, u1, v1, 0, 6, true, false);
        texture(b, w, 12, 4, u0, v0, u1, v1, 6, 6, false, true);
    }

    private void arm(int at, float s, float[] p, int hand, float w, float u0, float v0, float u1, float v1, Vector3f tip) {
        reach.set(s * p[hand], p[hand + 1], p[hand + 2]);
        solve(chest, s * 5, 22, s, 4, 6, p[hand + 3], true);
        limb(at, s * (4 + w / 2), 24, w, u0, v0, u1, v1);
        upper.transformPosition(tip.set(s * (4 + w / 2) * U, 11.5f * U, 0));
    }

    private void leg(int at, float s, float[] p, int foot, boolean planted, float u0, float v0, float u1, float v1) {
        reach.set(s * p[foot], p[foot + 1], p[foot + 2]);
        if (planted) {
            // ayak yere bağlı: gövde eğilse de yerinden oynamaz
            still.transformPosition(reach.add(s * 2, 12, 0).mul(U));
            inverse.transformPosition(reach).mul(16).sub(s * 2, 12, 0);
        }
        solve(body, s * 2, 12, s, 6, 6, p[foot + 3], false);
        limb(at, s * 2, 12, 4, u0, v0, u1, v1);
    }

    /** Pozdan ({@link Clip} kanalları) köşeleri hesaplar; root: ayakları orijinde olan modelin dünya matrisi. planted: ayaklar yere sabit */
    void update(Matrix4f root, float[] a, boolean slim, boolean planted) {
        still.set(root).translate(a[Clip.BX] * U, a[Clip.BY] * U, a[Clip.BZ] * U);
        body.set(still).translate(0, CENTER * U, 0).rotateY(a[Clip.TY]).rotateX(a[Clip.TX]).rotateZ(a[Clip.TZ]).translate(0, -CENTER * U, 0);
        if (planted) body.invert(inverse);
        chest.set(body).translate(0, 18 * U, 0).rotateZ(a[Clip.WZ]).rotateY(a[Clip.WY]).rotateX(a[Clip.WX]).translate(0, -18 * U, 0);
        // gövde: göğüs ve kalça, belde ortak halka
        Part up = parts[0], low = parts[1];
        ring(chest, up, 0, 0, 24, 4, 2, 0, .25f, true);
        ring(chest, up, 4, 0, 18, 4, 2, 0, .25f, false);
        ring(body, low, 0, 0, 18, 4, 2, 0, .25f, false);
        ring(body, low, 4, 0, 12, 4, 2, 0, .25f, true);
        for (int l = 0; l < 16; l += 8)
            for (int i = 0; i < 4; i++) {
                up.v[l + 4 + i].lerp(low.v[l + i], .5f);
                low.v[l + i].set(up.v[l + 4 + i]);
            }
        texture(up, 8, 12, 4, 16, 16, 16, 32, 0, 6, true, false);
        texture(low, 8, 12, 4, 16, 16, 16, 32, 6, 6, false, true);
        upper.set(chest).translate(0, 24 * U, 0).rotateZ(a[Clip.HZ]).rotateY(a[Clip.HY]).rotateX(a[Clip.HX]).translate(0, -24 * U, 0);
        ring(upper, parts[2], 0, 0, 32, 4, 4, 0, .5f, true);
        ring(upper, parts[2], 4, 0, 24, 4, 4, 0, .5f, true);
        texture(parts[2], 8, 8, 8, 0, 0, 32, 0, 0, 8, true, true);
        float w = slim ? 3 : 4;
        arm(3, -1, a, Clip.RH, w, 40, 16, 40, 32, rightHand);
        arm(5, 1, a, Clip.LH, w, 32, 48, 48, 48, leftHand);
        leg(7, -1, a, Clip.RF, planted, 0, 16, 0, 32);
        leg(9, 1, a, Clip.LF, planted, 16, 48, 0, 48);
        for (Part p : parts) {
            p.center.zero();
            for (int i = 0; i < 8; i++) p.center.add(p.v[i]);
            p.center.div(8);
            for (int f = 0; f < 6; f++) {
                int[] c = FACES[f];
                Vector3f n = p.normal[f], A = p.v[c[0]], B = p.v[c[1]], C = p.v[c[2]], D = p.v[c[3]];
                float x1 = C.x - A.x, y1 = C.y - A.y, z1 = C.z - A.z, x2 = D.x - B.x, y2 = D.y - B.y, z2 = D.z - B.z;
                n.set(y1 * z2 - z1 * y2, z1 * x2 - x1 * z2, x1 * y2 - y1 * x2);
                if (n.lengthSquared() > 1e-12f) n.normalize();
                p.plane[f] = n.x * (A.x + B.x + C.x + D.x) / 4 + n.y * (A.y + B.y + C.y + D.y) / 4 + n.z * (A.z + B.z + C.z + D.z) / 4;
            }
        }
        feet.set(parts[8].center).lerp(parts[10].center, .5f);
        middle.set(parts[1].center);
    }

    /** Bedenin en alçak noktası (yere bastırmak için) */
    float lowest() {
        float y = Float.MAX_VALUE;
        for (Part p : parts) for (int i = 0; i < 8; i++) y = Math.min(y, p.v[i].y);
        return y;
    }

    /** a parçası b'yi örtebilir mi: aralarındaki en iyi ayırıcı düzleme göre göz hangi tarafta */
    private static boolean covers(Part a, Part b, Vector3f eye) {
        float best = -1e9f;
        boolean aFront = false;
        for (int pass = 0; pass < 2; pass++) {
            Part o = pass == 0 ? a : b, q = pass == 0 ? b : a;
            for (int f = 0; f < 6; f++) {
                Vector3f n = o.normal[f];
                float gap = Float.MAX_VALUE;
                for (int i = 0; i < 8; i++) gap = Math.min(gap, n.dot(q.v[i]) - o.plane[f]);
                if (gap <= best) continue;
                best = gap;
                boolean eyeOut = n.dot(eye) - o.plane[f] > 0;
                aFront = (pass == 0) != eyeOut;
            }
        }
        return aFront;
    }

    /**
     * @param heat 0–1: beden kor gibi parlar (atmosfere giriş, küplerden oluşma)
     */
    void draw(Mesh mesh, Voxels.Light light, float dim, float heat, int heatColor) {
        Cam cam = mesh.cam;
        for (Part p : parts) p.done = false;
        for (int n = 0; n < parts.length; n++) {
            // önünde çizilmemiş parça kalmayan (hiçbirini örtmeyen değil, hiçbiri tarafından arkada bırakılmayan) en uzaktaki
            Part pick = null, far = null;
            float pd = -1, fd = -1;
            for (Part p : parts) {
                if (p.done) continue;
                float d = cam.depthOf(p.center);
                if (d > fd) { fd = d; far = p; }
                boolean free = true;
                for (Part q : parts) if (q != p && !q.done && covers(p, q, cam.eye)) { free = false; break; }
                if (free && d > pd) { pd = d; pick = p; }
            }
            if (pick == null) pick = far;
            if (pick == null) return;
            pick.done = true;
            part(mesh, pick, light, dim, heat, heatColor);
        }
    }

    private void part(Mesh mesh, Part p, Voxels.Light light, float dim, float heat, int heatColor) {
        Vector3f eye = mesh.cam.eye;
        rimColor = light.rimColor;
        for (int layer = 0; layer < 2; layer++) {
            for (int f = 0; f < 6; f++) {
                if (f == 4 && !p.top || f == 5 && !p.bottom) continue;
                Vector3f n = p.normal[f];
                int[] c = FACES[f];
                Vector3f A = p.v[layer * 8 + c[0]], B = p.v[layer * 8 + c[1]], C = p.v[layer * 8 + c[2]], D = p.v[layer * 8 + c[3]];
                if (n.dot(eye.x - A.x, eye.y - A.y, eye.z - A.z) <= 0 && n.dot(eye.x - C.x, eye.y - C.y, eye.z - C.z) <= 0) continue;
                float u = layer == 0 ? p.u0 : p.u1, v = layer == 0 ? p.v0 : p.v1, tu, tv, tw, th;
                switch (f) {
                    case 0 -> { tu = u + p.d; tv = v + p.d + p.texFrom; tw = p.w; th = p.texH; }
                    case 1 -> { tu = u + p.d + p.w + p.d; tv = v + p.d + p.texFrom; tw = p.w; th = p.texH; }
                    case 2 -> { tu = u; tv = v + p.d + p.texFrom; tw = p.d; th = p.texH; }
                    case 3 -> { tu = u + p.d + p.w; tv = v + p.d + p.texFrom; tw = p.d; th = p.texH; }
                    case 4 -> { tu = u + p.d; tv = v; tw = p.w; th = p.d; }
                    default -> { tu = u + p.d + p.w; tv = v; tw = p.w; th = p.d; }
                }
                float key = Math.max(0, n.dot(light.key)) * light.keyPower, fill = Math.max(0, n.dot(light.fill)) * light.fillPower;
                float r = (light.ambient * .92f + key + fill * .92f) * dim, g = (light.ambient * .92f + key * .95f + fill * .94f) * dim, b = (light.ambient * 1.18f + key * .86f + fill * 1.08f) * dim;
                int tint = Motion.lit(Motion.argb(alpha, 0xFFFFFF), r, g, b);
                // yakın çekimde doku kaymasın diye yüz parçalara bölünür (GUI'de perspektif düzeltmesi yok)
                int nx = tw >= 8 ? 4 : 2, ny = th >= 6 ? 3 : 2;
                cells(mesh, A, B, C, D, nx, ny, tint, Mesh.SKIN, tu / 64, tv / 64, tw / 64, th / 64);
                if (light.rimPower > .01f && layer == 0) {
                    // sıyırarak görünen ve arkadaki güneşe bakan yüzler parlar
                    float gx = eye.x - p.center.x, gy = eye.y - p.center.y, gz = eye.z - p.center.z, graze = 1 - Math.max(0, n.dot(gx, gy, gz)) / (float) Math.sqrt(gx * gx + gy * gy + gz * gz);
                    float rim = light.rimPower * (float) Math.pow(graze, 1.3) * Math.max(0, n.dot(light.rim) + .12f);
                    if (rim > .01f) cells(mesh, A, B, C, D, 1, 1, Motion.argb(Math.min(.8f, rim), light.rimColor), Mesh.COLOR, 0, 0, 0, 0);
                    // öne bakan yüzün güneş tarafındaki kenarında ince ışık
                    edge.set(A).sub(D).normalize();
                    float s = edge.dot(light.rim) * light.rimPower;
                    if (s > .05f) rim(mesh, A, B, C, D, .17f, s);
                    else if (s < -.05f) rim(mesh, D, C, B, A, .17f, -s);
                }
                if (heat > .01f && layer == 0) cells(mesh, A, B, C, D, 1, 1, Motion.argb(heat, heatColor), Mesh.COLOR, 0, 0, 0, 0);
            }
        }
    }

    private final Vector3f edge = new Vector3f();

    private void rim(Mesh mesh, Vector3f A, Vector3f B, Vector3f C, Vector3f D, float wide, float power) {
        at(A, B, C, D, 0, 0, 0);
        at(A, B, C, D, 0, 1, 3);
        at(A, B, C, D, wide, 1, 6);
        at(A, B, C, D, wide, 0, 9);
        mesh.fade(buf, Motion.argb(Math.min(.85f, power), rimColor), rimColor & 0xFFFFFF);
    }

    private int rimColor;

    private void cells(Mesh mesh, Vector3f A, Vector3f B, Vector3f C, Vector3f D, int nx, int ny, int argb, int kind, float u, float v, float w, float h) {
        for (int j = 0; j < ny; j++)
            for (int i = 0; i < nx; i++) {
                float x0 = i / (float) nx, x1 = (i + 1) / (float) nx, y0 = j / (float) ny, y1 = (j + 1) / (float) ny;
                at(A, B, C, D, x0, y0, 0);
                at(A, B, C, D, x0, y1, 3);
                at(A, B, C, D, x1, y1, 6);
                at(A, B, C, D, x1, y0, 9);
                mesh.face(buf, argb, kind, u + w * x0, v + h * y0, u + w * x1, v + h * y1);
            }
    }

    private void at(Vector3f A, Vector3f B, Vector3f C, Vector3f D, float x, float y, int o) {
        float a = (1 - x) * (1 - y), b = (1 - x) * y, c = x * y, d = x * (1 - y);
        buf[o] = A.x * a + B.x * b + C.x * c + D.x * d;
        buf[o + 1] = A.y * a + B.y * b + C.y * c + D.y * d;
        buf[o + 2] = A.z * a + B.z * b + C.z * c + D.z * d;
    }
}
