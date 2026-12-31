package dev.west.test;

import dev.west.hud.WestHud;
import net.fabricmc.fabric.api.client.gametest.v1.FabricClientGameTest;
import net.fabricmc.fabric.api.client.gametest.v1.context.ClientGameTestContext;
import net.minecraft.client.gui.screens.TitleScreen;

/** Oyuncunun ilk beş dakikası: ana menü → dünya → HUD → West menüsü → çıkış. Sürüme özel sınıf kullanmaz. */
public final class WestClientTest implements FabricClientGameTest {
    @Override
    public void runTest(ClientGameTestContext game) {
        west(game, "ana menü");
        game.waitTicks(60);
        game.takeScreenshot("1-ana-menu");
        try (var world = game.worldBuilder().create()) {
            // giriş sahnesi biter, oyuncu dünyada kalır
            game.waitFor(mc -> WestHud.game.inWorld() && WestHud.game.screenObject() == null, 2400);
            game.waitTicks(60);
            game.takeScreenshot("2-hud");
            game.runOnClient(mc -> WestHud.game.openWestScreen(false));
            west(game, "West menüsü");
            game.waitTicks(30);
            game.takeScreenshot("3-west-menusu");
            game.runOnClient(mc -> WestHud.game.openWestScreen(true));
            game.waitTicks(20);
            game.takeScreenshot("4-hud-duzenleyici");
            game.runOnClient(mc -> WestHud.game.closeScreen());
            game.waitTicks(5);
            check("oynama süresi sayılmadı", WestHud.stats.total() > 0);
        }
        west(game, "dünyadan çıkınca ana menü");
        game.waitTicks(40);
        game.takeScreenshot("5-donus");
        // İsteyen Minecraft'ın kendi menüsüne dönebilmeli
        game.runOnClient(mc -> WestHud.config.data.customTitle = false);
        game.setScreen(TitleScreen::new);
        game.waitForScreen(TitleScreen.class);
        if (!WestHud.failures().isEmpty()) throw new AssertionError("Hata veren parçalar: " + WestHud.failures());
    }

    private static void west(ClientGameTestContext game, String what) {
        try {
            game.waitFor(mc -> WestHud.game.screenObject() != null && WestHud.game.screenObject().getClass().getSimpleName().equals("WestHost"), 400);
        } catch (AssertionError e) {
            Object now = WestHud.game.screenObject();
            throw new AssertionError(what + " açılmadı; açık olan ekran: " + (now == null ? "yok" : now.getClass().getName()), e);
        }
    }

    private static void check(String error, boolean ok) {
        if (!ok) throw new AssertionError(error);
    }
}
