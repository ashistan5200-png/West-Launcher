package dev.west.hud.space;

import java.util.ArrayList;
import java.util.List;
import java.util.Locale;
import org.joml.Matrix3f;
import org.joml.Vector3f;

/**
 * Uzay menüsünün sahnesi: kesmesiz tek plan. Karakter başlangıçta bir noktada süzülür, arkasında dünyaların
 * dolandığı güneş vardır; "Tek oyunculu"da oraya, "Çok oyunculu"da yandaki yıldız kümesine uçar, kamera peşinden gider.
 * Tek kopyadır: alt ekranlar, yükleme ve dünyadan çıkış aynı sahneyi kaldığı yerden sürdürür.
 */
public final class SpaceScene {
    public enum Mode { HOME, WORLDS, SERVERS, FOCUS, LAUNCH, LOADING }

    private static final SpaceScene INSTANCE = new SpaceScene();

    public static SpaceScene get() { return INSTANCE; }

    /** Oyna'ya basıldıktan ne kadar sonra dünya yüklenmeye başlar (karakter o sırada seyir uçuşuna geçmiş olur) */
    private static final float LAUNCH_SECONDS = 2.35f;
    /** Yükleme bitince gezegene dalış */
    public static final float DIVE_SECONDS = 1.0f;

    private static final Vector3f HOME = new Vector3f(0, 0, 0), SUN = new Vector3f(-12.1f, -2.4f, -25), CLUSTER = new Vector3f(-25, 2.5f, 7);
    /** Seyir uçuşunda karakter küçülür: kamera gezegene yaklaşırken uzaklık ve büyüklük duygusu */
    private static final float TINY = .42f;
    /** Kümelere bakış yönü (dünyalar, sunucular) ve yörünge düzleminin kameraya doğru eğimi */
    private static final float[] VIEW = { .34f, 1.75f };
    private static final float TILT = .29f;

    public boolean slim, low, animate = true;

    private final Motion.Clock timer = new Motion.Clock();
    private Mode mode = Mode.HOME, galaxy = Mode.WORLDS;
    private float clock, modeTime, orbit, orbitSpeed = 1;

    // ── kamera: bir noktanın çevresinde küresel koordinatlar; her kanal ayrı ayrı yumuşar ──
    private final Cam cam = new Cam(), ideal = new Cam();
    private static final int PX = 0, PY = 1, PZ = 2, YAW = 3, PITCH = 4, DIST = 5, SX = 6, SY = 7, FOV = 8, ROLL = 9;
    private final Motion.Smooth[] rig = new Motion.Smooth[10];
    private final float[] want = new float[10];
    private float rigSpeed = 3, hold, launchLength = 2.35f;
    private boolean rigKnown;
    private float shake, lookX, lookY, mouseX, mouseY;

    private final Astronaut man = new Astronaut();
    private final Motion.Smooth size = new Motion.Smooth(1);
    private final Vector3f spot = new Vector3f(), aim = new Vector3f(), stream = new Vector3f(), sway = new Vector3f();
    private final Vector3f aim2 = new Vector3f(), sight = new Vector3f();
    private float bank, solo;
    /** Ana menüden ayrılalı kaç saniye oldu */
    private float away = 1e9f;
    private final Fx fx = new Fx();
    private final Sky sky = new Sky();
    private final Voxels.Light light = new Voxels.Light();
    private final Vector3f tmp = new Vector3f(), axis = new Vector3f(0, 0, 1);

    private final List<Body> worlds = new ArrayList<>(), servers = new ArrayList<>();
    private Body focus, hovered;
    private String filter = "";
    private float far = 1;

    private float entrance = 1e9f, returnTime = -1, idle, bitClock, power, rush, asideTime = 1e9f, aside;
    /** Seyirde güneş hangi yanda kalıyor (kamera öbür yana açılır) */
    private float sunSide = 1;
    private boolean fromWhite, started, dive, wantDive;
    private float diveTime, loadGoal, loadShown;
    private int acts, pokes;
    private final Mesh meshA = new Mesh(), meshB = new Mesh();
    private boolean flip;
    private int width = 480, height = 270;

    private SpaceScene() {
        for (int i = 0; i < rig.length; i++) rig[i] = new Motion.Smooth();
    }

    // ───── durum ─────
    public Mode mode() { return mode; }

    public Mode galaxy() { return galaxy; }

    public Body focused() { return focus; }

    public Body hovered() { return hovered; }

    public float modeTime() { return modeTime; }

    public List<Body> bodies() { return galaxy == Mode.SERVERS ? servers : worlds; }

    public List<Body> worlds() { return worlds; }

    public List<Body> servers() { return servers; }

    public boolean launching() { return mode == Mode.LAUNCH || mode == Mode.LOADING; }

    public boolean launchDone() { return mode == Mode.LAUNCH && modeTime >= (animate ? launchLength : .2f); }

    public float screenX(Body b) { return b.sx; }

    public float screenY(Body b) { return b.sy; }

    public float screenRadius(Body b) { return b.sr; }

    public float appear(Body b) { return b.sr <= 0 ? 0 : b.appear.x; }

    /** Gezegen adı bu noktada güneşin üstüne düşer mi */
    public boolean overStar(float x, float y) {
        Vector3f c = galaxy == Mode.SERVERS ? CLUSTER : SUN;
        float[] p = new float[3];
        if (!cam.project(c.x, c.y, c.z, p)) return false;
        float r = 1.5f * cam.scaleAt(p[2]);
        return Math.hypot(x - p[0], y - p[1]) < r + 6;
    }

    public void pointer(float nx, float ny) {
        mouseX = Motion.clamp(nx, -1, 1);
        mouseY = Motion.clamp(ny, -1, 1);
    }

    public void filter(String f) { filter = f.toLowerCase(Locale.ROOT); }

    /** Karakteri fareyle çevirme: dönme hızı verir, yay onu geri getirir */
    public void drag(float dx) { man.poke(dx * .55f); }

