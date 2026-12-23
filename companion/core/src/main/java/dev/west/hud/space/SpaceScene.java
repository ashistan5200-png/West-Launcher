package dev.west.hud.space;

import java.util.ArrayList;
import java.util.List;
import java.util.Random;
import org.joml.Matrix4f;
import org.joml.Quaternionf;
import org.joml.Vector3f;

/**
 * Uzay menüsünün sahnesi. Tek kopyadır: alt ekranlardan dönünce, yüklenirken ve dünyadan çıkarken
 * aynı sahne kaldığı yerden devam eder. Ekran ve düğmeler {@code SpaceHome} içindedir.
 */
public final class SpaceScene {
    public enum Mode { HOME, WORLDS, SERVERS, FOCUS, LAUNCH, LOADING }

    private static final SpaceScene INSTANCE = new SpaceScene();

    public static SpaceScene get() { return INSTANCE; }

    public static final float LAUNCH_SECONDS = 2.5f;

    public boolean slim, low, animate = true;
    private Mode mode = Mode.HOME, galaxy = Mode.WORLDS;
    private float clock, modeTime, orbit, intro, rise = -1, flash;
    private long last;
    private boolean started, returning;

    private final Cam cam = new Cam(), from = new Cam(), to = new Cam();
    private float tween = 1, tweenLen = 1;
    private boolean tweenArc;

    private final List<Body> bodies = new ArrayList<>();
    private Body focus, hovered;
    private String filter = "";
    private float mouseX, mouseY, lookX, lookY;

    private final Figure.Pose pose = new Figure.Pose(), other = new Figure.Pose();
    private final Vector3f figPos = new Vector3f(), goal = new Vector3f(), flyStart = new Vector3f(), flyEnd = new Vector3f(), flyMid = new Vector3f();
    private boolean figPlaced;
    private boolean startAnchored;
    private float startX, startY, startDepth;
    private int lastWidth, lastHeight;
    private float figYaw, figPitch, spinExtra, spinVel, actionClock;
    private int action;
    private final Matrix4f figRoot = new Matrix4f();

    private record Cube(Vector3f from, float u, float v, float light, float delay, float sx, float sy, float sz) {}

    private final List<Cube> cubes = new ArrayList<>();
    private boolean shattered;

    private final Mesh meshA = new Mesh(), meshB = new Mesh();
    private boolean flip;

    private final float[][] stars = new float[900][5];

    private SpaceScene() {
        Random r = new Random(7);
        for (float[] s : stars) {
            float z = r.nextFloat() * 2 - 1, a = r.nextFloat() * 6.2832f, h = (float) Math.sqrt(1 - z * z);
            s[0] = h * (float) Math.cos(a);
            s[1] = z;
            s[2] = h * (float) Math.sin(a);
            s[3] = r.nextFloat();
            s[4] = r.nextFloat() * 6.2832f;
        }
    }

    // ───── durum ─────
    public Mode mode() { return mode; }

    /** Galaksi görünümü dünyalar mı sunucular mı gösteriyor */
    public Mode galaxy() { return galaxy; }

    public Body focused() { return focus; }

    public Body hovered() { return hovered; }

    public float modeTime() { return modeTime; }

    public List<Body> bodies() { return bodies; }

    public boolean launching() { return mode == Mode.LAUNCH || mode == Mode.LOADING; }

    public boolean launchDone() { return mode == Mode.LAUNCH && modeTime >= (animate ? LAUNCH_SECONDS : .25f); }

    public float screenX(Body b) { return b.sx; }

    public float screenY(Body b) { return b.sy; }

    public float screenRadius(Body b) { return b.sr; }

    public float appear(Body b) { return b.appear; }

    public void pointer(float nx, float ny) {
        mouseX = nx;
        mouseY = ny;
    }

    public void filter(String f) { filter = f.toLowerCase(java.util.Locale.ROOT); }

    public void drag(float dx) {
        spinExtra += dx * .012f;
        spinVel = dx * .35f;
    }

    /** Dünyadan çıkılıyor: karakter aşağıdan uzaya yükselsin */
    public void beginReturn() {
        reset();
        returning = true;
        rise = 0;
        flash = 1;
    }

    public boolean returning() { return returning; }

    public float riseTime() { return rise; }

