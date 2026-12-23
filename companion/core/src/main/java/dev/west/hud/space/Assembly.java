package dev.west.hud.space;

import java.util.ArrayList;
import java.util.List;
import java.util.Random;
import org.joml.Matrix4f;
import org.joml.Vector3f;

/** Gökten inen parlayan küplerin oyuncunun bedenini oluşturması (koordinatlar oyuncunun ayaklarına göre). */
public final class Assembly {
    /** Bu andan sonra gerçek oyuncu modeli görünür */
    public static final float DONE = 3.35f;

    private record Cube(Vector3f home, Vector3f from, float u, float v, float light, float start) {}

    private final List<Cube> cubes = new ArrayList<>();
    private final Cam cam = new Cam();
    private final Mesh meshA = new Mesh(), meshB = new Mesh();
    private boolean flip;

    public void build(float yaw, boolean slim) {
        cubes.clear();
        Figure.Pose pose = new Figure.Pose();
        Figure.stand(pose);
        Matrix4f root = new Matrix4f().rotateY((float) Math.toRadians(-yaw)).scale(.9375f);
        Random r = new Random(11);
        Figure.texels(root, pose, slim, (p, u, v, light) -> {
            float height = Math.min(1, p.y / 2f);
            Vector3f from = new Vector3f((r.nextFloat() - .5f) * 5, 7 + r.nextFloat() * 6, (r.nextFloat() - .5f) * 5).add(p);
            cubes.add(new Cube(p, from, u, v, light, 1.1f + height * 1.25f + r.nextFloat() * .3f));
        });
    }

    public Mesh frame(int w, int h, float time, float ex, float ey, float ez, float yaw, float pitch, float fov) {
        double yr = Math.toRadians(yaw), pr = Math.toRadians(pitch);
        cam.eye.set(ex, ey, ez);
        cam.target.set(ex - (float) (Math.sin(yr) * Math.cos(pr)), ey - (float) Math.sin(pr), ez + (float) (Math.cos(yr) * Math.cos(pr)));
        cam.fov = fov;
        cam.prepare(w, h);
        flip = !flip;
        Mesh mesh = flip ? meshA : meshB;
        mesh.begin(cam);
        float[] s = new float[3];
        if (time < DONE) {
            mesh.object(1);
            Vector3f p = new Vector3f();
            int i = 0;
            for (Cube c : cubes) {
                float k = Ease.clamp((time - c.start) / .75f);
                i++;
                if (k <= 0) continue;
                float e = Ease.outCubic(k);
                p.set(c.from).lerp(c.home, e);
                float half = (1f / 34f) * (1 + (1 - k) * 1.4f);
                float hot = 1 - Ease.clamp((time - c.start - .6f) / .5f);
                Shapes.box(mesh, p, half, half, half, null, Ease.shade(0xFFFFFFFF, c.light * (1 + hot * .6f)), Mesh.SKIN, c.u, c.v, null);
                if (hot > 0 && i % 9 == 0 && cam.project(p.x, p.y, p.z, s)) {
                    float r = .22f * cam.scaleAt(s[2]);
                    mesh.glow(s[0], s[1], r, r, Ease.argb(Math.round(130 * hot), 0xBFE4FF));
                }
            }
        }
        // bedenin tamamlandığı anda parlama
        float burst = 1 - Math.abs(time - DONE) / .35f;
        if (burst > 0 && cam.project(0, 1, 0, s)) {
            float r = 1.7f * cam.scaleAt(s[2]);
            mesh.object(0);
            mesh.glow(s[0], s[1], r, r * 1.3f, Ease.argb(Math.round(210 * burst), 0xFFF2D8));
            mesh.ring(s[0], s[1], r * (1.6f - burst), 1.2f, Ease.argb(Math.round(200 * burst), 0xFFFFFF));
        }
        return mesh;
    }
}
