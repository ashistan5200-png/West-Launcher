package dev.west.hud.space;

import static dev.west.hud.space.Clip.*;

/**
 * Karakterin bütün hareketleri. Ölçü skin pikseli. El omuza, ayak kalçaya göredir: (dışa, yukarı, öne, dirsek/diz dışa açıklığı).
 * Kol 10, bacak 12 piksel uzar. Bel ve başta: x öne eğilme, y sola dönme, z sağa yatma.
 */
final class Moves {
    private Moves() {}

    private static float[] h(float... v) { return v; }

    /** bel xyz, baş xyz | sağ el | sol el | sağ ayak | sol ayak | gövde kayması xyz, gövde dönüşü xyz */
    private static float[] p(float[] spine, float[] rh, float[] lh, float[] rf, float[] lf, float[] body) {
        float[] o = new float[SIZE];
        System.arraycopy(spine, 0, o, 0, spine.length);
        System.arraycopy(rh, 0, o, RH, 4);
        System.arraycopy(lh, 0, o, LH, 4);
        System.arraycopy(rf, 0, o, RF, 4);
        System.arraycopy(lf, 0, o, LF, 4);
        System.arraycopy(body, 0, o, BX, body.length);
        return o;
    }

    static float[] mirror(float[] a) {
        float[] o = a.clone();
        for (int i = 0; i < 4; i++) {
            o[RH + i] = a[LH + i];
            o[LH + i] = a[RH + i];
            o[RF + i] = a[LF + i];
            o[LF + i] = a[RF + i];
        }
        for (int i : new int[] { WY, WZ, HY, HZ, BX, TY, TZ }) o[i] = -a[i];
        return o;
    }

    private static float[] with(float[] a, int at, float... v) {
        float[] o = a.clone();
        System.arraycopy(v, 0, o, at, v.length);
        return o;
    }

    private static float[] add(float[] a, int at, float... v) {
        float[] o = a.clone();
        for (int i = 0; i < v.length; i++) o[at + i] += v[i];
        return o;
    }

    // ───── kahraman duruşu: göğüs önde, sırt dik, bir diz hafif kırık; ağır ağır yükselip alçalır ─────
    /** @param up yükseklik, knee kırık dizin payı (1: sol, geride), turn gövdenin dönüşü */
    private static float[] hero(float[] rh, float[] lh, float up, float knee, float turn, float chin) {
        return p(h(-.15f - up * .008f, turn * .5f, 0, .10f + chin, turn * .5f, 0), rh, lh,
                h(.3f, -11.9f, .2f, .05f), h(.5f, -11.0f + knee * 1.3f, -1.6f - knee * 2.6f, .12f), h(0, up, 0, .03f, turn * .4f, 0));
    }

    private static float[] sides(float up, float turn) { return hero(h(2.9f, -9.2f, -1.4f, .45f), h(3.1f, -9.1f, -1.2f, .45f), up, .6f, turn, 0); }

    private static float[] hips(float up, float turn) { return hero(h(.5f, -7.5f, .9f, 1), h(.5f, -7.5f, .9f, 1), up, .8f, turn, -.03f); }

    private static float[] crossed(float up, float turn, float chin) { return hero(h(-5.0f, -4.4f, 5.4f, .35f), h(-4.6f, -5.4f, 4.2f, .35f), up, .4f, turn, chin); }

    static final float[] REST = sides(0, 0);
    /** Kollar göğse giderken önden dolanır */
    private static final float[] FOLD = hero(h(1.6f, -5.0f, 7.0f, .5f), h(1.6f, -5.8f, 6.6f, .5f), .6f, .5f, 0, .04f);
    private static final float[] GATHER = p(h(.20f, -.05f, -.03f, -.12f, .03f, .03f), h(2.6f, -2.2f, 6.8f, .6f), h(2.4f, -3.0f, 6.6f, .6f),
            h(1.4f, -6.6f, 6.4f, .2f), h(1.5f, -8.0f, .8f, .2f), h(0, -2.0f, 0, .10f, 0, -.02f));

    static final Clip FLOAT = new Clip().key(0, REST).key(2.2f, sides(1.9f, .05f)).key(4.6f, sides(.1f, .02f))
            .key(5.2f, hero(h(4.6f, -7.6f, 1.2f, .8f), h(4.6f, -7.6f, 1.2f, .8f), .3f, .7f, 0, .04f)).key(5.8f, hips(.8f, 0)).key(7.6f, hips(2.0f, -.06f)).key(10.0f, hips(.1f, .05f)).key(12.2f, hips(1.9f, .02f))
            .key(12.9f, FOLD).key(13.6f, crossed(1.0f, 0, .02f)).key(15.4f, crossed(.1f, .06f, 0)).key(17.6f, crossed(1.9f, -.04f, -.04f)).key(19.8f, crossed(.4f, 0, .02f))
            .key(20.5f, FOLD).key(21.3f, REST).loop(0).loose(.45f);