    /** Ana ekrana sıfırla (yükleme bitti ya da vazgeçildi) */
    public void reset() {
        mode = Mode.HOME;
        modeTime = 0;
        focus = null;
        hovered = null;
        cubes.clear();
        shattered = false;
        figPlaced = false;
        tween = 1;
        filter = "";
    }

    public void setBodies(Mode kind, List<Body> list) {
        List<Body> old = new ArrayList<>(bodies);
        boolean same = kind == galaxy;
        galaxy = kind;
        bodies.clear();
        for (int i = 0; i < list.size(); i++) {
            Body b = list.get(i);
            b.index = i;
            // iç içe halkalar: 1. halkada 6, sonra her halkada 4 fazla
            int ring = 0, start = 0, cap = 6;
            while (i >= start + cap) {
                start += cap;
                cap += 4;
                ring++;
            }
            int inRing = Math.min(cap, list.size() - start);
            b.ring = 4.6f + ring * 2.8f;
            b.angle = (i - start) * 6.2832f / Math.max(1, inRing) + ring * .7f + (kind == Mode.SERVERS ? 1.0f : 2.35f);
            b.size = b.kind == Body.Kind.NEW_WORLD || b.kind == Body.Kind.NEW_SERVER ? .62f : .84f;
            if (same) for (Body o : old) if (o.key.equals(b.key)) {
                b.appear = o.appear;
                if (o == focus) focus = b;
            }
            bodies.add(b);
        }
    }

    public void go(Mode next) {
        if (next == mode) return;
        Mode prev = mode;
        from.set(cam);
        mode = next;
        modeTime = 0;
        tween = 0;
        tweenArc = false;
        switch (next) {
            case HOME -> { tweenLen = 1.1f; tweenArc = true; focus = null; }
            case WORLDS, SERVERS -> {
                tweenLen = prev == Mode.FOCUS ? .8f : 1.4f;
                tweenArc = prev != Mode.FOCUS;
                focus = null;
            }
            case FOCUS -> tweenLen = .9f;
            default -> tweenLen = 1f;
        }
    }

    public void focus(Body b) {
        focus = b;
        go(Mode.FOCUS);
    }

    public void launch(Body b) {
        focus = b;
        go(Mode.LAUNCH);
        tweenLen = 1.5f;
        cubes.clear();
        shattered = false;
        flyStart.set(figPos);
        // kalkış noktası ekrana bağlı kalır: kamera giderken karakter kadrajdan çıkmasın
        float[] p = new float[3];
        startAnchored = lastWidth > 0 && cam.project(figPos.x, figPos.y, figPos.z, p);
        if (startAnchored) {
            startX = Math.max(-.8f, Math.min(.8f, p[0] / lastWidth * 2 - 1));
            startY = Math.max(-.6f, Math.min(.6f, 1 - p[1] / lastHeight * 2));
            startDepth = Math.max(3.5f, Math.min(9, p[2]));
        }
    }

    /** Listede olmayan bir dünyaya (ana ekrandaki düğme) uçmak için */
    public void launchInto(Body b) {
        if (!bodies.contains(b)) {
            b.ring = 4.6f;
            b.angle = 2.35f;
            b.appear = .01f;
            galaxy = Mode.WORLDS;
            bodies.clear();
            bodies.add(b);
        }
        launch(b);
    }

    public void loading() {
        if (mode != Mode.LOADING) {
            mode = Mode.LOADING;
            modeTime = 0;
        }
    }

    public Body pick(float mx, float my) {
        Body best = null;
        for (Body b : bodies) {
            if (b.appear < .7f) continue;
            float dx = mx - b.sx, dy = my - b.sy, r = Math.max(8, b.sr);
            if (dx * dx + dy * dy <= r * r && (best == null || b.depth < best.depth)) best = b;
        }
        return best;
    }

    public void hover(Body b) { hovered = b; }

