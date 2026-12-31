import { Fragment, useEffect, useLayoutEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { useLocation, useNavigate } from "react-router-dom";
import { AnimatePresence, motion } from "framer-motion";
import { useShallow } from "zustand/react/shallow";
import {
  Boxes, CalendarDays, Compass, CornerDownLeft, Download, Eye, EyeOff, FileText, FolderOpen, Globe2, Home, Images, Import, Languages,
  Library, Link, Music, Newspaper, Plus, RefreshCw, Search, Server, Settings, Settings2, Shirt, Sparkles, UserRound, Users, Wand2,
} from "lucide-react";
import { api, isTauri } from "@/lib/ipc";
import { match } from "@/lib/fuzzy";
import { errorText, formatRelative, LOADER_LABEL } from "@/lib/format";
import { getLang, LANGS, setLang, tx, type Lang } from "@/lib/i18n";
import { usePalette } from "@/stores/palette";
import { useInstances } from "@/stores/instances";
import { useSettings } from "@/stores/settings";
import { useAccounts } from "@/stores/accounts";
import { useOnboarding } from "@/stores/onboarding";
import { useContent } from "@/stores/content";
import { useUpdate } from "@/stores/update";
import { useWrapped } from "@/stores/wrapped";
import { usePet } from "@/stores/pet";
import { SETTINGS_INDEX, SETTINGS_TABS } from "@/pages/settingsIndex";
import { anyModalOpen } from "./Modal";
import { InstanceIcon } from "./InstanceIcon";
import type { HomeSummary } from "@/lib/types";

type Group = "recent" | "quick" | "instances" | "worlds" | "servers" | "pages" | "actions" | "settings" | "more";

const GROUP_LABEL: Record<Group, string> = {
  recent: tx("Son kullanılanlar"),
  quick: tx("Hızlı başlat"),
  instances: tx("Instance'lar"),
  worlds: tx("Dünyalar"),
  servers: tx("Sunucuların"),
  pages: tx("Sayfalar"),
  actions: tx("Eylemler"),
  settings: tx("Ayarlar"),
  more: tx("Daha fazla ara"),
};
/** Eşit puanda hangi bölüm öne geçsin */
const GROUP_BOOST: Partial<Record<Group, number>> = { instances: 4, pages: 3, worlds: 1 };
/** Aramada her bölümden en fazla bu kadar sonuç */
const LIMIT: Record<Group, number> = { recent: 4, quick: 4, instances: 6, worlds: 4, servers: 4, pages: 5, actions: 4, settings: 5, more: 2 };

interface Cmd {
  id: string;
  group: Group;
  title: string;
  hint?: string;
  keywords?: string;
  icon: ReactNode;
  /** Enter ile yapılan (alt satırda "↵ Oyna" gibi görünür) */
  verb: string;
  run: () => void;
  /** Ctrl+Enter: ikinci eylem (ör. oynamak yerine sayfasını aç) */
  alt?: { label: string; run: () => void };
  /** Boş aramada görünmez */
  searchOnly?: boolean;
  /** Sıralamaya eklenen puan */
  boost?: number;
  /** Sağda küçük durum etiketi */
  badge?: { text: string; tone?: "live" | "muted" };
}

interface Row {
  cmd: Cmd;
  ranges: [number, number][];
  /** Bu satırla yeni bir bölüm başlıyorsa bölümün adı */
  head?: string;
}

const MOD = typeof navigator !== "undefined" && /Mac|iPhone|iPad/.test(navigator.platform) ? "⌘" : "Ctrl";
export const PALETTE_SHORTCUT = `${MOD} K`;

/** Ana sayfa özeti (dünyalar, sunucular) palet açıldıkça yeniden istenmesin */
let summaryMemo: { at: number; data: HomeSummary | null } | null = null;

/** Ctrl+K kısayolu: açık bir pencere, kilit ya da kurulum yokken paleti açar/kapatır */
function useHotkey() {
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (!(e.ctrlKey || e.metaKey) || e.altKey || e.shiftKey || e.code !== "KeyK") return;
      const ob = useOnboarding.getState();
      const pal = usePalette.getState();
      if (!pal.open && (!ob.splashDone || ob.setupOpen || ob.locked !== false || anyModalOpen() || useWrapped.getState().open)) return;
      e.preventDefault();
      e.stopPropagation();
      pal.toggle();
    };
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, []);
}

