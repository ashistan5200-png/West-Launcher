package dev.west.companion.v263;

import dev.west.hud.Tr;
import dev.west.hud.WestHud;
import dev.west.hud.api.Game;
import net.fabricmc.loader.api.FabricLoader;
import net.fabricmc.loader.api.ModContainer;
import net.fabricmc.loader.api.metadata.ModMetadata;
import net.minecraft.client.KeyMapping;
import net.minecraft.client.Minecraft;
import net.minecraft.client.multiplayer.ClientPacketListener;
import net.minecraft.client.multiplayer.PlayerInfo;
import net.minecraft.client.multiplayer.ServerData;
import net.minecraft.client.resources.sounds.SimpleSoundInstance;
import net.minecraft.sounds.SoundEvents;
import net.minecraft.world.item.ItemStack;

import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Comparator;
import java.util.List;

/** 26.x oyun bilgisi köprüsü. */
public final class Game263 implements Game {
    private List<ModInfo> mods;

    private static Minecraft mc() {
        return Minecraft.getInstance();
    }

    @Override public boolean inWorld() { return mc().player != null && mc().level != null; }



    @Override public boolean hudHidden() { return mc().gui.hud.isHidden(); }
    @Override public boolean debugOpen() { return mc().getDebugOverlay().showDebugScreen(); }
    @Override public int fps() { return mc().getFps(); }

    @Override
    public int ping() {
        Minecraft m = mc();
        if (m.hasSingleplayerServer() || m.player == null) return -1;
        ClientPacketListener c = m.getConnection();
        if (c == null) return -1;
        PlayerInfo info = c.getPlayerInfo(m.player.getUUID());
        return info == null ? -1 : info.getLatency();
    }

    @Override public double x() { return mc().player == null ? 0 : mc().player.getX(); }
    @Override public double y() { return mc().player == null ? 0 : mc().player.getY(); }
    @Override public double z() { return mc().player == null ? 0 : mc().player.getZ(); }
    @Override public float yaw() { return mc().player == null ? 0 : mc().player.getYRot(); }

    @Override
    public boolean keyDown(Key k) {
        var o = mc().options;
        KeyMapping m = switch (k) {
            case FORWARD -> o.keyUp;
            case BACK -> o.keyDown;
            case LEFT -> o.keyLeft;
            case RIGHT -> o.keyRight;
            case JUMP -> o.keyJump;
            case SNEAK -> o.keyShift;
            case ATTACK -> o.keyAttack;
            case USE -> o.keyUse;
        };
        return m.isDown();
    }

    @Override
    public String server() {
        if (mc().hasSingleplayerServer()) return null;
        ServerData d = mc().getCurrentServer();
        return d == null ? null : d.ip;
    }

    @Override
    public float durability(int slot) {
        ItemStack s = Gfx263.stack(slot);
        if (s == null || s.isEmpty() || !s.isDamageableItem() || s.getMaxDamage() <= 0) return -1;
        return 1f - s.getDamageValue() / (float) s.getMaxDamage();
    }

    @Override
    public String minecraftVersion() {
        return FabricLoader.getInstance().getModContainer("minecraft").map(c -> c.getMetadata().getVersion().getFriendlyString()).orElse("26.3");
    }

    @Override public String loaderName() { return "Fabric"; }
    @Override public Path configDir() { return FabricLoader.getInstance().getConfigDir(); }

    @Override
    public List<ModInfo> mods() {
        if (mods != null) return mods;
        List<ModInfo> out = new ArrayList<>();
        for (ModContainer c : FabricLoader.getInstance().getAllMods()) {
            ModMetadata m = c.getMetadata();
            String id = m.getId();
            // Gömülü alt modlar (ör. Fabric API'nin parçaları) ve sistem girdileri listelenmez
            if (c.getContainingMod().isPresent() || id.equals("java") || id.equals("minecraft") || id.equals("fabricloader") || id.equals("mixinextras")) continue;
            out.add(new ModInfo(id, m.getName(), m.getVersion().getFriendlyString(), m.getDescription()));
        }
        out.sort(Comparator.comparing(i -> i.name().toLowerCase()));
        return mods = out;
    }

