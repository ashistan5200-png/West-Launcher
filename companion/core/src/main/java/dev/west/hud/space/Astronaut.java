package dev.west.hud.space;

import static dev.west.hud.space.Figure.*;

import org.joml.Matrix4f;
import org.joml.Quaternionf;
import org.joml.Vector3f;

/**
 * Uzaydaki karakterin oyunculuğu. Konum hazır yollardan gelir; beden onu yaylarla izler: önce baş, sonra gövde, kollar,
 * en son dirsek ve dizler yerine oturur. Hız değişince uzuvlar geride kalır, durunca öne savrulur.
 */
final class Astronaut {
    /** Eklemlerin hedefe yaklaşma hızı: gövdeden uca doğru yavaşlar (örtüşen hareket) */
    private static final float[] OMEGA = { 15, 13, 13, 17, 15, 15, 14, 13, 14, 10.5f, 13, 12, 13, 10, 13, 12, 10, 12, 11, 9.2f };

    enum Act { NONE, WAVE, LOUNGE, FLIP }

    final Vector3f pos = new Vector3f(), vel = new Vector3f();
    /** Bedenin bakacağı yön (yatay dönüş) ve başın bakacağı nokta */
    final Vector3f face = new Vector3f(0, 0, 1), gaze = new Vector3f(0, 0, 10);
    float scale = 1, clock;
    /** 0 süzülme … 1 tam uçuş duruşu */
    float fly;
    float lean, bank;

    final Motion.Turn turn = new Motion.Turn();
    final Figure figure = new Figure();
    private final Motion.Smooth[] joint = new Motion.Smooth[JOINTS];
    private final Motion.Spring[] drag = new Motion.Spring[JOINTS];
    private final float[] goal = new float[JOINTS], out = new float[JOINTS];
    private final Vector3f slowVel = new Vector3f(), local = new Vector3f(), spin = new Vector3f(), prev = new Vector3f(), dir = new Vector3f(0, 1, 0);
    private boolean known;
    private final Quaternionf hover = new Quaternionf(), flight = new Quaternionf(), inv = new Quaternionf();
    private final Matrix4f root = new Matrix4f();
    private final Motion.Smooth headYaw = new Motion.Smooth(), headPitch = new Motion.Smooth();

    // uçuş
    private final Vector3f p0 = new Vector3f(), v0 = new Vector3f(), coil = new Vector3f(), bulge = new Vector3f();
    private float t = 1e9f, wind, length;
    private float roll, flips;

    private Act act = Act.NONE;
    private float actTime;

    Astronaut() {
        for (int i = 0; i < JOINTS; i++) {
            joint[i] = new Motion.Smooth(FLOAT[i]);
            drag[i] = new Motion.Spring();
        }
    }

    void place(Vector3f p) {
        pos.set(p);
        vel.zero();
        slowVel.zero();
        known = false;
        t = 1e9f;
    }

    /**
     * Yeni bir yere uç. Önce hareketin tersine çekilip kurulur (wind sn), sonra fırlar ve hedefte frenler.
     * @param rolls gövde ekseni çevresinde tam tur, flips: takla (eksi: geriye)
     */
    void flyTo(Vector3f target, float wind, float length, Vector3f bulge, float rolls, float flips) {
        p0.set(pos);
        v0.set(vel);
        coil.set(target).sub(pos);
        float d = coil.length();
        coil.mul(d < 1e-3f ? 0 : -Math.min(.34f * scale, d * .12f) / d).add(pos);
        this.bulge.set(bulge);
        this.wind = wind;
        this.length = length;
        this.roll = rolls;
        this.flips = flips;
        t = 0;
        act = Act.NONE;
    }

    boolean flying() { return t < wind + length; }

    /** Fırlama anından bu yana geçen süre (kurulurken eksi) */
    float sinceKick() { return t - wind; }

    float flightTime() { return t; }

    /** Yolun ne kadarı bitti */
    float progress() { return Motion.span(t, wind, length); }

    void act(Act a) {
        if (flying()) return;
        act = a;
        actTime = 0;
    }

    Act act() { return act; }

    void poke(float dx) { turn.w.y += dx; }

    private float actLength() {
        return switch (act) { case WAVE -> 2.7f; case LOUNGE -> 7.5f; case FLIP -> 2.1f; default -> 0; };
    }