    // ───── kare ─────
    public Mesh frame(int w, int h) {
        long now = System.nanoTime();
        float dt = last == 0 ? 0 : Math.min(.05f, (now - last) / 1e9f);
        last = now;
        if (!started) {
            started = true;
            intro = 0;
        }
        clock += dt;
        modeTime += dt;
        intro += dt;
        if (rise >= 0) rise += dt;
        if (rise > 2.6f) {
            rise = -1;
            returning = false;
        }
        flash = Math.max(0, flash - dt / .8f);
        lastWidth = w;
        lastHeight = h;
        lookX = Ease.follow(lookX, mouseX, 4, dt);
        lookY = Ease.follow(lookY, mouseY, 4, dt);
        orbit += dt * (mode == Mode.FOCUS || launching() ? 0 : hovered != null ? .15f : 1);

        updateBodies(dt);
        updateCamera(dt, w, h);
        updateFigure(dt, w, h);

        flip = !flip;
        Mesh mesh = flip ? meshA : meshB;
        mesh.begin(cam);
        sky(mesh, w, h);
        Vector3f light = new Vector3f(cam.eye).normalize();
        sun(mesh);
        for (Body b : bodies) {
            Vector3f l = new Vector3f(b.pos).negate().normalize().mul(.75f).add(light.x * .35f, light.y * .35f + .2f, light.z * .35f).normalize();
            b.draw(mesh, cam, l, clock, low);
        }
        overlays(mesh);
        figure(mesh);
        if (flash > 0) {
            mesh.object(-1e6f);
            mesh.rect(0, 0, w, h, Ease.argb(Math.round(255 * flash * flash), 0xFFFFFF), Mesh.COLOR);
        }
        return mesh;
    }

    private final Mesh backdropMesh = new Mesh();

    /** Alt ekranların (ayarlar, dünya oluşturma…) arkasında yalnızca gökyüzü */
    public Mesh backdrop(int w, int h) {
        long now = System.nanoTime();
        float dt = last == 0 ? 0 : Math.min(.05f, (now - last) / 1e9f);
        last = now;
        clock += dt;
        intro += dt;
        cam.prepare(w, h);
        backdropMesh.begin(cam);
        sky(backdropMesh, w, h);
        return backdropMesh;
    }

    private void updateBodies(float dt) {
        boolean gal = mode != Mode.HOME;
        for (Body b : bodies) {
            boolean match = filter.isEmpty() || b.name.toLowerCase(java.util.Locale.ROOT).contains(filter) || b.kind == Body.Kind.NEW_WORLD || b.kind == Body.Kind.NEW_SERVER;
            float target = gal && match ? 1 : 0;
            float delay = mode == Mode.HOME || !animate ? 0 : .2f + b.index * .045f;
            if (modeTime >= delay || b.appear > .02f) b.appear = animate ? Ease.follow(b.appear, target, 6.5f, dt) : target;
            b.hover = Ease.follow(b.hover, b == hovered ? 1 : 0, 14, dt);
            b.dim = Ease.follow(b.dim, (mode == Mode.FOCUS || launching()) && b != focus ? .3f : 1, 6, dt);
            float a = b.angle + orbit * (.55f / b.ring), rad = b.ring * (.25f + .75f * Ease.outCubic(Ease.clamp(b.appear)));
            b.pos.set((float) Math.cos(a) * rad, (float) Math.sin(a * 2 + b.seed) * .35f, (float) Math.sin(a) * rad);
        }
    }

    private void wanted(Mode m, Cam c) {
        float side = galaxy == Mode.SERVERS ? -1 : 1;
        float far = 1;
        for (Body b : bodies) far = Math.max(far, b.ring / 6.3f);
        switch (m) {
            case HOME -> c.set(lookX * .8f, 1.2f + lookY * .5f, 21, -8.8f, -2.0f, 0, 42);
            case WORLDS, SERVERS -> c.set(lookX * 1.4f * side, (8.6f + lookY * .8f) * far, 13.2f * far * side, 0, -2.7f, .6f, 46);
            default -> {
                Body b = focus;
                if (b == null) {
                    wanted(galaxy, c);
                    return;
                }
                Vector3f d = new Vector3f(b.pos).sub(0, 8.6f * far, 13.2f * far * side).normalize();
                Vector3f right = d.cross(0, 1, 0, new Vector3f()).normalize();
                boolean close = m != Mode.FOCUS;
                float dist = close ? 4.6f : 5.6f, shift = close ? 0 : 1.35f;
                c.eye.set(b.pos).sub(d.x * dist, d.y * dist - .4f, d.z * dist);
                c.target.set(b.pos).sub(right.x * shift, 0, right.z * shift);
                c.fov = close ? 50 : 44;
                c.roll = 0;
            }
        }
    }