    @Override
    public void click() {
        mc().getSoundManager().play(SimpleSoundInstance.forUI(SoundEvents.UI_BUTTON_CLICK, 1f));
    }

    @Override
    public void open(Target t) {
        Minecraft m = mc();
        var parent = m.gui.screen();
        refreshWorlds();
        switch (t) {
            case SINGLEPLAYER -> m.gui.setScreen(new net.minecraft.client.gui.screens.worldselection.SelectWorldScreen(parent));
            case MULTIPLAYER -> m.gui.setScreen(new net.minecraft.client.gui.screens.multiplayer.JoinMultiplayerScreen(parent));
            case OPTIONS -> m.gui.setScreen(new net.minecraft.client.gui.screens.options.OptionsScreen(parent, m.options));
            case LANGUAGE -> m.gui.setScreen(new net.minecraft.client.gui.screens.options.LanguageSelectScreen(parent, m.options, m.getLanguageManager()));
            case QUIT -> m.stop();
            case CREATE_WORLD -> net.minecraft.client.gui.screens.worldselection.CreateWorldScreen.openFresh(m, () -> m.gui.setScreen(parent));
            case ADVANCEMENTS -> { if (m.player != null) m.gui.setScreen(new net.minecraft.client.gui.screens.advancements.AdvancementsScreen(m.player.connection.getAdvancements(), parent)); }
            case STATS -> { if (m.player != null) m.gui.setScreen(new net.minecraft.client.gui.screens.achievement.StatsScreen(parent, m.player.getStats())); }
            case SHARE_LAN -> { if (m.level != null) m.gui.setScreen(new net.minecraft.client.gui.screens.WorldOptionsScreen(parent, m.level)); }
            case DISCONNECT -> { refreshWorlds(); m.disconnectFromWorld(net.minecraft.client.multiplayer.ClientLevel.DEFAULT_QUIT_MESSAGE); }
            case WARDROBE -> m.gui.setScreen(new net.minecraft.client.gui.screens.options.SkinCustomizationScreen(parent, m.options));
            case ADD_SERVER -> m.gui.setScreen(new net.minecraft.client.gui.screens.multiplayer.JoinMultiplayerScreen(parent));
        }
    }

    private net.minecraft.client.multiplayer.ServerList serverList() {
        var l = new net.minecraft.client.multiplayer.ServerList(mc());
        l.load();
        return l;
    }

    @Override
    public List<ServerInfo> servers(int max) {
        var l = serverList();
        List<ServerInfo> out = new ArrayList<>();
        for (int i = 0; i < Math.min(max, l.size()); i++) out.add(new ServerInfo(l.get(i).name, l.get(i).ip));
        return out;
    }

    @Override
    public void joinServer(int index) {
        var l = serverList();
        if (index < 0 || index >= l.size()) return;
        ServerData d = l.get(index);
        net.minecraft.client.gui.screens.ConnectScreen.startConnecting(mc().gui.screen(), mc(), net.minecraft.client.multiplayer.resolver.ServerAddress.parseString(d.ip), d, false, null);
    }

    /** e4mc'nin sohbete yazdığı herkese açık adres */
    static volatile String tunnel;
    private static final java.util.regex.Pattern TUNNEL = java.util.regex.Pattern.compile("([a-z0-9-]+(?:\\.[a-z0-9-]+)*\\.e4mc\\.link)");

    /** Sohbet mesajlarından e4mc adresini yakala */
    public static void onChat(net.minecraft.network.chat.Component msg) {
        // Metin + bileşen ağacı (gizli adres "kopyalamak için tıkla" olayının içindedir)
        String s = msg.getString() + " " + msg;
        if (s.contains("e4mc_minecraft.domainAssigned") || s.contains("e4mc.link")) dev.west.hud.WestHud.LOG.info("e4mc: {}", msg.getString());
        if (s.contains("e4mc_minecraft.closeServer") || s.contains("no longer publicly hosted")) {
            tunnel = null;
            tunnelFailed = false;
            return;
        }
        if (s.contains("e4mc_minecraft.error") || s.contains("An error occurred in e4mc")) {
            tunnelFailed = true;
            return;
        }
        var m = TUNNEL.matcher(s);
        if (m.find()) tunnel = m.group(1);
    }