    // ───── yatay uçuş: öne yatar, yumruk ileride süzülür, hafifçe yatıp döner, ağırca doğrulur ─────
    private static float[] soar(float up, float roll, float kick) {
        return p(h(-.24f, roll * .4f, 0, -.74f, .10f - roll * .3f, .06f), h(-1.6f, 8.4f, 5.2f, .1f), h(1.0f, -9.7f, -1.2f, .15f),
                h(.2f, -11.9f, -.8f + kick, 0), h(.4f, -11.7f, -1.6f - kick, 0), h(0, up, 2, 1.30f, -.20f + roll * .5f, roll));
    }

    /** Yatay uçuşun başı ve sonu (iz ve akan yıldızlar için) */
    static final float SOAR_FROM = .70f, SOAR_TO = 6.3f;
    static final Clip SOAR = new Clip().key(0, REST)
            .key(.45f, p(h(.30f, 0, 0, -.16f, 0, 0), h(2.0f, -5.4f, -5.6f, .2f), h(2.4f, -7.0f, -5.0f, .2f), h(.8f, -8.4f, 3.4f, .1f), h(.8f, -8.8f, 1.6f, .1f), h(0, -2.8f, -1.5f, -.10f, .10f, 0)))
            .key(.95f, soar(3.0f, .02f, .4f)).key(1.9f, soar(2.0f, -.12f, -.5f)).key(3.1f, soar(3.4f, .16f, .5f)).key(4.3f, soar(2.2f, .04f, -.5f)).key(5.4f, soar(3.2f, -.12f, .4f)).key(6.3f, soar(2.4f, 0, 0))
            .key(6.85f, p(h(-.10f, 0, 0, -.10f, 0, 0), h(5.0f, 5.6f, 5.2f, .4f), h(4.0f, -8.0f, .6f, .4f), h(.6f, -10.8f, 3.4f, .05f), h(.8f, -11.0f, 1.8f, .05f), h(0, 1.8f, 0, -.10f, -.16f, 0)))
            .key(7.4f, sides(.2f, 0)).key(8.2f, sides(1.4f, 0)).key(9.0f, REST).gaze(.25f).loose(.4f);

    // ───── yumruk göğe: çekilir, yükselir, asılı kalır, ağırca iner ─────
    private static float[] salute(float up, float turn) {
        return p(h(-.20f, turn, -.06f, -.34f, -turn * .4f, 0), h(-.6f, 9.9f, .8f, .2f), h(.5f, -7.5f, .9f, 1), h(.3f, -12f, -.6f, 0), h(.6f, -8.6f, -1.0f, .1f), h(0, up, 0, .02f, turn * .5f, -.04f));
    }

    static final Clip SALUTE = new Clip().key(0, REST)
            .key(.45f, p(h(.26f, -.20f, .04f, -.10f, .16f, 0), h(1.6f, -4.4f, -3.6f, .2f), h(2.2f, -7.4f, 3.6f, .5f), h(.8f, -8.2f, 4.4f, .1f), h(.8f, -9.0f, .6f, .1f), h(0, -3.6f, 0, .10f, -.12f, 0)))
            .key(.76f, salute(8.2f, .14f)).key(1.05f, salute(7.0f, .10f)).key(2.1f, salute(7.8f, .04f)).key(3.1f, salute(7.0f, .08f))
            .key(3.7f, hero(h(6.4f, 3.6f, 3.2f, .5f), h(1.0f, -7.8f, .8f, .9f), 4.2f, .7f, .04f, 0)).key(4.5f, hips(.2f, 0)).key(5.6f, hips(.9f, 0)).key(6.5f, REST).gaze(.3f).loose(.4f);

    // ───── el sallama ─────
    private static float[] hi(float o, float u, float side) {
        return p(h(-.06f, .14f, -.17f - side * .05f, -.08f, .02f, .16f + side * .07f), h(o, u, 2.2f, .75f), h(5.6f, -6.8f, -1.2f - side, .55f),
                h(1.0f, -10.8f, 2.6f + side, .1f), h(1.8f, -9.6f, -4.6f - side, .15f), h(-side * .5f, 1.6f + side * .3f, 0, -.05f, 0, -.06f - side * .05f));
    }

