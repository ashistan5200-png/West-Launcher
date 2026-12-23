package dev.west.hud.space;

import org.joml.Matrix4f;
import org.joml.Vector3f;

/**
 * Dünyanın içinde geçen kısa film: kamerayı ve karakteri yönetir, kendi modelini dünyanın üstüne çizer.
 * Konumlar oyuncunun ayaklarına göredir. Süre gerçek zamanla akar; kare hızı yalnızca akıcılığı değiştirir.
 */
public abstract class Cutscene {
    /** Arazi ışını: a'dan b'ye giderken engele kadar katedilen oran (engel yoksa 1) */
    public interface Ray { float clip(double ax, double ay, double az, double bx, double by, double bz); }

    public double x, y, z;
    public float yaw, pitch;

    /** Karakterin durduğu yer, bakışı, göz yüksekliği; ışık 0 (zifiri) – 1 (gündüz) */
    final double px, py, pz;
    final float yaw0, pitch0, eye, bright;
    final boolean slim;
    private final Ray ray;
    final float end;

    float time;
    final Fx fx = new Fx();
    final Figure figure = new Figure();
    final Motion.Spring[] joint = new Motion.Spring[Figure.JOINTS];
    final Matrix4f root = new Matrix4f();
    final Vector3f body = new Vector3f(), eyeAt = new Vector3f(), look = new Vector3f();
    final Vector3f ahead = new Vector3f();
    private static final Vector3f STILL = new Vector3f();
    private final Voxels.Light light = new Voxels.Light();
    private final Cam cam = new Cam();
    private final Mesh mesh = new Mesh();
    private final float[] reach = new float[128];
    /** Kamera hangi yandan dolaşır (daha açık olan) */
    float side = 1;
    /** Karakterin göründüğü planın açısı, kameranın yüksekliği ve o anın başlangıcı */
    float angle = 38, low = .6f, heart = 1.6f;
    float heat, shake, power;
    private float bits;

    Cutscene(float end, double px, double py, double pz, float yaw, float pitch, float eye, float bright, boolean slim, Ray ray) {
        this.end = end;
        this.px = px;
        this.py = py;
        this.pz = pz;
        this.yaw0 = yaw;
        this.pitch0 = pitch;
        this.eye = eye;
        this.bright = Motion.clamp(bright);
        this.slim = slim;
        this.ray = ray;
        double a = Math.toRadians(yaw), b = Math.toRadians(pitch);
        ahead.set((float) (-Math.sin(a) * Math.cos(b)), (float) -Math.sin(b), (float) (Math.cos(a) * Math.cos(b)));
        fx.gravity = 11;
        fx.floor = 0;
        for (int i = 0; i < joint.length; i++) {
            joint[i] = new Motion.Spring();
            joint[i].x = Figure.STAND[i];
        }
    }

    /** Sahnenin hangi anında kamera ve bakış noktası nerede (arazi hesaba katılmadan) */
    abstract void path(float t);

    /** Bir simülasyon adımı: karakter ve efektler */
    abstract void act(float h);

    /** Karakterin arkasına ve önüne çizilecek ek ışıklar */
    void lights(Mesh mesh, Cam cam) {}

    /** Bütün ekranı kaplayan beyaz (0–1) */
    abstract float white();

    /** Ayağın dibinden yukarı, tavana kadar olan açıklık */
    float ceiling(float max) { return ray.clip(px, py + 1.9, pz, px, py + max, pz) * max; }