    @Override
    public boolean hasTunnel() {
        return FabricLoader.getInstance().isModLoaded("e4mc");
    }

    @Override
    public String tunnelAddress() {
        return tunnel;
    }

    static volatile boolean tunnelFailed;

    @Override
    public boolean tunnelFailed() {
        return tunnelFailed;
    }

    @Override
    public int publishWorld(int mode, boolean cheats, boolean offline) {
        var srv = mc().getSingleplayerServer();
        if (srv == null) return -1;
        if (srv.isPublished()) return srv.getPort();
        tunnel = null;
        tunnelFailed = false;
        // Varsayılan: yalnızca Microsoft hesapları (oturum doğrulanır). İstenirse offline hesaplar da girebilir.
        srv.setUsesAuthentication(!offline);
        int port = net.minecraft.util.HttpUtil.getAvailablePort();
        // 26.3'te misafirlere ayrı kip verilemiyor: dünyanın kendi kipiyle girerler (mode kullanılmaz)
        boolean ok = srv.publishServer(net.minecraft.server.MinecraftServer.MultiplayerScope.LAN, cheats, port);
        if (ok && System.getProperty("west.debugTunnel") != null) debugTunnel(System.getProperty("west.debugTunnel"));
        return ok ? port : -1;
    }

    /** Yalnızca test: e4mc'nin adres mesajının birebir aynısını sohbete yazar (gizli adres + kopyalama tıklaması) */
    private void debugTunnel(String domain) {
        new Thread(() -> {
            try { Thread.sleep(2000); } catch (InterruptedException ignored) {}
            mc().execute(() -> {
                var hidden = net.minecraft.network.chat.Component.translatable("text.e4mc_minecraft.hiddenDomain")
                        .withStyle(st -> st.withClickEvent(new net.minecraft.network.chat.ClickEvent.CopyToClipboard(domain)));
                var m = net.minecraft.network.chat.Component.translatable("text.e4mc_minecraft.domainAssigned", hidden)
                        .append(net.minecraft.network.chat.Component.translatable("text.e4mc_minecraft.clickToStop"));
                mc().gui.hud.getChat().addClientSystemMessage(m);
            });
        }, "west-debug-tunnel").start();
    }

    @Override
    public int publishedPort() {
        var srv = mc().getSingleplayerServer();
        return srv != null && srv.isPublished() ? srv.getPort() : -1;
    }

    @Override
    public void connect(String name, String address) {
        if (address == null || address.isBlank()) return;
        ServerData d = new ServerData(name == null || name.isBlank() ? address : name, address, ServerData.Type.OTHER);
        net.minecraft.client.gui.screens.ConnectScreen.startConnecting(mc().gui.screen(), mc(), net.minecraft.client.multiplayer.resolver.ServerAddress.parseString(address), d, false, null);
    }

    @Override
    public String playerName() {
        return mc().getUser().getName();
    }

    // ───── Lobi ─────
    private static final net.minecraft.client.multiplayer.ServerStatusPinger PINGER = new net.minecraft.client.multiplayer.ServerStatusPinger();
    private static final java.util.Map<String, ServerData> PINGS = new java.util.HashMap<>();
    private static final java.util.Map<String, Long> PINGED_AT = new java.util.HashMap<>();

    /** İstemci tick'inde: açık ping bağlantılarını ilerlet */
    private static final java.util.concurrent.ExecutorService PING_POOL = java.util.concurrent.Executors.newFixedThreadPool(2, r -> {
        Thread t = new Thread(r, "West Server Pinger");
        t.setDaemon(true);
        t.setContextClassLoader(Minecraft.class.getClassLoader());
        return t;
    });

    static void tickPinger() {
        PINGER.tick();
    }