    private void updateCamera(float dt, int w, int h) {
        wanted(mode, to);
        tween = animate ? Math.min(1, tween + dt / tweenLen) : 1;
        if (tween >= 1) cam.set(to);
        else {
            float e = mode == Mode.FOCUS ? Ease.inOutQuint(tween) : Ease.inOutCubic(tween);
            cam.lerp(from, to, e);
            if (tweenArc) {
                float bend = (float) Math.sin(Math.PI * e);
                cam.eye.add(bend * 6, bend * 1.5f, 0);
                cam.roll = bend * .1f;
                cam.fov += bend * 8;
            }
        }
        if (intro < 1.6f && animate && rise < 0) {
            float k = 1 - Ease.outCubic(Ease.clamp(intro / 1.6f));
            cam.eye.add(0, 2.5f * k, 9 * k);
        }
        cam.prepare(w, h);
    }

    private void figureGoal(int w, int h) {
        float nx, ny, depth;
        switch (mode) {
            case HOME -> { nx = .31f; ny = -.1f; depth = 5.6f; }
            case FOCUS -> { nx = .74f; ny = -.3f; depth = 5.4f; }
            default -> { nx = .74f; ny = -.38f; depth = 8.5f; }
        }
        cam.screenPoint(nx + lookX * .02f, ny, depth, w, h, goal);
    }

    private void updateFigure(float dt, int w, int h) {
        figureGoal(w, h);
        if (!figPlaced) {
            figPos.set(goal);
            figPlaced = true;
            actionClock = 0;
        }
        // boşta hareketler: el sallama, gerinme, takla dönüşü
        actionClock += dt;
        float len = action % 3 == 2 ? 1.6f : 2.4f;
        if (actionClock > 7 + len) {
            actionClock = 0;
            action++;
        }
        float at = actionClock - 7, weight = at <= 0 || !animate ? 0 : Math.min(Ease.inOutSine(Ease.clamp(at / .4f)), Ease.inOutSine(Ease.clamp((len - at) / .4f)));

        float t = animate ? clock : 0;
        Figure.idle(pose, t, lookX * .55f - .2f, lookY * .35f);
        if (weight > 0 && action % 3 != 2) {
            other.clear().blend(pose, 1);
            if (action % 3 == 0) Figure.wave(other, clock);
            else Figure.stretch(other, clock);
            pose.blend(other, weight);
        }
        float extraSpin = weight > 0 && action % 3 == 2 ? 6.2832f * Ease.inOutCubic(Ease.clamp(at / len)) : 0;

        spinExtra += spinVel * dt;
        spinVel *= (float) Math.exp(-2.2f * dt);
        if (Math.abs(spinVel) < .4f) spinExtra = Ease.follow(spinExtra, Math.round(spinExtra / 6.2832f) * 6.2832f, 1.6f, dt);

        Vector3f toEye = new Vector3f(cam.eye).sub(figPos);
        figYaw = (float) Math.atan2(toEye.x, toEye.z);
        figPitch = -(float) Math.atan2(toEye.y, Math.hypot(toEye.x, toEye.z)) * .6f;

        float roll = (float) Math.sin(t * 1.19f) * .09f, bob = (float) Math.sin(t * 1.7f) * .09f;
        Quaternionf q = new Quaternionf().rotateY(figYaw + spinExtra + extraSpin).rotateX(figPitch).rotateZ(roll);

        if (mode == Mode.LAUNCH || mode == Mode.LOADING) {
            fly(dt, q);
            return;
        }
        if (animate) figPos.lerp(goal, 1 - (float) Math.exp(-4.5f * dt));
        else figPos.set(goal);

        Vector3f p = new Vector3f(figPos).add(0, bob, 0);
        if (rise >= 0 && animate) {
            float k = 1 - Ease.outQuint(Ease.clamp((rise - .15f) / 1.7f));
            p.add(0, -7 * k, 0);
            q.rotateY(k * 6.2832f);
            if (k > .05f) pose.blend(other.clear().set(Figure.RARM, -.2f, 0, -2.5f).set(Figure.LARM, -.2f, 0, 2.5f), Ease.clamp(k * 3));
        } else if (intro < 1.3f && animate) {
            float k = 1 - Ease.outBack(Ease.span(intro, .2f, 1.1f));
            p.add(0, -5 * k, 0);
            q.rotateZ(k * .9f);
        }
        figRoot.translation(p).rotate(q).translate(0, -1, 0);
    }