    static final Clip WAVE = new Clip().key(0, REST)
            .key(.32f, p(h(.16f, -.14f, .10f, .06f, .10f, -.06f), h(2.4f, -9.0f, 2.2f, .2f), h(5.0f, -6.6f, 4.0f, .4f), h(1.2f, -7.6f, 5.2f, .15f), h(1.2f, -9.2f, -2.6f, .15f), h(0, -2.0f, 0, .08f, 0, .05f)))
            .key(.56f, p(h(-.02f, .02f, -.05f, -.02f, .04f, .04f), h(9.2f, 1.6f, 2.6f, .6f), h(6.0f, -7.4f, 1.0f, .4f), h(1.0f, -10.2f, 3.2f, .1f), h(1.5f, -10.0f, -3.6f, .1f), h(0, .4f, 0, 0, 0, -.02f)))
            .key(.86f, hi(2.2f, 9.5f, -1)).key(1.12f, hi(8.8f, 4.6f, 1)).key(1.38f, hi(2.0f, 9.5f, -1)).key(1.64f, hi(9.0f, 4.4f, 1)).key(1.90f, hi(2.2f, 9.4f, -.9f)).key(2.18f, hi(8.5f, 5.0f, .8f)).key(2.5f, hi(3.6f, 9.0f, -.2f))
            .key(2.86f, p(h(.02f, .04f, -.02f, 0, 0, .02f), h(9.4f, 1.0f, 1.6f, .55f), h(6.4f, -6.0f, 1.2f, .4f), h(1.1f, -9.8f, 4.0f, .15f), h(1.3f, -10.4f, -3.8f, .1f), h(0, .6f, 0, .02f, 0, 0)))
            .key(3.24f, p(h(.10f, -.04f, .05f, .05f, 0, -.03f), h(4.6f, -8.6f, -1.6f, .2f), h(6.0f, -6.2f, 3.2f, .4f), h(1.2f, -8.4f, 5.0f, .15f), h(1.3f, -9.8f, -3.2f, .1f), h(0, -1.3f, 0, .06f, 0, .05f)))
            .key(4.1f, REST);

    // ───── geriye takla ─────
    static final Clip FLIP = new Clip().key(0, REST)
            .key(.40f, p(h(.58f, 0, 0, -.38f, 0, 0), h(3.2f, -5.4f, -7.4f, .15f), h(3.2f, -5.6f, -7.2f, .15f), h(1.6f, -5.6f, 4.2f, .25f), h(1.6f, -5.8f, 3.6f, .25f), h(0, -4.4f, 0, .24f, 0, 0)))
            .key(.62f, p(h(-.30f, 0, 0, -.30f, 0, 0), h(2.2f, 9.4f, 1.8f, .4f), h(2.2f, 9.4f, 1.4f, .4f), h(.8f, -11.9f, -1.2f, 0), h(.8f, -11.8f, -1.8f, 0), h(0, 4.5f, 0, -.42f, 0, 0)))
            .key(.86f, p(h(.62f, 0, 0, .40f, 0, 0), h(.6f, -4.6f, 7.2f, .4f), h(.6f, -4.6f, 7.2f, .4f), h(1.0f, -4.4f, 5.0f, .2f), h(1.0f, -4.4f, 5.0f, .2f), h(0, 7.2f, 0, -1.75f, 0, 0)))
            .key(1.34f, p(h(.66f, 0, 0, .42f, 0, 0), h(.4f, -5.0f, 7.0f, .4f), h(.4f, -5.0f, 7.0f, .4f), h(1.0f, -4.2f, 4.8f, .2f), h(1.0f, -4.2f, 4.8f, .2f), h(0, 6.4f, 0, -5.05f, 0, 0)))
            .key(1.62f, p(h(-.20f, 0, 0, .05f, 0, 0), h(9.0f, 2.8f, 1.6f, .6f), h(9.0f, 2.8f, 1.6f, .6f), h(3.4f, -10.8f, 2.4f, .1f), h(3.2f, -11.0f, 1.0f, .1f), h(0, 3.0f, 0, -6.52f, 0, 0)))
            .key(2.02f, p(h(.18f, .04f, 0, -.10f, 0, 0), h(7.0f, -4.4f, 4.6f, .5f), h(7.2f, -4.0f, 4.2f, .5f), h(1.6f, -7.6f, 6.0f, .2f), h(1.6f, -8.8f, 2.4f, .2f), h(0, -2.6f, 0, -6.14f, 0, .02f)))
            .key(2.5f, add(sides(1.7f, 0), TX, -6.28319f))
            .key(3.2f, with(REST, TX, REST[TX] - 6.28319f)).gaze(.35f);

    // ───── buz patencisi dönüşü ─────
    static final Clip TWIRL = new Clip().key(0, REST)
            .key(.42f, p(h(.16f, -.50f, .04f, 0, .30f, 0), h(-3.0f, -3.4f, 7.6f, .5f), h(8.4f, -1.6f, -4.0f, .5f), h(2.2f, -7.8f, 5.0f, .2f), h(2.0f, -8.6f, -1.8f, .2f), h(0, -2.6f, 0, .06f, -.55f, 0)))
            .key(.72f, p(h(-.06f, .35f, 0, 0, .10f, 0), h(9.6f, .8f, -1.0f, .5f), h(9.4f, .6f, 1.4f, .5f), h(3.4f, -10.8f, 1.8f, .1f), h(1.0f, -11.8f, -.8f, 0), h(0, .8f, 0, 0, 1.1f, .05f)))
            .key(1.02f, p(h(-.08f, .10f, 0, -.08f, 0, 0), h(-3.4f, -2.2f, 5.6f, .7f), h(-3.4f, -1.4f, 6.4f, .7f), h(-1.0f, -11.4f, 1.8f, .05f), h(-.6f, -11.8f, -.8f, 0), h(0, 3.4f, 0, 0, 4.2f, -.03f)))
            .key(1.66f, p(h(-.08f, .10f, 0, -.14f, 0, 0), h(-3.2f, -2.0f, 5.8f, .7f), h(-3.2f, -1.2f, 6.6f, .7f), h(-1.0f, -11.5f, 1.6f, .05f), h(-.6f, -11.9f, -.7f, 0), h(0, 4.6f, 0, 0, 11.3f, .03f)))
            .key(1.98f, p(h(-.10f, .26f, 0, 0, -.16f, 0), h(9.4f, 1.8f, 1.0f, .5f), h(9.6f, 1.2f, .6f, .5f), h(3.2f, -10.6f, 3.2f, .1f), h(1.8f, -11.2f, -2.8f, .1f), h(0, 2.4f, 0, 0, 12.70f, .05f)))
            .key(2.40f, p(h(.10f, -.12f, .03f, -.04f, .14f, 0), h(7.6f, -4.8f, 3.4f, .5f), h(7.6f, -3.8f, 1.6f, .5f), h(1.4f, -8.2f, 5.6f, .15f), h(1.4f, -10.0f, -3.6f, .1f), h(0, -1.6f, 0, .03f, 12.48f, .05f)))
            .key(3.1f, with(REST, TY, 12.56637f)).gaze(.3f);