    @Override
    public ServerStatus serverStatus(String address) {
        if (address == null || address.isBlank()) return null;
        long now = System.currentTimeMillis();
        ServerData d = PINGS.get(address);
        Long at = PINGED_AT.get(address);
        if (d == null || at == null || now - at > 30_000) {
            ServerData nd = new ServerData(address, address, ServerData.Type.OTHER);
            nd.setState(ServerData.State.PINGING);
            PINGS.put(address, d == null ? nd : d);
            PINGED_AT.put(address, now);
            ServerData target = d == null ? nd : d;
            target.setState(ServerData.State.PINGING);
            // Minecraft'ın kendi ping havuzu gibi, oyunun sınıf yükleyicisine sahip ayrı bir iş parçacığında.
            // (Java'nın ortak havuzunda ağ katmanı ilk kez başlatılırsa başlatma bozulur ve oturum boyunca
            // hiçbir sunucuya ping atılamaz/bağlanılamaz.)
            PING_POOL.execute(() -> {
                try {
                    PINGER.pingServer(target, () -> {}, () -> {}, net.minecraft.server.network.EventLoopGroupHolder.remote(mc().options.useNativeTransport()));
                } catch (Throwable e) {
                    target.setState(ServerData.State.UNREACHABLE);
                    WestHud.LOG.debug("Sunucu durumu alınamadı ({}): {}", target.ip, e.toString());
                }
            });
            if (d == null) return new ServerStatus(0, 0, 0, -1);
        }
        // Pinger yanıt gelince yalnızca verileri doldurur; durumu (vanilla listesi gibi) sürüme göre biz belirleriz
        if (d.state() == ServerData.State.PINGING && d.players != null)
            d.setState(d.protocol == net.minecraft.SharedConstants.getCurrentVersion().protocolVersion() ? ServerData.State.SUCCESSFUL : ServerData.State.INCOMPATIBLE);
        return switch (d.state()) {
            case SUCCESSFUL -> new ServerStatus(1, d.players == null ? 0 : d.players.online(), d.players == null ? 0 : d.players.max(), d.ping);
            case UNREACHABLE -> new ServerStatus(2, 0, 0, -1);
            case INCOMPATIBLE -> new ServerStatus(3, d.players == null ? 0 : d.players.online(), d.players == null ? 0 : d.players.max(), d.ping);
            default -> new ServerStatus(0, 0, 0, -1);
        };
    }

    @Override
    public void playSound(String id, float volume, float pitch) {
        var ev = net.minecraft.core.registries.BuiltInRegistries.SOUND_EVENT.getOptional(net.minecraft.resources.Identifier.parse(id));
        ev.ifPresent(s -> mc().getSoundManager().play(net.minecraft.client.resources.sounds.SimpleSoundInstance.forUI(s, pitch, volume)));
    }

    @Override
    public java.util.UUID playerUuid() {
        return mc().getUser().getProfileId();
    }

    @Override
    public boolean onlineAccount() {
        var u = mc().getUser();
        return u.getXuid().isPresent() || (u.getAccessToken() != null && u.getAccessToken().chars().filter(c -> c == '.').count() == 2);
    }

    @Override
    public boolean mojangJoin(String serverId) {
        try {
            var u = mc().getUser();
            mc().services().sessionService().joinServer(u.getProfileId(), u.getAccessToken(), serverId);
            return true;
        } catch (Exception e) {
            WestHud.LOG.warn("Mojang oturum doğrulaması başarısız: {}", e.toString());
            return false;
        }
    }

    // ───── Paylaşılan dünyadaki oyuncular ve OP ─────
    private static int opTick;

    /** Dünya sahibinin bu dünyada OP verdiği arkadaşlar yeniden girince OP'leri geri verilir */
    static void restoreOps() {
        if (++opTick % 40 != 0) return;
        var srv = Minecraft.getInstance().getSingleplayerServer();
        if (srv == null || !srv.isPublished()) return;
        var world = srv.getWorldPath(net.minecraft.world.level.storage.LevelResource.ROOT);
        srv.execute(() -> {
            var list = srv.getPlayerList();
            for (var p : list.getPlayers()) {
                var id = p.nameAndId();
                if (srv.isSingleplayerOwner(id) || list.isOp(id)) continue;
                if (dev.west.hud.share.PlayerIdentity.isSavedOp(world, id.name())) list.op(id);
            }
        });
    }

