package dev.west.hud.space;

import java.util.ArrayList;
import java.util.List;
import java.util.Locale;
import org.joml.Matrix3f;
import org.joml.Vector3f;

/**
 * Uzay menüsünün sahnesi: kesmesiz tek plan. Karakter başlangıçta bir noktada süzülür, arkasında dünyaların
 * dolandığı güneş vardır; "Tek oyunculu"da oraya uçar. "Çok oyunculu"da önünde bir portal açılır, evrenler arası
 * tünelden geçer ve her sunucunun ayrı bir evren olduğu yere çıkar.
 * Tek kopyadır: alt ekranlar, yükleme ve dünyadan çıkış aynı sahneyi kaldığı yerden sürdürür.
 */
public final class SpaceScene {
    public enum Mode { HOME, WORLDS, SERVERS, FOCUS, LAUNCH, LOADING, WARP }

    private static final Vector3f DECK = new Vector3f(-10.5f, 7.6f, 4.2f);
    private static final SpaceScene INSTANCE = new SpaceScene();

    public static SpaceScene get() { return INSTANCE; }

    /** Oyna'ya basıldıktan ne kadar sonra dünya yüklenmeye başlar (karakter o sırada seyir uçuşuna geçmiş olur) */
    private static final float LAUNCH_SECONDS = 2.35f;
    /** Yükleme bitince gezegene dalış */
    public static final float DIVE_SECONDS = 1.0f;
    /** Gövdenin içindeyken kalan katların delinip çekirdeğe varılması */
    private float core = 1.45f;

    private static final Vector3f HOME = new Vector3f(0, 0, 0), SUN = new Vector3f(-12.1f, -2.4f, -25), CLUSTER = new Vector3f(-400, 60, 0), TUNNEL = new Vector3f(0, -400, 0), DEEP = new Vector3f(0, -900, 0);
    /** Seyir uçuşunda karakter küçülür: kamera gezegene yaklaşırken uzaklık ve büyüklük duygusu */
    private static final float TINY = .42f;
    /** Kümelere bakış yönü (dünyalar, sunucular) ve yörünge düzleminin kameraya doğru eğimi */
    private static final float[] VIEW = { .34f, .20f };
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
    private float jolt, shake, lookX, lookY, mouseX, mouseY;

    private final Astronaut man = new Astronaut();
    private final Motion.Smooth size = new Motion.Smooth(1);
    private final Vector3f spot = new Vector3f(), aim = new Vector3f(), stream = new Vector3f(), sway = new Vector3f();
    private final Vector3f aim2 = new Vector3f(), sight = new Vector3f();
    private float bank, solo;
    /** Ana menüden ayrılalı kaç saniye oldu */
    private float away = 1e9f;
    private final Fx fx = new Fx();
    private final Sky sky = new Sky(false), currents = new Sky(true);
    private final Multiverse multi = new Multiverse();
    private final Horizon horizon = new Horizon();
    private final Drift drift = new Drift();
    /** Ayarların yeri: ana sayfanın üstünde asılı dişli makineye bakış */
    private static final float DECK_YAW = 1.95f, DECK_FAR = 11.2f;
    private final Clockwork clockwork = new Clockwork(DECK, DECK_YAW);
    private boolean deck;
    private float deckTime = 1e9f, crankWas, helm, calmed;
    /** Menüde üzerine gelinen seçenek: güneşe doğru eğilme ve aralanan portal */
    private Mode hint;
    private float pull, crack;
    /** Portal zaten aralıktı: sıfırdan toplanmaz, olduğu yerden büyür */
    private boolean teased;
    /** Ufuktaki gezegenin aşağı çekilmesi: ana sayfada 0, galakside 1 */
    private final Motion.Smooth sunk = new Motion.Smooth(0);
    private final Voxels.Light light = new Voxels.Light();
    private final Vector3f tmp = new Vector3f(), axis = new Vector3f(0, 0, 1);

    private final Passage passage = new Passage();
    private final List<Boom> booms = new ArrayList<>();
    /** Silindi ama listede bir süre daha görünebilir (disk yeniden okunana dek) */
    private String doomed = "";
    private float doomTime, enterTime;
    private int bang, crossed;
    private final List<Body> worlds = new ArrayList<>(), servers = new ArrayList<>();
    private Body focus, hovered;
    /** En son girilen dünya ya da sunucu */
    private String visited = "";
    private String filter = "";
    private float far = 1, wide = 5.6f;

    private float entrance = 1e9f, idle, bitClock, power, rush, asideTime = 1e9f, aside;
    /** Seyirde güneş hangi yanda kalıyor (kamera öbür yana açılır) */
    private float sunSide = 1;
    private boolean returning, started, dive, wantDive;
    private float diveTime, loadGoal, loadShown;
    private int acts, pokes;
    private final Mesh meshA = new Mesh(), meshB = new Mesh();
    private boolean flip;
    private int width = 480, height = 270;

    // ── evrenler arası geçiş: portal açılır, karakter dalar, tünel akar, öbür uçtan çıkılır ──
    private static final float DIVE_IN = 1.80f;
    /** Karakter hangi uzayda: 0 dünyaların olduğu, 1 evrenler arası, 2 tünel, 3 gövdenin içi (yükleme) */
    private int region;
    private Mode warpTo = Mode.SERVERS;
    private Body warpInto;
    private float warp, tunnelLength, travel, flash, inner;
    private int flashColor = 0xFFFFFF, warps;
    private final Vector3f gate = new Vector3f(), gateNormal = new Vector3f(0, 0, 1);
    private float gateOpen, gateSpeed;
    /** Tünelden doğrudan bir sunucuya: uzun yaklaşma */
    private boolean arriveLong;
    private int[] leaving = Multiverse.HUES[0], arriving = Multiverse.HUES[1];

    private SpaceScene() {
        for (int i = 0; i < rig.length; i++) rig[i] = new Motion.Smooth();
    }

    // ───── durum ─────
    public Mode mode() { return mode; }

    public Mode galaxy() { return galaxy; }

    public Body focused() { return focus; }

    public Body hovered() { return hovered; }

    /** Portaldan ya da tünelden geçiliyor */
    public boolean warping() { return mode == Mode.WARP; }

    /** Gezegenin adının duracağı yükseklik (gezegenin hemen üstü) */
    public float labelY(Body b) { return b.sy - b.sr * (b.kind == Body.Kind.SERVER ? Universe.tall(b.realm) : 1.30f); }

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
        if (galaxy == Mode.SERVERS) return false;
        Vector3f c = SUN;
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

    /**
     * Dünyadan çıkılıyor: beyazın içinden dünyaların (ya da sunucuların) olduğu yere dönülür.
     * film: karakter az önce çıkılan gezegenden havalanır, kamera onunla açılır; değilse doğrudan yerindedir.
     */
    public void beginReturn(Mode to, boolean film) {
        reset();
        started = returning = true;
        mode = galaxy = to;
        region = to == Mode.SERVERS ? 1 : 0;
        modeTime = 0;
        sunk.snap(1);
        Body home = null;
        for (Body b : bodies()) if (b.key.equals(visited)) home = b;
        if (home != null && to == Mode.WORLDS) {
            // az önce oynanan dünya listede başa geçer: gezegeni de şimdiden orada dursun
            worlds.remove(home);
            worlds.add(0, home);
            int count = 0;
            for (Body b : worlds) if (!b.dying) count++;
            for (int i = 0; i < worlds.size(); i++) if (!worlds.get(i).dying) place(worlds.get(i), worlds.get(i).index = i, count, to);
        }
        orbits(0);
        shot(mode);
        anchor(mode, spot);
        for (int i = 0; i < rig.length; i++) rig[i].snap(want[i]);
        rigKnown = true;
        aimCamera();
        if (!film || !animate) {
            man.place(spot);
            return;
        }
        entrance = 0;
        Vector3f from = new Vector3f(home != null ? home.pos : to == Mode.SERVERS ? CLUSTER : SUN);
        man.place(tmp.set(from).fma(-(home != null ? home.size * 1.5f : 2.4f), cam.f));
        size.snap(.22f);
        man.flyTo(spot, .55f, 2.6f, new Vector3f(cam.u).mul(1.2f).fma(-2.2f, cam.r).fma(1.5f, cam.f), 1);
        rig[PX].snap(from.x);
        rig[PY].snap(from.y);
        rig[PZ].snap(from.z);
        rig[DIST].snap(home != null ? home.size * 6 : 7);
        rig[YAW].snap(want[YAW] - .42f);
        rig[PITCH].snap(want[PITCH] + .14f);
        rig[SX].snap(0);
        rig[FOV].snap(want[FOV] + 16);
        rig[ROLL].snap(.16f);
        rigSpeed = 2.6f;
    }

    public boolean returning() { return returning; }

