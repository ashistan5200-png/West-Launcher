package dev.west.hud.space;

import java.util.Random;
import org.joml.Matrix3f;
import org.joml.Vector3f;

/** Ana sayfanın derinliği: ağır ağır yuvarlanarak geçen göktaşları ve ara sıra kayan yıldızlar. */
final class Drift {
    private static final int ROCKS = 13;
    private static Voxels[] models;
    private final float[][] rock = new float[ROCKS][8];
    private final Matrix3f m = new Matrix3f();
    private final Vector3f at = new Vector3f(), d0 = new Vector3f(), d1 = new Vector3f();
    private final float[] p = new float[3], q = new float[3];

    Drift() {
        Random r = new Random(21);
        for (int i = 0; i < ROCKS; i++) {
            float[] k = rock[i];
            boolean front = i < 2;
            // derinlik katmanları: ikisi kameranın dibinde, ötekiler gezegenin üstünde ve ötesinde
            k[2] = front ? 2.6f - i * .8f : -3.5f - 17 * r.nextFloat();
            k[1] = front ? -1.02f + i * 2.35f : -.9f + 6.4f * r.nextFloat();
            k[0] = r.nextFloat() * 40;
            k[3] = (front ? .15f : .10f) + .24f * (float) Math.pow(r.nextFloat(), 2.4f) * (front ? .3f : 1);
            k[4] = .10f + .16f * r.nextFloat();
            k[5] = r.nextFloat() * 6.28f;
            k[6] = .10f + .30f * r.nextFloat();
            k[7] = front ? 5.2f : 9 - k[2] * .62f;
        }
    }

    private static Voxels stone(int seed) {
        int n = 8;
        return new Voxels(n, (x, y, z) -> {
            float a = x - 3.5f, b = (y - 3.5f) * 1.25f, c = (z - 3.5f) * 1.1f, r = (float) Math.sqrt(a * a + b * b + c * c);
            if (r > 2.1f + 2.2f * Voxels.noise(x * .42f, y * .42f, z * .42f, seed)) return 0;
            float t = Voxels.hash(x, y, z, seed);
            return t > .965f ? 0xFF6FE0D0 : t > .93f ? 0xFFE8B45A : Motion.lit(0xFFA39CB8, .82f + .34f * t, .82f + .34f * t, .84f + .34f * t);
        }, seed);
    }

    void draw(Mesh mesh, Voxels.Light light, float clock, float show, boolean low) {
        if (show < .02f) return;
        if (models == null) models = new Voxels[] { stone(3), stone(8), stone(15) };
        for (int i = 0; i < (low ? 6 : ROCKS); i++) {
            float[] k = rock[i];
            float span = k[7] * 2, x = Math.floorMod((int) ((k[0] + clock * k[4]) * 1000), (int) (span * 1000)) / 1000f - k[7];
            at.set(x, k[1] + .12f * Motion.noise(clock * .12f + i * 4, 17) - (1 - show) * 6, k[2]);
            if (!mesh.cam.project(at.x, at.y, at.z, p)) continue;
            float edge = Motion.clamp((k[7] - Math.abs(x)) / 1.2f);
            mesh.object(p[2]);
            models[i % 3].draw(mesh, at, k[3] * Motion.ease(edge), m.rotationX(k[5] + clock * k[6]).rotateY(k[5] * 2 + clock * k[6] * .7f), light, i < 2 ? .8f : 1.15f, 1, 1, 1);
        }
    }

    /** Kayan yıldız: birkaç saniyede bir, gökte kısa bir yay çizer */
    void meteor(Mesh mesh, float clock) {
        float every = 5.4f, n = (float) Math.floor(clock / every), t = clock - n * every, length = .85f;
        int s = (int) n;
        float start = 1 + 2.6f * Voxels.hash(s, 1, 0, 7), u = (t - start) / length;
        if (u <= 0 || u >= 1.25f) return;
        Cam cam = mesh.cam;
        float x = -.9f + 1.5f * Voxels.hash(s, 2, 0, 7), y = .95f - .5f * Voxels.hash(s, 3, 0, 7), dx = .55f + .35f * Voxels.hash(s, 4, 0, 7), dy = -.30f - .25f * Voxels.hash(s, 5, 0, 7);
        float head = Math.min(1, u), tail = Math.max(0, u - .28f), power = Motion.bump(Math.min(1, u / 1.25f));
        float ax = (1 + x + dx * head) * cam.width / 2, ay = (1 - y - dy * head) * cam.height / 2, bx = (1 + x + dx * tail) * cam.width / 2, by = (1 - y - dy * tail) * cam.height / 2, unit = cam.height / 270f;
        mesh.object(8e5f);
        mesh.line(ax, ay, bx, by, 1.5f * unit, 0, Motion.argb(.9f * power, 0xFFF3E0), 0x8FA8FF, Mesh.ADD);
        mesh.glow(ax, ay, 5 * unit, 5 * unit, Motion.argb(.6f * power, 0xFFE2C0));
    }
}