    @Override
    public List<SharedPlayer> sharedPlayers() {
        var srv = mc().getSingleplayerServer();
        if (srv == null) return List.of();
        List<SharedPlayer> out = new ArrayList<>();
        try {
            var list = srv.getPlayerList();
            for (var p : new ArrayList<>(list.getPlayers())) {
                var id = p.nameAndId();
                if (srv.isSingleplayerOwner(id)) continue;
                out.add(new SharedPlayer(id.name(), id.id().toString(), list.isOp(id)));
            }
        } catch (Exception ignored) {
        }
        return out;
    }

    @Override
    public void setOp(String uuid, boolean op) {
        var srv = mc().getSingleplayerServer();
        if (srv == null) return;
        srv.execute(() -> {
            var list = srv.getPlayerList();
            for (var p : list.getPlayers()) {
                var id = p.nameAndId();
                if (!id.id().toString().equals(uuid) || srv.isSingleplayerOwner(id)) continue;
                if (op) list.op(id);
                else list.deop(id);
                dev.west.hud.share.PlayerIdentity.setSavedOp(srv.getWorldPath(net.minecraft.world.level.storage.LevelResource.ROOT), id.name(), op);
                p.sendSystemMessage(net.minecraft.network.chat.Component.literal(op ? Tr.t("Dünya sahibi sana OP verdi") : Tr.t("Dünya sahibi OP yetkini aldı")));
            }
        });
    }

    @Override
    public float masterVolume() {
        return mc().options.getSoundSourceVolume(net.minecraft.sounds.SoundSource.MASTER);
    }

    // ───── Uzay menüsü ─────
    @Override
    public boolean supportsSpaceMenu() { return true; }

    @Override
    public int perspective() { return mc().options.getCameraType().ordinal(); }

    private static final java.util.Map<String, int[]> ICON_COLORS = new java.util.HashMap<>();

    @Override
    public int[] iconColors(String iconPath) {
        if (iconPath == null) return null;
        if (ICON_COLORS.containsKey(iconPath)) return ICON_COLORS.get(iconPath);
        int[] out = null;
        try (var in = java.nio.file.Files.newInputStream(java.nio.file.Path.of(iconPath));
             var img = com.mojang.blaze3d.platform.NativeImage.read(in)) {
            out = new int[256];
            for (int y = 0; y < 16; y++)
                for (int x = 0; x < 16; x++)
                    out[y * 16 + x] = img.getPixel(x * img.getWidth() / 16 + img.getWidth() / 32, y * img.getHeight() / 16 + img.getHeight() / 32) & 0xFFFFFF;
        } catch (Exception e) {
            out = null;
        }
        ICON_COLORS.put(iconPath, out);
        return out;
    }

    private net.minecraft.client.gui.screens.Screen menu() {
        return new WestHost(WestHud.home());
    }

    @Override
    public void editWorld(String id) {
        Minecraft m = mc();
        var parent = m.gui.screen();
        try {
            var access = m.getLevelSource().validateAndCreateAccess(id);
            m.gui.setScreen(net.minecraft.client.gui.screens.worldselection.EditWorldScreen.create(m, access, changed -> {
                access.safeClose();
                refreshWorlds();
                m.gui.setScreen(parent);
            }));
        } catch (Exception e) {
            WestHud.LOG.warn("Dünya düzenlenemedi: {}", e.toString());
            open(Target.SINGLEPLAYER);
        }
    }