/** Kısayol, paletin kendi sınırının dışında durur: palet çökse bile Ctrl+K çalışmaya devam eder */
export function PaletteHotkey() {
  useHotkey();
  return null;
}

export function CommandPalette() {
  const open = usePalette((s) => s.open);
  return <AnimatePresence>{open && <PaletteBody key="palette" />}</AnimatePresence>;
}

function PaletteBody() {
  const navigate = useNavigate();
  const hide = usePalette((s) => s.hide);
  const seed = usePalette((s) => s.seed);
  const recentIds = usePalette((s) => s.recent);
  const cmds = useCommands();
  const [query, setQuery] = useState(seed);
  const [active, setActive] = useState(0);
  const input = useRef<HTMLInputElement>(null);
  const list = useRef<HTMLDivElement>(null);
  const prevFocus = useRef<HTMLElement | null>(null);
  /** Komut çalıştıysa kapanınca odak eski yerine dönmez (yeni sayfa/pencere odaklanır) */
  const ran = useRef(false);
  /** Fare gerçekten oynadıysa üzerine gelinen satır seçilir (kaydırma sırasında değil) */
  const pointer = useRef({ x: -1, y: -1 });

  useLayoutEffect(() => {
    prevFocus.current = document.activeElement as HTMLElement | null;
    input.current?.focus({ preventScroll: true });
    return () => {
      const prev = prevFocus.current;
      if (!ran.current && prev?.isConnected) prev.focus({ preventScroll: true });
    };
  }, []);

  // Esc: paletin üstünde başka katman yok; yakala ve yalnız paleti kapat
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key !== "Escape") return;
      e.preventDefault();
      e.stopPropagation();
      hide();
    };
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, [hide]);

  const rows = useMemo<Row[]>(() => {
    const q = query.trim();
    const out: Row[] = [];
    const push = (group: Group, items: { cmd: Cmd; ranges: [number, number][] }[], label = GROUP_LABEL[group]) => {
      items.forEach((it, i) => out.push({ ...it, head: i === 0 ? label : undefined }));
    };
    if (!q) {
      const byId = new Map(cmds.map((c) => [c.id, c]));
      const recent = recentIds.map((id) => byId.get(id)).filter((c): c is Cmd => !!c).slice(0, LIMIT.recent);
      const used = new Set(recent.map((c) => c.id));
      const pick = (g: Group, n: number) => cmds.filter((c) => c.group === g && !c.searchOnly && !used.has(c.id)).slice(0, n);
      push("recent", recent.map((cmd) => ({ cmd, ranges: [] })));
      push("quick", pick("instances", LIMIT.quick).map((cmd) => ({ cmd, ranges: [] })));
      push("worlds", pick("worlds", 3).map((cmd) => ({ cmd, ranges: [] })));
      push("pages", pick("pages", 20).map((cmd) => ({ cmd, ranges: [] })));
      push("actions", pick("actions", 5).map((cmd) => ({ cmd, ranges: [] })));
      return out;
    }
    const recentSet = new Set(recentIds);
    const scored: { cmd: Cmd; ranges: [number, number][]; score: number }[] = [];
    for (const cmd of cmds) {
      const m = match(q, cmd.title, `${cmd.keywords ?? ""} ${cmd.hint ?? ""}`);
      if (!m) continue;
      scored.push({ cmd, ranges: m.ranges, score: m.score + (cmd.boost ?? 0) + (GROUP_BOOST[cmd.group] ?? 0) + (recentSet.has(cmd.id) ? 6 : 0) });
    }
    scored.sort((a, b) => b.score - a.score);
    const groups = new Map<Group, typeof scored>();
    for (const s of scored) {
      const g = groups.get(s.cmd.group) ?? [];
      if (g.length < LIMIT[s.cmd.group]) g.push(s);
      groups.set(s.cmd.group, g);
    }
    // Bölümler en iyi sonucuna göre sıralanır: en uygun sonuç hep en üstte
    [...groups.entries()].sort((a, b) => b[1][0].score - a[1][0].score).forEach(([g, items]) => push(g, items));
    push("more", searchMore(q, navigate));
    return out;
  }, [cmds, query, recentIds, navigate]);

  useEffect(() => setActive(0), [query]);
  const clamped = Math.min(active, Math.max(0, rows.length - 1));
  const current = rows[clamped]?.cmd;

  // Seçili satır görünür kalsın
  useLayoutEffect(() => {
    list.current?.querySelector<HTMLElement>(`[data-i="${clamped}"]`)?.scrollIntoView({ block: "nearest" });
  }, [clamped]);

  const exec = (cmd: Cmd, alt = false) => {
    // Kapanış animasyonu sürerken satırlar hâlâ tıklanabilir: ikinci çalıştırmayı engelle
    if (!usePalette.getState().open) return;
    ran.current = true;
    usePalette.getState().remember(cmd.id);
    hide();
    // Palet kapanırken açılacak pencere odağı alabilsin
    window.setTimeout(() => {
      try {
        (alt && cmd.alt ? cmd.alt.run : cmd.run)();
      } catch (e) {
        useContent.getState().notify(errorText(e), "error");
      }
    }, 0);
  };

  const onKeyDown = (e: React.KeyboardEvent) => {
    const n = rows.length;
    if (!n) return;
    if (e.key === "ArrowDown" || (e.key === "n" && e.ctrlKey)) {
      e.preventDefault();
      setActive((clamped + 1) % n);
    } else if (e.key === "ArrowUp" || (e.key === "p" && e.ctrlKey)) {
      e.preventDefault();
      setActive((clamped - 1 + n) % n);
    } else if (e.key === "PageDown") {
      e.preventDefault();
      setActive(Math.min(n - 1, clamped + 6));
    } else if (e.key === "PageUp") {
      e.preventDefault();
      setActive(Math.max(0, clamped - 6));
    } else if (e.key === "Enter" && current) {
      e.preventDefault();
      if (e.nativeEvent.isComposing) return;
      exec(current, e.ctrlKey || e.metaKey);
    } else if (e.key === "Tab") {
      e.preventDefault();
    }
  };

  return (
    <motion.div
      className="pal-backdrop"
      initial={{ opacity: 0 }}
      animate={{ opacity: 1 }}
      exit={{ opacity: 0 }}
      transition={{ duration: 0.12 }}
      onMouseDown={hide}
    >
      <motion.div
        className="pal"
        role="dialog"
        aria-modal="true"
        aria-label={tx("Komut paleti")}
        initial={{ opacity: 0, y: -8, scale: 0.985 }}
        animate={{ opacity: 1, y: 0, scale: 1 }}
        exit={{ opacity: 0, y: -4, scale: 0.99 }}
        transition={{ duration: 0.14, ease: [0.22, 1, 0.36, 1] }}
        onMouseDown={(e) => e.stopPropagation()}
      >
        <div className="pal-input">
          <Search size={17} />
          <input
            ref={input}
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            onKeyDown={onKeyDown}
            placeholder={tx("Instance, dünya, sunucu, sayfa ya da ayar ara…")}
            spellCheck={false}
            autoComplete="off"
            role="combobox"
            aria-expanded="true"
            aria-controls="pal-list"
            aria-activedescendant={current ? `pal-${clamped}` : undefined}
          />
          <kbd>esc</kbd>
        </div>
        <div className="pal-list" id="pal-list" role="listbox" ref={list} aria-label={tx("Sonuçlar")}>
          {rows.map((r, i) => (
            <Fragment key={`${r.cmd.group}:${r.cmd.id}`}>
              {r.head && <div className="pal-group" role="presentation">{r.head}</div>}
              <div
                id={`pal-${i}`}
                data-i={i}
                role="option"
                aria-selected={i === clamped}
                className={i === clamped ? "pal-item on" : "pal-item"}
                onMouseMove={(e) => {
                  if (e.clientX === pointer.current.x && e.clientY === pointer.current.y) return;
                  pointer.current = { x: e.clientX, y: e.clientY };
                  if (i !== clamped) setActive(i);
                }}
                onClick={(e) => exec(r.cmd, e.ctrlKey || e.metaKey)}
              >
                <span className="pal-ico">{r.cmd.icon}</span>
                <span className="pal-title"><Marked text={r.cmd.title} ranges={r.ranges} /></span>
                {r.cmd.hint && <span className="pal-hint">{r.cmd.hint}</span>}
                {r.cmd.badge && <span className={`pal-badge ${r.cmd.badge.tone ?? "muted"}`}>{r.cmd.badge.text}</span>}
                <span className="pal-verb">{r.cmd.verb} <CornerDownLeft size={13} /></span>
              </div>
            </Fragment>
          ))}
          {!rows.length && <div className="pal-empty">{tx("Burada henüz bir şey yok.")}</div>}
        </div>
        <div className="pal-foot">
          <span><kbd>↑</kbd><kbd>↓</kbd> {tx("gezin")}</span>
          <span><kbd>↵</kbd> {current?.verb ?? tx("seç")}</span>
          {current?.alt && <span><kbd>{MOD}</kbd><kbd>↵</kbd> {current.alt.label}</span>}
          <span className="grow" />
          <span className="pal-brand"><Wand2 size={12} /> {tx("Komut paleti")}</span>
        </div>
      </motion.div>
    </motion.div>
  );
}

