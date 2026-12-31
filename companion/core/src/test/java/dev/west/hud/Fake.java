package dev.west.hud;

import dev.west.hud.api.Game;
import dev.west.hud.api.Gfx;

import java.lang.reflect.InvocationHandler;
import java.lang.reflect.Proxy;
import java.nio.file.Path;
import java.util.List;
import java.util.Map;
import java.util.concurrent.ConcurrentHashMap;

/** Oyunsuz Game ve Gfx: verilen değerleri döndürür, gerisinde arayüzün kendi varsayılanı ya da 0/null/false. */
final class Fake {
    private Fake() {}

    static final Map<String, Object> VALUES = new ConcurrentHashMap<>();

    static Game game(Path config) {
        VALUES.clear();
        VALUES.putAll(Map.of("configDir", config, "minecraftVersion", "26.3", "loaderName", "Fabric", "inWorld", false,
                "fps", 120, "ping", -1, "durability", -1f, "supportsSpaceMenu", true, "mods", List.of(new Game.ModInfo("sodium", "Sodium", "0.8", "Hızlı çizim"))));
        return proxy(Game.class, (p, m, a) -> VALUES.get(m.getName()));
    }

    /** Çizilen her şeyin ekranda sonlu bir yeri olduğunu denetleyen yüzey */
    static Gfx gfx(int w, int h, int[] calls) {
        return proxy(Gfx.class, (p, m, a) -> {
            calls[0]++;
            if (a != null) for (Object o : a) if (o instanceof Float f && !Float.isFinite(f)) throw new AssertionError(m.getName() + " sonsuz değer aldı");
            return switch (m.getName()) {
                case "width" -> w;
                case "height" -> h;
                case "textWidth", "textBoldWidth" -> ((String) a[0]).length() * 6;
                case "lineHeight" -> 9;
                case "mesh", "mask" -> true;
                default -> null;
            };
        });
    }

    private static <T> T proxy(Class<T> type, InvocationHandler known) {
        return type.cast(Proxy.newProxyInstance(type.getClassLoader(), new Class<?>[] { type }, (p, m, a) -> {
            Object v = known.invoke(p, m, a);
            if (v != null) return v;
            if (m.isDefault()) return InvocationHandler.invokeDefault(p, m, a);
            Class<?> r = m.getReturnType();
            if (r == boolean.class) return false;
            if (r == int.class) return 0;
            if (r == long.class) return 0L;
            if (r == float.class) return 0f;
            if (r == double.class) return 0d;
            return null;
        }));
    }
}