    @Override
    public void deleteWorld(String id, String name) {
        Minecraft m = mc();
        var parent = m.gui.screen();
        m.gui.setScreen(new net.minecraft.client.gui.screens.ConfirmScreen(yes -> {
            if (yes) {
                boolean gone = false;
                try (var access = m.getLevelSource().createAccess(id)) {
                    access.deleteLevel();
                    gone = true;
                } catch (Exception e) {
                    WestHud.LOG.warn("Dünya silinemedi: {}", e.toString());
                }
                worldCache = null;
                dev.west.hud.space.SpaceScene.get().go(dev.west.hud.space.SpaceScene.Mode.WORLDS);
                if (gone) dev.west.hud.space.SpaceScene.get().explode(dev.west.hud.space.SpaceScene.Mode.WORLDS, id);
                m.gui.setScreen(menu());
            } else m.gui.setScreen(parent);
        }, net.minecraft.network.chat.Component.translatable("selectWorld.deleteQuestion"),
                net.minecraft.network.chat.Component.translatable("selectWorld.deleteWarning", name),
                net.minecraft.network.chat.Component.translatable("selectWorld.deleteButton"),
                net.minecraft.network.chat.CommonComponents.GUI_CANCEL));
    }

    private ServerData newServer() {
        return new ServerData(net.minecraft.client.resources.language.I18n.get("selectServer.defaultName"), "", ServerData.Type.OTHER);
    }

    @Override
    public void addServer() {
        Minecraft m = mc();
        var parent = m.gui.screen();
        ServerData data = newServer();
        m.gui.setScreen(new net.minecraft.client.gui.screens.ManageServerScreen(parent, net.minecraft.network.chat.Component.translatable("manageServer.add.title"), ok -> {
            if (ok) {
                var list = serverList();
                list.add(data, false);
                list.save();
            }
            m.gui.setScreen(parent);
        }, data));
    }

    @Override
    public void editServer(int index) {
        Minecraft m = mc();
        var parent = m.gui.screen();
        var list = serverList();
        if (index < 0 || index >= list.size()) return;
        ServerData data = list.get(index), copy = new ServerData(data.name, data.ip, ServerData.Type.OTHER);
        copy.copyFrom(data);
        m.gui.setScreen(new net.minecraft.client.gui.screens.ManageServerScreen(parent, net.minecraft.network.chat.Component.translatable("manageServer.edit.title"), ok -> {
            if (ok) {
                data.name = copy.name;
                data.ip = copy.ip;
                data.copyFrom(copy);
                list.save();
            }
            m.gui.setScreen(parent);
        }, copy));
    }

    @Override
    public void deleteServer(int index, String name) {
        Minecraft m = mc();
        var parent = m.gui.screen();
        m.gui.setScreen(new net.minecraft.client.gui.screens.ConfirmScreen(yes -> {
            if (yes) {
                var list = serverList();
                if (index >= 0 && index < list.size() && list.get(index).name.equals(name)) {
                    list.remove(list.get(index));
                    list.save();
                }
                dev.west.hud.space.SpaceScene.get().go(dev.west.hud.space.SpaceScene.Mode.SERVERS);
                m.gui.setScreen(menu());
            } else m.gui.setScreen(parent);
        }, net.minecraft.network.chat.Component.translatable("selectServer.deleteQuestion"),
                net.minecraft.network.chat.Component.translatable("selectServer.deleteWarning", name),
                net.minecraft.network.chat.Component.translatable("selectServer.deleteButton"),
                net.minecraft.network.chat.CommonComponents.GUI_CANCEL));
    }

    @Override
    public void directConnect() {
        Minecraft m = mc();
        var parent = m.gui.screen();
        ServerData data = newServer();
        m.gui.setScreen(new net.minecraft.client.gui.screens.DirectJoinServerScreen(parent, ok -> {
            if (ok) net.minecraft.client.gui.screens.ConnectScreen.startConnecting(parent, m, net.minecraft.client.multiplayer.resolver.ServerAddress.parseString(data.ip), data, false, null);
            else m.gui.setScreen(parent);
        }, data));
    }

    @Override
    public boolean slimSkin() {
        return SpaceMesh.skin().model() == net.minecraft.world.entity.player.PlayerModelType.SLIM;
    }

    @Override
    public float pitch() { return mc().player == null ? 0 : mc().player.getXRot(); }

