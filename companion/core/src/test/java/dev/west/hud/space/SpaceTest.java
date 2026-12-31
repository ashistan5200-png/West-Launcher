package dev.west.hud.space;

import org.junit.jupiter.api.Test;

import java.util.ArrayList;
import java.util.List;

import static org.junit.jupiter.api.Assertions.*;

class SpaceTest {
    // ───── kare hızı ─────
    private static Pace run(float dt, float seconds) {
        Pace p = new Pace();
        for (float t = 0; t < seconds; t += dt) p.frame(dt);
        return p;
    }

    @Test
    void slowComputerGetsTheLightScene() {
        assertTrue(run(1 / 25f, 8).low());
        assertFalse(run(1 / 60f, 30).low());
        assertFalse(run(1 / 25f, 2).low(), "açılışta karar verilmez");
    }

    @Test
    void occasionalHitchesDoNotCount() {
        Pace p = new Pace();
        for (int i = 0; i < 6000; i++) p.frame(i % 30 == 0 ? .12f : 1 / 100f);
        assertFalse(p.low());
        for (int i = 0; i < 100; i++) p.frame(2f); // pencere arkadayken gelen uzun kareler
        assertFalse(p.low());
    }

    @Test
    void lightSceneDrawsLess() {
        SpaceScene s = scene();
        s.go(SpaceScene.Mode.SERVERS);
        run(s, 12);
        int full = run(s, .5f);
        s.low = true;
        int light = run(s, .5f);
        s.low = false;
        assertTrue(light < full * .75f, "sade: " + light + ", tam: " + full);
    }

    // ───── hareket ─────
    @Test
    void curvesMeetTheirEnds() {
        assertEquals(3, Motion.quintic(3, 1, 9, 2, 0), 1e-4);
        assertEquals(9, Motion.quintic(3, 1, 9, 2, 1.9999f), 1e-2);
        assertEquals(1, Motion.ease(1), 1e-5);
        assertEquals(0, Motion.ease(0), 1e-5);
        assertEquals(.1f, Motion.wrap((float) Math.PI * 4 + .1f), 1e-4);
    }

    @Test
    void smoothingNeverOvershootsAndIgnoresFrameRate() {
        Motion.Smooth fast = new Motion.Smooth(0), slow = new Motion.Smooth(0);
        for (int i = 0; i < 240; i++) assertTrue(fast.step(1, 5, 1 / 120f) <= 1.0001f);
        for (int i = 0; i < 60; i++) slow.step(1, 5, 1 / 30f);
        assertEquals(fast.y, slow.y, .02f);
    }

    // ───── sahnenin bütün yolculukları ─────
    private static List<Body> bodies(Body.Kind kind, int n) {
        List<Body> l = new ArrayList<>();
        for (int i = 0; i < n; i++) l.add(new Body(kind, kind.name() + i, "Ad " + i));
        return l;
    }

    private static SpaceScene scene() {
        SpaceScene s = SpaceScene.get();
        s.restart();
        s.animate = true;
        s.setBodies(SpaceScene.Mode.WORLDS, bodies(Body.Kind.WORLD, 6));
        s.setBodies(SpaceScene.Mode.SERVERS, bodies(Body.Kind.SERVER, 5));
        return s;
    }

    /** Sahneyi sürer; bozuk köşe var mı bakar. Ortalama dörtgen sayısını verir. */
    private static int run(SpaceScene s, float seconds) {
        int n = Math.round(seconds * 60);
        long sum = 0;
        for (int i = 0; i < n; i++) {
            List<Mesh.Quad> q = s.frame(427, 240, 1 / 60f, false).finish();
            assertFalse(q.isEmpty(), "boş kare: " + s.mode());
            for (Mesh.Quad quad : q) for (float v : quad.xy) if (!Float.isFinite(v)) fail("bozuk köşe: " + s.mode());
            sum += q.size();
        }
        return (int) (sum / n);
    }

    @Test
    void everyJourneyFinishes() {
        SpaceScene s = scene();
        run(s, 2);
        s.go(SpaceScene.Mode.WORLDS);
        run(s, 4);
        assertEquals(SpaceScene.Mode.WORLDS, s.mode());
        s.focus(s.bodies().get(2));
        run(s, 2);
        s.launch(s.bodies().get(2));
        run(s, 4);
        assertTrue(s.launchDone());
        s.loading();
        s.progress(1);
        run(s, 2);
        s.dive();
        run(s, 3);
        assertTrue(s.diveDone());
        s.reset();
        s.beginReturn(SpaceScene.Mode.WORLDS, true);
        run(s, 5);
        s.arrived();
        s.go(SpaceScene.Mode.HOME);
        run(s, 4);
        assertEquals(SpaceScene.Mode.HOME, s.mode());
        s.go(SpaceScene.Mode.SERVERS);
        run(s, 10);
        assertEquals(SpaceScene.Mode.SERVERS, s.mode(), "tünelden çıkılmalı");
    }

    @Test
    void emptyGalaxyAndTinyWindowWork() {
        SpaceScene s = scene();
        s.setBodies(SpaceScene.Mode.WORLDS, List.of());
        s.go(SpaceScene.Mode.WORLDS);
        run(s, 3);
        for (int i = 0; i < 30; i++) s.frame(1, 1, 1 / 60f, true).finish();
    }
}