    /** Karaktere tıklandı mı */
    public boolean onFigure(float x, float y) {
        float[] p = new float[3];
        if (!cam.project(man.pos.x, man.pos.y, man.pos.z, p)) return false;
        float r = cam.scaleAt(p[2]) * man.scale;
        return Math.abs(x - p[0]) < r * .55f && Math.abs(y - p[1]) < r;
    }

    public void poke() {
        if (man.flying() || (man.act() == Astronaut.Act.FLIP || man.act() == Astronaut.Act.TWIRL) && man.actTime() < 2) return;
        Astronaut.Act[] list = { Astronaut.Act.FLIP, Astronaut.Act.TWIRL, Astronaut.Act.WAVE };
        man.act(list[pokes++ % 3]);
        idle = 0;
    }

    /** Menü ne kadar içeride (0 dışarıda, 1 yerinde) */
    public float menuIn() {
        if (!animate) return mode == Mode.HOME ? 1 : 0;
        if (mode != Mode.HOME) return 1 - Motion.ease(away / .5f);
        return Motion.out(Math.min(entrance - 1.75f, modeTime - .55f) / .8f);
    }

    /** Galaksi ve kart arayüzü için giriş */
    public float panelIn(float delay) { return animate ? Motion.out((modeTime - delay) / .6f) : 1; }

    /** Dünyadan çıkılıyor: beyazın içinden uzaya geri dönüş */
    public void beginReturn() {
        reset();
        returnTime = 0;
        enter(true);
    }

    public boolean returning() { return returnTime >= 0; }

    /** Ana ekrana sıfırla (dünya açıldı ya da vazgeçildi) */
    public void reset() {
        mode = Mode.HOME;
        away = 1e9f;
        hold = 0;
        galaxy = Mode.WORLDS;
        modeTime = 10;
        focus = null;
        hovered = null;
        dive = wantDive = false;
        loadGoal = loadShown = 0;
        filter = "";
        fx.clear();
        stream.zero();
        size.snap(1);
        man.scale = 1;
        man.lean = 0;
        man.place(HOME);
        rigKnown = false;
        worlds.removeIf(b -> b.formed < 1 || b.key.startsWith("#fresh"));
    }

    /** Karakter uzaklardan gelip yerine yerleşir. */
    private void enter(boolean white) {
        if (!animate) {
            entrance = 1e9f;
            size.snap(1);
            man.place(HOME);
            shot(Mode.HOME);
            for (int i = 0; i < rig.length; i++) rig[i].snap(want[i]);
            rigKnown = true;
            aimCamera();
            return;
        }
        fromWhite = white;
        entrance = 0;
        idle = -2;
        fx.clear();
        man.place(white ? tmp.set(3.6f, -7.5f, -9) : tmp.set(SUN).add(-1.2f, 1.6f, 3));
        size.snap(white ? .8f : .3f);
        man.flyTo(HOME, 0, white ? 2.5f : 2.7f, white ? new Vector3f(-2.6f, 1.2f, 0) : new Vector3f(-6.5f, 3.2f, 0), 1);
        shot(Mode.HOME);
        want[YAW] += white ? -.75f : .62f;
        want[PITCH] += white ? -.22f : .16f;
        want[DIST] += white ? 1.8f : 3.2f;
        want[FOV] += 8;
        want[SX] = white ? .20f : .12f;
        want[ROLL] = white ? .10f : -.07f;
        for (int i = 0; i < rig.length; i++) rig[i].snap(want[i]);
        rigKnown = true;
        rigSpeed = 1.9f;
    }

    public void setBodies(Mode kind, List<Body> list) {
        List<Body> mine = kind == Mode.SERVERS ? servers : worlds, old = new ArrayList<>(mine);
        mine.clear();
        int fresh = 0;
        for (int i = 0; i < list.size(); i++) {
            Body b = list.get(i);
            b.index = i;
            place(b, i, list.size(), kind);
            Body was = null;
            for (Body o : old) if (o.key.equals(b.key)) was = o;
            if (was != null) {
                b.appear.x = was.appear.x;
                b.appear.v = was.appear.v;
                b.hover.x = was.hover.x;
                b.spin = was.spin;
                b.dim = was.dim;
                b.pos.set(was.pos);
                if (was == focus) focus = b;
                if (was == hovered) hovered = b;
                old.remove(was);
            } else b.appearDelay = old.isEmpty() && !started ? 0 : .10f * fresh++;
            mine.add(b);
        }
        // silinenler küçülerek kaybolur
        for (Body o : old) if (!o.dying && o.kind == Body.Kind.WORLD && o.appear.x > .3f) {
            o.dying = true;
            mine.add(o);
        }
        orbits(0);
    }

    private static void place(Body b, int i, int count, Mode kind) {
        // iç içe halkalar; ilk sıradaki (en son oynanan) dünya kameraya en yakın yerde başlar
        int ring = 0, start = 0, cap = 6;
        while (i >= start + cap) {
            start += cap;
            cap += 4;
            ring++;
        }
        int in = Math.min(cap, count - start);
        b.ring = 5.1f + ring * 2.8f;
        float step = 6.2832f / Math.max(in, ring == 0 ? 5 : 1);
        int k = i - start;
        b.angle = 1.95f + ring * .5f + ((k & 1) == 0 ? -(k / 2) * step : (k + 1) / 2 * step);
        b.size = b.add() ? .58f : .82f;
    }

    public void go(Mode next) {
        if (next == mode) return;
        Mode prev = mode;
        if (prev == Mode.HOME) away = 0;
        mode = next;
        modeTime = 0;
        idle = 0;
        entrance = 1e9f;
        hovered = null;
        switch (next) {
            case HOME -> {
                focus = null;
                land(prev == Mode.FOCUS ? 2.5f : 2.3f, .34f, 0);
            }
            case WORLDS, SERVERS -> {
                galaxy = next;
                focus = null;
                // gezegenden dönerken önce kamera açılır, karakter genişleyen kadrajın içinden uçar
                land(prev == Mode.HOME ? 2.1f : 2.2f, prev == Mode.HOME ? .42f : .50f, prev == Mode.HOME ? 1 : 0);
                hold = prev == Mode.HOME ? .62f : 0;
            }
            default -> {}
        }
    }

