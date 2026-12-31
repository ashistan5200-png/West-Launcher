package dev.west.hud;

import com.google.gson.JsonObject;
import com.google.gson.JsonParser;
import dev.west.hud.api.Game;
import dev.west.hud.screen.EditorScreen;
import dev.west.hud.screen.MenuScreen;
import dev.west.hud.screen.SpaceHome;
import dev.west.hud.screen.TitleHome;
import dev.west.hud.screen.WestScreen;
import dev.west.hud.share.PlayerIdentity;
import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.BeforeEach;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

import java.io.InputStreamReader;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.time.LocalDate;
import java.util.List;
import java.util.TreeSet;
import java.util.UUID;
import java.util.function.Supplier;
import java.util.regex.Pattern;

import static org.junit.jupiter.api.Assertions.*;

class CoreTest {
    @TempDir
    Path dir;

    @BeforeEach
    void start() {
        WestHud.init(Fake.game(dir));
    }

    /** İstatistikler arka planda yazılır: geçici klasör silinmeden önce yazma bitmeli */
    @AfterEach
    void finishWriting() throws Exception {
        Stats.WRITER.submit(() -> {}).get(10, java.util.concurrent.TimeUnit.SECONDS);
    }

    // ───── ayar dosyası ─────
    @Test
    void configSurvivesRestart() {
        WestHud.config.data.spaceMenu = false;
        WestHud.HUD.byId("fps").x = .25f;
        WestHud.save();
        WestHud.HUD.byId("fps").x = -1;
        WestHud.init(Fake.game(dir));
        assertFalse(WestHud.config.data.spaceMenu);
        assertEquals(.25f, WestHud.HUD.byId("fps").x);
    }

    @Test
    void brokenConfigFallsBackToDefaults() throws Exception {
        Files.writeString(dir.resolve("west-companion.json"), "{ bozuk");
        WestHud.init(Fake.game(dir));
        assertTrue(WestHud.config.data.customTitle);
    }

    @Test
    void oldAccentMovesToUfukButChosenOneStays() throws Exception {
        Path f = dir.resolve("west-companion.json");
        Files.writeString(f, "{\"version\":2,\"accent\":" + 0xE8A25C + "}");
        WestHud.init(Fake.game(dir));
        assertEquals(0xFF8A4C, WestHud.config.data.accent);
        Files.writeString(f, "{\"version\":2,\"accent\":" + 0x33AAFF + "}");
        WestHud.init(Fake.game(dir));
        assertEquals(0x33AAFF, WestHud.config.data.accent);
    }

    // ───── oynama süresi ─────
    @Test
    void statsCountSecondsPerWorldAndServer() throws Exception {
        play("Kale", true, 60);
        play("oyun.example.com", false, 5);
        Stats s = WestHud.stats;
        assertEquals(60L, s.data.worlds.get("Kale"));
        assertEquals(5L, s.data.servers.get("oyun.example.com"));
        assertEquals(65, s.total());
        assertEquals(2, s.data.sessions);
        assertEquals(60, s.data.longestSession);
        assertEquals(1, s.streak());
        finishWriting();
        WestHud.init(Fake.game(dir));
        assertEquals(65, WestHud.stats.total(), "istatistikler diske yazılmalı");
    }

    @Test
    void streakBreaksOnEmptyDay() {
        LocalDate d = LocalDate.now();
        for (int back : new int[] { 1, 2, 3, 5 }) WestHud.stats.data.days.put(d.minusDays(back).toString(), 10L);
        assertEquals(3, WestHud.stats.streak());
    }

    private void play(String name, boolean single, int seconds) {
        Fake.VALUES.put("session", new Game.Session(single, name, "", false));
        Fake.VALUES.put("inWorld", true);
        for (int i = 0; i < seconds * 20; i++) WestHud.stats.tick(WestHud.game);
        Fake.VALUES.put("inWorld", false);
        WestHud.stats.tick(WestHud.game);
    }