    // ───── eli alnında uzaklara bakma ─────
    private static float[] scout(float yaw, float dip) {
        return p(h(.16f + dip * .06f, yaw * .30f, -.05f, -.04f, yaw * .55f, .06f), h(.2f, 8.4f, 4.6f, .95f), h(.8f, -7.0f, -.4f, 1),
                h(1.2f, -10.8f, 3.2f, .1f), h(1.4f, -9.4f, -5.4f, .1f), h(0, .6f + dip, .5f, .06f, yaw * .55f, -.03f - yaw * .05f));
    }

    static final Clip SCOUT = new Clip().key(0, REST)
            .key(.34f, p(h(.18f, .10f, .04f, .08f, -.10f, 0), h(3.6f, -7.8f, 4.0f, .3f), h(4.4f, -7.6f, 1.0f, .5f), h(1.2f, -7.8f, 5.0f, .15f), h(1.2f, -9.4f, -2.0f, .15f), h(0, -1.8f, 0, .07f, -.10f, .02f)))
            .key(.62f, p(h(-.02f, 0, -.03f, 0, -.15f, .03f), h(4.6f, 4.0f, 7.0f, .8f), h(4.0f, -7.0f, -1.6f, .9f), h(1.2f, -10.4f, 3.4f, .1f), h(1.3f, -10.2f, -4.0f, .1f), h(0, 1.2f, 0, .02f, -.20f, 0)))
            .key(.92f, scout(-.62f, 0)).key(1.15f, scout(-.50f, .4f)).key(1.95f, scout(-.58f, 0)).key(2.75f, scout(.52f, .7f)).key(3.00f, scout(.44f, .2f)).key(3.75f, scout(.52f, 0))
            .key(4.05f, p(h(.06f, .10f, -.04f, .02f, .10f, .05f), h(5.4f, 6.4f, 5.2f, .7f), h(3.4f, -7.4f, 0, .8f), h(1.1f, -10.4f, 3.6f, .1f), h(1.3f, -9.8f, -4.8f, .1f), h(0, 1.0f, 0, .02f, .10f, 0)))
            .key(4.40f, p(h(.04f, 0, .03f, .04f, 0, 0), h(7.4f, -4.8f, 3.4f, .4f), h(5.6f, -7.0f, 1.0f, .5f), h(1.1f, -9.2f, 4.8f, .15f), h(1.2f, -10.2f, -4.0f, .1f), h(0, -.9f, 0, .04f, 0, .04f)))
            .key(5.2f, REST).gaze(.15f);

    // ───── ışıklı bir küpü elden ele atma ─────
    private static float[] cup(float r, float l, float side, float headY) {
        return p(h(.06f - (r + l) * .02f, side * .16f, -side * .06f, -.06f, headY, 0), h(1.6f + r * .2f, -4.8f + r, 6.6f, .35f), h(1.6f + l * .2f, -4.8f + l, 6.6f, .35f),
                h(1.2f, -8.4f + side * .8f, 5.4f, .2f), h(1.4f, -9.8f - side * .8f, -2.8f, .15f), h(side * .4f, -.3f + (r + l) * .25f, 0, .03f, side * .10f, side * .05f));
    }

    /** Atış anları ve hangi elden (küp 0.8 sn havada) */
    static final float[] TOSS = { 1.55f, 2.75f, 3.95f, 5.15f };
    static final float AIR = .82f, SPAWN = .75f, LETGO = 6.55f;