    /** Yeni durumun durak yerine uç */
    private void land(float length, float wind, float rolls) {
        boolean back = (mode == Mode.WORLDS || mode == Mode.SERVERS) && rolls == 0;
        shot(mode);
        anchor(mode, spot);
        tmp.set(spot).sub(man.pos);
        float d = tmp.length();
        Vector3f up = new Vector3f(0, Math.min(1.1f, d * .06f), 0);
        // hedefe yandan bir kavis: düz çizgide gitmez
        tmp.cross(0, 1, 0);
        if (tmp.lengthSquared() > 1e-4f) up.fma((mode == Mode.HOME ? 1 : back ? 2.5f : -1) * Math.min(1.6f, d * .07f), tmp.normalize());
        if (animate) man.flyTo(spot, wind, length, up, rolls);
        else {
            man.place(spot);
            rigKnown = false;
        }
        rigSpeed = back ? 3.4f : 2.2f;
    }

    public void focus(Body b) {
        focus = b;
        mode = Mode.FOCUS;
        modeTime = 0;
        hovered = null;
        land(1.65f, .22f, 0);
    }

    public void launch(Body b) {
        focus = b;
        hovered = null;
        entrance = 1e9f;
        if (mode == Mode.HOME) away = 0;
        mode = Mode.LAUNCH;
        modeTime = 0;
        dive = wantDive = false;
        loadGoal = loadShown = 0;
        // yaklaşma ekseni: gezegenden karaktere doğru, biraz yukarıdan
        // güneş yanda kadrajın dışında kalsın diye yörüngeye teğet
        Vector3f c = galaxy == Mode.SERVERS ? CLUSTER : SUN;
        float ox = b.pos.x - c.x, oz = b.pos.z - c.z, l = (float) Math.hypot(ox, oz);
        ox /= l;
        oz /= l;
        sunSide = (man.pos.x - b.pos.x) * oz - (man.pos.z - b.pos.z) * ox < 0 ? -1 : 1;
        axis.set(oz * sunSide - ox * .28f, .24f, -ox * sunSide - oz * .28f).normalize();
        shot(mode);
        anchor(mode, spot);
        float d = tmp.set(spot).sub(man.pos).length();
        Vector3f side = new Vector3f(axis).cross(0, 1, 0).normalize();
        boolean longWay = d > 9;
        launchLength = longWay ? 3.2f : LAUNCH_SECONDS;
        hold = longWay ? .95f : 0;
        if (animate) man.flyTo(spot, .46f, longWay ? 2.3f : 1.75f, side.mul(longWay ? .9f : .95f).add(0, longWay ? 1.3f : .75f, 0), 1);
        else {
            man.place(spot);
            rigKnown = false;
        }
        rigSpeed = 2.4f;
    }

    /** Listede olmayabilecek bir dünyaya (ana ekrandaki düğme) uç */
    public void launchInto(Body b) {
        galaxy = b.kind == Body.Kind.SERVER ? Mode.SERVERS : Mode.WORLDS;
        List<Body> l = bodies();
        if (!l.contains(b)) {
            place(b, 0, 1, galaxy);
            l.removeIf(o -> o.key.equals(b.key));
            l.add(0, b);
            orbits(0);
        }
        launch(b);
    }

    /** Yeni kurulan dünya: gezegen yükleme ilerledikçe küp küp oluşur */
    public void launchNew(Body b) {
        b.formed = 0;
        b.appear.x = 1;
        launchInto(b);
    }

    public void loading() {
        if (mode == Mode.LAUNCH && modeTime >= launchLength * .6f || !animate) {
            if (mode != Mode.LOADING) modeTime = 0;
            mode = Mode.LOADING;
        }
    }

    public void progress(float p) { loadGoal = Math.max(loadGoal, Motion.clamp(p)); }

    /** Dünya hazır: karakter gezegene dalar, ekran beyaza boğulur. {@link #diveDone} olunca dünya görünebilir. */
    public void dive() {
        if (dive) return;
        loadGoal = 1;
        // çok hızlı yüklenen dünyada önce seyre geçmesi beklenir
        if (animate && mode == Mode.LAUNCH && modeTime < launchLength * .92f) {
            wantDive = true;
            return;
        }
        wantDive = false;
        dive = true;
        diveTime = 0;
    }

    public boolean diveDone() { return dive && diveTime >= DIVE_SECONDS; }

    public Body pick(float mx, float my) {
        Body best = null;
        for (Body b : bodies()) {
            if (b.dying || b.appear.x < .7f || b.sr <= 0 || !matches(b)) continue;
            float dx = mx - b.sx, dy = my - b.sy, r = Math.max(8, b.sr * 1.12f);
            if (dx * dx + dy * dy <= r * r && (best == null || b.depth < best.depth)) best = b;
        }
        return best;
    }

    public void hover(Body b) { hovered = b; }

    private boolean matches(Body b) { return filter.isEmpty() || b.add() || b.name.toLowerCase(Locale.ROOT).contains(filter); }

    // ───── zaman ─────
    public Mesh frame(int w, int h) { return frame(w, h, timer.tick(), false); }

    /** Alt ekranların (ayarlar, dünya oluşturma…) arkasında: sahne sürer, kamera karakterden gökyüzüne döner */
    public Mesh backdrop(int w, int h) { return frame(w, h, timer.tick(), true); }