    /** Kameranın yolundaki araziyi baştan ölçer; ani sıçrama yerine önceden yumuşakça yaklaşır. */
    final void survey() {
        float[] best = null;
        float score = -1, pick = 1, angle0 = angle, low0 = low, angle1 = angle, low1 = low;
        // önü en açık planı ara: önce tasarlanan açı, sonra başka yanlar ve daha yukarıdan bakışlar
        for (int c = 0; c < 24; c++) {
            side = c % 2 == 0 ? 1 : -1;
            angle = angle0 + new float[] { 0, 30, 62, -24 }[c / 2 % 4];
            low = low0 + c / 8 * 1.05f;
            float[] k = new float[reach.length];
            float sum = 0;
            for (int i = 0; i < k.length; i++) {
                path(end * i / (k.length - 1));
                float open = ray.clip(px, py + 1.3, pz, px + eyeAt.x, py + eyeAt.y, pz + eyeAt.z);
                k[i] = open >= .999f ? 1 : Math.max(.12f, open * .90f);
                // karakterin yakından göründüğü an en önemlisi
                float t = end * i / (k.length - 1);
                sum += k[i] * (t > heart && t < heart + 1.6f ? 4 : 1);
            }
            sum -= c * 1.2f;
            if (sum > score + 3) {
                score = sum;
                best = k;
                pick = side;
                angle1 = angle;
                low1 = low;
            }
        }
        side = pick;
        angle = angle1;
        low = low1;
        int n = reach.length, r = Math.round(.32f / end * n);
        float[] near = new float[n];
        for (int i = 0; i < n; i++) {
            near[i] = 1;
            for (int j = Math.max(0, i - r); j <= Math.min(n - 1, i + r); j++) near[i] = Math.min(near[i], best[j]);
        }
        for (int i = 0; i < n; i++) {
            float sum = 0, w = 0;
            for (int j = -r; j <= r; j++) {
                float g = 1 - Math.abs(j) / (float) (r + 1);
                sum += near[Math.max(0, Math.min(n - 1, i + j))] * g;
                w += g;
            }
            reach[i] = sum / w;
        }
    }

    private float reach(float t) {
        float f = Motion.clamp(t / end) * (reach.length - 1);
        int i = Math.min(reach.length - 2, (int) f);
        return Motion.lerp(reach[i], reach[i + 1], f - i);
    }

    /** Oyuncunun baktığı yöne göre a derece dönük, r uzaklıkta ve h yükseklikte nokta */
    final Vector3f polar(Vector3f out, float a, float r, float h) {
        double k = Math.toRadians(yaw0 + a * side);
        return out.set((float) -Math.sin(k) * r, h, (float) Math.cos(k) * r);
    }

    public final float time() { return time; }

    public final float end() { return end; }

    public final boolean over() { return time >= end; }

    /** Zamanı ilerletir ve kamerayı yerleştirir */
    public final void advance(float dt) {
        int n = Math.max(1, (int) Math.ceil(dt / Motion.STEP - 1e-3f));
        if (dt > 0) for (int i = 0; i < n; i++) {
            time += dt / n;
            act(dt / n);
            fx.step(dt / n, STILL);
        }
        path(Math.min(time, end));
        float k = reach(time);
        eyeAt.set(eyeAt.x * k, 1.3f + (eyeAt.y - 1.3f) * k, eyeAt.z * k);
        look.sub(eyeAt);
        float s = shake * .05f;
        eyeAt.add(s * Motion.noise(time * 13, 1), s * Motion.noise(time * 15, 2), s * Motion.noise(time * 12, 3));
        float flat = (float) Math.hypot(look.x, look.z);
        yaw = (float) Math.toDegrees(Math.atan2(-look.x, look.z)) + shake * .8f * Motion.noise(time * 14, 4);
        pitch = (float) -Math.toDegrees(Math.atan2(look.y, flat)) + shake * .8f * Motion.noise(time * 12, 5);
        x = px + eyeAt.x;
        y = py + eyeAt.y;
        z = pz + eyeAt.z;
    }

    /** Eklemler hedefe yayla gider: gövde önde, uçlar geride; hedefi geçip geri otururlar */
    final void pose(float[] goal, float hz, float damping, float h) {
        for (int i = 0; i < goal.length; i++) {
            float lag = i <= Figure.WZ || i == Figure.PX || i == Figure.QX ? 1.15f : i == Figure.RE || i == Figure.LE || i == Figure.HX ? .78f : 1;
            joint[i].step(goal[i], hz * lag, damping, h);
        }
    }

    /** Bedeni yerleştirir; plant: ayaklar (ya da diz) yere değene kadar indirilir */
    final void place(float height, boolean plant, float lean) {
        float[] a = new float[joint.length];
        for (int i = 0; i < a.length; i++) a[i] = joint[i].x;
        for (int pass = 0; pass < (plant ? 2 : 1); pass++) {
            root.identity().translate(body.x, height, body.z).rotateY((float) -Math.toRadians(yaw0)).scale(.9375f)
                    .translate(0, .8f, 0).rotateX(lean).translate(0, -.8f, 0);
            figure.update(root, a, slim);
            if (plant) height -= figure.lowest() - .004f;
        }
    }