    /** @param target hedefin şu anki yeri (yavaşça kayabilir) */
    void step(float h, Vector3f target) {
        clock += h;
        t += h;
        prev.set(pos);
        float gone = t - wind;
        if (gone < 0) pos.set(Motion.quintic(p0.x, v0.x, coil.x, wind, t), Motion.quintic(p0.y, v0.y, coil.y, wind, t), Motion.quintic(p0.z, v0.z, coil.z, wind, t));
        else if (gone < length) {
            Vector3f s = wind > 0 ? coil : p0;
            float k = wind > 0 ? 0 : 1, b = Motion.bump(gone / length);
            pos.set(Motion.quintic(s.x, v0.x * k, target.x, length, gone) + bulge.x * b,
                    Motion.quintic(s.y, v0.y * k, target.y, length, gone) + bulge.y * b,
                    Motion.quintic(s.z, v0.z * k, target.z, length, gone) + bulge.z * b);
        } else pos.set(target);
        if (known) vel.set(pos).sub(prev).div(h);
        known = true;

        float speed = vel.length(), rel = speed / scale;
        float wantFly = Motion.ease((rel - 1.1f) / 3.4f);
        if (gone < 0) wantFly = 0;
        fly = Motion.follow(fly, Math.max(wantFly, lean), 11, h);
        if (speed > .15f * scale) dir.lerp(local.set(vel).div(speed), 1 - (float) Math.exp(-12 * h)).normalize();
        orientation(h, gone);
        pose(h, gone);
    }

    /** Sürekli uçuşta (yükleme) gidilen yön dışarıdan verilir */
    void heading(Vector3f d, float amount, float h) {
        lean = amount;
        if (amount > .01f) dir.lerp(d, 1 - (float) Math.exp(-15.3f * amount * h)).normalize();
    }

    private void orientation(float h, float gone) {
        float yaw = (float) Math.atan2(face.x, face.z), n = .5f + .5f * (1 - fly);
        hover.identity().rotateY(yaw + .16f * n * Motion.noise(clock * .19f, 3))
                .rotateX(-face.y * .8f + .10f * n * Motion.noise(clock * .23f, 4) + (act == Act.LOUNGE ? -.62f * envelope(.9f, 1.1f) : 0))
                .rotateZ(.13f * n * Motion.noise(clock * .17f, 5) - .05f);
        // baş gidilen yöne, göğüs aşağıya (dikey uçuşta bakılan yöne)
        Vector3f y = dir, z = local.set(face.x * .75f, -1, face.z * .75f);
        z.fma(-z.dot(y), y);
        if (z.lengthSquared() < 1e-4f) z.set(face);
        z.normalize();
        Vector3f x = y.cross(z, new Vector3f());
        flight.setFromNormalized(new org.joml.Matrix3f(x, y, z)).rotateY(bank);
        hover.slerp(flight, fly);
        float k = Motion.ease(Motion.span(gone, length * .08f, length * .72f));
        if (flying() && gone > 0) hover.rotateY(roll * 6.28319f * k).rotateX(flips * 6.28319f * k);
        if (act == Act.FLIP) hover.rotateX(-6.28319f * Motion.ease(Motion.span(actTime, .30f, 1.25f)) + .22f * Motion.bump(Motion.span(actTime, 0, .5f)));
        turn.step(hover, 1.75f + 1.1f * fly, .72f, h);
    }

    private float envelope(float in, float out) {
        return Motion.ease(actTime / in) * Motion.ease((actLength() - actTime) / out);
    }

    private void toward(float[] pose, float w) {
        if (w > 0) for (int i = 0; i < JOINTS; i++) goal[i] += (pose[i] - goal[i]) * w;
    }

