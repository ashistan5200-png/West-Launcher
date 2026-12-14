package dev.west.hud.ui;

/**
 * West arayüz renkleri. Dört tema: gece/gün camı ve piksel gece/gün. Vurgu rengi kullanıcıdan.
 */
public final class Theme {
    public final String id;
    public final int backdrop, panel, side, card, cardHover, line, text, muted, accent, onAccent, danger, ok;
    /** Köşe yuvarlaklığı (piksel temalarda 0) */
    public final int radius;
    public final boolean pixel;

    private Theme(String id, int backdrop, int panel, int side, int card, int cardHover, int line, int text, int muted, int accent, int radius, boolean pixel) {
        this.id = id;
        this.backdrop = backdrop;
        this.panel = panel;
        this.side = side;
        this.card = card;
        this.cardHover = cardHover;
        this.line = line;
        this.text = text;
        this.muted = muted;
        this.accent = accent;
        this.onAccent = luminance(accent) > 0.55 ? 0xFF1A140C : 0xFFFFFFFF;
        this.danger = 0xFFFF6B7A;
        this.ok = 0xFF5EE2A0;
        this.radius = radius;
        this.pixel = pixel;
    }

    public static Theme of(String id, int accent) {
        accent = 0xFF000000 | (accent & 0xFFFFFF);
        return switch (id) {
            case "day" -> new Theme(id, 0x66100E2A, 0xF6F6F3FC, 0xF2ECE8F6, 0x0C1A1745, 0x161A1745, 0x1A1A1745, 0xFF1A1745, 0xFF5E5A82, accent, 10, false);
            case "pixel-night" -> new Theme(id, 0x88060518, 0xF2181436, 0xF21F1B45, 0x14FFFFFF, 0x22FFFFFF, 0x30FFFFFF, 0xFFF7F3FD, 0xFFB7B1D2, accent, 0, true);
            case "pixel-day" -> new Theme(id, 0x66100E2A, 0xF5F1E9DC, 0xF5E7DECD, 0x10000000, 0x1C000000, 0x30000000, 0xFF1E1A16, 0xFF6A6056, accent, 0, true);
            default -> new Theme("night", 0x99060518, 0xF2100E2A, 0xF20B0A20, 0x10FFFFFF, 0x1EFFFFFF, 0x1EFFFFFF, 0xFFF7F3FD, 0xFFB7B1D2, accent, 10, false);
        };
    }

    public static double luminance(int argb) {
        int r = (argb >> 16) & 255, g = (argb >> 8) & 255, b = argb & 255;
        return (0.299 * r + 0.587 * g + 0.114 * b) / 255.0;
    }

    /** Rengin saydamlığını değiştir (0–255). */
    public static int alpha(int argb, int a) {
        return (Math.max(0, Math.min(255, a)) << 24) | (argb & 0xFFFFFF);
    }

    /** İki rengi karıştır (t = 0 → a, 1 → b). */
    public static int mix(int a, int b, float t) {
        t = Math.max(0, Math.min(1, t));
        int aa = (a >>> 24), ar = (a >> 16) & 255, ag = (a >> 8) & 255, ab = a & 255;
        int ba = (b >>> 24), br = (b >> 16) & 255, bg = (b >> 8) & 255, bb = b & 255;
        return ((int) (aa + (ba - aa) * t) << 24) | ((int) (ar + (br - ar) * t) << 16) | ((int) (ag + (bg - ag) * t) << 8) | (int) (ab + (bb - ab) * t);
    }

    /** Launcher'daki vurgu renkleriyle aynı dokuz renk */
    public static final int[] ACCENTS = { 0xFF8A4C, 0xFF5F86, 0xFFC552, 0x8F7CFF, 0x5AB4FF, 0x4FD6A0, 0x2FD0D0, 0xD6CFFF, 0xFF7A7A };
}