/** Eşleşen harfleri kalın gösterir */
function Marked({ text, ranges }: { text: string; ranges: [number, number][] }) {
  if (!ranges.length) return <>{text}</>;
  const parts: ReactNode[] = [];
  let at = 0;
  ranges.forEach(([a, b], k) => {
    if (a > at) parts.push(text.slice(at, a));
    parts.push(<mark key={k}>{text.slice(a, b)}</mark>);
    at = b;
  });
  if (at < text.length) parts.push(text.slice(at));
  return <>{parts}</>;
}

/** Hiçbir şey tutmasa da arama bir yere varsın: Keşfet'te ve sunucularda ara */
function searchMore(q: string, navigate: (to: string) => void): { cmd: Cmd; ranges: [number, number][] }[] {
  const go = (path: string) => () => navigate(path);
  return [
    {
      cmd: { id: "more:browse", group: "more", title: tx("Keşfet'te ara: “{0}”", q), icon: <Compass size={16} />, verb: tx("Ara"), run: go(`/browse?q=${encodeURIComponent(q)}`) },
      ranges: [],
    },
    {
      cmd: { id: "more:servers", group: "more", title: tx("Sunucularda ara: “{0}”", q), icon: <Globe2 size={16} />, verb: tx("Ara"), run: go(`/servers?q=${encodeURIComponent(q)}`) },
      ranges: [],
    },
  ];
}

