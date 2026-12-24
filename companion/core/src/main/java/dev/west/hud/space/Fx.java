package dev.west.hud.space;

import java.util.Random;
import org.joml.Matrix3f;
import org.joml.Vector3f;

/** Karakterin ışık izi, savrulan küçük küpler ve kameranın çevresindeki uzay tozu (derinlik ve hız duygusu). */
final class Fx {
    static final int TRAIL = 110, BITS = 420, DUST = 240;
    private static final float BOX = 11;

    private final float[][] trail = new float[TRAIL][5]; // x y z güç yaş
    private int head;
    private float trailClock;

    private static final class Bit {
        float x, y, z, vx, vy, vz, size, life, age = 1e9f, rx, ry, spin, drag;
        int color;
        boolean lamp;
    }

    private final Bit[] bits = new Bit[BITS];
    private int nextBit;
    private final float[][] dust = new float[DUST][6];
    private final Vector3f drift = new Vector3f(), prevEye = new Vector3f(), camVel = new Vector3f();
    private boolean eyeKnown;
    final Random random = new Random(9);
    /** Dünyadaki sahnelerde küpler yere düşüp seker */
    float gravity, floor = -1e9f;

    Fx() {
        for (float[] t : trail) t[4] = 1e9f;
        for (int i = 0; i < BITS; i++) bits[i] = new Bit();
        Random r = new Random(4);
        for (float[] d : dust) {
            d[0] = r.nextFloat() * BOX * 2;
            d[1] = r.nextFloat() * BOX * 2;
            d[2] = r.nextFloat() * BOX * 2;
            d[3] = .006f + .030f * (float) Math.pow(r.nextFloat(), 3);
            d[4] = r.nextFloat() * 6.28f;
            d[5] = r.nextFloat();
        }
    }

    void clear() {
        for (float[] t : trail) t[4] = 1e9f;
        for (Bit b : bits) b.age = 1e9f;
        eyeKnown = false;
    }

    /** İzin ucu; güç 0 ise iz kopar */
    void trail(float x, float y, float z, float power, float dt, Vector3f stream) {
        for (float[] t : trail) {
            t[4] += dt;
            t[0] += stream.x * dt;
            t[1] += stream.y * dt;
            t[2] += stream.z * dt;
        }
        trailClock += dt;
        if (trailClock < 1f / 75) return;
        trailClock = 0;
        head = (head + 1) % TRAIL;
        float[] t = trail[head];
        t[0] = x;
        t[1] = y;
        t[2] = z;
        t[3] = power;
        t[4] = 0;
    }

    void bit(float x, float y, float z, float vx, float vy, float vz, float size, float life, int color, boolean lamp, float drag) {
        Bit b = bits[nextBit];
        nextBit = (nextBit + 1) % BITS;
        b.x = x; b.y = y; b.z = z; b.vx = vx; b.vy = vy; b.vz = vz;
        b.size = size;
        b.life = life;
        b.age = 0;
        b.color = color;
        b.lamp = lamp;
        b.drag = drag;
        b.rx = random.nextFloat() * 6.28f;
        b.ry = random.nextFloat() * 6.28f;
        b.spin = (random.nextFloat() - .5f) * 7;
    }

    float spread() { return random.nextFloat() * 2 - 1; }

    void step(float dt, Vector3f stream) {
        for (Bit b : bits) {
            if (b.age > b.life) continue;
            b.age += dt;
            float k = (float) Math.exp(-b.drag * dt);
            b.vx *= k;
            b.vy *= k;
            b.vz *= k;
            b.vy -= gravity * dt;
            b.x += (b.vx + stream.x) * dt;
            b.y += (b.vy + stream.y) * dt;
            b.z += (b.vz + stream.z) * dt;
            if (b.y < floor + b.size && b.vy < 0) {
                b.y = floor + b.size;
                b.vy *= -.34f;
                b.vx *= .62f;
                b.vz *= .62f;
                b.spin *= .6f;
            }
            b.rx += b.spin * dt * k;
            b.ry += b.spin * dt * .7f;
        }
        drift.add(stream.x * dt, stream.y * dt, stream.z * dt);
    }

    /** Kare başına bir kez: tozun bulanıklığı kameranın hızından gelir */
    void frame(Cam cam, float dt) {
        if (!eyeKnown || dt <= 0) camVel.zero();
        else camVel.set(cam.eye).sub(prevEye).div(Math.max(dt, 1e-3f));
        prevEye.set(cam.eye);
        eyeKnown = true;
    }

    void drawTrail(Mesh mesh, float scale, float life, int hot, int cool) {
        float[] a = new float[3], b = new float[3];
        Cam cam = mesh.cam;
        boolean open = false;
        float ox = 0, oy = 0, ow = 0, nx = 0, ny = 0, oa = 0, ok = 0;
        for (int i = 0; i < TRAIL; i++) {
            float[] t = trail[Math.floorMod(head - i, TRAIL)];
            float k = t[4] / life, power = t[3] * (1 - Motion.clamp(k));
            if (power <= .01f || !cam.project(t[0], t[1], t[2], a)) { open = false; if (t[4] > life) break; continue; }
            float w = scale * cam.scaleAt(a[2]) * .30f * (.15f + .85f * (1 - k)) * Math.min(1, t[3] * 1.5f);
            if (open) {
                float dx = a[0] - ox, dy = a[1] - oy, l = (float) Math.sqrt(dx * dx + dy * dy);
                if (l > .6f) {
                    float mx = -dy / l, my = dx / l;
                    if (nx == 0 && ny == 0) { nx = mx; ny = my; }
                    if (mx * nx + my * ny < 0) { mx = -mx; my = -my; }
                    // önceki kesitin yönüyle yumuşat: keskin dönüşte iz kırılmasın
                    float sx = nx * .5f + mx * .5f, sy = ny * .5f + my * .5f, sl = (float) Math.sqrt(sx * sx + sy * sy) + 1e-5f;
                    sx /= sl;
                    sy /= sl;
                    strip(mesh, ox, oy, nx, ny, ow, ok, oa, a[0], a[1], sx, sy, w, k, power, hot, cool);
                    nx = sx;
                    ny = sy;
                } else continue;
            }
            ox = a[0];
            oy = a[1];
            ow = w;
            oa = power;
            ok = k;
            open = true;
        }
    }