    public Mesh frame(int w, int h, float dt, boolean behind) {
        width = Math.max(1, w);
        height = Math.max(1, h);
        if (!started) {
            started = true;
            enter(false);
        }
        aside = behind ? 1 : 0;
        dt = Math.min(dt, .25f);
        int n = Math.max(1, (int) Math.ceil(dt / Motion.STEP - 1e-3f));
        if (dt > 0) for (int i = 0; i < n; i++) step(dt / n);
        aimCamera();
        fx.frame(cam, dt);
        man.update(slim);
        return draw();
    }

    private void step(float h) {
        clock += h;
        modeTime += h;
        away += h;
        entrance += h;
        if (returnTime >= 0 && (returnTime += h) > 3.2f) returnTime = -1;
        if (wantDive) dive();
        if (dive) diveTime += h;
        loadShown = Motion.follow(loadShown, loadGoal, 1.6f, h);
        lookX = Motion.follow(lookX, mouseX, 3.2f, h);
        lookY = Motion.follow(lookY, mouseY, 3.2f, h);
        orbitSpeed = Motion.follow(orbitSpeed, mode == Mode.FOCUS || launching() ? 0 : hovered != null ? .12f : 1, 2.5f, h);
        if (animate) orbit += h * orbitSpeed;
        orbits(h);
        camera(h);
        astronaut(h);
        effects(h);
    }

    private void orbits(float h) {
        float reach = 5.1f;
        for (Body b : bodies()) if (!b.dying) reach = Math.max(reach, b.ring);
        far = h == 0 && !started ? reach / 5.1f : Motion.follow(far, reach / 5.1f, 2, h);
        for (int g = 0; g < 2; g++) {
            List<Body> l = g == 0 ? worlds : servers;
            Vector3f c = g == 0 ? SUN : CLUSTER;
            l.removeIf(b -> b.dying && b.appear.x < .02f);
            for (Body b : l) {
                float a = b.angle + orbit * .10f / b.ring;
                float ca = (float) Math.cos(a) * b.ring, sa = (float) Math.sin(a) * b.ring, v = VIEW[g], cv = (float) Math.cos(v), sv = (float) Math.sin(v);
                // sa: kameraya doğru; öndeki yarı aşağıda, arkadaki yukarıda kalsın diye düzlem eğik
                b.pos.set(c.x + ca * cv + sa * sv, c.y - sa * TILT + ca * .10f + .30f * Motion.noise(a * 1.3f, b.seed & 63), c.z - ca * sv + sa * cv);
                boolean on = b == focus;
                if (b.formed < 1) b.formed = Math.min(on && mode == Mode.LOADING ? .06f + .94f * loadShown : .05f, 1);
                // yolun üstündeki komşular uçuş boyunca kenara çekilir; hedef yaklaştıkça büyür
                float clear = 1;
                if (launching() && !on && g == (galaxy == Mode.SERVERS ? 1 : 0)) {
                    // hem yolda duranlar hem de hedefin tam arkasına düşenler
                    aim2.set(axis).lerp(sight.set(cam.eye).sub(focus.pos).normalize(), Motion.ease(modeTime + (mode == Mode.LOADING ? 1 : 0))).normalize();
                    tmp.set(b.pos).sub(focus.pos);
                    float along = tmp.dot(aim2);
                    clear = Motion.ease((tmp.fma(-along, aim2).length() - 1.7f) / 2.2f);
                }
                b.aside = Motion.follow(b.aside, clear, 4, h);
                b.swell = Motion.follow(b.swell, on && launching() ? 1.25f + .65f * loadShown : 1, 1.8f, h);
                b.step(h, b == hovered, focus != null && !on && l == bodies() ? .35f : matches(b) ? 1 : .25f, matches(b) ? 1 : .5f);
            }
        }
    }

    // ───── kamera ─────
    /** Durumun çerçevesi (hedef kanallar) */
    private void shot(Mode m) {
        float n1 = animate ? Motion.noise(clock * .10f, 41) : 0, n2 = animate ? Motion.noise(clock * .083f, 42) : 0, n3 = animate ? Motion.noise(clock * .07f, 43) : 0;
        want[ROLL] = .012f * n3;
        switch (m) {
            case HOME -> set(HOME.x, HOME.y + .02f, HOME.z, .17f + .05f * n1, -.07f + .025f * n2, 6.0f, .54f, -.17f, 42);
            case WORLDS, SERVERS -> {
                Vector3f c = m == Mode.WORLDS ? SUN : CLUSTER;
                float d = 5.1f * far * 2.0f + 4.7f;
                set(c.x, c.y - .3f - (far - 1) * .8f, c.z, VIEW[m == Mode.WORLDS ? 0 : 1] + .03f * n1, .36f + .015f * n2, d, -.13f, .13f, 45);
            }
            case FOCUS -> {
                Body b = focus;
                Vector3f c = galaxy == Mode.WORLDS ? SUN : CLUSTER;
                // teğet yönünden bak: güneş kadrajın dışında kalır ve gezegeni yandan aydınlatır
                float ox = b.pos.x - c.x, oz = b.pos.z - c.z, l = (float) Math.hypot(ox, oz);
                ox /= l;
                oz /= l;
                float gy = VIEW[galaxy == Mode.WORLDS ? 0 : 1], tx = oz, tz = -ox;
                if (tx * Math.sin(gy) + tz * Math.cos(gy) < 0) { tx = -tx; tz = -tz; }
                float ex = tx * .95f + ox * .34f, ez = tz * .95f + oz * .34f;
                set(b.pos.x, b.pos.y, b.pos.z, (float) Math.atan2(ex, ez) + .04f * n1, .22f + .02f * n2, 5.6f, .30f, .06f, 40);
            }
            default -> {
                Body b = focus;
                anchor(m, aim);
                float close = Motion.ease(diveTime / DIVE_SECONDS), d = dive ? close : 0;
                float yaw = (float) Math.atan2(axis.x, axis.z), pitch = (float) Math.asin(axis.y);
                // karakterin arkasında, biraz yukarıda ve yanda
                float ahead = Motion.lerp(.42f, 1, d);
                set(Motion.lerp(aim.x, b.pos.x, ahead), Motion.lerp(aim.y, b.pos.y, ahead), Motion.lerp(aim.z, b.pos.z, ahead),
                        yaw + sunSide * (.46f * (1 - d) + .10f * n1), pitch + .17f * (1 - d) + .05f * n2, Motion.lerp(4.7f, 1.6f, d), 0, .03f, 46 + 24 * d);
                want[ROLL] = .05f * n3 - bank * .10f;
            }
        }
    }