    final void trail(float h, float want, float scale, Vector3f vel) {
        power = Motion.follow(power, want, want > power ? 12 : 6, h);
        Vector3f f = figure.feet;
        fx.trail(f.x, f.y, f.z, power, h, STILL);
        bits += h * power * 40;
        while (bits > 1) {
            bits--;
            fx.bit(f.x + fx.spread() * .12f, f.y + fx.spread() * .12f, f.z + fx.spread() * .12f, vel.x * .15f + fx.spread(), vel.y * .15f + fx.spread(), vel.z * .15f + fx.spread(),
                    scale * (.03f + .05f * fx.random.nextFloat()), .5f + .6f * fx.random.nextFloat(), 0xFFFFE2B0, true, 1.6f);
        }
    }

    /** Yerden halka hâlinde savrulan küpler */
    final void burst(int count, float speed, float up) {
        int dust = Motion.lit(0xFFD8CDBE, .35f + .65f * bright, .35f + .65f * bright, .42f + .58f * bright);
        for (int i = 0; i < count; i++) {
            float a = i * 6.2832f / count + fx.spread() * .12f, r = speed * (.55f + .6f * fx.random.nextFloat());
            boolean lamp = i % 3 == 0;
            fx.bit((float) Math.cos(a) * .35f, .08f, (float) Math.sin(a) * .35f, (float) Math.cos(a) * r, up * (.35f + .9f * fx.random.nextFloat()), (float) Math.sin(a) * r,
                    .03f + .055f * fx.random.nextFloat(), .8f + .8f * fx.random.nextFloat(), lamp ? 0xFFFFDFA8 : dust, lamp, 1.5f);
        }
    }

    /** Yere yatık halka (ışık dalgası ya da gölge); içi ve dışı ayrı saydamlıkta */
    final void ring(float r0, float r1, int in, int out, int kind) {
        float[][] p = new float[4][3];
        int n = 28;
        for (int i = 0; i < n; i++) {
            float a = i * 6.2832f / n, b = (i + 1) * 6.2832f / n;
            float ca = (float) Math.cos(a), sa = (float) Math.sin(a), cb = (float) Math.cos(b), sb = (float) Math.sin(b), h = .02f;
            if (!cam.project(body.x + ca * r0, h, body.z + sa * r0, p[0]) || !cam.project(body.x + ca * r1, h, body.z + sa * r1, p[1])
                    || !cam.project(body.x + cb * r1, h, body.z + sb * r1, p[2]) || !cam.project(body.x + cb * r0, h, body.z + sb * r0, p[3])) continue;
            mesh.quad(p[0][0], p[0][1], p[1][0], p[1][1], p[2][0], p[2][1], p[3][0], p[3][1], in, out, out, in, kind);
        }
    }

    final void glow(Vector3f at, float radius, int argb) {
        float[] p = new float[3];
        if (!cam.project(at.x, at.y, at.z, p)) return;
        float r = radius * cam.scaleAt(p[2]);
        mesh.glow(p[0], p[1], r, r, argb);
    }

    public final Mesh frame(int w, int h, float fov) {
        cam.eye.set(eyeAt);
        cam.fov = fov;
        cam.look(yaw, pitch);
        cam.prepare(w, h);
        fx.frame(cam, 0);
        mesh.begin(cam);
        float day = .34f + .66f * bright;
        light.key.set(.45f, .85f, .30f).fma(-.35f, cam.f).normalize();
        light.fill.set(cam.f).negate().normalize();
        light.ambient = .50f;
        light.keyPower = .48f;
        light.fillPower = .16f;
        float near = eyeAt.distance(body.x, figure.middle.y + .5f, body.z);
        figure.alpha = Motion.span(near, .75f, .75f);
        mesh.object(1e5f);
        float air = Math.max(0, figure.lowest()), s = 1 / (1 + air * .5f);
        if (figure.alpha > 0 && near > .8f) ring(0, .62f * (1 + air * .2f), Motion.argb(.42f * s * s * figure.alpha, 0), 0, Mesh.COLOR);
        lights(mesh, cam);
        float d = cam.depthOf(figure.middle);
        mesh.object(d + .6f);
        fx.drawTrail(mesh, 1.5f, .75f, 0xFFFFEBCB, 0xFFFF6E3A);
        if (power > .02f) glow(figure.feet, .95f, Motion.argb(.6f * power, 0xFFC78A));
        if (figure.alpha > .01f) {
            mesh.object(d);
            figure.draw(mesh, light, day, heat * figure.alpha, 0xFFF0D2);
            if (heat > .02f) glow(figure.middle, 1.9f, Motion.argb(.5f * heat, 0xFFB46A));
        }
        fx.drawBits(mesh, light, 1);
        mesh.cover(Motion.argb(white(), 0xFFFFFF));
        return mesh;
    }
}