    private void fly(float dt, Quaternionf facing) {
        Body b = focus;
        if (b == null) return;
        if (startAnchored) cam.screenPoint(startX, startY, startDepth, lastWidth, lastHeight, flyStart);
        float t = animate ? (mode == Mode.LOADING ? LAUNCH_SECONDS : modeTime) : LAUNCH_SECONDS;
        Vector3f toEye = new Vector3f(cam.eye).sub(b.pos).normalize();
        flyEnd.set(toEye).mul(b.size * 1.9f).add(b.pos);
        flyMid.set(flyStart).lerp(flyEnd, .35f).add(0, 2.2f, 0);
        float go = Ease.inOutCubic(Ease.span(t, .3f, 1.25f));
        Vector3f p = bezier(flyStart, flyMid, flyEnd, go);
        Vector3f ahead = bezier(flyStart, flyMid, flyEnd, Math.min(1, go + .03f)).sub(p);
        if (go > .97f) ahead.set(b.pos).sub(p);
        ahead.normalize();

        Figure.crouch(other);
        pose.blend(other, Ease.inOutCubic(Ease.span(t, 0, .28f)));
        Figure.fly(other, clock);
        float lean = Ease.inOutCubic(Ease.span(t, .28f, .3f));
        pose.blend(other, lean);
        Quaternionf heading = new Quaternionf().rotationTo(new Vector3f(0, 1, 0), ahead);
        Quaternionf q = new Quaternionf(facing).slerp(heading, lean);
        figPos.set(p);
        float shrink = 1 - .25f * go;
        if (!shattered) figRoot.translation(p).rotate(q).scale(shrink).translate(0, -1, 0);

        if (t >= 1.35f && !shattered) {
            shattered = true;
            Random r = new Random(3);
            float[] min = { Float.MAX_VALUE, -Float.MAX_VALUE };
            List<Object[]> raw = new ArrayList<>();
            Figure.texels(figRoot, pose, slim, (pos, u, v, light) -> {
                float d = pos.distance(b.pos);
                min[0] = Math.min(min[0], d);
                min[1] = Math.max(min[1], d);
                raw.add(new Object[] { pos, u, v, light, d });
            });
            for (Object[] o : raw) {
                float order = ((Float) o[4] - min[0]) / Math.max(.01f, min[1] - min[0]);
                cubes.add(new Cube((Vector3f) o[0], (Float) o[1], (Float) o[2], (Float) o[3], order * .45f + r.nextFloat() * .1f,
                        r.nextFloat() - .5f, r.nextFloat() - .5f, r.nextFloat() - .5f));
            }
        }
    }

    private static Vector3f bezier(Vector3f a, Vector3f b, Vector3f c, float t) {
        float i = 1 - t;
        return new Vector3f(a).mul(i * i).add(b.x * 2 * i * t, b.y * 2 * i * t, b.z * 2 * i * t).add(c.x * t * t, c.y * t * t, c.z * t * t);
    }

    private void figure(Mesh mesh) {
        if (!shattered) {
            Figure.draw(mesh, cam, figRoot, pose, slim, 0xFFFFFFFF);
            return;
        }
        Body b = focus;
        if (b == null || mode == Mode.LOADING) return;
        float t = modeTime - 1.35f;
        Vector3f p = new Vector3f();
        mesh.object(cam.depthOf(figPos) - .5f);
        for (Cube c : cubes) {
            float k = Ease.clamp((t - c.delay) / .6f);
            if (k >= 1) continue;
            float e = Ease.inCubic(k), bulge = (float) Math.sin(Math.PI * k);
            p.set(c.from).lerp(b.pos, e).add(c.sx * bulge * 1.4f, c.sy * bulge * 1.4f, c.sz * bulge * 1.4f);
            float half = 1f / 40f * (1 - .5f * e);
            int tint = Ease.shade(0xFFFFFFFF, c.light);
            Shapes.box(mesh, p, half, half, half, null, tint, Mesh.SKIN, c.u, c.v, null);
            if (k > .1f && c.sx > .38f) {
                float[] s = new float[3];
                if (cam.project(p.x, p.y, p.z, s)) mesh.glow(s[0], s[1], 6, 6, Ease.argb(Math.round(150 * bulge), 0xFFD9A0));
            }
        }
    }