/** Paletteki bütün komutlar: o anki instance'lar, dünyalar, sunucular, hesaplar ve ayarlarla */
function useCommands(): Cmd[] {
  const navigate = useNavigate();
  const { pathname } = useLocation();
  const { instances, running, launching } = useInstances(useShallow((s) => ({ instances: s.instances, running: s.running, launching: s.launching })));
  const offlineName = useSettings((s) => s.offlineName);
  const reduceMotion = useSettings((s) => s.settings.theme.reduceMotion);
  const music = useSettings((s) => s.settings.music);
  const petOn = usePet((s) => s.enabled);
  const accounts = useAccounts((s) => s.accounts);
  const [summary, setSummary] = useState<HomeSummary | null>(summaryMemo?.data ?? null);

  useEffect(() => {
    if (!isTauri() || (summaryMemo && Date.now() - summaryMemo.at < 60_000)) return;
    let live = true;
    api
      .homeSummary()
      .then((d) => {
        summaryMemo = { at: Date.now(), data: d ?? null };
        if (live) setSummary(d ?? null);
      })
      .catch(() => {
        summaryMemo = { at: Date.now(), data: null };
      });
    return () => {
      live = false;
    };
  }, []);

  return useMemo(() => {
    const out: Cmd[] = [];
    const notifyErr = (e: unknown) => useContent.getState().notify(errorText(e), "error");
    const { launch, kill } = useInstances.getState();
    const play = (id: string, join?: string) => void launch(id, offlineName, join).catch(notifyErr);
    const openInstance = (id: string, tab?: string) => navigate(`/instance/${id}`, tab ? { state: { tab } } : undefined);

    // ── Instance'lar (son oynanan önde)
    const list = instances
      .filter((i) => !i.isTemplate)
      .sort((a, b) => (b.lastPlayed ?? "").localeCompare(a.lastPlayed ?? ""));
    for (const i of list) {
      const on = running[i.id] !== undefined;
      const busy = !!launching[i.id];
      const loader = `${LOADER_LABEL[i.loader.kind] ?? i.loader.kind} ${i.mcVersion}`;
      out.push({
        id: `inst:${i.id}`,
        group: "instances",
        title: i.name,
        hint: i.lastPlayed ? `${loader} · ${formatRelative(i.lastPlayed)}` : loader,
        keywords: `oyna play başlat spielen ${i.group ?? ""}`,
        icon: <InstanceIcon instance={i} size={26} />,
        verb: busy ? tx("Aç") : on ? tx("Durdur") : tx("Oyna"),
        badge: on ? { text: tx("Oyunda"), tone: "live" } : busy ? { text: tx("Başlatılıyor"), tone: "muted" } : undefined,
        run: () => (busy ? openInstance(i.id) : on ? void kill(i.id).catch(notifyErr) : play(i.id)),
        alt: { label: tx("Sayfasını aç"), run: () => openInstance(i.id) },
      });
      const sub = (key: string, title: string, icon: ReactNode, run: () => void, keywords = "") =>
        out.push({ id: `inst-${key}:${i.id}`, group: "actions", title, hint: i.name, icon, verb: tx("Aç"), run, keywords: `${i.name} ${keywords}`, searchOnly: true, boost: -12 });
      sub("mods", tx("Modlar"), <Boxes size={16} />, () => openInstance(i.id, "content"), "mod içerik content resource shader");
      if (i.loader.kind !== "vanilla") sub("add", tx("Mod ekle"), <Download size={16} />, () => navigate(`/browse?instance=${encodeURIComponent(i.id)}`), "keşfet indir install modrinth");
      sub("worlds", tx("Dünyalar"), <Globe2 size={16} />, () => openInstance(i.id, "worlds"), "world save kayıt");
      sub("logs", tx("Loglar"), <FileText size={16} />, () => openInstance(i.id, "logs"), "log hata crash çökme");
      sub("settings", tx("Ayarlar"), <Settings2 size={16} />, () => openInstance(i.id, "settings"), "bellek ram java");
      sub("folder", tx("Klasörü aç"), <FolderOpen size={16} />, () => void api.instancePath(i.id).then((p) => api.openPath(p)).catch(notifyErr), "folder dosya");
    }

    // ── Dünyalar ve sunucular (ana sayfa özetinden)
    const byId = new Map(instances.map((i) => [i.id, i]));
    for (const w of summary?.worlds ?? []) {
      if (!byId.has(w.instanceId)) continue;
      const on = running[w.instanceId] !== undefined;
      out.push({
        id: `world:${w.instanceId}:${w.folder}`,
        group: "worlds",
        title: w.folder,
        hint: `${w.instanceName} · ${formatRelative(w.lastPlayed)}`,
        keywords: "dünya world gir",
        icon: <Globe2 size={16} />,
        verb: on ? tx("Aç") : tx("Gir"),
        badge: on ? { text: tx("Oyun açık"), tone: "muted" } : undefined,
        run: () => (on ? openInstance(w.instanceId) : play(w.instanceId, `world:${w.folder}`)),
        alt: { label: tx("Dünyaları aç"), run: () => openInstance(w.instanceId, "worlds") },
      });
    }
    for (const s of summary?.servers ?? []) {
      if (!byId.has(s.instanceId)) continue;
      const on = running[s.instanceId] !== undefined;
      out.push({
        id: `server:${s.instanceId}:${s.address}`,
        group: "servers",
        title: s.name || s.address,
        hint: `${s.address} · ${s.instanceName}`,
        keywords: "sunucu server katıl join",
        icon: <Server size={16} />,
        verb: on ? tx("Aç") : tx("Katıl"),
        badge: on ? { text: tx("Oyun açık"), tone: "muted" } : undefined,
        run: () => (on ? openInstance(s.instanceId) : play(s.instanceId, s.address)),
        alt: { label: tx("Sayfasını aç"), run: () => openInstance(s.instanceId) },
        searchOnly: true,
      });
    }

    // ── Sayfalar
    const pages: [string, string, ReactNode, string][] = [
      ["/", tx("Ana sayfa"), <Home size={16} />, "home başlangıç start"],
      ["/library", tx("Kütüphane"), <Library size={16} />, "instance paket library bibliothek"],
      ["/browse", tx("Keşfet"), <Compass size={16} />, "mod modpack shader resource pack indir modrinth curseforge entdecken"],
      ["/servers", tx("Sunucular"), <Server size={16} />, "server multiplayer çok oyunculu"],
      ["/skins", tx("Skinler"), <Shirt size={16} />, "skin kostüm pelerin cape"],
      ["/gallery", tx("Galeri"), <Images size={16} />, "ekran görüntüsü screenshot fotoğraf"],
      ["/news", tx("Haberler"), <Newspaper size={16} />, "snapshot sürüm notları news patch"],
      ["/account", tx("Hesabım"), <UserRound size={16} />, "profil account microsoft giriş konto"],
      ["/settings", tx("Ayarlar"), <Settings size={16} />, "settings tercih einstellungen"],
    ];
    for (const [to, title, icon, keywords] of pages) {
      const here = pathname === to;
      out.push({ id: `page:${to}`, group: "pages", title, icon, keywords, verb: tx("Git"), run: () => navigate(to), hint: here ? tx("Buradasın") : undefined, boost: here ? -8 : 0 });
    }

    // ── Eylemler
    const act = (id: string, title: string, icon: ReactNode, run: () => void, keywords = "", searchOnly = false) =>
      out.push({ id: `act:${id}`, group: "actions", title, icon, keywords, verb: tx("Çalıştır"), run, searchOnly });
    act("new", tx("Yeni instance oluştur"), <Plus size={16} />, () => navigate("/library?new=1"), "yeni oluştur create kur new");
    act("connect", tx("Sunucuya adresle bağlan"), <Link size={16} />, () => navigate("/servers?connect=1"), "ip adres join katıl server bağlan");
    act("import", tx("Başka launcher'dan aktar"), <Import size={16} />, () => useOnboarding.getState().openWizard(), "import içe aktar prism multimc modrinth curseforge tlauncher");
    act("update", tx("Güncellemeleri denetle"), <RefreshCw size={16} />, () => void checkUpdate(), "update sürüm yeni version");
    act("wrapped", tx("Yılın özeti"), <CalendarDays size={16} />, () => useWrapped.getState().show(), "wrapped yıl özet istatistik recap jahresrückblick saat");
    act("tour", tx("Tanıtım turunu başlat"), <Sparkles size={16} />, () => {
      navigate("/");
      useOnboarding.getState().startTour();
    }, "rehber yardım tour help", true);
    act("data", tx("Launcher klasörünü aç"), <FolderOpen size={16} />, () => void api.getDataDir().then((p) => api.openPath(p)).catch(notifyErr), "veri data klasör folder dizin", true);
    act("motion", reduceMotion ? tx("Animasyonları aç") : tx("Animasyonları azalt"), <Wand2 size={16} />, () => useSettings.getState().updateTheme({ reduceMotion: !reduceMotion }), "animasyon hareket motion erişilebilirlik", true);
    act("pet", petOn ? tx("Ashi'yi köşeden kaldır") : tx("Ashi'yi köşeye getir"), petOn ? <EyeOff size={16} /> : <Eye size={16} />, () => usePet.getState().setEnabled(!petOn), "ashi maskot pet", true);
    act("music", music ? tx("Arka plan müziğini kapat") : tx("Arka plan müziğini aç"), <Music size={16} />, () => void useSettings.getState().update({ music: !music }), "müzik ses music sound", true);
    if (!accounts.some((a) => a.kind === "microsoft")) act("login", tx("Microsoft ile giriş yap"), <UserRound size={16} />, () => void useAccounts.getState().startLogin(), "hesap login giriş microsoft", true);
    for (const a of accounts.filter((x) => !x.active)) {
      act(`account:${a.uuid}`, tx("Hesaba geç: {0}", a.username), <Users size={16} />, () => void useAccounts.getState().setActive(a.uuid).catch(notifyErr), "hesap değiştir account switch", true);
    }
    const lang = getLang();
    for (const l of LANGS.filter((x) => x.id !== lang)) {
      act(`lang:${l.id}`, tx("Dili değiştir: {0}", l.label), <Languages size={16} />, () => void changeLang(l.id), "dil language sprache", true);
    }

    // ── Ayarlar (her satır, bölümüyle)
    for (const [tab, title, keywords] of SETTINGS_INDEX) {
      const t = SETTINGS_TABS.find((x) => x.id === tab)!;
      out.push({
        id: `set:${tab}:${title}`,
        group: "settings",
        title,
        hint: t.label,
        keywords: `ayar settings ${keywords ?? ""}`,
        icon: <t.icon size={16} />,
        verb: tx("Aç"),
        run: () => navigate(`/settings?tab=${tab}&focus=${encodeURIComponent(title)}`),
        searchOnly: true,
        boost: -4,
      });
    }
    return out;
  }, [instances, running, launching, summary, pathname, offlineName, reduceMotion, music, petOn, accounts, navigate]);
}

async function checkUpdate() {
  const up = useUpdate.getState();
  await up.check();
  const { status, error } = useUpdate.getState();
  if (error) useContent.getState().notify(error, "error");
  else if (status?.info) up.setOpen(true);
  else useContent.getState().notify(tx("West Client güncel."));
}

async function changeLang(l: Lang) {
  await useSettings.getState().update({ language: l });
  setLang(l);
  location.reload();
}

/** Başlık çubuğundaki arama düğmesi */
export function PaletteButton() {
  const show = usePalette((s) => s.show);
  return (
    <button className="tb-search" onClick={() => show()} title={tx("Komut paleti ({0})", PALETTE_SHORTCUT)}>
      <Search size={14} />
      <span className="tb-search-text">{tx("Ara ya da bir şey yap")}</span>
      <kbd>{PALETTE_SHORTCUT}</kbd>
    </button>
  );
}