    /** Menü açıldı: dönüş tamam */
    public void arrived() { returning = false; }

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
        region = 0;
        deck = false;
        helm = clockwork.built = 0;
        warpInto = null;
        gateOpen = flash = inner = 0;
        enterTime = jolt = 0;
        for (Body b : servers) b.shell = 1 + (b.burst = 0);
        worlds.removeIf(b -> b.formed < 1 || b.key.startsWith("#fresh"));
    }

    /** Karakter uzaklardan gelip yerine yerleşir. */
    private void enter() {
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
        entrance = 0;
        idle = -2;
        fx.clear();
        man.place(tmp.set(SUN).add(-1.2f, 1.6f, 3));
        size.snap(.3f);
        man.flyTo(HOME, 0, 2.7f, new Vector3f(-6.5f, 3.2f, 0), 1);
        shot(Mode.HOME);
        want[YAW] += .62f;
        want[PITCH] += .16f;
        want[DIST] += 3.2f;
        want[FOV] += 8;
        want[SX] = .12f;
        want[ROLL] = -.07f;
        // gün doğumu: gezegen önce güneşi örter, alçaldıkça ışık kenarından taşar
        sunk.snap(-.10f);
        for (int i = 0; i < rig.length; i++) rig[i].snap(want[i]);
        rigKnown = true;
        rigSpeed = 1.9f;
    }

    public void setBodies(Mode kind, List<Body> list) {
        List<Body> mine = kind == Mode.SERVERS ? servers : worlds, old = new ArrayList<>(mine);
        mine.clear();
        if (!doomed.isEmpty() && kind == Mode.WORLDS) list.removeIf(b -> b.key.equals(doomed));
        List<Body> before = new ArrayList<>();
        for (Body b : list) before.add(earlier(b, list, old));
        if (kind == Mode.SERVERS) realms(list, before);
        int fresh = 0;
        for (int i = 0; i < list.size(); i++) {
            Body b = list.get(i);
            b.index = i;
            place(b, i, list.size(), kind);
            Body was = before.get(i);
            if (was != null) {
                b.appear.x = was.appear.x;
                b.appear.v = was.appear.v;
                b.hover.x = was.hover.x;
                b.spin = was.spin;
                b.dim = was.dim;
                b.pos.set(was.pos);
                b.shell = was.shell;
                if (was == focus) focus = b;
                if (was == hovered) hovered = b;
                old.remove(was);
            } else b.appearDelay = old.isEmpty() && !started ? 0 : .10f * fresh++;
            mine.add(b);
        }
        // silinenler patlar; adı ya da adresi değişen (yerine yenisi gelen) sessizce yenilenir
        for (Body o : old) {
            if (!o.dying && !o.add() && fresh == 0 && o.appear.x > .3f && mode == kind) explode(o);
            if (o.boom != null && !o.boom.blown) mine.add(o);
        }
        List<Vector3f> was = new ArrayList<>();
        for (Body b : mine) was.add(new Vector3f(b.pos).sub(b.shift));
        for (Body b : mine) b.shift.zero();
        orbits(0);
        // yeri değişenler eski yerinden süzülerek gider
        if (animate && started) for (int i = 0; i < mine.size(); i++) {
            Body b = mine.get(i);
            if (b.appear.x > .3f && b.boom == null) b.shiftSpan = b.shift.set(was.get(i)).sub(b.pos).length();
        }
    }

    private void explode(Body o) {
        if (!animate) return;
        o.dying = true;
        o.boom = new Boom(o, o.pos);
        booms.add(o.boom);
    }

    /** Gövdenin önceki hali: aynı anahtar; yoksa, adresi düzenlendiyse, listede aynı yerde duran */
    private static Body earlier(Body b, List<Body> list, List<Body> old) {
        for (Body o : old) if (o.key.equals(b.key) && !o.dying) return o;
        int i = list.indexOf(b);
        long live = old.stream().filter(o -> !o.dying).count();
        if (b.kind != Body.Kind.SERVER || live != list.size() || i >= old.size()) return null;
        Body o = old.get(i);
        for (Body n : list) if (n.key.equals(o.key)) return null;
        return o.dying || o.kind != b.kind ? null : o;
    }

    /** Her sunucuya kendi evreni: türü adresinden gelir, yedi tür bitmeden ikincisi verilmez */
    private static void realms(List<Body> list, List<Body> before) {
        java.util.Set<Integer> taken = new java.util.HashSet<>();
        for (int i = 0; i < list.size(); i++) {
            Body o = before.get(i);
            if (o != null && o.realm >= 0 && taken.add(o.realm)) list.get(i).realm = o.realm;
        }
        for (Body b : list) if (!b.add() && b.realm < 0) {
            int first = Math.floorMod(b.key.hashCode() * 31 >>> 7, 7), k = 0;
            while (!taken.add(first)) first = ++k % 7 == 0 ? first / 7 * 7 + 7 + Math.floorMod(first + 1, 7) : first / 7 * 7 + (first + 1) % 7;
            b.realm = first;
        }
    }

    private static final float[][] CONSTELLATION = { { 0, -.4f }, { -6.6f, 1.9f }, { 6.5f, 1.5f }, { -5.4f, -3.6f }, { 5.6f, -3.6f }, { .4f, 4.6f }, { -11.0f, -1.4f } };

    private static void place(Body b, int i, int count, Mode kind) {
        if (kind == Mode.SERVERS) {
            // ilk yedisi elle dizilmiş bir takımyıldız: en son girilen ortada ve önde; fazlası çevredeki boşluklara
            List<float[]> slots = new ArrayList<>(List.of(CONSTELLATION));
            if (i >= slots.size()) {
                List<float[]> more = new ArrayList<>();
                for (int row = -7; row <= 7; row++) for (int col = -9; col <= 9; col++) {
                    float x = (col + ((row & 1) == 0 ? 0 : .5f)) * 6.2f, y = row * 5.0f, close = 1e9f;
                    for (float[] o : CONSTELLATION) close = Math.min(close, (x - o[0]) * (x - o[0]) + (y - o[1]) * (y - o[1]));
                    if (close > 22) more.add(new float[] { x, y });
                }
                more.sort((p, q) -> Float.compare(p[0] * p[0] * .30f + p[1] * p[1] + p[0] * .02f - p[1] * .01f, q[0] * q[0] * .30f + q[1] * q[1] + q[0] * .02f - q[1] * .01f));
                slots.addAll(more);
            }
            float[] at = slots.get(Math.min(i, slots.size() - 1));
            b.slotX = at[0] + .35f * Motion.noise(b.seed * .37f % 97, 3);
            b.slotY = at[1] + .3f * Motion.noise(b.seed * .53f % 89, 4);
            b.slotZ = -.05f * (at[0] * at[0] * .4f + at[1] * at[1]) + (i == 0 ? 1.9f : 1.6f * Motion.noise(b.seed * .71f % 83, 5) - .6f);
            b.size = b.add() ? .60f : i == 0 ? 1.34f : 1.08f;
            return;
        }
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
        if (next == mode || mode == Mode.WARP) return;
        if (region == 3) {
            // yükleme yarıda kaldı: karakter gövdeden geri çıkar
            beginReturn(next == Mode.SERVERS || next != Mode.WORLDS && galaxy == Mode.SERVERS ? Mode.SERVERS : Mode.WORLDS, true);
            returning = false;
            return;
        }
        Mode prev = mode;
        // öteki evrenler başka bir uzayda: oraya da oradan da portaldan geçilir
        int there = next == Mode.SERVERS ? 1 : next == Mode.HOME || next == Mode.WORLDS ? 0 : region;
        if (there != region) {
            if (animate) {
                warp(next, null);
                return;
            }
            region = there;
            rigKnown = false;
        }
        if (prev == Mode.HOME) away = 0;
        mode = next;
        modeTime = 0;
        idle = 0;
        entrance = 1e9f;
        hovered = null;
        switch (next) {
            case HOME -> {
                focus = null;
                land(prev == Mode.FOCUS ? 2.5f : 2.3f, .34f, 0, false);
            }
            case WORLDS, SERVERS -> {
                galaxy = next;
                focus = null;
                // gezegenden dönerken önce kamera açılır, karakter genişleyen kadrajın içinden uçar
                land(prev == Mode.HOME ? 2.1f : 2.2f, prev == Mode.HOME ? .42f : .50f, 0, prev != Mode.HOME);
                hold = prev == Mode.HOME ? .62f : 0;
            }
            default -> {}
        }
    }

    /** Karakterin önünde portal açılır; into verilirse çıkışta doğrudan o sunucunun evrenine dalınır */
    private void warp(Mode next, Body into) {
        if (mode == Mode.HOME) away = 0;
        warpTo = next;
        warpInto = into;
        mode = Mode.WARP;
        modeTime = warp = 0;
        idle = 0;
        entrance = 1e9f;
        focus = hovered = null;
        // ilk geçiş uzun, sonrakiler kısa: her seferinde bekletmesin
        tunnelLength = warps++ == 0 ? 2.5f : next == Mode.HOME ? 1.15f : 1.6f;
        leaving = Multiverse.HUES[next == Mode.HOME ? 6 : 0];
        arriving = into != null ? into.hue() : Multiverse.HUES[next == Mode.HOME ? 0 : 1];
        // portal karakterin ilerisinde, kadrajın ortasına doğru
        aimGate();
        teased = crack > .3f;
        gateOpen = teased ? .42f * crack : 0;
        gateSpeed = crack = 0;
        man.flyTo(tmp.set(gate).fma(-1.2f, gateNormal), .58f, .92f, new Vector3f(cam.u).mul(.55f).fma(.5f, cam.r), 1);
        rigSpeed = 2.2f;
    }

    private void aimGate() {
        gate.set(man.pos).fma(5.2f, cam.f).fma(-2.3f, cam.r).fma(.55f, cam.u);
        gateNormal.set(cam.eye).sub(gate).normalize().lerp(tmp.set(man.pos).sub(gate).normalize(), .35f).normalize();
    }

    /** Portal geçişinin saati */
    private void warping(float h) {
        warp += h;
        if (region != 2) {
            gateSpeed += ((1 - gateOpen) * 46 - gateSpeed * 8.6f) * h;
            gateOpen = Math.max(0, gateOpen + gateSpeed * h);
            // açılış anında çerçeveden dışarı küpler savrulur
            if (warp > .05f && warp - h <= .05f || warp > DIVE_IN - .28f && warp - h <= DIVE_IN - .28f) {
                Vector3f x = new Vector3f(gateNormal).cross(0, 1, 0).normalize(), y = new Vector3f(x).cross(gateNormal);
                for (int i = 0; i < 44; i++) {
                    float a = i * 6.2832f / 44, r = 2.2f + 2.4f * fx.random.nextFloat(), c = (float) Math.cos(a), d = (float) Math.sin(a);
                    tmp.set(x).mul(c * r).fma(d * r, y).fma(.8f + fx.random.nextFloat(), gateNormal);
                    fx.bit(gate.x + (x.x * c + y.x * d) * .9f, gate.y + (x.y * c + y.y * d) * .9f, gate.z + (x.z * c + y.z * d) * .9f, tmp.x, tmp.y, tmp.z,
                            .03f + .05f * fx.random.nextFloat(), .7f + .7f * fx.random.nextFloat(), 0xFF000000 | leaving[i % 2 + 1], true, 1.9f);
                }
            }
            if (warp >= DIVE_IN) {
                region = 2;
                arriveLong = false;
                travel = 40 * warps;
                flash = 1;
                flashColor = Motion.mix(leaving[1], 0xFFFFFF, .72f);
                fx.clear();
                stream.zero();
                man.place(TUNNEL);
                man.lean = 1;
                axis.set(0, 0, 1);
                shot(Mode.WARP);
                for (int i = 0; i < rig.length; i++) rig[i].snap(want[i]);
                rig[DIST].snap(want[DIST] + 1.6f);
                rig[FOV].snap(want[FOV] + 26);
                rigSpeed = 2.6f;
            }
            return;
        }
        float t = warp - DIVE_IN;
        travel += h * Motion.lerp(20, 40, Motion.ease(t / tunnelLength)) + h * 16 * Motion.bump(Motion.clamp(t / .7f));
        if (t >= tunnelLength) emerge();
    }

    /** Tünelin öbür ucu: karakter kameranın yanından geçip yeni uzaya dalar, kamera arkasından açılır */
    private void emerge() {
        region = warpTo == Mode.SERVERS ? 1 : 0;
        galaxy = warpTo == Mode.SERVERS ? Mode.SERVERS : Mode.WORLDS;
        flash = 1;
        flashColor = Motion.mix(arriving[1], 0xFFFFFF, .80f);
        gateOpen = 0;
        fx.clear();
        stream.zero();
        man.lean = 0;
        if (region == 1) {
            // evrenler ortadan dışa doğru birer birer şişerek belirir
            for (Body b : servers) {
                b.appear.x = b.appear.v = 0;
                b.appearDelay = warpInto != null ? 0 : .22f + .085f * b.index;
            }
            orbits(0);
        }
        if (warpInto != null) {
            Body b = warpInto;
            for (Body o : servers) if (o.key.equals(b.key)) b = o;
            warpInto = null;
            b.appear.x = 1;
            mode = Mode.SERVERS;
            Vector3f from = toward(b, new Vector3f());
            man.place(tmp.set(b.pos).fma(13.5f, from).add(0, 1.4f, 0));
            size.snap(.7f);
            launch(b);
            arriveLong = true;
            launchLength = 3.3f;
            anchor(mode, spot);
            man.flyTo(spot, 0, 2.7f, new Vector3f(axis).cross(0, 1, 0).normalize().mul(-.8f * sunSide).add(0, .9f, 0), 0);
            shot(mode);
            for (int i = 0; i < rig.length; i++) rig[i].snap(want[i]);
            rig[PX].snap(man.pos.x);
            rig[PY].snap(man.pos.y);
            rig[PZ].snap(man.pos.z);
            rig[DIST].snap(3.6f);
            rig[FOV].snap(70);
            rigSpeed = 1.3f;
            return;
        }
        mode = warpTo;
        modeTime = 0;
        shot(mode);
        anchor(mode, spot);
        for (int i = 0; i < rig.length; i++) rig[i].snap(want[i]);
        rig[DIST].snap(want[DIST] * (region == 1 ? .50f : .62f));
        rig[FOV].snap(want[FOV] + 30);
        rig[PITCH].snap(want[PITCH] - .16f);
        rig[ROLL].snap(.22f);
        aimCamera();
        // kameranın sol altından girer, bir kavisle durağına varır
        man.place(tmp.set(cam.eye).fma(1.5f, cam.f).fma(-.9f, cam.r).fma(-.8f, cam.u));
        size.snap(.55f);
        Vector3f arc = new Vector3f(cam.f).mul(3.0f).fma(-2.6f, cam.r).fma(1.7f, cam.u);
        man.flyTo(spot, 0, region == 1 ? 2.6f : 2.3f, arc, 0);
        for (int i = 0; i < 70; i++) {
            float a = fx.random.nextFloat() * 6.2832f, r = .5f + 1.6f * fx.random.nextFloat(), k = 5 + 9 * fx.random.nextFloat();
            tmp.set(cam.r).mul((float) Math.cos(a) * r).fma((float) Math.sin(a) * r, cam.u);
            fx.bit(cam.eye.x + tmp.x + cam.f.x, cam.eye.y + tmp.y + cam.f.y, cam.eye.z + tmp.z + cam.f.z, cam.f.x * k + tmp.x * 1.4f, cam.f.y * k + tmp.y * 1.4f, cam.f.z * k + tmp.z * 1.4f,
                    .02f + .05f * fx.random.nextFloat(), .8f + 1.1f * fx.random.nextFloat(), 0xFF000000 | arriving[1 + i % 2], true, 1.3f);
        }
        rigSpeed = region == 1 ? 2.7f : 1.9f;
        idle = 0;
    }

    /** Sunucu evrenine bakış ekseni: kameraya doğru, biraz sağdan ve yukarıdan */
    private static Vector3f toward(Body b, Vector3f out) {
        float a = VIEW[1] + (b.slotX > 1 ? -.42f : .42f);
        return out.set((float) Math.sin(a), .20f, (float) Math.cos(a)).normalize();
    }

    /** Yeni durumun durak yerine uç */
    private void land(float length, float wind, float rolls, boolean back) {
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
        land(1.65f, .22f, 0, false);
    }

    public void launch(Body b) {
        focus = b;
        visited = b.key;
        hovered = null;
        arriveLong = false;
        entrance = 1e9f;
        if (mode == Mode.HOME) away = 0;
        mode = Mode.LAUNCH;
        modeTime = 0;
        dive = wantDive = false;
        loadGoal = loadShown = 0;
        // yaklaşma ekseni: gezegenden karaktere doğru, biraz yukarıdan
        // güneş yanda kadrajın dışında kalsın diye yörüngeye teğet
        if (galaxy == Mode.SERVERS) {
            sunSide = b.slotX > 1 ? 1 : -1;
            toward(b, axis);
        } else {
            float ox = b.pos.x - SUN.x, oz = b.pos.z - SUN.z, l = (float) Math.hypot(ox, oz);
            ox /= l;
            oz /= l;
            sunSide = (man.pos.x - b.pos.x) * oz - (man.pos.z - b.pos.z) * ox < 0 ? -1 : 1;
            axis.set(oz * sunSide - ox * .28f, .24f, -ox * sunSide - oz * .28f).normalize();
        }
        shot(mode);
        anchor(mode, spot);
        float d = tmp.set(spot).sub(man.pos).length();
        Vector3f side = new Vector3f(axis).cross(0, 1, 0).normalize();
        boolean longWay = d > 9;
        launchLength = longWay ? 3.2f : LAUNCH_SECONDS;
        hold = longWay && region == 0 ? .95f : 0;
        if (animate) man.flyTo(spot, .46f, longWay ? 2.3f : 1.75f, side.mul(longWay ? .9f : .95f).add(0, longWay ? 1.3f : .75f, 0), 0);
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
        if (galaxy == Mode.SERVERS && region == 0) {
            if (animate) {
                warp(Mode.SERVERS, b);
                return;
            }
            region = 1;
        } else if (galaxy == Mode.WORLDS && region != 0) {
            region = 0;
            man.place(HOME);
            rigKnown = false;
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
        // çok hızlı yüklenen dünyada önce gövdenin içine girmesi beklenir
        if (animate && (mode == Mode.LAUNCH && modeTime < launchLength * .92f || layered() && (region != 3 || passage.time < 1.3f))) {
            wantDive = true;
            return;
        }
        wantDive = false;
        // ne kadar çok kat kaldıysa o kadar uzun: hiçbiri göz açıp kapayana dek geçmesin
        core = 1.15f + .32f * (Passage.LAYERS - 1 - passage.layer());
        dive = true;
        diveTime = 0;
    }

    public boolean diveDone() { return dive && diveTime >= (region == 3 ? core : DIVE_SECONDS); }

    /** Yükleme gövdenin katmanlarında geçer (yeni kurulan dünya dışında: o küp küp oluşur) */
    private boolean layered() { return animate && launching() && focus != null && focus.formed >= 1; }

    /** Gövdenin içindeyken katın adı, yoksa null */
    public String layerName() { return region == 3 ? passage.name() : null; }

    public int layer() { return region == 3 ? passage.layer() : -1; }

    public static int layers() { return Passage.LAYERS; }

    /** Bir kat delindiyse sesi (1 taş, 2 cam, 3 bulut, 4 enerji), yoksa 0; okuyunca sıfırlanır */
    public int crossed() {
        int c = crossed;
        crossed = 0;
        return c;
    }

    /** Patlama olduysa türü (1 parçalanma, 2 süpernova, 3 hipernova), yoksa 0; okuyunca sıfırlanır */
    public int banged() {
        int b = bang;
        bang = 0;
        return b;
    }

    /** Seyirden gövdenin içine */
    private void descend() {
        region = 3;
        passage.enter(focus, focus.kind == Body.Kind.WORLD ? focus.climate() : 0, DEEP);
        flash = 1;
        flashColor = Motion.mix(focus.tint(), 0xFFFFFF, .62f);
        fx.clear();
        stream.zero();
        axis.set(0, 0, 1);
        sway.zero();
        man.place(DEEP);
        man.lean = 1;
        shot(mode);
        for (int i = 0; i < rig.length; i++) rig[i].snap(want[i]);
        rig[DIST].snap(want[DIST] + 1.8f);
        rig[FOV].snap(want[FOV] + 24);
        rigSpeed = 2.4f;
    }

    /** Dünya ya da sunucu silindi: gövdesi patlar */
    public void explode(Mode kind, String key) {
        if (!animate) return;
        for (Body b : kind == Mode.SERVERS ? servers : worlds) if (b.key.equals(key) && !b.dying && !b.add()) {
            b.dying = true;
            b.boom = new Boom(b, b.pos);
            booms.add(b.boom);
            if (kind == Mode.WORLDS) {
                doomed = key;
                doomTime = 4;
            }
            return;
        }
    }

    private void explosions(float h) {
        doomTime -= h;
        if (doomTime < 0) doomed = "";
        for (Boom b : booms) {
            // kamera galaksiye açılana dek fitil bekler ki patlama kadrajda olsun
            if (region > 1 || mode == Mode.FOCUS || !b.blown && modeTime < 1.1f) continue;
            b.t += h;
            if (b.blown || b.t < b.fuse) continue;
            b.blown = true;
            bang = b.style + 1;
            // sabit dursun: gövdenin yerini artık kimse güncellemez
            worlds.remove(b.body);
            servers.remove(b.body);
            float power = b.style == Boom.SHATTER ? 1 : 1.7f;
            for (int i = 0; i < (low ? 60 : 150); i++) {
                tmp.set(fx.spread(), fx.spread(), fx.spread()).normalize().mul((1.5f + 6.5f * fx.random.nextFloat()) * power);
                fx.bit(b.pos.x, b.pos.y, b.pos.z, tmp.x, tmp.y, tmp.z, .02f + .06f * fx.random.nextFloat(), 1 + 1.8f * fx.random.nextFloat(), 0xFF000000 | Motion.mix(b.body.tint(), 0xFFF0D0, fx.random.nextFloat()) & 0xFFFFFF, true, .9f);
            }
        }
        booms.removeIf(Boom::over);
    }

    /** Patlama sönene dek komşular boşalan yere kaymaz */
    private boolean settled() {
        for (Boom b : booms) if (b.t < b.fuse + (b.style == Boom.SHATTER ? 1.5f : 2.2f)) return false;
        return true;
    }

    private Boom explosion() { return booms.isEmpty() || booms.get(0).t > booms.get(0).fuse + 2.2f ? null : booms.get(0); }

    public Body pick(float mx, float my) {
        Body best = null;
        for (Body b : bodies()) {
            if (b.dying || b.appear.x < .7f || b.sr <= 0 || !matches(b)) continue;
            float dx = mx - b.sx, dy = my - b.sy, r = Math.max(8, b.sr * (b.kind == Body.Kind.SERVER ? 1.7f : 1.12f));
            if (dx * dx + dy * dy <= r * r && (best == null || b.depth < best.depth)) best = b;
        }
        return best;
    }

    public void hover(Body b) { hovered = b; }

    /** Ana sayfada üzerine gelinen seçenek (WORLDS, SERVERS ya da null): karakter ve kamera oraya ilgi gösterir */
    public void hint(Mode m) { hint = m; }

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
            enter();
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
        if (wantDive) {
            if (mode == Mode.LAUNCH && modeTime >= launchLength * .92f) loading();
            dive();
        }
        if (dive) diveTime += h;
        if (mode == Mode.LOADING && region < 2 && layered() && !dive && (enterTime += h) >= .75f) descend();
        if (mode != Mode.LOADING) enterTime = 0;
        if (region == 3 && passage.step(h, loadGoal, dive ? Math.max(0, core - diveTime) : -1, fx)) {
            crossed = passage.voice() + 1;
            jolt = 1;
            if (flash < .5f) {
                flash = .5f;
                flashColor = Motion.mix(passage.tint(passage.layer()), 0xFFFFFF, .35f);
            }
        }
        jolt = Motion.follow(jolt, 0, 3.2f, h);
        explosions(h);
        loadShown = Motion.follow(loadShown, loadGoal, 1.6f, h);
        lookX = Motion.follow(lookX, mouseX, 3.2f, h);
        lookY = Motion.follow(lookY, mouseY, 3.2f, h);
        orbitSpeed = Motion.follow(orbitSpeed, mode == Mode.FOCUS || launching() ? 0 : hovered != null ? .12f : 1, 2.5f, h);
        if (animate) orbit += h * orbitSpeed;
        orbits(h);
        if (mode == Mode.WARP) warping(h);
        flash = Math.max(0, flash - h / .42f);
        inner = Motion.follow(inner, region == 1 && launching() && man.past(arriveLong ? .68f : .42f) ? 1 : 0, 3.4f, h);
        boolean calm = mode == Mode.HOME && entrance > 2.6f && !man.flying() && aside == 0;
        pull = Motion.follow(pull, calm && hint == Mode.WORLDS ? 1 : 0, 3.4f, h);
        crack = Motion.follow(crack, calm && hint == Mode.SERVERS ? 1 : 0, 3.8f, h);
        if (mode == Mode.HOME && crack > .005f) aimGate();
        sunk.step(region == 0 && (mode == Mode.HOME || mode == Mode.WARP) ? 0 : 1, mode == Mode.HOME ? entrance < 5 ? 1.55f : 2.0f : 1.5f, h);
        settings(h);
        camera(h);
        astronaut(h);
        effects(h);
    }

    /** Ana sayfadan bir alt ekrana girilince Gök Saati'ne gidilir, çıkınca dönülür */
    private void settings(float h) {
        boolean on = aside > 0 && mode == Mode.HOME && region == 0 && (deck || entrance > 1.2f);
        deckTime += h;
        if (on != deck) {
            deck = on;
            deckTime = 0;
            idle = 0;
            if (mode == Mode.HOME) {
                if (entrance < 6) entrance = 6;
                anchor(mode, spot);
                if (animate) man.flyTo(spot, on ? .30f : .22f, on ? 2.5f : 2.3f, on ? new Vector3f(3.2f, 1.6f, -1.2f) : new Vector3f(1.8f, 1.4f, .8f), 0);
                else rigKnown = false;
            }
        }
        if (!animate) clockwork.built = deck ? Clockwork.DONE : 0;
        // çark ellerle döner; makine de çarkla hızlanır
        float a = man.act() == Astronaut.Act.CRANK ? (float) Math.asin(Motion.clamp((man.body.pose[Clip.RH + 1] + 4.2f) / 4.6f, -1, 1)) : crankWas;
        calmed = Motion.follow(calmed, deck && deckTime > 2.4f ? 1 : 0, deck ? 1.3f : 5, h);
        clockwork.step(h, deck, h > 0 ? (a - crankWas) / h : 0, fx);
        crankWas = a;
        boolean holds = man.act() == Astronaut.Act.CRANK && man.actTime() > .45f;
        helm = Motion.follow(helm, holds ? 1 : 0, holds ? 5 : 12, h);
        if (deck && animate && !man.flying() && man.act() == Astronaut.Act.NONE && (idle += h) > 1.5f) man.act(Astronaut.Act.CRANK);
    }

    private void orbits(float h) {
        float reach = 5.1f;
        for (Body b : worlds) if (!b.dying) reach = Math.max(reach, b.ring);
        float want1 = 5.6f;
        for (Body b : servers) if (!b.dying) want1 = Math.max(want1, Math.max((Math.abs(b.slotX) + 2.0f) * .84f, (Math.abs(b.slotY) + 2.4f) * 1.55f));
        wide = h == 0 ? want1 : Motion.follow(wide, want1, 2, h);
        far = h == 0 && !started ? reach / 5.1f : Motion.follow(far, reach / 5.1f, 2, h);
        for (int g = 0; g < 2; g++) {
            List<Body> l = g == 0 ? worlds : servers;
            Vector3f c = g == 0 ? SUN : CLUSTER;
            l.removeIf(b -> b.dying && b.appear.x < .02f);
            for (Body b : l) {
                float a = g == 0 ? b.angle + orbit * .10f / b.ring : b.slotX;
                float ca = (float) Math.cos(a) * b.ring, sa = (float) Math.sin(a) * b.ring, v = VIEW[g], cv = (float) Math.cos(v), sv = (float) Math.sin(v);
                // sa: kameraya doğru; öndeki yarı aşağıda, arkadaki yukarıda kalsın diye düzlem eğik
                if (g == 0) b.pos.set(c.x + ca * cv + sa * sv, c.y - sa * TILT + ca * .10f + .30f * Motion.noise(a * 1.3f, b.seed & 63), c.z - ca * sv + sa * cv);
                else {
                    // havada asılı durur, hafifçe yükselip alçalır
                    float t = orbit * .22f, x = b.slotX + .20f * Motion.noise(t + b.index * 3.1f, 11), y = b.slotY + .26f * Motion.noise(t * 1.1f + b.index * 1.7f, 12);
                    b.pos.set(c.x + x * cv + b.slotZ * sv, c.y + y, c.z - x * sv + b.slotZ * cv);
                }
                b.pos.add(b.shift);
                // yer değiştirenler birbirinin içinden değil önünden arkasından geçsin
                if (b.shiftSpan > .1f) b.pos.z += (Math.floorMod(b.index * 2, 5) - 2) * 1.7f * Motion.bump(1 - Math.min(1, b.shift.length() / b.shiftSpan));
                if (settled()) b.shift.mul((float) Math.exp(-2.4f * h));
                for (Boom o : booms) if (o.body != b) o.push(b.pos, b.pos);
                boolean on = b == focus;
                float was = b.shell;
                b.shell = Motion.follow(b.shell, on && region == 1 && launching() && man.past(arriveLong ? .58f : .30f) ? 9 : 1, 2.6f, h);
                if (on && was < 1.06f && b.shell >= 1.06f) shatter(b);
                b.burst = on && region == 1 && launching() ? Motion.ease((b.shell - 2.2f) / 4.5f) : Motion.follow(b.burst, 0, 4, h);
                if (b.formed < 1) b.formed = Math.min(on && mode == Mode.LOADING ? .06f + .94f * loadShown : .05f, 1);
                // yolun üstündeki komşular uçuş boyunca kenara çekilir; hedef yaklaştıkça büyür
                float clear = 1;
                if (launching() && !on && g == (galaxy == Mode.SERVERS ? 1 : 0)) {
                    // hem yolda duranlar hem de hedefin tam arkasına düşenler
                    aim2.set(axis).lerp(sight.set(cam.eye).sub(focus.pos).normalize(), Motion.ease(modeTime + (mode == Mode.LOADING ? 1 : 0))).normalize();
                    tmp.set(b.pos).sub(focus.pos);
                    float along = tmp.dot(aim2);
                    clear = g == 1 ? 1 - Motion.ease(inner * 1.3f) : Motion.ease((tmp.fma(-along, aim2).length() - 1.7f) / 2.2f);
                }
                b.aside = Motion.follow(b.aside, clear, 4, h);
                b.swell = b.boom != null ? b.boom.swell() : Motion.follow(b.swell, on && launching() ? 1.25f + .65f * loadShown : 1, 1.8f, h);
                b.step(h, b == hovered, b.boom != null ? 1 : focus != null && !on && l == bodies() ? .35f : matches(b) ? 1 : .25f, matches(b) ? 1 : .5f);
            }
        }
    }

    /** Karakter zarı deler: değdiği yerden evrenin renginde küpler saçılır, zar halka halka açılır */
    private void shatter(Body b) {
        int[] hue = b.hue();
        Vector3f x = new Vector3f(axis).cross(0, 1, 0).normalize(), y = new Vector3f(x).cross(axis);
        for (int i = 0; i < 90; i++) {
            float a = fx.random.nextFloat() * 6.2832f, t = (float) Math.sqrt(fx.random.nextFloat()), c = (float) Math.cos(a) * t, d = (float) Math.sin(a) * t, r = b.size * Body.SHELL, out = 1.2f + 2.6f * fx.random.nextFloat();
            float up = (float) Math.sqrt(1 - t * t * .96f);
            tmp.set(axis).mul(up).fma(c, x).fma(d, y);
            fx.bit(b.pos.x + tmp.x * r, b.pos.y + tmp.y * r, b.pos.z + tmp.z * r, tmp.x * out, tmp.y * out, tmp.z * out, .022f + .045f * fx.random.nextFloat(), .8f + .9f * fx.random.nextFloat(), 0xFF000000 | Motion.mix(hue[1 + i % 2], 0xFFFFFF, .25f), true, 1.5f);
        }
        flash = .55f;
        flashColor = Motion.mix(hue[1], 0xFFFFFF, .4f);
    }

    // ───── kamera ─────
    /** Durumun çerçevesi (hedef kanallar) */
    private void shot(Mode m) {
        float n1 = animate ? Motion.noise(clock * .10f, 41) : 0, n2 = animate ? Motion.noise(clock * .083f, 42) : 0, n3 = animate ? Motion.noise(clock * .07f, 43) : 0;
        want[ROLL] = .012f * n3;
        switch (m) {
            case HOME -> {
                if (deck) {
                    // yolda görüş açılır ve kamera dönüşe yatar, makine toplanırken yavaşça yaklaşılır
                    float go = Motion.bump(deckTime / 2.6f), late = 1 - Motion.ease(deckTime / 5.5f);
                    set(DECK.x, DECK.y, DECK.z, DECK_YAW + .06f * n1 - .20f * late, .05f + .03f * n2 + .10f * late, DECK_FAR + 2.2f * late, 0, 0, 45 + 12 * go);
                    want[ROLL] += .16f * go;
                    return;
                }
                set(HOME.x, HOME.y + .02f, HOME.z, .23f + .04f * n1, -.02f + .02f * n2, 6.7f, .53f, .06f, 42);
                float go = Motion.bump(deckTime / 2.2f);
                want[FOV] += 9 * go;
                want[ROLL] -= .10f * go;
            }
            case WORLDS, SERVERS -> {
                if (m == Mode.SERVERS) {
                    set(CLUSTER.x, CLUSTER.y, CLUSTER.z, VIEW[1] + .05f * n1, .07f + .025f * n2, wide * 1.55f + .6f, -.13f, -.04f, 45);
                    return;
                }
                Vector3f c = SUN;
                float d = 5.1f * far * 2.0f + 4.7f;
                set(c.x, c.y - .3f - (far - 1) * .8f, c.z, VIEW[m == Mode.WORLDS ? 0 : 1] + .03f * n1, .36f + .015f * n2, d, -.13f, .13f, 45);
            }
            case WARP -> {
                if (region == 2) {
                    // karakterin arkasında; tünel kıvrıldıkça kamera o yana yatar
                    float t = warp - DIVE_IN, k = Motion.ease((t - tunnelLength + .55f) / .55f);
                    set(TUNNEL.x, TUNNEL.y + .25f, TUNNEL.z - 1.6f, .42f * Motion.noise(clock * .42f, 44), .30f + .10f * n2, 3.9f - 1.0f * k, 0, .02f, 64 + 22 * k);
                    want[ROLL] = .26f * Motion.noise(travel * .020f, 5) + .10f * n3;
                    return;
                }
                float k = Motion.ease((warp - .55f) / (DIVE_IN - .72f)), e = Motion.ease((warp - .05f) / .8f);
                Vector3f a = tmp2.set(man.pos).lerp(gate, .35f + .65f * e);
                set(a.x, a.y, a.z, (float) Math.atan2(gateNormal.x, gateNormal.z), (float) Math.asin(gateNormal.y), Motion.lerp(6.6f, .12f, k), .22f * (1 - e), -.05f * (1 - e), 44 + 34 * k);
                want[ROLL] = .30f * k;
            }
            case FOCUS -> {
                Body b = focus;
                if (galaxy == Mode.SERVERS) {
                    toward(b, tmp2);
                    set(b.pos.x, b.pos.y, b.pos.z, (float) Math.atan2(tmp2.x, tmp2.z) + .05f * n1, .12f + .02f * n2, 6.3f, .30f, .06f, 42);
                    return;
                }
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
                if (region == 3) {
                    float end = dive ? Motion.ease((diveTime - core * .45f) / (core * .55f)) : 0;
                    set(DEEP.x, DEEP.y + .15f, DEEP.z - 1.8f, .40f * Motion.noise(clock * .36f, 44), .30f + .14f * n2, 4.1f - .8f * end - .5f * jolt, 0, .02f, 62 + 16 * end + 9 * jolt + (dive ? 8 : 0));
                    want[ROLL] = .24f * Motion.noise(passage.travel * .012f, 5) + .10f * n3;
                    return;
                }
                anchor(m, aim);
                float close = Motion.ease(diveTime / DIVE_SECONDS), d = dive ? close : .55f * Motion.in(enterTime / .75f);
                float yaw = (float) Math.atan2(axis.x, axis.z), pitch = (float) Math.asin(axis.y);
                // karakterin arkasında, biraz yukarıda ve yanda
                float ahead = Motion.lerp(.42f, 1, d);
                set(Motion.lerp(aim.x, b.pos.x, ahead), Motion.lerp(aim.y, b.pos.y, ahead), Motion.lerp(aim.z, b.pos.z, ahead),
                        yaw + sunSide * (.46f * (1 - d) + .10f * n1), pitch + .17f * (1 - d) + .05f * n2, Motion.lerp(4.7f, 1.6f, d), 0, .03f, 46 + 24 * d);
                want[ROLL] = .05f * n3 - bank * .10f;
            }
        }
    }

    private final Vector3f tmp2 = new Vector3f();

    private void set(float x, float y, float z, float yaw, float pitch, float dist, float sx, float sy, float fov) {
        want[PX] = x; want[PY] = y; want[PZ] = z; want[YAW] = yaw; want[PITCH] = pitch; want[DIST] = dist; want[SX] = sx; want[SY] = sy; want[FOV] = fov;
    }

    /** Durumda karakterin duracağı yer: ideal kadrajın sabit bir noktası */
    private void anchor(Mode m, Vector3f out) {
        switch (m) {
            case HOME -> {
                if (!deck) {
                    out.set(HOME);
                    return;
                }
                toCam(ideal, DECK.x, DECK.y, DECK.z, DECK_YAW, .05f, DECK_FAR, 0, 0, 45, 0);
                ideal.screenPoint(.86f, -.42f, 6.4f, out);
            }
            case WARP -> {
                if (region == 2) out.set(TUNNEL).add(sway);
                else out.set(gate).fma(-1.2f, gateNormal);
            }
            case WORLDS, SERVERS, FOCUS -> {
                float save = clock;
                clock = 0;
                float[] keep = want.clone();
                shot(m);
                toCam(ideal, want[PX], want[PY], want[PZ], want[YAW], want[PITCH], want[DIST], want[SX], want[SY], want[FOV], 0);
                System.arraycopy(keep, 0, want, 0, keep.length);
                clock = save;
                if (m == Mode.FOCUS) ideal.screenPoint(.71f, -.34f, 5.4f, out);
                else if (m == Mode.SERVERS) ideal.screenPoint(.74f, -.36f, 6.6f, out);
                else ideal.screenPoint(.72f, -.40f, 6.6f, out);
            }
            default -> {
                if (region == 3) {
                    out.set(DEEP).add(sway);
                    return;
                }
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
        shot(hold > 0 && animate && mode != Mode.WARP ? Mode.HOME : mode);
        // fare: küçük bir paralaks
        float g = mode == Mode.HOME ? 1 : mode == Mode.FOCUS ? .5f : launching() || mode == Mode.WARP ? 0 : .7f;
        want[YAW] += lookX * .07f * g;
        want[PITCH] -= lookY * .045f * g;
        if (mode == Mode.HOME) {
            want[YAW] += .045f * pull - .02f * crack;
            want[FOV] -= 3.2f * pull + 1.6f * crack;
            want[SX] -= .03f * pull;
        }
        if (aside > 0 && !deck) {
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
        float goal = deck ? deckTime < 2.4f ? 2.35f : 2.9f : aside > 0 ? 3.2f : mode == Mode.FOCUS ? 3.7f : mode == Mode.LAUNCH ? arriveLong ? Motion.lerp(2.0f, 3.5f, Motion.ease((modeTime - 1.4f) / 1.4f)) : 3.5f : mode == Mode.LOADING ? dive ? 8f : 3.2f : mode == Mode.WARP ? region == 2 ? 3.4f : 2.6f + 15 * Motion.ease((warp - .35f) / .8f) : entrance < 4 ? mode == Mode.HOME ? 2.1f : 3.2f : 3.1f;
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
        boolean tunnel = region >= 2, cruise = launching() || tunnel;
        anchor(mode, spot);
        size.step(tunnel ? .74f : cruise ? TINY * (dive ? 1 - .75f * Motion.ease(diveTime / DIVE_SECONDS) : 1) : 1, cruise ? 5.2f : entrance < 4 ? 3.4f : 4, h);
        man.scale = size.y;
        float n = clock * .16f, amp = .10f * man.scale;
        if (animate) spot.add(amp * Motion.noise(n, 71), amp * 1.3f * Motion.noise(n * 1.2f, 72), amp * Motion.noise(n * .9f, 73));
        switch (mode) {
            case HOME -> {
                if (deck) {
                    // makineye yandan durur: elindeki çark kameradan görünsün
                    aim.lerp(clockwork.heart(), 1 - (float) Math.exp(-4 * h));
                    tmp.set(cam.r).negate().fma(.38f, cam.f);
                    man.face.set(tmp.x, 0, tmp.z).normalize();
                    man.gaze.set(aim);
                    break;
                }
                aim.lerp(SUN, 1 - (float) Math.exp(-4 * h));
                tmp.set(cam.eye).sub(man.pos).normalize();
                float turn = -.55f + lookX * .22f - .62f * Math.max(pull, crack);
                float c = (float) Math.cos(turn), s = (float) Math.sin(turn);
                man.face.set(tmp.x * c + tmp.z * s, 0, -tmp.x * s + tmp.z * c).normalize();
                man.gaze.set(cam.eye).fma(lookX * 2.6f - .5f, cam.r).fma(lookY * 1.6f, cam.u);
                if (pull > .01f) man.gaze.lerp(tmp.set(cam.eye).fma(4, cam.f).fma(-7, cam.r), pull);
                if (crack > .01f) man.gaze.lerp(tmp.set(cam.eye).fma(5, cam.f).fma(-6, cam.r).fma(1.2f, cam.u), crack);
            }
            case WORLDS, SERVERS, FOCUS -> {
                Vector3f at = explosion() != null ? explosion().pos : hovered != null ? hovered.pos : focus != null ? focus.pos : mode == Mode.SERVERS ? CLUSTER : SUN;
                aim.lerp(at, 1 - (float) Math.exp(-5 * h));
                tmp.set(aim).sub(man.pos).normalize();
                // yüzü biraz kameraya açık dursun: tam sırt yerine üç çeyrek
                tmp.fma(-.42f, cam.r).normalize();
                man.face.set(tmp.x, tmp.y * .5f, tmp.z);
                man.gaze.set(aim);
            }
            case WARP -> {
                man.face.set(gateNormal).negate();
                man.gaze.set(gate);
                if (tunnel) {
                    man.face.set(0, 0, -1);
                    man.gaze.set(TUNNEL).add(0, 0, -20);
                }
            }
            default -> {
                man.face.set(axis).negate();
                if (region == 3) man.gaze.set(DEEP).add(0, 0, -20);
                else man.gaze.set(focus.pos);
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
        boolean steady = tunnel || cruise && man.past(.5f);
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
        boolean cruise = launching() || region >= 2;
        // seyirde yıldız tozu karakterin üstüne üstüne akar
        float speed = !cruise || region != 3 && man.sinceKick() < 0 ? 0 : region == 3 ? passage.speed * .8f : dive ? 15 : region == 2 ? 13 : 6.5f;
        float k = 1 - (float) Math.exp(-2.6f * h);
        boolean soar = man.act() == Astronaut.Act.SOAR && man.actTime() > Moves.SOAR_FROM && man.actTime() < Moves.SOAR_TO;
        if (soar) {
            // yerinde uçar: yıldızlar ve iz yanından akar
            float a = man.body.pose[Clip.TY];
            man.turn.q.transform(tmp.set((float) Math.sin(a), .18f, (float) Math.cos(a))).normalize().mul(-6);
        } else tmp.set(axis).mul(speed);
        stream.lerp(tmp, k);
        float rel = man.vel.length() / man.scale;
        float want = !animate ? 0 : soar ? .8f : region == 3 || cruise && man.sinceKick() > 0 ? 1 : man.flying() && man.sinceKick() > 0 ? Motion.ease((rel - 2.4f) / 5) : 0;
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
        rush = Motion.follow(rush, region == 3 ? dive ? 1 : .25f + .5f * jolt : enterTime > 0 ? .8f : dive ? 1 : region == 2 ? .8f : mode == Mode.WARP ? Motion.ease((warp - .9f) / .6f) : mode == Mode.LAUNCH && man.sinceKick() > 0 ? .55f * Motion.bump(Motion.span(man.sinceKick(), 0, 1.5f)) : 0, 6, h);
        float blast = 0;
        for (Boom b : booms) blast = Math.max(blast, b.shake());
        shake = Math.max(blast, Motion.follow(shake, region == 3 ? .18f + 1.5f * jolt + (dive ? .7f : 0) : dive ? 1.1f : mode == Mode.WARP ? region == 2 ? .55f : .7f * Motion.ease((warp - .8f) / .6f) : mode == Mode.LAUNCH ? .5f * Motion.bump(Motion.span(man.sinceKick(), 0, .9f)) : 0, 9, h));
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
        Universe.crowd = mode == Mode.HOME ? 0 : servers.size();
        float[] p = new float[3];
        float cx = cam.cx, cy = cam.cy;
        if (focus != null && cam.project(focus.pos.x, focus.pos.y, focus.pos.z, p)) { cx = p[0]; cy = p[1]; }
        float mouth = mode == Mode.HOME ? .65f * crack : mode == Mode.WARP && region != 2 ? 1.55f * gateOpen : 0;
        Sky here = region == 0 ? sky : currents;
        here.lens[2] = 0;
        if (mouth > .01f && cam.project(gate.x, gate.y, gate.z, p)) {
            here.lens[0] = p[0];
            here.lens[1] = p[1];
            here.lens[2] = Math.min(height * 1.5f, mouth * cam.scaleAt(p[2]));
        }
        if (region == 3) passage.draw(mesh, clock, low, dive ? Motion.ease(diveTime / core) : 0);
        else if (region == 2) {
            currents.tint[0] = currents.tint[1] = currents.tint[2] = 1;
            currents.draw(mesh, cam, clock, low, .8f, rush, cx, cy);
            float left = warp - DIVE_IN - tunnelLength;
            multi.tunnel(mesh, TUNNEL, travel, Motion.clamp(1 + left / .75f), leaving, arriving, clock, low);
        } else if (region == 1) {
            // evrenin zarı delinince gök o evrenin rengine döner
            int in = focus != null ? focus.hue()[1] : 0xFFFFFF;
            for (int i = 0; i < 3; i++) currents.tint[i] = Motion.lerp(1, .35f + 1.25f * ((in >> 16 - 8 * i) & 255) / 255f, inner);
            currents.draw(mesh, cam, clock, low, 1, rush, cx, cy);
            multi.beyond(mesh, CLUSTER, VIEW[1], clock, 1 - inner, low);
            multi.threads(mesh, servers, clock, (1 - inner) * (1 - .6f * solo));
        } else {
            sky.draw(mesh, cam, clock, low, 1, rush, cx, cy);
            drift.meteor(mesh, clock);
            star(mesh, SUN);
            lightFrom(SUN, HOME, .95f);
            drift.draw(mesh, light, clock, 1 - Math.max(0, sunk.y), low);
            paths(mesh, 1 - solo);
            horizon.draw(mesh, SUN, clock, sunk.y, low);
            if (clockwork.built > 0) {
                lightFrom(SUN, DECK, 1.1f);
                light.rim.set(SUN).sub(DECK).normalize();
                light.ambient = .30f;
                light.rimPower = .95f;
                light.rimColor = 0xFFB276;
                clockwork.draw(mesh, light, clock, low);
            }
        }
        if (region < 2) for (Body b : region == 0 ? worlds : servers) {
            if (region == 0) lightFrom(SUN, b.pos, .85f);
            else lightFrom(lamp(b.pos), b.pos, .85f);
            float reach = region == 1 ? 1.2f : 0;
            b.near = b == focus ? 1 : (1 - .5f * solo) * Math.min(b.aside, Motion.ease((cam.eye.distance(b.pos) - 1.7f - reach - 3 * solo) / 2.4f));
            // ana sayfada yazıların altına giren gezegen küçülüp çekilir
            if (region == 0 && b.sx > 0) b.near *= Motion.lerp(1, Motion.ease((b.sx / width - .43f) / .07f), Motion.clamp(1 - sunk.y));
            b.draw(mesh, cam, light, clock, low);
        }
        if (region < 2) for (Boom b : booms) if ((b.body.kind == Body.Kind.SERVER) == (region == 1)) {
            if (region == 0) lightFrom(SUN, b.pos, .85f);
            else lightFrom(lamp(b.pos), b.pos, .85f);
            b.draw(mesh, light, clock, low);
        }
        if (mode == Mode.HOME && crack > .01f) multi.gate(mesh, gate, gateNormal, .65f, crack, clock, Multiverse.HUES[0], Multiverse.HUES[5]);
        if (mode == Mode.WARP && region != 2) multi.gate(mesh, gate, gateNormal, teased ? 1.55f * gateOpen : 1.55f, teased ? 1 : gateOpen, clock, leaving, Multiverse.HUES[(warpTo == Mode.HOME ? 6 : 5)]);
        boolean gone = mode == Mode.WARP && region != 2 && !man.flying();
        lightFrom(region == 0 ? SUN : lamp(man.pos), man.pos, .30f);
        light.ambient = .40f;
        light.keyPower = .62f;
        light.fillPower = .30f;
        light.rim.set(region == 0 ? SUN : lamp(man.pos)).sub(man.pos).normalize();
        light.rimPower = region == 0 ? 1.25f : region == 1 ? .8f : 0;
        light.rimColor = region == 0 ? 0xFFB276 : 0xB59CFF;
        if (region == 2) {
            light.rim.set(0, .25f, -1).normalize();
            light.rimPower = 1.5f;
            light.rimColor = multi.glow;
        }
        if (region == 3) {
            light.rim.set(0, .25f, -1).normalize();
            light.rimPower = 1.4f;
            light.rimColor = passage.glow;
        }
        if (clockwork.built > 0 && region == 0) {
            // makinenin sıcak ışığı karakterin arkasında parlar ki dişlilerin önünde seçilsin
            float on = Motion.ease(clockwork.built / Clockwork.DONE - .3f);
            if (cam.project(man.pos.x, man.pos.y, man.pos.z, p)) {
                float s = cam.scaleAt(p[2]);
                // sinematik bitince makine loşlaşır: önündeki yazılar rahat okunur
                mesh.object(p[2] + 1.4f);
                mesh.rect(0, 0, width, height, Motion.argb(.42f * calmed, 0x0B0A24), Mesh.COLOR);
                mesh.object(p[2] + 1.2f);
                mesh.glow(p[0], p[1], s * 1.7f, s * 2.0f, Motion.argb(.34f * on, 0xFF8A4C));
            }
            light.rim.lerp(tmp.set(clockwork.heart()).sub(man.pos).normalize(), .6f * on).normalize();
        }
        // portalın ışığı karaktere kendi renginde vurur
        float spill = region == 2 ? 0 : mode == Mode.HOME ? crack : mode == Mode.WARP ? Motion.clamp(gateOpen) : 0;
        if (spill > .01f) {
            light.rim.lerp(tmp.set(gate).sub(man.pos).normalize(), spill).normalize();
            light.rimPower = Motion.lerp(light.rimPower, 1.7f, spill);
            light.rimColor = Motion.mix(light.rimColor, Multiverse.HUES[warpTo == Mode.HOME && mode == Mode.WARP ? 6 : 5][1], spill) & 0xFFFFFF;
        }
        float fig = cam.depthOf(man.pos);
        boolean away = man.turn.q.transform(tmp.set(0, 1, 0)).dot(cam.f) > 0;
        mesh.object(fig + (away ? -.6f : .6f) * man.scale);
        fx.drawTrail(mesh, man.scale * (region == 2 ? .55f : 1), region == 2 ? .16f : region == 3 ? .15f : launching() ? .42f : .95f, 0xFFFFE9C4, 0xFFFF6E3A);
        if (power > .02f && cam.project(man.figure.feet.x, man.figure.feet.y, man.figure.feet.z, p)) {
            float r = cam.scaleAt(p[2]) * man.scale * .62f;
            mesh.glow(p[0], p[1], r, r, Motion.argb(.55f * power, 0xFFC78A));
        }
        mesh.object(fig);
        float heat = region == 3 ? Math.max(.35f * jolt, dive ? Motion.ease((diveTime - .5f) / .8f) : 0) : dive ? Motion.ease(diveTime / (DIVE_SECONDS * .7f)) : entrance < 2 && mode == Mode.HOME ? 1 - Motion.ease(entrance / 1.5f) : 0;
        // portalın ışığı karakteri sarar
        if (mode == Mode.WARP) heat = Math.max(heat, region == 2 ? .10f : .75f * Motion.ease((warp - 1.05f) / .4f));
        if (!gone) man.figure.draw(mesh, light, 1, heat * .92f, 0xFFF0D2);
        drawCube(mesh, p);
        if (helm > .02f) clockwork.wheel(mesh, light, man.figure.rightHand, man.figure.leftHand, man.turn.q.transform(tmp.set(0, 0, 1)), man.scale, helm);
        fx.drawBits(mesh, light, 1);
        if (region != 3) fx.drawDust(mesh, light, stream, 1, low, clock);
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

    /** Evrenler arasında ışık sol üstten, kameranın yanından gelir */
    private Vector3f lamp(Vector3f at) { return tmp2.set(at).fma(9, cam.u).fma(-8, cam.r).fma(-6, cam.f); }

    private Voxels sunModel;

    private void star(Mesh mesh, Vector3f c) {
        float[] p = new float[3];
        if (!cam.project(c.x, c.y, c.z, p)) return;
        float half = 1.25f * Motion.ease((cam.eye.distance(c) - 1.8f) / 2.6f), r = half * cam.scaleAt(p[2]);
        if (p[0] + r * 6 < 0 || p[0] - r * 6 > width || p[1] + r * 6 < 0 || p[1] - r * 6 > height) return;
        if (sunModel == null) {
            Voxels.Fill ball = (x, y, z) -> {
                float a = x - 5, b = y - 5, d = z - 5, e = (float) Math.sqrt(Math.sqrt(a * a * a * a + b * b * b * b + d * d * d * d));
                return e > 5.3f ? 0 : 0xFE000000 | Motion.mix(0xFFE2A0, 0xFFFFF6, Voxels.noise(x * .45f, y * .45f, z * .45f, 5) * 1.5f - .2f) & 0xFFFFFF;
            };
            sunModel = new Voxels(11, ball, 1);
        }
        float dim = focus != null ? .72f : 1, beat = 1 + .025f * Motion.noise(clock * .5f, 91), home = (1 - sunk.y) * (region == 0 ? 1 : 0);
        mesh.object(p[2]);
        mesh.glow(p[0], p[1], r * 5.6f * beat, r * 5.6f * beat, Motion.argb(.38f * dim, 0xFF6A3A));
        if (home > .01f) mesh.glow(p[0], p[1], r * 13, r * 7, Motion.argb(.20f * home, 0xFF5A48));
        rays(mesh, p[0], p[1], r, dim, home);
        mesh.glow(p[0], p[1], r * 2.7f, r * 2.7f, Motion.argb(.75f * dim, 0xFFA85A));
        light.key.set(0, 1, 0);
        sunModel.draw(mesh, c, half, new Matrix3f().rotateZ(.32f).rotateY(clock * .07f).rotateX(.4f), light, 1, 1, .8f + .2f * dim, 1);
        mesh.glow(p[0], p[1], r * 1.65f, r * 1.65f, Motion.argb(.60f * dim, 0xFFC98A));
        // mercek: ufkun üstünde kaldığı kadar
        float seen = dim * Motion.ease((horizon.above(cam.eye, c, sunk.y) + .035f) / .07f);
        if (seen < .02f) return;
        mesh.object(15);
        float w = r * (9 + 5 * home) * beat, thin = Math.max(.5f, r * .055f);
        mesh.line(p[0], p[1], p[0] - w, p[1], thin, 0, Motion.argb(.42f * seen, 0xFFC08A), 0xFF7A50, Mesh.ADD);
        mesh.line(p[0], p[1], p[0] + w, p[1], thin, 0, Motion.argb(.42f * seen, 0xFFC08A), 0xFF7A50, Mesh.ADD);
        float gx = width / 2f - p[0], gy = height / 2f - p[1];
        for (int i = 0; i < 3; i++) {
            float k = i == 0 ? .55f : i == 1 ? 1.35f : 1.9f, s = r * (i == 0 ? .5f : i == 1 ? 1.1f : .7f);
            mesh.glow(p[0] + gx * k, p[1] + gy * k, s, s, Motion.argb(.10f * seen, i == 1 ? 0x7A8CFF : 0xFF9A6A));
        }
    }

    /** Güneşin hüzmeleri: her biri kendi hızında uzayıp kısalır, yavaşça döner */
    private void rays(Mesh mesh, float x, float y, float r, float dim, float home) {
        for (int i = 0; i < 22; i++) {
            float a = i * 6.2832f / 22 + .30f * Motion.noise(i * 7.1f, 3) + clock * .012f, n = .5f + .5f * Motion.noise(clock * .22f + i * 5.3f, 93);
            float len = r * (3.2f + 4.2f * n) * (1 + .5f * home), wide = r * (.35f + .85f * n), c = (float) Math.cos(a), s = (float) Math.sin(a);
            mesh.line(x + c * r * .6f, y + s * r * .6f, x + c * len, y + s * len, r * .22f, wide, Motion.argb((.05f + .10f * n) * dim, 0xFFB070), 0xFF7A4A, Mesh.ADD);
        }
    }

    /** Dünyaların yörüngeleri: gezegenin arkasında parlayıp sönen ince iz */
    private void paths(Mesh mesh, float show) {
        if (show < .02f) return;
        float cv = (float) Math.cos(VIEW[0]), sv = (float) Math.sin(VIEW[0]);
        float[] a = new float[3], b = new float[3];
        for (Body w : worlds) {
            if (w.dying || w.appear.x < .3f || w.near < .3f) continue;
            float from = w.angle + orbit * .10f / w.ring, fade = show * Math.min(1, w.appear.x) * w.dim * (w == hovered ? 1.8f : 1);
            for (int i = 0; i <= 26; i++) {
                float t = from - i * .040f, ca = (float) Math.cos(t) * w.ring, sa = (float) Math.sin(t) * w.ring;
                boolean ok = cam.project(SUN.x + ca * cv + sa * sv, SUN.y - sa * TILT + ca * .10f + .30f * Motion.noise(t * 1.3f, w.seed & 63), SUN.z - ca * sv + sa * cv, b);
                if (ok && i > 0 && a[2] > 0) {
                    mesh.object((a[2] + b[2]) / 2 + .05f);
                    float k0 = 1 - (i - 1) / 26f, k1 = 1 - i / 26f, wide = .055f * w.size * cam.scaleAt(b[2]);
                    mesh.line(a[0], a[1], b[0], b[1], wide * k0, wide * k1, Motion.argb(.34f * fade * k0 * k0, w.tint()), Motion.argb(.34f * fade * k1 * k1, w.tint()), Mesh.ADD);
                }
                float[] o = a;
                a = b;
                b = o;
                if (!ok) a[2] = 0;
            }
        }
    }

    /** En üstteki ışık: açılış karanlığı, dönüşteki beyaz, dalıştaki parlama */
    private void veil(Mesh mesh, float fig, float[] p) {
        if (region == 3) {
            // çekirdek yaklaşır, beyaza boğulur
            if (dive) mesh.cover(Motion.argb(Motion.ease((diveTime / core - .70f) / .28f), 0xFFFFFF));
        } else if (enterTime > 0) mesh.cover(Motion.argb(Motion.ease((enterTime - .50f) / .25f), Motion.mix(focus.tint(), 0xFFFFFF, .62f)));
        if (region < 2) for (Boom b : booms) if ((b.body.kind == Body.Kind.SERVER) == (region == 1)) b.veil(mesh);
        if (dive && region != 3) {
            float k = diveTime / DIVE_SECONDS;
            if (cam.project(focus.pos.x, focus.pos.y, focus.pos.z, p)) {
                mesh.object(Math.max(.05f, fig - 1));
                float r = height * (.25f + 1.9f * Motion.in(k));
                mesh.glow(p[0], p[1], r * 1.4f, r * 1.4f, Motion.argb(.95f * Motion.ease(k * 1.25f), 0xFFE7C2));
            }
            mesh.cover(Motion.argb(Motion.ease((k - .56f) / .42f), 0xFFFFFF));
        }
        // portalın iki ucundaki parlama
        float light = Math.max(flash * flash * (3 - 2 * flash), mode == Mode.WARP ? region == 2 ? Motion.ease((warp - DIVE_IN - tunnelLength + .22f) / .20f) : Motion.ease((warp - DIVE_IN + .26f) / .24f) : 0);
        if (light > 0) mesh.cover(Motion.argb(light, region == 2 && flash <= 0 ? Motion.mix(arriving[1], 0xFFFFFF, .80f) : mode == Mode.WARP && region != 2 ? Motion.mix(leaving[1], 0xFFFFFF, .72f) : flashColor));
        if (entrance < 1.2f && animate) mesh.cover(Motion.argb(1 - Motion.ease(entrance / (mode == Mode.HOME ? .9f : 1.15f)), mode == Mode.HOME ? 0x070617 : 0xFFFFFF));
    }

    /** Sınama: verilen adımla, gerçek saat olmadan */
    public void restart() {
        reset();
        started = false;
    }
}