    // ───── gökyüzü ve süsler ─────
    private void sky(Mesh mesh, int w, int h) {
        mesh.object(1e6f);
        mesh.quad(0, 0, 0, h, w, h, w, 0, 0xFF0B0A24, 0xFF1C1646, 0xFF241A4C, 0xFF0D0C2A, Mesh.COLOR);
        float[] p = new float[3];
        float[][] nebula = { { -.55f, -.15f, -.82f, .9f }, { .45f, -.45f, -.77f, .7f }, { .1f, -.75f, -.65f, 1.1f }, { -.2f, -.35f, .91f, .9f }, { .8f, -.3f, .52f, .8f } };
        int[] colors = { 0x5B3A9E, 0xB0447E, 0x2C4C9C, 0x6A3C90, 0x2F5FA8 };
        for (int i = 0; i < nebula.length; i++) {
            float[] n = nebula[i];
            if (!cam.projectDir(n[0], n[1], n[2], p)) continue;
            float breathe = 1 + .06f * (float) Math.sin(clock * .35f + i * 2);
            float r = h * .75f * n[3] * breathe;
            mesh.glow(p[0], p[1], r * 1.35f, r * .85f, Ease.argb(80, colors[i]));
        }
        float fade = animate ? Ease.clamp(intro / .9f) : 1;
        float turn = clock * .004f, cs = (float) Math.cos(turn), sn = (float) Math.sin(turn);
        int count = low ? 350 : stars.length;
        for (int i = 0; i < count; i++) {
            float[] s = stars[i];
            if (!cam.projectDir(s[0] * cs - s[2] * sn, s[1], s[0] * sn + s[2] * cs, p)) continue;
            if (p[0] < -2 || p[0] > w + 2 || p[1] < -2 || p[1] > h + 2) continue;
            float tw = .65f + .35f * (float) Math.sin(clock * (1 + s[3] * 2) + s[4]);
            float size = s[3] > .985f ? 1.6f : s[3] > .85f ? 1f : .6f;
            int col = s[3] > .93f ? 0xFFD9B0 : s[3] < .12f ? 0xB8CCFF : 0xFFFFFF;
            mesh.rect(p[0] - size / 2, p[1] - size / 2, p[0] + size / 2, p[1] + size / 2, Ease.argb(Math.round((90 + 165 * s[3]) * tw * fade), col), Mesh.ADD);
            if (s[3] > .985f) mesh.glow(p[0], p[1], 5 * tw, 5 * tw, Ease.argb(Math.round(70 * fade), col));
        }
        // kayan yıldız
        float cycle = clock % 9f;
        if (cycle < .8f && animate) {
            int n = (int) (clock / 9);
            float x = w * (.15f + .6f * ((n * 37 % 100) / 100f)) + cycle * w * .35f, y = h * (.08f + .25f * ((n * 53 % 100) / 100f)) + cycle * h * .18f;
            float a = (float) Math.sin(Math.PI * cycle / .8f);
            mesh.quad(x - w * .09f, y - h * .046f, x - w * .09f, y - h * .046f, x, y + .9f, x, y - .9f, 0x00FFFFFF, 0x00FFFFFF, Ease.argb(Math.round(230 * a), 0xFFFFFF), Ease.argb(Math.round(230 * a), 0xFFFFFF), Mesh.ADD);
        }
    }

