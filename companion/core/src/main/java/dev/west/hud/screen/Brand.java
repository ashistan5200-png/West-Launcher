package dev.west.hud.screen;

import dev.west.hud.Tr;
import dev.west.hud.WestHud;
import dev.west.hud.api.Game;
import dev.west.hud.api.Gfx;
import dev.west.hud.mods.ModBridge;
import dev.west.hud.ui.Icons;
import dev.west.hud.ui.Icons.Icon;
import dev.west.hud.ui.Rota;
import dev.west.hud.ui.Rota.Kind;
import dev.west.hud.ui.Theme;
import dev.west.hud.ui.Ui;
import java.util.List;

/** Sağ üstte West Client logosu: işaret, "West Client" ve Minecraft sürümü (West ve vanilla ana menü) */
public final class Brand {
    private Brand() {}

    public static void draw(Gfx g, int sw, float in) {
        int a = Math.round(255 * in);
        if (a < 8) return;
        int mark = Rota.clamp(Math.round(g.height() * 0.11f), 30, 52);
        String west = "West", client = " Client";
        float sc = mark >= 44 ? 1.6f : 1.35f;
        int tw = Math.round((g.textBoldWidth(west) + g.textBoldWidth(client)) * sc);
        int right = sw - 16, top = 14;
        int mx = right - Math.max(mark, tw) / 2 - mark / 2;
        if (!g.texture("west_companion:textures/gui/west_mark.png", mx, top, mark, mark, 0, 0, 256, 256, 256, 256, Theme.alpha(0xFFFFFFFF, a)))
            Icons.draw(g, Icon.LOGO, mx, top, mark, Theme.alpha(WestHud.theme().accent, a));
        int ty = top + mark + 6, tx = right - Math.max(mark, tw) / 2 - tw / 2;
        g.push();
        g.translate(tx, ty);
        g.scale(sc);
        g.textBold(west, 0, 0, Theme.alpha(0xFFFFFFFF, a), true);
        g.textBold(client.trim(), g.textBoldWidth(west + " "), 0, Theme.alpha(WestHud.theme().accent | 0xFF000000, a), true);
        g.pop();
        String ver = Tr.t("Minecraft {0}", WestHud.game.minecraftVersion());
        g.push();
        g.translate(right - Math.max(mark, tw) / 2 - Rota.smallWidth(g, ver) / 2f, ty + Math.round(10 * sc) + 4);
        g.scale(0.8f);
        g.text(ver, 0, 0, Theme.alpha(0xFFE6E7EA, (int) (a * 0.85f)), true);
        g.pop();
    }

    /** Logonun kapladığı alan (tıklama için): x, y, w, h */
    public static int[] bounds(Gfx g, int sw) {
        int mark = Rota.clamp(Math.round(g.height() * 0.11f), 30, 52);
        float sc = mark >= 44 ? 1.6f : 1.35f;
        int tw = Math.round((g.textBoldWidth("West") + g.textBoldWidth(" Client")) * sc);
        int w = Math.max(mark, tw) + 8, right = sw - 12;
        return new int[] { right - w, 10, w + 4, mark + Math.round(10 * sc) + 22 };
    }
}