    private void set(float x, float y, float z, float yaw, float pitch, float dist, float sx, float sy, float fov) {
        want[PX] = x; want[PY] = y; want[PZ] = z; want[YAW] = yaw; want[PITCH] = pitch; want[DIST] = dist; want[SX] = sx; want[SY] = sy; want[FOV] = fov;
    }

    /** Durumda karakterin duracağı yer: ideal kadrajın sabit bir noktası */
    private void anchor(Mode m, Vector3f out) {
        switch (m) {
            case HOME -> out.set(HOME);
            case WORLDS, SERVERS, FOCUS -> {
                float save = clock;
                clock = 0;
                float[] keep = want.clone();
                shot(m);
                toCam(ideal, want[PX], want[PY], want[PZ], want[YAW], want[PITCH], want[DIST], want[SX], want[SY], want[FOV], 0);
                System.arraycopy(keep, 0, want, 0, keep.length);
                clock = save;
                if (m == Mode.FOCUS) ideal.screenPoint(.71f, -.34f, 5.4f, out);
                else ideal.screenPoint(.80f, -.42f, 6.6f, out);
            }
            default -> {
                float d = Motion.lerp(4.7f, 3.5f, Motion.ease(loadShown));
                Vector3f side = tmp.set(axis).cross(0, 1, 0).normalize();
                out.set(focus.pos).fma(d, axis).fma(-.10f, side).add(0, -.10f, 0).add(sway);
                if (dive) out.lerp(focus.pos, Motion.in(diveTime / (DIVE_SECONDS * .92f)) * .86f);
            }
        }
    }

    private void toCam(Cam c, float x, float y, float z, float yaw, float pitch, float dist, float sx, float sy, float fov, float roll) {
        float cp = (float) Math.cos(pitch);
        c.eye.set(x + (float) Math.sin(yaw) * cp * dist, y + (float) Math.sin(pitch) * dist, z + (float) Math.cos(yaw) * cp * dist);
        c.lookAt(x, y, z);
        c.shiftX = sx;
        c.shiftY = sy;
        c.fov = fov;
        c.roll = roll;
        c.prepare(width, height);
    }

    private void camera(float h) {
        // büyük yolculukta kamera önce karakterin kurulmasını bekler, o fırlayınca peşine takılır
        hold -= h;
        shot(hold > 0 && animate ? Mode.HOME : mode);
        // fare: küçük bir paralaks
        float g = mode == Mode.HOME ? 1 : mode == Mode.FOCUS ? .5f : launching() ? 0 : .7f;
        want[YAW] += lookX * .07f * g;
        want[PITCH] -= lookY * .045f * g;
        if (aside > 0) {
            // karakter kadrajın sağ altından çıkar, menünün arkasında gökyüzü kalır
            want[YAW] += .34f;
            want[PITCH] -= .30f;
            want[SX] += .62f;
            want[SY] -= .75f;
            want[FOV] += 6;
        }
        if (mode == Mode.LAUNCH && man.flying()) {
            // kurulurken yaklaş, fırlayınca geride kal ve görüş açısını aç
            float kick = man.sinceKick();
            want[FOV] += kick < 0 ? -5 : 15 * Motion.bump(Motion.span(kick, -.1f, 1.5f));
        }
        float goal = aside > 0 ? 3.2f : mode == Mode.FOCUS ? 3.7f : mode == Mode.LAUNCH ? 3.5f : mode == Mode.LOADING ? dive ? 8f : 3.2f : entrance < 4 ? 2.1f : 3.1f;
        rigSpeed = Motion.follow(rigSpeed, goal, 2.4f, h);
        if (!rigKnown || !animate) {
            for (int i = 0; i < rig.length; i++) rig[i].snap(want[i]);
            rigKnown = true;
            return;
        }
        rig[YAW].shift(6.28319f * Math.round((want[YAW] - rig[YAW].y) / 6.28319f));
        for (int i = 0; i < rig.length; i++) {
            // dönüş önde gider, yaklaşma arkadan gelir: kanallar aynı anda başlayıp bitmez
            // yola çıkarken bakış noktası önden gider ki karakter kadrajda kalsın
            float k = mode == Mode.LAUNCH && i <= PZ ? 1.4f : i == YAW || i == PITCH ? 1.12f : i == DIST ? .92f : i == FOV ? 1.3f : 1;
            rig[i].step(want[i], rigSpeed * k, h);
        }
    }

    private void aimCamera() {
        toCam(cam, rig[PX].y, rig[PY].y, rig[PZ].y, rig[YAW].y, rig[PITCH].y, rig[DIST].y, rig[SX].y, rig[SY].y, rig[FOV].y, rig[ROLL].y);
        if (shake > .001f) {
            float s = shake * cam.height * .012f;
            cam.cx += s * Motion.noise(clock * 11, 61);
            cam.cy += s * Motion.noise(clock * 13, 62);
        }
    }