    private void sun(Mesh mesh) {
        Vector3f c = new Vector3f();
        float[] p = new float[3];
        if (!cam.project(0, 0, 0, p)) return;
        float r = 1.6f * cam.scaleAt(p[2]), dim = mode == Mode.FOCUS || launching() ? .45f : 1;
        float pulse = 1 + .04f * (float) Math.sin(clock * 1.3f);
        mesh.object(cam.depthOf(c));
        mesh.glow(p[0], p[1], r * 3.6f * pulse, r * 3.6f * pulse, Ease.argb(Math.round(70 * dim), 0xFF8A4C));
        mesh.glow(p[0], p[1], r * 1.9f, r * 1.9f, Ease.argb(Math.round(130 * dim), 0xFFC27A));
        var rot = new org.joml.Matrix3f().rotateY(clock * .12f).rotateX(.42f).rotateZ(.3f);
        float time = clock;
        Shapes.cells(mesh, cam, c, 1.2f, rot, low ? 5 : 10, (x, y, z) -> {
            float n = Shapes.noise(x * 2.4f + time * .35f, y * 2.4f, z * 2.4f - time * .25f, 11);
            float k = Ease.clamp((n - .25f) * 2f);
            return k < .5f ? Ease.mix(0xFFE8612C, 0xFFFF9A45, k * 2) : Ease.mix(0xFFFF9A45, 0xFFFFE9A8, k * 2 - 1);
        }, null, 1);
        mesh.glow(p[0], p[1], r * 1.2f, r * 1.2f, Ease.argb(Math.round(32 * dim), 0xFFC27A));
    }

    private void overlays(Mesh mesh) {
        if (hovered != null && mode != Mode.LAUNCH && mode != Mode.LOADING && hovered.appear > .5f) {
            mesh.object(hovered.depth - 1.2f);
            float r = hovered.sr * (1.15f + .06f * (float) Math.sin(clock * 5));
            mesh.ring(hovered.sx, hovered.sy, r, 1f, Ease.argb(Math.round(220 * hovered.hover), 0xFF8A4C));
        }
        // uçuş izi
        if (mode == Mode.LAUNCH && animate && focus != null) {
            mesh.object(cam.depthOf(figPos) + .2f);
            float[] p = new float[3];
            float t = modeTime;
            for (int i = 0; i < 26; i++) {
                float back = Ease.inOutCubic(Ease.span(t - i * .022f, .3f, 1.25f));
                if (back <= 0 || back >= 1 || t > 1.7f) continue;
                Vector3f q = bezier(flyStart, flyMid, flyEnd, back);
                if (cam.project(q.x, q.y, q.z, p)) mesh.glow(p[0], p[1], 9 - i * .25f, 9 - i * .25f, Ease.argb(170 - i * 6, i < 8 ? 0xFFF0CC : 0xFF8A4C));
            }
            // gezegen küpleri emerken parlar
            float soak = Ease.span(t, 1.7f, .6f);
            if (soak > 0 && cam.project(focus.pos.x, focus.pos.y, focus.pos.z, p)) {
                mesh.object(focus.depth - .8f);
                float a = (float) Math.sin(Math.PI * soak);
                mesh.glow(p[0], p[1], focus.sr * (2 + 2 * soak), focus.sr * (2 + 2 * soak), Ease.argb(Math.round(170 * a), 0xFFE6B0));
                mesh.ring(p[0], p[1], focus.sr * (1 + 2.2f * soak), 1.2f, Ease.argb(Math.round(200 * (1 - soak)), 0xFFFFFF));
            }
        }
        // yükleme: gezegenin çevresinde dönen küp halkası
        if (mode == Mode.LOADING && focus != null) {
            float[] p = new float[3];
            int n = 24;
            for (int i = 0; i < n; i++) {
                float a = i * 6.2832f / n + clock * .9f;
                Vector3f q = new Vector3f((float) Math.cos(a) * 1.55f, (float) Math.sin(a) * .42f, (float) Math.sin(a) * 1.55f).add(focus.pos);
                if (!cam.project(q.x, q.y, q.z, p)) continue;
                mesh.object(cam.depthOf(q));
                boolean lit = i < loadProgress * n;
                if (lit) mesh.glow(p[0], p[1], 8, 8, Ease.argb(150, 0xFF8A4C));
                Shapes.box(mesh, q, .07f, .07f, .07f, new org.joml.Matrix3f().rotateY(clock * 3 + i).rotateX(.6f), lit ? 0xFFFFC27A : 0xFF4A4578, Mesh.COLOR, 0, 0, null);
            }
        }
    }

    private float loadProgress;

    public void progress(float p) { loadProgress = Math.max(0, Math.min(1, p)); }
}