    // ───── paylaşılan dünyada kimlik ─────
    @Test
    void friendKeepsItemsWhenIdentityChanges() throws Exception {
        Path data = Files.createDirectories(dir.resolve("playerdata"));
        UUID offline = PlayerIdentity.offlineUuid("Ayse"), online = UUID.randomUUID();
        Files.writeString(data.resolve(offline + ".dat"), "eşyalar");
        PlayerIdentity.beforeLoad(dir, data, dir.resolve("adv"), dir.resolve("stats"), null, "Ayse", online);
        assertEquals("eşyalar", Files.readString(data.resolve(online + ".dat")));
        assertTrue(Files.exists(data.resolve(offline + ".dat")), "eski kayıt silinmemeli");
    }

    @Test
    void existingPlayerDataIsNeverOverwritten() throws Exception {
        Path data = Files.createDirectories(dir.resolve("playerdata"));
        UUID online = UUID.randomUUID();
        Files.writeString(data.resolve(PlayerIdentity.offlineUuid("Ayse") + ".dat"), "eski");
        Files.writeString(data.resolve(online + ".dat"), "yeni");
        PlayerIdentity.beforeLoad(dir, data, dir.resolve("adv"), dir.resolve("stats"), null, "Ayse", online);
        assertEquals("yeni", Files.readString(data.resolve(online + ".dat")));
    }

    // ───── çeviriler ─────
    @Test
    void translationsKeepTheirPlaceholders() {
        Pattern hole = Pattern.compile("\\{\\d+}");
        for (String l : List.of("en", "de")) {
            JsonObject o = JsonParser.parseReader(new InputStreamReader(Tr.class.getResourceAsStream("/west_i18n/" + l + ".json"), StandardCharsets.UTF_8)).getAsJsonObject();
            for (var e : o.entrySet()) {
                var want = new TreeSet<>(hole.matcher(e.getKey()).results().map(r -> r.group()).toList());
                var got = new TreeSet<>(hole.matcher(e.getValue().getAsString()).results().map(r -> r.group()).toList());
                assertEquals(want, got, l + ": " + e.getKey());
            }
        }
    }

    // ───── ekranlar her boyutta, her dilde hatasız çizilir ve tıklanır ─────
    @Test
    void everyScreenDrawsAtEverySize() {
        Fake.VALUES.put("worlds", List.of(new Game.WorldInfo("kale", "Kale", 1, 0, false, null), new Game.WorldInfo("uzun", "Çok uzun adı olan bir dünya, sığmaz", 2, 1, true, null)));
        Fake.VALUES.put("servers", List.of(new Game.ServerInfo("Sunucu", "oyun.example.com"), new Game.ServerInfo("", "")));
        List<Supplier<WestScreen>> screens = List.of(SpaceHome::new, TitleHome::new, MenuScreen::new, () -> new EditorScreen(null));
        for (String lang : List.of("tr", "en", "de")) {
            WestHud.config.data.language = lang;
            for (int[] size : new int[][] { { 320, 240 }, { 427, 240 }, { 960, 540 } })
                for (Supplier<WestScreen> make : screens) {
                    WestScreen s = make.get();
                    int[] calls = { 0 };
                    var g = Fake.gfx(size[0], size[1], calls);
                    for (int i = 0; i < 12; i++) {
                        int x = size[0] * i / 12, y = size[1] * (i * 7 % 12) / 12;
                        s.render(g, x, y, .5f);
                        s.mouseScrolled(x, y, i % 2 == 0 ? 1 : -1);
                    }
                    s.removed();
                    assertTrue(calls[0] > 20, s.getClass().getSimpleName() + " hiçbir şey çizmedi");
                }
        }
    }

    @Test
    void hudDrawsInWorld() {
        Fake.VALUES.put("inWorld", true);
        int[] calls = { 0 };
        for (var e : WestHud.HUD.elements) e.enabled = true;
        WestHud.renderHud(Fake.gfx(427, 240, calls));
        assertTrue(calls[0] > 20);
        assertEquals(java.util.Set.of(), WestHud.failures());
    }
}