    // ───── karakter ─────
    private void astronaut(float h) {
        boolean cruise = launching();
        anchor(mode, spot);
        size.step(cruise ? TINY * (dive ? 1 - .75f * Motion.ease(diveTime / DIVE_SECONDS) : 1) : 1, cruise ? 5.2f : entrance < 4 ? 3.4f : 4, h);
        man.scale = size.y;
        float n = clock * .16f, amp = .10f * man.scale;
        if (animate) spot.add(amp * Motion.noise(n, 71), amp * 1.3f * Motion.noise(n * 1.2f, 72), amp * Motion.noise(n * .9f, 73));
        switch (mode) {
            case HOME -> {
                tmp.set(cam.eye).sub(man.pos).normalize();
                float turn = -.55f + lookX * .22f;
                float c = (float) Math.cos(turn), s = (float) Math.sin(turn);
                man.face.set(tmp.x * c + tmp.z * s, 0, -tmp.x * s + tmp.z * c).normalize();
                man.gaze.set(cam.eye).fma(lookX * 2.6f - .5f, cam.r).fma(lookY * 1.6f, cam.u);
            }
            case WORLDS, SERVERS, FOCUS -> {
                Vector3f at = hovered != null ? hovered.pos : focus != null ? focus.pos : mode == Mode.SERVERS ? CLUSTER : SUN;
                aim.lerp(at, 1 - (float) Math.exp(-5 * h));
                tmp.set(aim).sub(man.pos).normalize();
                // yüzü biraz kameraya açık dursun: tam sırt yerine üç çeyrek
                tmp.fma(-.42f, cam.r).normalize();
                man.face.set(tmp.x, tmp.y * .5f, tmp.z);
                man.gaze.set(aim);
            }
            default -> {
                man.face.set(axis).negate();
                man.gaze.set(focus.pos);
            }
        }
        // seyir: yanlara salınır, salındığı yana yatar
        float side = .34f * Motion.noise(clock * .33f, 81), up = .16f * Motion.noise(clock * .29f, 82), w = cruise ? 1 : 0;
        float before = sway.x;
        tmp.set(axis).cross(0, 1, 0);
        if (tmp.lengthSquared() > 1e-4f) tmp.normalize();
        sway.lerp(tmp.mul(side * w).add(0, up * w, 0), 1 - (float) Math.exp(-3 * h));
        bank = Motion.follow(bank, cruise ? Motion.clamp((Motion.noise(clock * .33f + .25f, 81) - Motion.noise(clock * .33f, 81)) * 1.5f, -.6f, .6f) : 0, 4, h);
        man.bank = -bank;
        boolean steady = cruise && man.past(.5f);
        man.heading(tmp.set(axis).negate(), Motion.follow(man.lean, steady ? 1 : 0, 5, h), h);
        if (animate) man.step(h, spot);
        else {
            man.place(spot);
            man.step(h, spot);
        }
        man.musing = mode == Mode.WORLDS || mode == Mode.SERVERS || mode == Mode.FOCUS;
        if (mode == Mode.HOME && entrance > 4 && aside == 0 && animate && man.act() == Astronaut.Act.NONE && !man.flying()) {
            // önce selam verir, sonra aralarda dinlenerek sırayla oyalanır
            idle += h;
            if (idle > (acts == 0 ? 1.2f : acts == 1 ? 4 : 9)) {
                Astronaut.Act[] list = { Astronaut.Act.WAVE, Astronaut.Act.SOAR, Astronaut.Act.SALUTE, Astronaut.Act.SOAR, Astronaut.Act.FLIP, Astronaut.Act.SOAR, Astronaut.Act.JUGGLE, Astronaut.Act.SOAR, Astronaut.Act.SCOUT, Astronaut.Act.SOAR, Astronaut.Act.TWIRL, Astronaut.Act.SOAR };
                man.act(list[acts++ % list.length]);
                idle = 0;
            }
        }
    }

    private void effects(float h) {
        boolean cruise = launching();
        // seyirde yıldız tozu karakterin üstüne üstüne akar
        float speed = !cruise || man.sinceKick() < 0 ? 0 : dive ? 15 : 6.5f;
        float k = 1 - (float) Math.exp(-2.6f * h);
        boolean soar = man.act() == Astronaut.Act.SOAR && man.actTime() > Moves.SOAR_FROM && man.actTime() < Moves.SOAR_TO;
        if (soar) {
            // yerinde uçar: yıldızlar ve iz yanından akar
            float a = man.body.pose[Clip.TY];
            man.turn.q.transform(tmp.set((float) Math.sin(a), .18f, (float) Math.cos(a))).normalize().mul(-6);
        } else tmp.set(axis).mul(speed);
        stream.lerp(tmp, k);
        float rel = man.vel.length() / man.scale;
        float want = !animate ? 0 : soar ? .8f : cruise && man.sinceKick() > 0 ? 1 : man.flying() && man.sinceKick() > 0 ? Motion.ease((rel - 2.4f) / 5) : 0;
        power = Motion.follow(power, want, want > power ? 9 : 5, h);
        man.update(slim);
        Vector3f f = man.figure.feet;
        fx.trail(f.x, f.y, f.z, power, h, stream);
        solo = Motion.follow(solo, mode == Mode.FOCUS ? 1 : 0, 3, h);
        bitClock += h * power * (cruise ? 26 : 34);
        while (bitClock > 1) {
            bitClock--;
            float s = man.scale;
            fx.bit(f.x + fx.spread() * .08f * s, f.y + fx.spread() * .08f * s, f.z + fx.spread() * .08f * s,
                    -man.vel.x * .12f + fx.spread() * .7f * s, -man.vel.y * .12f + fx.spread() * .7f * s, -man.vel.z * .12f + fx.spread() * .7f * s,
                    s * (.018f + .03f * fx.random.nextFloat()), .5f + .7f * fx.random.nextFloat(), 0xFFFFE2B0, true, 1.4f);
        }
        // fırlama anı: ayakların altından küçük bir küp patlaması
        if (animate && man.flying() && man.sinceKick() >= 0 && man.sinceKick() < h && entrance > 4) {
            float s = man.scale;
            for (int i = 0; i < 22; i++) {
                float a = i * 6.2832f / 22, r = 1.5f + fx.random.nextFloat();
                tmp.set((float) Math.cos(a) * r, fx.spread() * .8f - .8f, (float) Math.sin(a) * r).mul(s);
                man.turn.q.transform(tmp);
                fx.bit(f.x, f.y, f.z, tmp.x, tmp.y, tmp.z, s * (.022f + .035f * fx.random.nextFloat()), .6f + .5f * fx.random.nextFloat(), 0xFFFFD9A0, true, 2.8f);
            }
        }
        tricks(h);
        fx.step(h, stream);
        rush = Motion.follow(rush, dive ? 1 : mode == Mode.LAUNCH && man.sinceKick() > 0 ? .55f * Motion.bump(Motion.span(man.sinceKick(), 0, 1.5f)) : 0, 6, h);
        shake = Motion.follow(shake, dive ? 1.1f : mode == Mode.LAUNCH ? .5f * Motion.bump(Motion.span(man.sinceKick(), 0, .9f)) : 0, 9, h);
    }

