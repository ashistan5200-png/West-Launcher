package dev.west.hud.space;

import static dev.west.hud.space.Clip.*;

import org.joml.Matrix4f;
import org.joml.Quaternionf;
import org.joml.Vector3f;

/**
 * Uzaydaki karakterin oyunculuğu. Yolculuk hazır yollardan, beden dili {@link Moves} içindeki kurgulu hareketlerden gelir.
 * Üstüne iki katman biner: baş ilgilendiği noktaya bakar, eller ve ayaklar hız değişiminin gerisinde kalıp savrulur.
 */
final class Astronaut {
    enum Act {
        NONE(null), WAVE(Moves.WAVE), SALUTE(Moves.SALUTE), SOAR(Moves.SOAR), FLIP(Moves.FLIP), TWIRL(Moves.TWIRL), SCOUT(Moves.SCOUT), JUGGLE(Moves.JUGGLE), CRANK(Moves.CRANK);

        final Clip clip;

        Act(Clip clip) { this.clip = clip; }
    }

    final Vector3f pos = new Vector3f(), vel = new Vector3f();
    /** Bedenin bakacağı yön (yatay dönüş) ve başın bakacağı nokta */
    final Vector3f face = new Vector3f(0, 0, 1), gaze = new Vector3f(0, 0, 10);
    float scale = 1, clock;
    /** 0 süzülme … 1 tam uçuş duruşu */
    float fly;
    float lean, bank;
    /** Gezegenlerin karşısında: sakin süzülme yerine onları inceler */
    boolean musing;

    final Motion.Turn turn = new Motion.Turn();
    final Figure figure = new Figure();
    final Player body = new Player(Moves.FLOAT);
    private final float[] out = new float[SIZE];
    /** Savrulma: sağ el, sol el, sağ ayak, sol ayak (x, y, z) ve bel */
    private final Motion.Spring[] drag = new Motion.Spring[14];
    private final Vector3f slowVel = new Vector3f(), local = new Vector3f(), spin = new Vector3f(), prev = new Vector3f(), dir = new Vector3f(0, 1, 0);
    private boolean known;
    private final Quaternionf hover = new Quaternionf(), flight = new Quaternionf(), inv = new Quaternionf();
    private final Matrix4f root = new Matrix4f();
    private final Motion.Smooth headYaw = new Motion.Smooth(), headPitch = new Motion.Smooth(), attention = new Motion.Smooth(1), loose = new Motion.Smooth(1);

    // uçuş
    private final Vector3f p0 = new Vector3f(), v0 = new Vector3f(), coil = new Vector3f(), bulge = new Vector3f();
    private float t = 1e9f, wind, length, roll, peak, curve;
    /** Doğrulma: yolun bu oranında başlar, durduktan sonra bu kadar saniye daha sürer */
    private static final float RISE = .46f, SETTLE = .75f;
    private final Quaternionf rel = new Quaternionf(), lastRel = new Quaternionf();
    private Act act = Act.NONE;