    static final Clip JUGGLE = new Clip().key(0, REST)
            .key(.60f, p(h(.14f, .06f, -.04f, .10f, .05f, 0), h(1.2f, -5.2f, 6.4f, .3f), h(5.0f, -6.4f, 3.0f, .4f), h(1.2f, -8.0f, 5.4f, .15f), h(1.2f, -9.8f, -3.0f, .15f), h(0, -1, 0, .05f, 0, 0)))
            .key(1.00f, cup(.4f, -1, 0, 0))
            .key(1.36f, cup(-2.0f, -.4f, -.6f, 0)).key(1.60f, cup(3.4f, 0, .5f, 0)).key(1.95f, cup(.6f, .2f, .6f, 0)).key(2.32f, cup(0, 1.6f, .6f, 0)).key(2.56f, cup(0, -2.2f, .7f, 0))
            .key(2.80f, cup(.4f, 3.4f, -.5f, 0)).key(3.15f, cup(.2f, .6f, -.6f, 0)).key(3.52f, cup(1.6f, 0, -.6f, 0)).key(3.76f, cup(-2.2f, 0, -.7f, 0))
            .key(4.00f, cup(3.4f, .4f, .5f, 0)).key(4.35f, cup(.6f, .2f, .6f, 0)).key(4.72f, cup(0, 1.6f, .6f, 0)).key(4.96f, cup(0, -2.4f, .7f, 0))
            .key(5.20f, cup(.6f, 3.6f, -.5f, 0)).key(5.55f, cup(.8f, .4f, -.5f, 0)).key(5.92f, cup(1.6f, -.4f, -.5f, 0)).key(6.18f, cup(-2.0f, -1, -.4f, 0))
            .key(6.32f, p(h(.18f, -.16f, .08f, 0, 0, 0), h(2.6f, -7.6f, -3.6f, .2f), h(5.6f, -4.0f, 4.0f, .4f), h(1.4f, -7.8f, 5.0f, .15f), h(1.4f, -9.0f, -2.0f, .15f), h(0, -2.0f, 0, .08f, -.10f, .04f)))
            .key(6.62f, p(h(-.18f, .20f, -.16f, -.24f, 0, .05f), h(3.0f, 9.2f, 2.4f, .4f), h(6.4f, -7.0f, -.8f, .4f), h(1.0f, -11.4f, .4f, .1f), h(1.4f, -10.6f, -4.6f, .1f), h(0, 3.4f, 0, -.08f, .08f, -.08f)))
            .key(7.30f, p(h(-.12f, .12f, -.10f, -.28f, 0, .05f), h(5.8f, 7.4f, 2.6f, .5f), h(6.8f, -6.0f, .6f, .4f), h(1.0f, -10.6f, 2.6f, .1f), h(1.4f, -10.6f, -4.4f, .1f), h(0, 2.6f, 0, -.05f, .05f, -.05f)))
            .key(7.75f, p(h(.06f, 0, .03f, .02f, 0, 0), h(8.2f, -3.0f, 2.8f, .4f), h(6.4f, -5.6f, 2.2f, .4f), h(1.1f, -9.0f, 5.0f, .15f), h(1.2f, -10.2f, -4.0f, .1f), h(0, -.6f, 0, .04f, 0, .04f)))
            .key(8.6f, REST).gaze(1).loose(.4f);

    // ───── uçuş ─────
    /** Kurulma: dizler karında, kollar geride, bakış hedefte */
    static final Clip COIL = new Clip().key(0, GATHER)
            .key(.34f, p(h(.60f, 0, 0, -.62f, 0, 0), h(3.4f, -4.4f, -8.0f, .15f), h(3.4f, -4.8f, -7.8f, .15f), h(1.4f, -4.6f, 4.6f, .2f), h(1.4f, -5.4f, 2.8f, .2f), h(0, -2.6f, -1, .10f, 0, 0)))
            .key(.60f, p(h(.66f, 0, 0, -.66f, 0, 0), h(3.4f, -3.8f, -8.4f, .15f), h(3.4f, -4.2f, -8.2f, .15f), h(1.4f, -4.2f, 4.8f, .2f), h(1.4f, -5.0f, 3.0f, .2f), h(0, -3.2f, -1, .12f, 0, 0))).gaze(.3f);

    private static float[] fly(float kick, float roll, float arm) {
        return p(h(-.20f, roll, -roll * .4f, -.92f, -roll * .6f, 0), h(-1.4f - arm * .3f, 10f, 1.0f, .3f), h(2.0f + arm, -9.4f + arm * .4f, -1.6f - arm * .5f, .3f),
                h(.6f, -11.4f, -1.0f + kick * 1.7f, 0), h(.6f, -10.8f, -2.6f - kick * 1.9f, 0), h(0, 0, 0, kick * .015f, roll * .5f, 0));
    }