    /** Karakterin elinden eline attığı ışıklı küp */
    private final Vector3f cube = new Vector3f(), thrown = new Vector3f(), cubeVel = new Vector3f(), palm = new Vector3f();
    private float cubeSize, trickClock;
    private boolean loose;

    /** Oyalanma hareketlerinin eşyası ve ışıltısı */
    private void tricks(float h) {
        Astronaut.Act act = man.act();
        float t = man.actTime(), s = man.scale;
        if (act == Astronaut.Act.JUGGLE && t > Moves.SPAWN && t < Moves.LETGO) {
            loose = false;
            cubeSize = Motion.follow(cubeSize, 1, 9, h);
            int last = -1;
            for (int i = 0; i < Moves.TOSS.length; i++) if (t >= Moves.TOSS[i]) last = i;
            // çift atışlar sağdan sola
            boolean from = last % 2 == 0;
            float u = last < 0 ? 1 : Motion.clamp((t - Moves.TOSS[last]) / Moves.AIR);
            palm(last < 0 || !from, palm);
            tmp.set(cube);
            if (u < 1) {
                if (t - h < Moves.TOSS[last]) thrown.set(cube);
                cube.set(thrown).lerp(palm, u).add(0, .72f * s * 4 * u * (1 - u), 0);
            } else cube.set(palm);
            cubeVel.set(cube).sub(tmp).div(h);
            man.gaze.lerp(cube, .8f);
        } else if (cubeSize > 0) {
            // yukarı fırlatılan küp uzaklaşıp ışık tozuna dağılır
            if (!loose) {
                loose = true;
                if (act == Astronaut.Act.JUGGLE) cubeVel.set(cam.r).mul(-.5f).fma(3.1f, cam.u).fma(1.2f, cam.f).mul(s);
                else cubeVel.zero();
            }
            cube.fma(h, cubeVel);
            float before = cubeSize;
            cubeSize -= h * (act == Astronaut.Act.JUGGLE ? .85f : 3);
            if (act == Astronaut.Act.JUGGLE) man.gaze.set(cube);
            if (before > .12f && cubeSize <= .12f) {
                for (int i = 0; i < 26; i++) fx.bit(cube.x, cube.y, cube.z, fx.spread() * 1.6f * s, fx.spread() * 1.6f * s, fx.spread() * 1.6f * s, s * (.016f + .026f * fx.random.nextFloat()), .6f + .6f * fx.random.nextFloat(), 0xFFFFE2B0, true, 1.8f);
                cubeSize = 0;
            }
        }
        boolean spinning = act == Astronaut.Act.FLIP && t > .55f && t < 1.6f || act == Astronaut.Act.TWIRL && t > .75f && t < 2;
        trickClock += h * (spinning ? 46 : cubeSize > 0 && loose ? 30 : 0);
        while (trickClock > 1) {
            trickClock--;
            Vector3f at = !spinning ? cube : fx.random.nextBoolean() ? man.figure.rightHand : man.figure.leftHand;
            fx.bit(at.x, at.y, at.z, fx.spread() * .35f * s, fx.spread() * .35f * s, fx.spread() * .35f * s, s * (.012f + .02f * fx.random.nextFloat()), .45f + .5f * fx.random.nextFloat(), 0xFFFFE2B0, true, 1.6f);
        }
    }

    /** Avucun az üstü */
    private void palm(boolean right, Vector3f out) {
        out.set(right ? man.figure.rightHand : man.figure.leftHand).add(0, .24f * man.scale, 0);
    }

    private void drawCube(Mesh mesh, float[] p) {
        if (cubeSize <= .02f || !cam.project(cube.x, cube.y, cube.z, p)) return;
        float half = .085f * man.scale * cubeSize, r = half * cam.scaleAt(p[2]);
        mesh.object(p[2] - .15f * man.scale);
        mesh.glow(p[0], p[1], r * 5.5f, r * 5.5f, Motion.argb(.5f * cubeSize, 0xFFA85A));
        light.key.set(0, 1, 0);
        Voxels.cube(mesh, cube.x, cube.y, cube.z, half, new Matrix3f().rotateY(clock * 2.6f).rotateX(clock * 1.9f), light, 0xFFFFF0CC, true);
        mesh.glow(p[0], p[1], r * 2.4f, r * 2.4f, Motion.argb(.55f * cubeSize, 0xFFD9A0));
    }

