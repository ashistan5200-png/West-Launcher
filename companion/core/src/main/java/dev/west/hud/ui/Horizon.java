package dev.west.hud.ui;

import dev.west.hud.api.Gfx;

/**
 * "Ufuk" sahnesi: ana menünün arka planında batan bir piksel güneş ve basamaklı iki sıra dağ silüeti.
 * Yalnızca dolu dikdörtgenlerle çizilir (her sürümde çalışır); panorama üstüne saydam biner.
 * Sol kenardaki panel genişliği {@code left} verilir ki güneş boş alanın ortasına otursun.
 */
public final class Horizon {
    private Horizon() {}

    /** Güneşin yarıçapı (hücre) */
    private static final int R = 6;

    public static void draw(Gfx g, int sw, int sh, int left, float time, boolean animate, int accent) {
        int cell = Math.max(4, Math.round(sh / 56f));
        int base = sh - cell * 9;
        int sx = left + (sw - left) * 52 / 100;

        // Gökyüzü: yukarıdan hafif indigo örtü, ufukta sıcak ışık
        g.gradient(0, 0, sw, sh * 45 / 100, 0x66120E30, 0x00120E30);
        g.gradient(0, sh * 38 / 100, sw, sh, 0x00FF7A4C, 0x58FF5F86);

        // Güneş (ufka doğru yavaşça alçalıp yükselir; hücre ızgarasına oturur)
        int bob = animate ? Math.round((float) Math.sin(time * 0.35f) * 0.9f) * cell : 0;
        int cy = base - cell * 2 + bob;
        halo(g, sx, cy, cell, R + 6, 0x0CFF8A4C);
        halo(g, sx, cy, cell, R + 3, 0x14FF9A5C);
        for (int r = -R; r < R; r++) {
            double dy = r + 0.5;
            int hw = (int) Math.round(Math.sqrt(Math.max(0, R * R - dy * dy)));
            if (hw <= 0) continue;
            float t = (r + R) / (float) (2 * R);
            g.fill(sx - hw * cell, cy + r * cell, sx + hw * cell, cy + (r + 1) * cell, Theme.mix(0xFFFFF1D6, 0xFFFFAB55, t));
        }

        // Dağlar: arkadaki daha açık, öndeki daha koyu
        ridge(g, sw, sh, cell, base - cell, 11, 0xD02A1B52, 4, 7);
        ridge(g, sw, sh, cell, base + cell * 3, 29, 0xF00B0920, 3, 9);
    }

    private static void halo(Gfx g, int cx, int cy, int cell, int rad, int color) {
        for (int r = -rad; r < rad; r++) {
            double dy = r + 0.5;
            int hw = (int) Math.round(Math.sqrt(Math.max(0, rad * rad - dy * dy)));
            if (hw <= 0) continue;
            g.fill(cx - hw * cell, cy + r * cell, cx + hw * cell, cy + (r + 1) * cell, color);
        }
    }

    /** Sabit tohumlu basamaklı silüet: her sütunun yüksekliği bir önceki sütundan en çok ±1 hücre sapar. */
    private static void ridge(Gfx g, int sw, int sh, int cell, int top, long seed, int color, int minH, int maxH) {
        int colW = cell * 2;
        int n = sw / colW + 2;
        long s = seed * 6364136223846793005L + 1442695040888963407L;
        int h = (minH + maxH) / 2;
        for (int i = 0; i < n; i++) {
            s = s * 6364136223846793005L + 1442695040888963407L;
            int step = (int) ((s >>> 33) % 3) - 1;
            h = Math.max(minH, Math.min(maxH, h + step));
            int y = top - (h - minH) * cell;
            if (y < sh) g.fill(i * colW, y, (i + 1) * colW, sh, color);
        }
    }
}