    /** Fırlayış (yay gibi açılır) ve ardından bitmeyen seyir: ayak çırpma, kol değiştirme */
    static final Clip FLY = new Clip().key(0, p(h(.30f, 0, 0, -.60f, 0, 0), h(3.0f, -2.0f, 6.0f, .3f), h(3.4f, -6.4f, -6.0f, .2f), h(1.0f, -8.6f, 2.0f, .1f), h(1.0f, -8.8f, .4f, .1f), h(0, 0, 0, .06f, 0, 0)))
            .key(.16f, p(h(-.36f, 0, 0, -.80f, 0, 0), h(-.8f, 9.9f, 1.4f, .2f), h(2.2f, -9.6f, -2.4f, .2f), h(.4f, -12f, -1.4f, 0), h(.4f, -12f, -2.2f, 0), h(0, 1.0f, 0, -.04f, 0, 0)))
            .key(.55f, fly(-.3f, 0, .3f)).key(.95f, fly(.9f, .06f, .6f)).key(1.35f, fly(-.9f, .10f, .9f)).key(1.75f, fly(.8f, .06f, .5f)).key(2.15f, fly(-.9f, 0, .2f)).key(2.55f, fly(.9f, -.08f, .5f)).key(2.95f, fly(-.8f, -.10f, .9f)).key(3.35f, fly(.6f, -.05f, .6f))
            .key(3.75f, p(h(-.10f, -.16f, .06f, -.86f, .05f, 0), h(5.4f, 7.2f, 3.0f, .5f), h(6.8f, -4.0f, 4.6f, .4f), h(.8f, -10.8f, -2.8f, 0), h(.8f, -11.2f, .6f, 0), h(0, -.4f, 0, .02f, -.20f, 0)))
            .key(4.20f, mirror(fly(-.6f, -.10f, .5f))).key(4.60f, mirror(fly(.9f, .06f, .6f))).key(5.0f, mirror(fly(-.9f, .10f, .9f))).key(5.4f, mirror(fly(.8f, .06f, .5f))).key(5.8f, mirror(fly(-.9f, 0, .2f))).key(6.2f, mirror(fly(.9f, -.08f, .5f))).key(6.6f, mirror(fly(-.8f, -.10f, .9f)))
            .key(7.05f, mirror(p(h(-.10f, -.16f, .06f, -.86f, .05f, 0), h(5.4f, 7.2f, 3.0f, .5f), h(6.8f, -4.0f, 4.6f, .4f), h(.8f, -10.8f, -2.8f, 0), h(.8f, -11.2f, .6f, 0), h(0, -.4f, 0, .02f, -.20f, 0))))
            .key(7.55f, fly(-.3f, 0, .3f)).loop(.55f).gaze(.5f).loose(.5f);

    /** Fren: kollar yavaşça yanlara açılır, bacaklar öne süzülür, sonra hepsi birlikte dinlenmeye iner */
    static final Clip BRAKE = new Clip().key(0, fly(0, 0, .5f))
            .key(.55f, p(h(.02f, 0, 0, -.44f, .02f, 0), h(3.6f, 4.6f, 5.0f, .5f), h(5.2f, -3.4f, 3.4f, .4f), h(.8f, -11.0f, 2.0f, .1f), h(1.0f, -11.2f, .8f, .1f), h(0, 0, .4f, -.05f, 0, 0)))
            .key(1.15f, p(h(-.08f, .03f, 0, -.02f, 0, 0), h(7.6f, -.4f, 3.6f, .5f), h(7.8f, -1.6f, 2.8f, .5f), h(1.4f, -10.4f, 4.0f, .1f), h(1.4f, -11.2f, 2.0f, .1f), h(0, .4f, -.4f, -.10f, 0, .01f)))
            .key(1.85f, p(h(.03f, 0, .01f, -.05f, 0, 0), h(5.6f, -6.0f, 2.6f, .4f), h(5.8f, -6.2f, 2.4f, .4f), h(.8f, -11.2f, 1.0f, .1f), h(.9f, -11.0f, -.8f, .1f), h(0, -.6f, .2f, .03f, 0, 0)))
            .key(2.6f, sides(1.4f, 0)).key(3.4f, REST).gaze(.8f).loose(.35f);

    /** Gezegenlerin karşısında: kollar kavuşuk, sonra eller belde */
    static final Clip MUSE = new Clip().key(0, REST).key(.7f, FOLD).key(1.3f, crossed(.9f, 0, .02f)).key(3.2f, crossed(.1f, .07f, -.02f)).key(5.4f, crossed(1.8f, -.05f, 0)).key(5.9f, crossed(1.5f, -.05f, .10f)).key(6.4f, crossed(1.1f, -.05f, -.02f)).key(8.4f, crossed(.2f, .02f, 0))
            .key(9.1f, FOLD).key(9.9f, hips(1.0f, 0)).key(11.8f, hips(1.8f, .07f)).key(14.0f, hips(.1f, -.04f)).key(14.8f, FOLD).key(15.5f, crossed(.9f, 0, .02f)).loop(1.3f).gaze(.7f).loose(.4f);

    /** Dümenin çevresindeki eller: a açısı; iki el çarkın karşılıklı uçlarında */
    private static float[] crank(float a, float up, float look) {
        float c = 4.6f * (float) Math.cos(a), s = 4.6f * (float) Math.sin(a);
        return p(h(-.04f, .10f * a, .05f * a, -.10f + look, -.08f * a, 0), h(-5.0f + c, -4.2f + s, 7.4f, .55f), h(-5.0f + c, -4.2f - s, 7.4f, .55f), h(.5f, -11.8f, .4f, .06f), h(.5f, -10.8f, -2.4f, .12f), h(0, up, 0, .05f, 0, 0));
    }