    @Override
    public float eyeHeight() { return mc().player == null ? 1.62f : mc().player.getEyeHeight(); }

    @Override
    public float fov() { return mc().options.fov().get(); }

    @Override
    public float clip(double x, double y, double z, double tx, double ty, double tz) {
        Minecraft m = mc();
        if (m.level == null || m.player == null) return 1;
        var from = new net.minecraft.world.phys.Vec3(x, y, z);
        var to = new net.minecraft.world.phys.Vec3(tx, ty, tz);
        var hit = m.level.clip(new net.minecraft.world.level.ClipContext(from, to, net.minecraft.world.level.ClipContext.Block.VISUAL,
                net.minecraft.world.level.ClipContext.Fluid.NONE, m.player));
        if (hit.getType() == net.minecraft.world.phys.HitResult.Type.MISS) return 1;
        return (float) (hit.getLocation().distanceTo(from) / Math.max(1e-3, to.distanceTo(from)));
    }

    @Override
    public float brightness() {
        Minecraft m = mc();
        if (m.level == null || m.player == null) return 1;
        var at = net.minecraft.core.BlockPos.containing(m.player.getX(), m.player.getEyeY(), m.player.getZ());
        float block = m.level.getBrightness(net.minecraft.world.level.LightLayer.BLOCK, at) / 15f;
        float sky = m.level.getBrightness(net.minecraft.world.level.LightLayer.SKY, at) / 15f * (1 - m.level.getSkyDarken() / 15f);
        return Math.max(block, sky);
    }

    @Override
    public boolean hurt() { return mc().player != null && mc().player.hurtTime > 0; }

    // ───── Dünyalar ─────
    static volatile List<WorldInfo> worldCache;
    private static volatile boolean worldsLoading;

    /** Ana menü yeniden açıldığında dünya listesi tazelensin */
    public static void refreshWorlds() {
        if (!worldsLoading) worldCache = null;
    }

    @Override
    public List<WorldInfo> worlds(int max) {
        if (worldCache == null && !worldsLoading) {
            worldsLoading = true;
            try {
                var src = mc().getLevelSource();
                src.loadLevelSummaries(src.findLevelCandidates()).thenAccept(list -> {
                    List<WorldInfo> out = new ArrayList<>();
                    for (net.minecraft.world.level.storage.LevelSummary s : list) {
                        if (s.isDisabled()) continue;
                        out.add(new WorldInfo(s.getLevelId(), s.getLevelName(), s.getLastPlayed(), s.getGameMode().getId(), s.isHardcore(),
                                s.getIcon() == null ? null : s.getIcon().toString()));
                    }
                    out.sort(Comparator.comparingLong(WorldInfo::lastPlayed).reversed());
                    worldCache = out;
                    worldsLoading = false;
                }).exceptionally(e -> {
                    worldCache = List.of();
                    worldsLoading = false;
                    return null;
                });
            } catch (Exception e) {
                worldCache = List.of();
                worldsLoading = false;
            }
        }
        List<WorldInfo> c = worldCache;
        return c == null ? List.of() : c.subList(0, Math.min(max, c.size()));
    }

    private static final String[] MODE_NAMES = { "Hayatta kalma", "Yaratıcı", "Macera", "İzleyici" };

    @Override
    public Session session() {
        Minecraft m = mc();
        boolean sp = m.hasSingleplayerServer();
        String mode = m.gameMode == null ? "" : Tr.t(MODE_NAMES[Math.max(0, Math.min(3, m.gameMode.getPlayerMode().getId()))]);
        if (sp) {
            var srv = m.getSingleplayerServer();
            String diff = m.level == null ? "" : m.level.getDifficulty().getDisplayName().getString();
            return new Session(true, srv.getWorldData().getLevelName(), mode + (diff.isEmpty() ? "" : " · " + diff), !srv.isPublished());
        }
        ServerData d = m.getCurrentServer();
        return new Session(false, d == null ? Tr.t("Sunucu") : d.name, d == null ? mode : d.ip, false);
    }