    private static void strip(Mesh mesh, float ax, float ay, float anx, float any, float aw, float ak, float aa, float bx, float by, float bnx, float bny, float bw, float bk, float ba, int hot, int cool) {
        int ca = Motion.mix(hot, cool, ak * 1.6f), cb = Motion.mix(hot, cool, bk * 1.6f);
        int A = Motion.argb(aa * .62f, ca), B = Motion.argb(ba * .62f, cb), a0 = ca & 0xFFFFFF, b0 = cb & 0xFFFFFF;
        for (int s = -1; s <= 1; s += 2) {
            mesh.quad(ax, ay, ax + anx * aw * s, ay + any * aw * s, bx + bnx * bw * s, by + bny * bw * s, bx, by, A, a0, b0, B, Mesh.ADD);
            float t = .3f;
            mesh.quad(ax, ay, ax + anx * aw * t * s, ay + any * aw * t * s, bx + bnx * bw * t * s, by + bny * bw * t * s, bx, by, A, a0, b0, B, Mesh.ADD);
        }
    }

    void drawBits(Mesh mesh, Voxels.Light light, float glow) {
        Matrix3f m = new Matrix3f();
        float[] p = new float[3];
        for (Bit b : bits) {
            if (b.age >= b.life) continue;
            if (!mesh.cam.project(b.x, b.y, b.z, p)) continue;
            // merceğe çok yaklaşan küp ekranı kaplamadan küçülür
            float k = b.age / b.life, s = b.size * Math.min(1, b.age * 14) * (1 - k * k * k) * Motion.ease((p[2] - .35f) / 2.2f);
            if (s < 1e-4f) continue;
            mesh.object(p[2]);
            int c = b.lamp ? Motion.mix(b.color, 0xFFFF7A3C, k * 1.2f) : b.color;
            if (b.lamp && glow > 0) {
                float r = s * mesh.cam.scaleAt(p[2]) * 5;
                mesh.glow(p[0], p[1], r, r, Motion.argb(.34f * glow * (1 - k), c));
            }
            Voxels.cube(mesh, b.x, b.y, b.z, s, m.rotationY(b.ry).rotateX(b.rx), light, c, b.lamp);
        }
    }

    void drawDust(Mesh mesh, Voxels.Light light, Vector3f stream, float amount, boolean low, float clock) {
        Cam cam = mesh.cam;
        Matrix3f m = new Matrix3f();
        float[] p = new float[3], q = new float[3];
        float vx = stream.x - camVel.x, vy = stream.y - camVel.y, vz = stream.z - camVel.z, speed = (float) Math.sqrt(vx * vx + vy * vy + vz * vz);
        float shutter = .022f;
        for (int i = 0; i < (low ? DUST / 3 : DUST); i++) {
            float[] d = dust[i];
            float x = wrap(d[0] + drift.x - cam.eye.x), y = wrap(d[1] + drift.y - cam.eye.y), z = wrap(d[2] + drift.z - cam.eye.z);
            float dist = (float) Math.sqrt(x * x + y * y + z * z);
            float fade = Motion.clamp((BOX - dist) / 4) * Motion.clamp((dist - 1.1f) / 1.2f) * amount;
            if (fade < .02f || !cam.project(x + cam.eye.x, y + cam.eye.y, z + cam.eye.z, p)) continue;
            float px = d[3] * cam.scaleAt(p[2]);
            int col = d[5] > .8f ? 0xFFC79A : 0xC9CBF5;
            if (speed > 1.6f && cam.project(x + cam.eye.x - vx * shutter, y + cam.eye.y - vy * shutter, z + cam.eye.z - vz * shutter, q)) {
                mesh.object(p[2]);
                mesh.line(p[0], p[1], q[0], q[1], px * 1.5f, px * .7f, Motion.argb(fade * .8f, col), Motion.argb(0, col), Mesh.COLOR);
            } else if (px > 1.3f) {
                mesh.object(p[2]);
                Voxels.cube(mesh, x + cam.eye.x, y + cam.eye.y, z + cam.eye.z, d[3], m.rotationY(d[4] + clock * .4f).rotateX(d[4] * 2 + clock * .27f), light, Motion.argb(fade, col), false);
            } else {
                mesh.object(p[2]);
                mesh.rect(p[0] - px, p[1] - px, p[0] + px, p[1] + px, Motion.argb(fade * .7f, col), Mesh.COLOR);
            }
        }
    }

    private static float wrap(float a) {
        float s = BOX * 2;
        a %= s;
        return a > BOX ? a - s : a < -BOX ? a + s : a;
    }
}