    /** Gök Saati'nin dümeni: ağır ağır çevirir, bekler, geri alır */
    static final Clip CRANK = new Clip().key(0, REST).key(.8f, crank(0, .3f, 0)).key(1.5f, crank(-.55f, .8f, .06f)).key(2.7f, crank(.75f, 1.3f, 0)).key(3.4f, crank(.70f, 1.5f, -.16f)).key(4.8f, crank(-.65f, .6f, .04f))
            .key(5.6f, crank(-.60f, .2f, -.12f)).key(6.9f, crank(.60f, .9f, 0)).key(8.6f, crank(.55f, 1.4f, -.20f)).key(9.9f, crank(-.50f, .6f, .05f)).key(10.8f, crank(0, .3f, 0)).loop(.8f).gaze(.6f).loose(.12f);

    // ───── yerde: ayaklar dünyaya sabit, kalça onlara göre konur ─────
    /** kalça (x, y, z), sağ ve sol ayak (dışa, ayak yüksekliği, öne) */
    private static float[] stand(float[] spine, float[] rh, float[] lh, float hipX, float hipY, float hipZ, float[] rf, float[] lf) {
        return p(spine, rh, lh, h(rf[0] + hipX, rf[1] - 12 - hipY, rf[2] - hipZ, .12f), h(lf[0] - hipX, lf[1] - 12 - hipY, lf[2] - hipZ, .12f), h(hipX, hipY, hipZ, 0, 0, 0));
    }

    /** Kalçadan öne eğilme */
    private static float[] tilt(float x, float[] pose) {
        pose[TX] = x;
        return pose;
    }

    static final float[] STAND = stand(h(0, 0, 0, 0, 0, 0), h(.4f, -9.9f, .3f, .1f), h(.4f, -9.9f, .3f, .1f), 0, 0, 0, h(0, 0, 0), h(0, 0, 0));

    /** Varıştan hemen önce: ayaklar yere uzanır, kollar havada dengeler */
    static final Clip REACH = new Clip().key(0, p(h(-.12f, 0, 0, -.10f, 0, 0), h(7.0f, 5.0f, 3.0f, .5f), h(7.4f, 4.0f, 2.0f, .5f), h(1.4f, -9.6f, 5.0f, .1f), h(1.2f, -10.6f, 1.0f, .1f), h(0, 0, 0, 0, 0, 0)))
            .key(.4f, p(h(.06f, 0, 0, .12f, 0, 0), h(7.8f, 5.6f, 1.0f, .5f), h(8.0f, 5.0f, .4f, .5f), h(1.8f, -11.4f, 3.0f, .1f), h(1.4f, -11.6f, -.6f, .1f), h(0, 0, 0, 0, 0, 0))).gaze(0).loose(0);

    /** İniş: ezilir, tek dizin üstünde yumruğunu yere dayar, bekler, ağırlığıyla doğrulur, omuzlarını silker */
    static final Clip LAND = new Clip().key(0, tilt(.05f, stand(h(.10f, 0, 0, .10f, 0, 0), h(7.4f, 6.4f, .6f, .5f), h(7.8f, 5.8f, 0, .5f), 0, -1.0f, 0, h(1.2f, 0, -2.6f), h(1.4f, 0, 2.6f))))
            .key(.11f, tilt(.72f, stand(h(.90f, .10f, 0, .05f, -.10f, 0), h(1.2f, .6f, 9.8f, .2f), h(8.4f, -.8f, -3.0f, .5f), 0, -5.7f, -.6f, h(1.0f, 1.6f, -7.6f), h(2.2f, 0, 4.0f))))
            .key(.30f, tilt(.62f, stand(h(.84f, .12f, 0, 0, -.14f, 0), h(1.2f, .4f, 9.8f, .2f), h(8.0f, 0, -5.0f, .5f), 0, -4.7f, -.5f, h(1.0f, 1.6f, -7.6f), h(2.2f, 0, 4.0f))))
            .key(.74f, tilt(.66f, stand(h(.86f, .11f, 0, -.05f, -.12f, 0), h(1.2f, .4f, 9.8f, .2f), h(7.6f, -1.0f, -5.4f, .5f), 0, -5.0f, -.5f, h(1.0f, 1.6f, -7.6f), h(2.2f, 0, 4.0f))))
            .key(1.02f, tilt(.52f, stand(h(.70f, .06f, 0, -.72f, -.08f, 0), h(1.4f, -2.6f, 9.2f, .2f), h(5.0f, -5.0f, -4.4f, .4f), 0, -4.6f, .4f, h(1.0f, 1.4f, -7.2f), h(2.0f, 0, 4.0f))))
            .key(1.34f, tilt(.24f, stand(h(.46f, 0, .03f, -.30f, 0, 0), h(1.8f, -8.4f, 4.0f, .3f), h(1.8f, -7.0f, 5.6f, .4f), .7f, -2.6f, 2.0f, h(.9f, 2.4f, -3.0f), h(1.6f, 0, 3.4f))))
            .key(1.66f, tilt(-.03f, stand(h(-.06f, 0, -.02f, .04f, 0, 0), h(2.2f, -9.3f, -2.0f, .2f), h(2.4f, -9.3f, -1.6f, .2f), .2f, -.1f, 2.2f, h(.8f, 0, 2.4f), h(1.2f, 0, 2.9f))))
            .key(1.94f, tilt(.02f, stand(h(.07f, 0, 0, -.06f, 0, 0), h(1.2f, -9.5f, 1.9f, .2f), h(1.2f, -9.5f, 1.7f, .2f), 0, -.8f, 2.4f, h(.8f, 0, 2.4f), h(1.0f, 0, 2.7f))))
            .key(2.30f, stand(h(-.09f, 0, 0, -.08f, 0, 0), h(1.8f, -8.8f, -.8f, .4f), h(1.8f, -8.8f, -.8f, .4f), 0, -.05f, 2.4f, h(.8f, 0, 2.4f), h(1.0f, 0, 2.7f)))
            .key(2.80f, stand(h(.03f, 0, 0, .02f, 0, 0), h(.7f, -9.8f, .7f, .1f), h(.7f, -9.8f, .7f, .1f), 0, -.2f, 2.3f, h(.8f, 0, 2.4f), h(1.0f, 0, 2.7f)))
            .key(3.6f, stand(h(-.02f, 0, 0, 0, 0, 0), h(.7f, -9.8f, .5f, .1f), h(.7f, -9.8f, .5f, .1f), 0, -.05f, 2.3f, h(.8f, 0, 2.4f), h(1.0f, 0, 2.7f))).gaze(0).loose(0).plant();