    @Override
    public void joinWorld(String id) {
        refreshWorlds();
        mc().createWorldOpenFlows().openWorld(id, () -> mc().gui.setScreen(new WestHost(WestHud.home())));
    }

    @Override
    public boolean fullscreen() {
        return mc().options.fullscreen().get();
    }

    @Override
    public void toggleFullscreen() {
        mc().options.fullscreen().set(!fullscreen());
    }

    @Override
    public void openVanillaTitle() {
        WestHud.config.data.customTitle = false;
        WestHud.save();
        mc().gui.setScreen(new net.minecraft.client.gui.screens.TitleScreen());
    }

    @Override
    public void openWestScreenPage(int page) {
        if (page < 0) return;
        mc().gui.setScreen(new WestHost(new dev.west.hud.screen.MenuScreen(page)));
    }

    @Override
    public void closeScreen() {
        mc().gui.setScreen(null);
    }

    @Override
    public void openWestScreen(boolean editor) {
        mc().gui.setScreen(new WestHost(editor ? WestHud.editor(WestHud.menu()) : WestHud.menu()));
    }

    @Override
    public Object screenObject() {
        return mc().gui.screen();
    }

    @Override
    public void setScreenObject(Object screen) {
        if (screen instanceof net.minecraft.client.gui.screens.Screen) mc().gui.setScreen((net.minecraft.client.gui.screens.Screen) screen);
    }

    // ───── Oyun içi mod merkezi ─────
    @Override public String worldFolder() { return LiveContent.worldFolder(); }
    @Override public String serverAddress() { return LiveContent.serverAddress(); }
    @Override public void stopGame() { LiveContent.stop(); }
    @Override public void applyResourcePacks(List<String> enable, List<String> disable, Runnable then) { LiveContent.applyResourcePacks(enable, disable, then); }
    @Override public java.util.Set<String> activeResourcePacks() { return LiveContent.activeResourcePacks(); }
    @Override public boolean shadersSupported() { return LiveContent.shadersSupported(); }

    @Override
    public int renderDistance() {
        try {
            return mc().options.renderDistance().get();
        } catch (Throwable e) {
            return 0;
        }
    }
    @Override public String activeShader() { return LiveContent.activeShader(); }
    @Override public boolean applyShader(String file) { return LiveContent.applyShader(file); }
    @Override public void enableDatapack(String file) { LiveContent.enableDatapack(file); }
    @Override public java.util.Set<String> loadedMods() { return LiveContent.loadedMods(); }
    @Override public void openUrl(String url) { LiveContent.openUrl(url); }

    @Override
    public void openModHub() {
        var back = mc().gui.screen();
        dev.west.hud.screen.WestScreen inner = back instanceof WestHost h ? h.inner() : null;
        hubReturn = back instanceof WestHost ? null : back;
        mc().gui.setScreen(new WestHost(new dev.west.hud.screen.ModHubScreen(inner)));
    }

    private net.minecraft.client.gui.screens.Screen hubReturn;

    @Override
    public boolean minimizeWindow(boolean minimize) {
        if (mc() == null || mc().getWindow() == null) return false;
        long h = mc().getWindow().handle();
        if (minimize) org.lwjgl.sdl.SDLVideo.SDL_MinimizeWindow(h);
        else {
            org.lwjgl.sdl.SDLVideo.SDL_RestoreWindow(h);
            org.lwjgl.sdl.SDLVideo.SDL_RaiseWindow(h);
        }
        return true;
    }

    @Override
    public String clipboard() {
        String s = mc().keyboardHandler.getClipboard();
        return s == null ? "" : s;
    }

    @Override
    public void setClipboard(String text) {
        mc().keyboardHandler.setClipboard(text);
    }

    @Override
    public void silenceMusic() {
        mc().getMusicManager().stopPlaying();
    }

    @Override
    public void closeModHub() {
        var r = hubReturn;
        hubReturn = null;
        mc().gui.setScreen(r);
    }

    @Override
    public boolean modLoaded(String id) {
        return net.fabricmc.loader.api.FabricLoader.getInstance().isModLoaded(id);
    }
}