    Astronaut() {
        for (int i = 0; i < drag.length; i++) drag[i] = new Motion.Spring();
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
     * @param rolls gövde ekseni çevresinde tam tur
     */
    void flyTo(Vector3f target, float wind, float length, Vector3f bulge, float rolls) {
        p0.set(pos);
        v0.set(vel);
        coil.set(target).sub(pos);
        float d = coil.length();
        coil.mul(d < 1e-3f ? 0 : -Math.min(.34f * scale, d * .12f) / d).add(pos);
        this.bulge.set(bulge);
        this.wind = wind;
        this.length = length;
        this.roll = rolls;
        t = 0;
        act = Act.NONE;
        if (wind > 0) body.begin(Moves.COIL, 0, .16f);
        else body.begin(Moves.FLY, .3f, .1f);
    }

    boolean flying() { return t < wind + length; }

    /** Uçuşun bu oranı geride kaldı mı */
    boolean past(float part) { return t - wind > length * part; }

    /** Fırlama anından bu yana geçen süre (kurulurken eksi) */
    float sinceKick() { return t - wind; }

    void act(Act a) {
        if (flying() || lean > .1f) return;
        act = a;
        body.begin(a.clip, 0, .42f);
    }

    Act act() { return act; }

    /** Oynayan hareketin saniyesi */
    float actTime() { return body.time; }

    void poke(float dx) { turn.w.y += dx; }

    /** @param target hedefin şu anki yeri (yavaşça kayabilir) */
    void step(float h, Vector3f target) {
        clock += h;
        t += h;
        prev.set(pos);
        float gone = t - wind;
        if (gone < 0) pos.set(Motion.quintic(p0.x, v0.x, coil.x, wind, t), Motion.quintic(p0.y, v0.y, coil.y, wind, t), Motion.quintic(p0.z, v0.z, coil.z, wind, t));
        else if (gone < length) {
            Vector3f s = wind > 0 ? coil : p0;
            // uzun yolda fren kalkıştan uzun sürer: durağa süzülerek girer
            float skew = length > 1.5f ? 1.32f : 1, u = 1 - (float) Math.pow(1 - gone / length, skew), at = u * length;
            float k = wind > 0 ? 0 : 1 / skew, b = Motion.bump(u);
            pos.set(Motion.quintic(s.x, v0.x * k, target.x, length, at) + bulge.x * b,
                    Motion.quintic(s.y, v0.y * k, target.y, length, at) + bulge.y * b,
                    Motion.quintic(s.z, v0.z * k, target.z, length, at) + bulge.z * b);
        } else pos.set(target);
        if (known) vel.set(pos).sub(prev).div(h);
        known = true;

        float speed = vel.length(), fast = speed / scale;
        float rise = length * RISE;
        if (gone < rise) fly = peak = Motion.follow(fly, Math.max(gone < 0 ? 0 : Motion.ease((fast - 1.1f) / 3.4f), lean), 9, h);
        else fly = Math.max(peak * (1 - Motion.ease(Motion.span(gone, rise, length - rise + SETTLE))), lean);
        if (speed > .15f * scale) dir.lerp(local.set(vel).div(speed), 1 - (float) Math.exp(-12 * (1 - lean) * h)).normalize();
        orientation(h, gone);
        choose(gone);
        // sakin döngüler hep aynı hızda akmaz
        body.step(h * (body.clip == Moves.FLOAT || body.clip == Moves.MUSE ? 1 + .16f * Motion.noise(clock * .15f, 9) : 1));
        layers(h);
    }

    /** Sürekli uçuşta (yükleme) gidilen yön dışarıdan verilir */
    void heading(Vector3f d, float amount, float h) {
        lean = amount;
        if (amount > .01f) dir.lerp(d, 1 - (float) Math.exp(-15.3f * amount * h)).normalize();
    }

    /** Sıradaki hareket */
    private void choose(float gone) {
        Clip rest = musing ? Moves.MUSE : Moves.FLOAT;
        if (flying()) {
            if (gone < 0) return;
            if (lean > .1f || gone < length * .55f) body.play(Moves.FLY, .16f);
            else body.play(Moves.BRAKE, .7f);
        } else if (lean > .1f) body.play(Moves.FLY, .3f);
        else if (body.clip == Moves.FLY || body.clip == Moves.COIL) body.play(Moves.BRAKE, .6f);
        else if (body.over() || (body.clip == Moves.MUSE || body.clip == Moves.FLOAT) && body.clip != rest) {
            act = Act.NONE;
            body.begin(rest, 0, .5f);
        }
    }

    private void orientation(float h, float gone) {
        float yaw = (float) Math.atan2(face.x, face.z), n = 1 - fly;
        hover.identity().rotateY(yaw + .10f * n * Motion.noise(clock * .19f, 3))
                .rotateX(-face.y * .8f + .06f * n * Motion.noise(clock * .23f, 4))
                .rotateZ(.07f * n * Motion.noise(clock * .17f, 5));
        // baş gidilen yöne, göğüs aşağıya (dikey uçuşta bakılan yöne)
        Vector3f y = dir, z = local.set(face.x * .75f, -1, face.z * .75f);
        z.fma(-z.dot(y), y);
        if (z.lengthSquared() < 1e-4f) z.set(face);
        z.normalize();
        Vector3f x = y.cross(z, new Vector3f());
        flight.setFromNormalized(new org.joml.Matrix3f(x, y, z)).rotateY(bank + curve * fly);
        // iki duruş arasındaki dönüş hep aynı yandan: karşıt yönlerdeyken en kısa yol taraf değiştirip savurmasın
        hover.conjugate(rel).mul(flight);
        if (fly < .02f ? rel.w < 0 : rel.dot(lastRel) < 0) rel.set(-rel.x, -rel.y, -rel.z, -rel.w);
        lastRel.set(rel);
        float half = (float) Math.acos(Motion.clamp(rel.w, -1, 1)), sin = (float) Math.sin(half);
        if (sin > 1e-4f) {
            float k = (float) Math.sin(half * fly) / sin;
            hover.mul(rel.set(rel.x * k, rel.y * k, rel.z * k, (float) Math.cos(half * fly)));
        }
        if (flying() && gone > 0) hover.rotateY(roll * 6.28319f * Motion.ease(Motion.span(gone, length * .06f, length * .56f)));
        // dönemeçte içeri yatar
        inv.set(turn.q).conjugate().transform(local.set(vel).sub(slowVel)).div(scale);
        curve = Motion.follow(curve, -.55f * soft(local.x * .22f), 5, h);
        turn.step(hover, gone < 0 ? 1.5f : 1.45f + .9f * fly, .92f, h);
    }

    private void layers(float h) {
        System.arraycopy(body.pose, 0, out, 0, SIZE);
        Clip clip = body.clip;
        float focus = attention.step(clip.gaze * (1 - .5f * fly), 7, h), slack = loose.step(clip.loose, 8, h);

        // baş bakılan noktaya döner; arkasındakine bakmaya çalışmaz
        turn.q.conjugate(inv);
        inv.transform(local.set(gaze).sub(pos)).normalize();
        float yaw = (float) Math.atan2(local.x, local.z), free = (1 - Motion.span(Math.abs(yaw), 1.9f, .8f)) * focus;
        float hy = headYaw.step(Motion.clamp(yaw, -1.0f, 1.0f) * free, 7.5f, h);
        float hx = headPitch.step(-Motion.clamp((float) Math.asin(Motion.clamp(local.y, -1, 1)), -.65f, .7f) * free, 7.5f, h);
        out[HY] += hy * .82f;
        out[HX] += hx;
        out[WY] += hy * .18f;

        // eylemsizlik: uzuvlar hız değişiminin gerisinde kalır, dönerken dışa açılır
        slowVel.lerp(vel, 1 - (float) Math.exp(-5.5f * h));
        inv.transform(local.set(vel).sub(slowVel)).div(scale);
        inv.transform(spin.set(turn.w));
        float ax = soft(local.x * .13f), ay = soft(local.y * .13f), az = soft(local.z * .15f), wide = Math.min(3, Math.abs(spin.y) * .6f), turnLag = 2.6f * soft(spin.y * .14f), nod = 2.4f * soft(spin.x * .14f);
        for (int s = 0; s < 2; s++) {
            float sign = s == 0 ? -1 : 1;
            pull(s * 3, -ax * 4 * sign + wide, 1.35f, h);
            pull(s * 3 + 1, -ay * 4, 1.35f, h);
            pull(s * 3 + 2, -az * 4.5f + sign * turnLag, 1.35f, h);
            pull(6 + s * 3, -ax * 4.5f * sign + wide * .4f, 1.1f, h);
            pull(7 + s * 3, -ay * 3, 1.1f, h);
            pull(8 + s * 3, -az * 5.5f + sign * turnLag * .4f + nod, 1.1f, h);
        }
        pull(12, -az * .3f, 1.6f, h);
        pull(13, -soft(spin.y * .07f), 1.6f, h);
        for (int limb = 0; limb < 4; limb++)
            for (int c = 0; c < 3; c++) out[RH + limb * 4 + c] += slack * (drag[limb * 3 + c].x + .40f * Motion.noise(clock * (.31f + .023f * c) + limb * 7.3f, limb * 3 + c + 11));
        // nefes
        out[WX] += slack * drag[12].x + .016f * (float) Math.sin(clock * 1.9f);
        out[WY] += slack * drag[13].x;
    }

    private static float soft(float x) { return (float) Math.tanh(x); }

    private void pull(int i, float want, float hz, float h) { drag[i].step(want, hz, .40f, h); }

    void update(boolean slim) {
        root.translation(pos).rotate(turn.q).scale(scale).translate(0, -Figure.CENTER / 16, 0);
        figure.update(root, out, slim, false);
    }
}