    /** Ayrılış: göğe bakar, kollarını önden savurup derin çömelir, yay gibi fırlar (1.45. saniyede yerden kesilir) */
    static final float LEAP = 1.45f;
    static final Clip LEAVE = new Clip().key(0, STAND)
            .key(.40f, stand(h(-.08f, .05f, .02f, -.42f, .05f, .03f), h(1.0f, -9.7f, -.4f, .2f), h(1.0f, -9.7f, -.4f, .2f), -.4f, -.1f, 0, h(.4f, 0, 0), h(.6f, 0, 0)))
            .key(.62f, stand(h(-.08f, .05f, .02f, -.38f, .05f, .03f), h(1.0f, -9.7f, -.2f, .2f), h(1.0f, -9.7f, -.2f, .2f), -.4f, -.1f, 0, h(.4f, 0, 0), h(.6f, 0, 0)))
            .key(.86f, stand(h(-.12f, 0, 0, -.10f, 0, 0), h(1.6f, -1.6f, 9.4f, .2f), h(1.6f, -1.8f, 9.4f, .2f), 0, .5f, .4f, h(.6f, .2f, 0), h(.8f, .2f, .4f)))
            .key(1.12f, stand(h(.58f, 0, 0, .10f, 0, 0), h(1.6f, -8.6f, -3.6f, .1f), h(1.6f, -8.6f, -3.6f, .1f), 0, -5.4f, -1.6f, h(.8f, 0, 0), h(1.0f, 0, .4f)))
            .key(1.30f, stand(h(.76f, 0, 0, -.55f, 0, 0), h(2.0f, -4.6f, -8.2f, .1f), h(2.0f, -4.6f, -8.2f, .1f), 0, -7.0f, -2.2f, h(.8f, 0, 0), h(1.0f, 0, .4f)))
            .key(LEAP, stand(h(.10f, 0, 0, -.40f, 0, 0), h(1.6f, 3.0f, 8.8f, .2f), h(2.0f, 2.0f, 8.6f, .2f), 0, -.2f, .3f, h(.6f, 0, 0), h(.8f, 0, .4f)))
            .key(1.60f, p(h(-.32f, 0, 0, -.50f, 0, 0), h(-.4f, 10f, 1.2f, .2f), h(3.0f, 4.0f, 7.0f, .3f), h(.5f, -12f, -1.4f, 0), h(.5f, -12f, -2.0f, 0), h(0, 0, 0, 0, 0, 0)))
            .key(1.95f, p(h(-.18f, .10f, 0, -.62f, 0, 0), h(-1.0f, 10f, .6f, .2f), h(2.4f, -9.2f, -2.0f, .2f), h(.6f, -11.6f, -2.6f, 0), h(.8f, -9.6f, .6f, .1f), h(0, 0, 0, 0, 0, 0)))
            .key(2.8f, p(h(-.18f, .16f, 0, -.62f, 0, 0), h(-1.2f, 10f, .6f, .2f), h(2.0f, -9.4f, -1.6f, .2f), h(.6f, -11.8f, -1.8f, 0), h(.8f, -10.2f, -.4f, .1f), h(0, 0, 0, 0, 0, 0))).gaze(0).loose(0).plant(LEAP);
}