    // ───── çizim ─────
    private Mesh draw() {
        flip = !flip;
        Mesh mesh = flip ? meshA : meshB;
        mesh.begin(cam);
        float[] p = new float[3];
        float cx = cam.cx, cy = cam.cy;
        if (focus != null && cam.project(focus.pos.x, focus.pos.y, focus.pos.z, p)) { cx = p[0]; cy = p[1]; }
        sky.draw(mesh, cam, clock, low, 1, rush, cx, cy);
        star(mesh, SUN, false);
        star(mesh, CLUSTER, true);
        for (int g = 0; g < 2; g++) {
            Vector3f c = g == 0 ? SUN : CLUSTER;
            for (Body b : g == 0 ? worlds : servers) {
                lightFrom(c, b.pos, .85f);
                b.near = b == focus ? 1 : (1 - .5f * solo) * Math.min(b.aside, Motion.ease((cam.eye.distance(b.pos) - 1.7f - 3 * solo) / 2.4f));
                b.draw(mesh, cam, light, clock);
            }
        }
        lightFrom(launching() || mode == Mode.FOCUS ? galaxy == Mode.SERVERS ? CLUSTER : SUN : SUN, man.pos, .30f);
        light.ambient = .40f;
        light.keyPower = .62f;
        light.fillPower = .30f;
        float fig = cam.depthOf(man.pos);
        boolean away = man.turn.q.transform(tmp.set(0, 1, 0)).dot(cam.f) > 0;
        mesh.object(fig + (away ? -.6f : .6f) * man.scale);
        fx.drawTrail(mesh, man.scale, launching() ? .42f : .95f, 0xFFFFE9C4, 0xFFFF6E3A);
        if (power > .02f && cam.project(man.figure.feet.x, man.figure.feet.y, man.figure.feet.z, p)) {
            float r = cam.scaleAt(p[2]) * man.scale * .62f;
            mesh.glow(p[0], p[1], r, r, Motion.argb(.55f * power, 0xFFC78A));
        }
        mesh.object(fig);
        float heat = dive ? Motion.ease(diveTime / (DIVE_SECONDS * .7f)) : entrance < 2 && !fromWhite ? 1 - Motion.ease(entrance / 1.5f) : 0;
        man.figure.draw(mesh, light, 1, heat * .92f, 0xFFF0D2);
        drawCube(mesh, p);
        fx.drawBits(mesh, light, 1);
        fx.drawDust(mesh, light, stream, 1, low, clock);
        veil(mesh, fig, p);
        return mesh;
    }

    /** Işık: güneşin yönü ile kameranın sol üstünden gelen ana ışığın karışımı (yüzler hiç zifiri kalmaz) */
    private void lightFrom(Vector3f source, Vector3f at, float real) {
        light.key.set(source).sub(at).normalize().mul(real).fma(.62f, cam.u).fma(-.45f, cam.r).fma(-.42f, cam.f).normalize();
        light.fill.set(cam.f).negate().fma(.6f, cam.r).normalize();
        light.ambient = .24f;
        light.keyPower = .84f;
        light.fillPower = .26f;
    }

    private Voxels sunModel, clusterModel;

    private void star(Mesh mesh, Vector3f c, boolean cool) {
        float[] p = new float[3];
        if (!cam.project(c.x, c.y, c.z, p)) return;
        float half = (cool ? .95f : 1.25f) * Motion.ease((cam.eye.distance(c) - 1.8f) / 2.6f), r = half * cam.scaleAt(p[2]);
        if (p[0] + r * 6 < 0 || p[0] - r * 6 > width || p[1] + r * 6 < 0 || p[1] - r * 6 > height) return;
        if (sunModel == null) {
            Voxels.Fill ball = (x, y, z) -> {
                float a = x - 5, b = y - 5, d = z - 5, e = (float) Math.sqrt(Math.sqrt(a * a * a * a + b * b * b * b + d * d * d * d));
                return e > 5.3f ? 0 : 0xFE000000 | Motion.mix(0xFFE2A0, 0xFFFFF6, Voxels.noise(x * .45f, y * .45f, z * .45f, 5) * 1.5f - .2f) & 0xFFFFFF;
            };
            sunModel = new Voxels(11, ball, 1);
            clusterModel = new Voxels(11, (x, y, z) -> ball.at(x, y, z) == 0 ? 0 : 0xFE000000 | Motion.mix(0xAFC2FF, 0xFAFBFF, Voxels.noise(x * .45f, y * .45f, z * .45f, 5) * 1.5f - .2f) & 0xFFFFFF, 1);
        }
        float dim = focus != null ? .72f : 1, beat = 1 + .025f * Motion.noise(clock * .5f, 91);
        mesh.object(p[2]);
        mesh.glow(p[0], p[1], r * 5.6f * beat, r * 5.6f * beat, Motion.argb(.42f * dim, cool ? 0x5A6CFF : 0xFF6A3A));
        mesh.glow(p[0], p[1], r * 2.7f, r * 2.7f, Motion.argb(.75f * dim, cool ? 0x8FA6FF : 0xFFA85A));
        light.key.set(0, 1, 0);
        (cool ? clusterModel : sunModel).draw(mesh, c, half, new Matrix3f().rotateZ(.32f).rotateY(clock * .07f).rotateX(.4f), light, 1, 1, .8f + .2f * dim, 1);
        mesh.glow(p[0], p[1], r * 1.65f, r * 1.65f, Motion.argb(.60f * dim, cool ? 0xAFC0FF : 0xFFC98A));
    }

    /** En üstteki ışık: açılış karanlığı, dönüşteki beyaz, dalıştaki parlama */
    private void veil(Mesh mesh, float fig, float[] p) {
        if (dive) {
            float k = diveTime / DIVE_SECONDS;
            if (cam.project(focus.pos.x, focus.pos.y, focus.pos.z, p)) {
                mesh.object(Math.max(.05f, fig - 1));
                float r = height * (.25f + 1.9f * Motion.in(k));
                mesh.glow(p[0], p[1], r * 1.4f, r * 1.4f, Motion.argb(.95f * Motion.ease(k * 1.25f), 0xFFE7C2));
            }
            mesh.cover(Motion.argb(Motion.ease((k - .56f) / .42f), 0xFFFFFF));
        }
        if (entrance < 1.2f && animate) mesh.cover(Motion.argb(1 - Motion.ease(entrance / (fromWhite ? 1.15f : .9f)), fromWhite ? 0xFFFFFF : 0x070617));
    }

    /** Sınama: verilen adımla, gerçek saat olmadan */
    public void restart() {
        reset();
        started = false;
    }
}