    private void pose(float h, float gone) {
        System.arraycopy(FLOAT, 0, goal, 0, JOINTS);
        // yavaş, tekrarsız salınım: her eklem kendi zamanında
        for (int i = 0; i < JOINTS; i++) {
            float amp = i <= WZ ? .07f : i <= HZ ? .05f : i == RE || i == LE || i == PK || i == QK ? .22f : i == RY || i == LY ? .12f : .16f;
            goal[i] += amp * Motion.noise(clock * (.21f + .013f * (i % 5)) + i * 7.3f, i + 11);
        }
        if (act != Act.NONE) {
            actTime += h;
            switch (act) {
                case WAVE -> {
                    float e = envelope(.55f, .7f);
                    toward(WAVE, e);
                    float s = (float) Math.sin((actTime - .5f) * 10.5f) * Motion.span(actTime, .45f, .3f) * e;
                    goal[RE] += .42f * s;
                    goal[RZ] -= .10f * s;
                    goal[HZ] += .05f * s;
                }
                case LOUNGE -> {
                    toward(LOUNGE, envelope(.9f, 1.0f));
                    goal[QK] += .28f * (float) Math.sin(actTime * 2.3f) * envelope(2, 1.2f);
                }
                case FLIP -> toward(TUCK, Motion.ease(Motion.span(actTime, .18f, .3f)) * Motion.ease((1.35f - actTime) / .45f));
                default -> {}
            }
            if (actTime > actLength()) act = Act.NONE;
        }
        toward(FLY, fly);
        if (flying()) {
            if (gone < 0) toward(COIL, Motion.ease(t / Math.max(.01f, wind * .55f)));
            else {
                toward(COIL, 1 - Motion.span(gone, 0, .10f));
                float stop = Motion.span(gone / length, .66f, .30f);
                toward(BRAKE, Motion.bump(stop) * .85f);
                if (flips != 0) toward(TUCK, Motion.bump(Motion.span(gone / length, .12f, .66f)));
            }
        }
        // baş bakılan noktaya döner; uçarken ileri bakar
        turn.q.conjugate(inv);
        inv.transform(local.set(gaze).sub(pos)).normalize();
        float yaw = (float) Math.atan2(local.x, local.z), away = 1 - Motion.span(Math.abs(yaw), 1.9f, .8f), free = (1 - fly) * away * (act == Act.LOUNGE ? .35f : 1);
        goal[HY] += headYaw.step(Motion.clamp(yaw, -1.05f, 1.05f) * free, 7, h);
        goal[HX] += headPitch.step(-Motion.clamp((float) Math.asin(Motion.clamp(local.y, -1, 1)), -.65f, .75f) * free, 7, h);
        goal[WY] += goal[HY] * .18f * (1 - fly);

        // eylemsizlik: uzuvlar hız değişiminin gerisinde kalır
        float lag = 1 - (float) Math.exp(-5.5f * h);
        slowVel.lerp(vel, lag);
        inv.transform(local.set(vel).sub(slowVel)).div(scale);
        inv.transform(spin.set(turn.w));
        float ax = soft(local.x * .13f), ay = soft(local.y * .13f), az = soft(local.z * .15f), out3 = Math.min(.55f, Math.abs(spin.y) * .11f);
        trail(RX, az, h);
        trail(LX, az, h);
        trail(PX, az * .9f - spin.x * .07f, h);
        trail(QX, az * .9f - spin.x * .07f, h);
        trail(RZ, -ax + ay - out3, h);
        trail(LZ, -ax - ay + out3, h);
        trail(PZ, -ax - out3 * .4f, h);
        trail(QZ, -ax + out3 * .4f, h);
        trail(RE, Math.abs(az) * .5f - spin.x * .05f, h);
        trail(LE, Math.abs(az) * .5f - spin.x * .05f, h);
        trail(PK, az * .8f, h);
        trail(QK, az * .8f, h);
        trail(WY, -soft(spin.y * .07f), h);
        trail(WX, -az * .35f, h);
        trail(HY, -soft(spin.y * .05f), h);

        for (int i = 0; i < JOINTS; i++) out[i] = joint[i].step(goal[i], OMEGA[i] * (gone >= 0 && gone < .5f && t < 1e8f ? 1.5f : 1), h) + drag[i].x;
        for (int i : new int[] { RE, LE, PK, QK }) out[i] = Motion.clamp(out[i], -.05f, 2.25f);
    }

    private static float soft(float x) { return (float) Math.tanh(x) * .75f; }

    private void trail(int i, float want, float h) {
        // ucuna yakın eklem daha gevşek
        boolean tip = i == RE || i == LE || i == PK || i == QK;
        drag[i].step(want, tip ? 1.0f : 1.35f, tip ? .34f : .42f, h);
    }

    void update(boolean slim) {
        root.translation(pos).rotate(turn.q).scale(scale).translate(0, -CENTER / 16, 0);
        figure.update(root, out, slim);
    }
}
