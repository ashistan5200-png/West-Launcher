package dev.west.hud.space;

/** Arka plandaki öteki gökadalar */
final class Galaxy {
    private Galaxy() {}

    /** Çok uzaktaki gökada: eğik bir ışık elipsi, parlak çekirdeği ve iki kolu */
    static void distant(Mesh mesh, float px, float py, float r, float tilt, float roll, int[] hue, float alpha) {
        float c = (float) Math.cos(roll), s = (float) Math.sin(roll);
        for (int k = 0; k < 2; k++) {
            float big = r * (k == 0 ? 1 : .52f);
            int edge = (k == 0 ? hue[1] : Motion.mix(hue[2], 0xFFFFFF, .3f)) & 0xFFFFFF, core = Motion.argb((k == 0 ? .42f : .60f) * alpha, edge);
            int seg = r > 8 ? 20 : 10;
            float ox = 0, oy = 0;
            for (int i = 0; i <= seg; i++) {
                float a = i * 6.28319f / seg, ex = (float) Math.cos(a) * big, ey = (float) Math.sin(a) * big * tilt, nx = px + ex * c - ey * s, ny = py + ex * s + ey * c;
                if (i > 0) mesh.quad(px, py, ox, oy, nx, ny, px, py, core, edge, edge, core, Mesh.ADD);
                ox = nx;
                oy = ny;
            }
        }
        if (r > 4) for (int arm = 0; arm < 2; arm++) {
            float ox = 0, oy = 0;
            for (int i = 0; i <= 12; i++) {
                float t = i / 12f, a = arm * 3.14159f + t * 3.6f, d = r * (.12f + .78f * t), ex = (float) Math.cos(a) * d, ey = (float) Math.sin(a) * d * tilt, nx = px + ex * c - ey * s, ny = py + ex * s + ey * c;
                if (i > 0) mesh.line(ox, oy, nx, ny, r * .11f * (1 - t * .6f), r * .10f * (1 - t * .6f), Motion.argb(.42f * alpha * (1 - t), hue[2]), Motion.argb(.42f * alpha * (1 - t) * .9f, hue[2]), Mesh.ADD);
                ox = nx;
                oy = ny;
            }
        }
        mesh.glow(px, py, r * .30f, r * .24f, Motion.argb(.9f * alpha, 0xFFF4E4));
    }
}
