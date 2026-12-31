package dev.west.hud.space;

/**
 * Uzay menüsünün kare hızını izler; bilgisayar yetişemiyorsa sahneyi kendiliğinden sadeleştirir.
 * Tek tük takılma sayılmaz: {@link #WINDOW} saniyenin çoğunda kareler yavaşsa karar verilir. Karar oyun kapanana
 * dek geçerlidir; açılıp kapanan ayrıntılar göze düşük kare hızından daha çok batar.
 */
public final class Pace {
    /** Bundan uzun süren kare yavaştır (40 FPS) */
    static final float SLOW = 1f / 40f;
    /** Açılışta dokular ve yazı tipleri yüklenirken ölçülmez */
    static final float WARMUP = 2.5f;
    static final float WINDOW = 3f;
    private static final float SHARE = .6f;

    private float age, time, slow;
    private boolean low;

    /** @param dt önceki kareden bu yana geçen gerçek süre (sn) */
    public boolean frame(float dt) {
        if (low || dt <= 0 || dt > .25f) return low;
        if (age < WARMUP) {
            age += dt;
            return false;
        }
        time += dt;
        if (dt > SLOW) slow += dt;
        if (time >= WINDOW) {
            low = slow > time * SHARE;
            time = slow = 0;
        }
        return low;
    }

    public boolean low() { return low; }
}
