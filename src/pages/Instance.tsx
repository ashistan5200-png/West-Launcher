import { useEffect, useState } from "react";
import { useLocation, useNavigate, useParams } from "react-router-dom";
import { Paintbrush, Pencil, Boxes, Clock, Copy, FileText, FolderOpen, Globe2, LayoutTemplate, Loader2, MoreVertical, Play, Settings2, Share2, Square, Tag, Timer, Trash2, Folder, Truck, Wrench, MonitorUp, Check } from "lucide-react";
import clsx from "clsx";
import { useInstances } from "@/stores/instances";
import { useShallow } from "zustand/react/shallow";
import { useLaunchPhase } from "@/lib/launchPhase";
import { LaunchLine } from "@/components/LaunchStatus";
import { useSettings } from "@/stores/settings";
import { useContent } from "@/stores/content";
import { useAccounts } from "@/stores/accounts";
import { useAshi, useHuntRunning } from "@/stores/ashi";
import { InstanceIcon } from "@/components/InstanceIcon";
import { InstanceBanner } from "@/components/InstanceBanner";
import { AppearanceModal } from "@/components/AppearanceModal";
import { Modal } from "@/components/Modal";
import { ContentTab } from "@/components/instance/ContentTab";
import { FilesTab, LogsTab, ShareTab, WorldsTab } from "@/components/instance/OtherTabs";
import { Menu } from "@/components/instance/Menu";
import { AshiPorter } from "@/components/instance/AshiPorter";
import { api } from "@/lib/ipc";
import { LOADER_LABEL, formatDuration, formatRelative, errorText } from "@/lib/format";
import type { CompanionConfig, CompanionInfo, Instance, JvmProfile, LoaderKind, LoaderVersion, ManifestEntry, PackUpdate } from "@/lib/types";
import { askConfirm } from "@/components/ConfirmDialog";
import { tx } from "@/lib/i18n";
import { PerfCard } from "@/components/features/PerfCard";

type Tab = "content" | "files" | "worlds" | "logs" | "share" | "settings";
const TABS: { id: Tab; label: string; icon: typeof Boxes }[] = [
  { id: "content", label: tx("İçerik"), icon: Boxes },
  { id: "files", label: tx("Dosyalar"), icon: Folder },
  { id: "worlds", label: tx("Dünyalar"), icon: Globe2 },
  { id: "logs", label: tx("Loglar"), icon: FileText },
  { id: "share", label: tx("Paylaş"), icon: Share2 },
];

export function InstancePage() {
  const { id = "" } = useParams();
  const navigate = useNavigate();
  // Loglar burada okunmaz (LogsTab kendisi dinler): her log satırında bütün sayfa yeniden çizilmesin
  const { instances, running, launching, lastExit, launch, kill, remove, clone, refresh } = useInstances(
    useShallow((s) => ({ instances: s.instances, running: s.running, launching: s.launching, lastExit: s.lastExit, launch: s.launch, kill: s.kill, remove: s.remove, clone: s.clone, refresh: s.refresh })),
  );
  const offlineName = useSettings((s) => s.offlineName);
  const loaded = useInstances((s) => s.loaded);
  const inst = instances.find((i) => i.id === id);
  const hunting = useHuntRunning(id);
  const openAshi = useAshi((s) => s.openConfirm);
  const location = useLocation();
  const askedTab = (location.state as { tab?: Tab } | null)?.tab;
  const [tab, setTab] = useState<Tab>(askedTab ?? "content");
  // Aynı instance açıkken başka sekmeyle gelinirse (komut paleti) o sekmeye geç
  useEffect(() => {
    if (askedTab) setTab(askedTab);
  }, [location.key]); // eslint-disable-line react-hooks/exhaustive-deps
  const [cloneOpen, setCloneOpen] = useState(false);
  const [notice, setNotice] = useState<string | null>(null);
  const [appearOpen, setAppearOpen] = useState(false);
  const [portOpen, setPortOpen] = useState(false);
  // Modpack güncellemesi: paketin yeni sürümü varsa üstte bir satır
  const [packUpd, setPackUpd] = useState<PackUpdate | null>(null);
  const [packBusy, setPackBusy] = useState(false);
  useEffect(() => {
    setPackUpd(null);
    let live = true;
    api.modpackUpdateCheck(id).then((u) => live && setPackUpd(u?.available ? u : null)).catch(() => {});
    return () => { live = false; };
  }, [id]);
  const updatePack = async () => {
    setPackBusy(true);
    try {
      await api.modpackUpdate(id);
      await refresh();
      setPackUpd(null);
      setNotice(tx("Paket güncellendi. Dünyaların ve ayarların yerinde."));
    } catch (e) {
      useInstances.getState().clearProgress(id);
      setNotice(errorText(e));
    } finally {
      setPackBusy(false);
    }
  };

  const [repair, setRepair] = useState<{ busy: boolean; error?: boolean; text: string } | null>(null);
  const [deleting, setDeleting] = useState(false);
  if (!inst) return loaded ? <p className="muted pad">{tx("Instance bulunamadı.")}</p> : null;

  const isRunning = running[id] !== undefined;
  const isLaunching = !!launching[id];
  const exit = lastExit[id];
  const locked = isRunning || isLaunching || hunting;
  // "Dosyaları onar": oyun dosyaları SHA1 ile doğrulanır, eksik/bozuk olanlar ve kayıp modlar yeniden iner
  const runRepair = async () => {
    setRepair({ busy: true, text: tx("Dosyalar tek tek kontrol ediliyor; eksik ya da bozuk olanlar yeniden iniyor…") });
    try {
      const r = await api.repairInstance(id);
      setRepair({ busy: false, text: r.gameFiles + r.content === 0 ? tx("Her şey yerinde; eksik ya da bozuk dosya yok.") : tx("Onarıldı: {0} oyun dosyası ve {1} mod yeniden indirildi.", r.gameFiles, r.content) });
    } catch (e) {
      setRepair({ busy: false, error: true, text: errorText(e) });
    }
  };
  const del = async () => {
    if (deleting || !(await askConfirm(tx("\"{0}\" Çöp Kutusu'na taşınsın mı? Dünyaları dahil 30 gün içinde geri alabilirsin.", inst.name)))) return;
    const name = inst.name;
    setDeleting(true);
    try {
      // Önce kütüphaneye geç: liste yenilenince "bulunamadı" sayfası kısa süre görünmesin
      navigate("/library");
      await remove(id);
      useContent.getState().notify(tx("\"{0}\" Çöp Kutusu'na taşındı. Kütüphane'den geri alabilirsin.", name));
    } catch (e) {
      useContent.getState().notify(tx("\"{0}\" silinemedi: {1}", name, errorText(e)), "error");
      await useInstances.getState().refresh();
      navigate(`/instance/${id}`);
    } finally {
      setDeleting(false);
    }
  };

  return (
    <div className="ix">
      <header className={clsx("ix-hero", (isRunning || isLaunching) && "live")}>
        <InstanceBanner instance={inst} className="ix-hero-art" wide />
        <div className="ix-hero-fade" />
        <button className="ix-edit" onClick={() => setAppearOpen(true)} title={tx("Profil fotoğrafı, banner ve ad")}><Pencil size={13} /> {tx("Görünümü düzenle")}</button>
        <div className="ix-hero-body">
          <div className="ix-icon"><InstanceIcon instance={inst} size={88} /></div>
          <div className="ix-text">
            <h1 className="ix-title truncate">{inst.name}</h1>
            <div className="ix-facts">
              <span><Tag size={13} /> {LOADER_LABEL[inst.loader.kind]} {inst.mcVersion}</span>
              <span><Timer size={13} /> {formatDuration(inst.totalPlaySecs)}</span>
              {inst.importedFrom && <span>↳ {inst.importedFrom}</span>}
              <HeadStatus inst={inst} />
            </div>
          </div>
          <div className="ix-actions">
            <button
              className={clsx("ix-play", isRunning && "stop")}
              disabled={isLaunching || hunting}
              title={hunting ? tx("Ashi bu instance'ta suçlu avında") : undefined}
              onClick={() => (isRunning ? kill(id) : launch(id, offlineName))}
            >
              {isLaunching ? <Loader2 size={20} className="spin" /> : isRunning ? <Square size={17} fill="currentColor" /> : <Play size={20} fill="currentColor" />}
              {hunting ? tx("Ashi avda") : isRunning ? tx("Durdur") : tx("Oyna")}
            </button>
            <button className={clsx("round-btn", tab === "settings" && "on")} title={tx("Instance ayarları")} aria-label={tx("Instance ayarları")} onClick={() => setTab(tab === "settings" ? "content" : "settings")}>
              <Settings2 size={19} />
            </button>
            <Menu
              trigger={() => <button className="round-btn" aria-label={tx("Daha fazla")}><MoreVertical size={19} /></button>}
              items={[
              { label: tx("Görünümü düzenle"), icon: <Paintbrush size={14} />, onClick: () => setAppearOpen(true) },
              { label: tx("Klasörü aç"), icon: <FolderOpen size={14} />, onClick: () => void api.instancePath(id).then((p) => api.openPath(p)).catch((e) => setNotice(errorText(e))) },
              { label: tx("Dosyaları onar"), icon: <Wrench size={14} />, disabled: locked || repair?.busy, onClick: () => void runRepair() },
              { label: tx("Ashi Taşıyıcı: başka sürüme taşı"), icon: <Truck size={14} />, disabled: locked, onClick: () => setPortOpen(true) },
              { label: tx("Masaüstüne kısayol ekle"), icon: <MonitorUp size={14} />, onClick: async () => {
                try { await api.createShortcut(id); setNotice(tx("Masaüstüne kısayol eklendi. Tıklayınca bu paket açılır.")); }
                catch (e) { setNotice(errorText(e)); }
              } },
              { label: tx("Klonla"), icon: <Copy size={14} />, onClick: () => setCloneOpen(true) },
              { label: tx("Şablon oluştur"), icon: <LayoutTemplate size={14} />, onClick: async () => {
                try { await api.makeTemplate(id, `${inst.name} şablonu`); await refresh(); setNotice(tx("Şablon oluşturuldu; Kütüphane'de bulabilirsin.")); }
                catch (e) { setNotice(errorText(e)); }
              } },
              { label: tx("Instance'ı sil"), icon: <Trash2 size={14} />, danger: true, disabled: locked, onClick: () => void del() },
            ]}
            />
          </div>
        </div>
      </header>

      {packUpd && (
        <div className="banner row">
          <span className="grow">{tx("Paketin yeni sürümü çıktı: {0} → {1}. Dünyaların ve ayarların korunur.", packUpd.current || "?", packUpd.latest)}</span>
          <button className="btn btn-sm btn-primary" disabled={packBusy || locked} onClick={() => void updatePack()}>
            {packBusy ? <Loader2 size={14} className="spin" /> : null}{tx("Güncelle")}
          </button>
        </div>
      )}

      {notice && (
        <div className="banner row">
          <span className="grow">{notice}</span>
          <button className="btn btn-sm btn-ghost" onClick={() => setNotice(null)}>{tx("Kapat")}</button>
        </div>
      )}

      {exit?.crashed && !exit.duringHunt && !isRunning && !hunting && (
        <div className="banner banner-error row">
          <span className="grow">{tx("Oyun")} {exit.code} {tx("çıkış koduyla çöktü.")}</span>
          <button className="btn btn-sm btn-ghost" onClick={() => setTab("logs")}>{tx("Logları gör")}</button>
          <button className="btn btn-sm btn-ghost" disabled={repair?.busy} onClick={() => void runRepair()}>{tx("Dosyaları onar")}</button>
          {exit.modCount >= 2 && (
            <button className="btn btn-sm btn-ghost" onClick={() => openAshi(id, inst.name)}>
              {tx("Ashi'den suçluyu bulmasını iste")}
            </button>
          )}
        </div>
      )}

      {repair && (
        <div className={clsx("banner row", repair.error ? "banner-error" : "banner-info")}>
          {repair.busy && <Loader2 size={15} className="spin" />}
          <span className="grow">{repair.text}</span>
          {!repair.busy && <button className="btn btn-sm btn-ghost" onClick={() => setRepair(null)}>{tx("Kapat")}</button>}
        </div>
      )}

      <PerfCard instance={inst} onOpenSettings={() => setTab("settings")} refreshKey={isRunning} />

      <nav className="ix-tabs" role="tablist">
        {TABS.map(({ id: t, label, icon: Icon }) => (
          <button key={t} role="tab" aria-selected={tab === t} className={clsx("ix-tab", tab === t && "on")} onClick={() => setTab(t)}>
            <Icon size={16} /> {label}
          </button>
        ))}
      </nav>

      {tab === "content" && <ContentTab instanceId={id} locked={locked} />}
      {tab === "files" && <FilesTab instanceId={id} />}
      {tab === "worlds" && <WorldsTab instanceId={id} locked={locked} />}
      {tab === "logs" && <LogsTab instanceId={id} />}
      {tab === "share" && <ShareTab instance={inst} />}
      {tab === "settings" && <InstanceSettings instance={inst} onDelete={() => void del()} />}

      <AppearanceModal instance={inst} open={appearOpen} onClose={() => setAppearOpen(false)} />
      <AshiPorter instance={inst} open={portOpen} onClose={() => setPortOpen(false)} />
      <CloneModal open={cloneOpen} onClose={() => setCloneOpen(false)} name={inst.name} onConfirm={(n, w) => clone(id, n, w)} />
    </div>
  );
}

function InstanceSettings({ instance, onDelete }: { instance: Instance; onDelete: () => void }) {
  const refresh = useInstances((s) => s.refresh);
  const accounts = useAccounts((s) => s.accounts);
  const [draft, setDraft] = useState(instance);
  const [jvm, setJvm] = useState<JvmProfile | null>(null);
  const [maxMem, setMaxMem] = useState(16384);

  useEffect(() => setDraft(instance), [instance]);
  useEffect(() => {
    api.getHardware().then((h) => setMaxMem(Math.floor((h.totalMemoryMb * 0.8) / 256) * 256)).catch(() => {});
    const [, minor = 0, patch = 0] = instance.mcVersion.split(".").map((n) => parseInt(n, 10) || 0);
    const major = minor > 20 || (minor === 20 && patch >= 5) ? 21 : minor >= 17 ? 17 : 8;
    api.previewJvm(instance.id, major).then(setJvm).catch(() => setJvm(null));
  }, [instance.id, instance.mcVersion, instance.memoryMb]);

  // Kaydet: sonucu düğmenin yanında söyler (sessizce başarısız olmasın)
  const [saveState, setSaveState] = useState<{ busy?: boolean; ok?: boolean; error?: string }>({});
  const dirty = JSON.stringify(draft) !== JSON.stringify(instance);
  const save = async () => {
    setSaveState({ busy: true });
    try {
      await api.updateInstance(draft);
      await refresh();
      setSaveState({ ok: true });
      window.setTimeout(() => setSaveState((s) => (s.ok ? {} : s)), 2000);
    } catch (e) {
      setSaveState({ error: errorText(e) });
    }
  };

  return (
    <div className="ix-set">
      <section className="card ix-sec">
        <h3>{tx("Genel")}</h3>
        <label className="field">
          <span>{tx("Ad")}</span>
          <input value={draft.name} onChange={(e) => setDraft({ ...draft, name: e.target.value })} />
        </label>
        <label className="field">
          <span>{tx("Bellek")}</span>
          <div className="ix-mem">
            <input
              type="range" min={1024} max={maxMem} step={256} disabled={draft.memoryMb === null}
              value={draft.memoryMb ?? jvm?.memoryMb ?? 4096}
              onChange={(e) => setDraft({ ...draft, memoryMb: Number(e.target.value) })}
            />
            <b>{draft.memoryMb ? `${draft.memoryMb} MB` : tx("otomatik")}</b>
          </div>
        </label>
        <label className="check">
          <input type="checkbox" checked={draft.memoryMb === null} onChange={(e) => setDraft({ ...draft, memoryMb: e.target.checked ? null : 4096 })} />
          {tx("Donanıma ve mod sayısına göre otomatik ayarla")}
        </label>
        <label className="field">
          <span>{tx("Hesap")}</span>
          <select value={draft.account ?? ""} onChange={(e) => setDraft({ ...draft, account: e.target.value || null })}>
            <option value="">{tx("Etkin hesap")}</option>
            {accounts.map((a) => <option key={a.uuid} value={a.uuid}>{a.username} · {a.kind === "microsoft" ? "Microsoft" : tx("Çevrimdışı")}</option>)}
          </select>
          <span className="muted tiny">{tx("Bu paket hep seçtiğin hesapla açılır. İki paketi farklı hesaplarla aynı anda oynayabilirsin.")}</span>
        </label>
        <label className="field">
          <span>{tx("Java yolu (boş = otomatik)")}</span>
          <input value={draft.javaPath ?? ""} placeholder={tx("Otomatik seçim")} onChange={(e) => setDraft({ ...draft, javaPath: e.target.value || null })} />
        </label>
        <label className="field">
          <span>{tx("Ek JVM argümanları")}</span>
          <input
            value={draft.extraJvmArgs.join(" ")}
            onChange={(e) => setDraft({ ...draft, extraJvmArgs: e.target.value.split(/\s+/).filter(Boolean) })}
          />
        </label>
        <div className="ix-save">
          <button className="btn btn-primary" disabled={saveState.busy || (!dirty && !saveState.error)} onClick={() => void save()}>
            {saveState.busy ? <Loader2 size={15} className="spin" /> : saveState.ok ? <Check size={15} /> : null} {saveState.ok ? tx("Kaydedildi") : tx("Kaydet")}
          </button>
          <button className="btn btn-danger-ghost" onClick={onDelete}><Trash2 size={15} /> {tx("Sil")}</button>
        </div>
        {saveState.error && <div className="banner banner-error" role="alert">{saveState.error}</div>}
      </section>

      <VersionCard instance={instance} />

      <CompanionCard instanceId={instance.id} />

      <section className="card ix-sec">
        <h3>{tx("JVM Optimizatörü")}</h3>
        {jvm ? (
          <>
            <p className="small">{jvm.reason}</p>
            <div className="flag-list">{jvm.flags.map((f) => <code key={f}>{f}</code>)}</div>
          </>
        ) : (
          <p className="muted small">{tx("Önizleme yükleniyor…")}</p>
        )}
      </section>
    </div>
  );
}

function CloneModal({ open, onClose, name, onConfirm }: { open: boolean; onClose: () => void; name: string; onConfirm: (n: string, worlds: boolean) => Promise<void> }) {
  const [n, setN] = useState(`${name} (kopya)`);
  const [worlds, setWorlds] = useState(false);
  return (
    <Modal
      open={open}
      onClose={onClose}
      title={tx("Instance'ı klonla")}
      footer={
        <>
          <button className="btn btn-ghost" onClick={onClose}>{tx("İptal")}</button>
          <button className="btn btn-primary" onClick={async () => { await onConfirm(n, worlds); onClose(); }}>{tx("Klonla")}</button>
        </>
      }
    >
      <label className="field"><span>{tx("Yeni ad")}</span><input value={n} onChange={(e) => setN(e.target.value)} /></label>
      <label className="check"><input type="checkbox" checked={worlds} onChange={(e) => setWorlds(e.target.checked)} /> {tx("Dünyaları da kopyala")}</label>
    </Modal>
  );
}

/** West Companion oyun içi mod ayarları — oyun açıkken bile ~2 sn içinde uygulanır. */
function CompanionCard({ instanceId }: { instanceId: string }) {
  const [info, setInfo] = useState<CompanionInfo | null>(null);
  useEffect(() => {
    api.getCompanion(instanceId).then(setInfo).catch(() => setInfo(null));
  }, [instanceId]);
  if (!info) return null;
  const set = (patch: Partial<CompanionConfig>) => {
    const config = { ...info.config, ...patch };
    setInfo({ ...info, config });
    void api.setCompanionConfig(instanceId, config);
  };
  const c = info.config;
  return (
    <section className="card ix-sec">
      <h3>{tx("West Companion")} <span className="muted tiny">{tx("oyun içi")}</span></h3>
      {!info.compatible ? (
        <p className="muted small">{tx("West Companion şimdilik Fabric 26.2, Fabric 1.21.11 ve 1.21.1 (Fabric/NeoForge) instance'larında çalışır. Diğer sürümler sırayla ekleniyor.")}</p>
      ) : !info.enabled ? (
        <p className="muted small">{tx("Ayarlar'dan \"West Companion\" kapatılmış.")}</p>
      ) : (
        <>
          <label className="check"><input type="checkbox" checked={c.fullbright} onChange={(e) => set({ fullbright: e.target.checked })} /> {tx("FullBright (her yer aydınlık)")}</label>
          <label className="check"><input type="checkbox" checked={c.fpsOverlay} onChange={(e) => set({ fpsOverlay: e.target.checked })} /> {tx("FPS göstergesi")}</label>
          <p className="muted tiny">{tx("Oyunda")} <kbd>{tx("Sağ Shift")}</kbd> {tx("West menüsünü açar: HUD öğeleri (CPS, tuş göstergesi, koordinatlar, pusula, zırh…), sürükle-bırak HUD düzenleyici, temalar. Oyundan çıkmadan, oyunun içinde.")}</p>
        </>
      )}
    </section>
  );
}

/** Minecraft ve yükleyici sürümünü değiştirme. Kaydedince oyun bir sonraki açılışta yeni sürümü kurar. */
function VersionCard({ instance }: { instance: Instance }) {
  const refresh = useInstances((s) => s.refresh);
  const running = useInstances((s) => s.running[instance.id] !== undefined);
  const [snapshots, setSnapshots] = useState(false);
  const [mcList, setMcList] = useState<ManifestEntry[]>([]);
  const [mc, setMc] = useState(instance.mcVersion);
  const [kind, setKind] = useState<LoaderKind>(instance.loader.kind);
  const [loaderList, setLoaderList] = useState<LoaderVersion[] | null>(null);
  const [lv, setLv] = useState<string | null>(instance.loader.version);
  const [msg, setMsg] = useState<{ ok: boolean; text: string } | null>(null);
  const [busy, setBusy] = useState(false);

  useEffect(() => { setMc(instance.mcVersion); setKind(instance.loader.kind); setLv(instance.loader.version); }, [instance]);
  useEffect(() => { api.listMcVersions(snapshots).then((l) => setMcList(l ?? [])).catch(() => setMcList([])); }, [snapshots]);
  useEffect(() => {
    if (kind === "vanilla") { setLoaderList([]); setLv(null); return; }
    setLoaderList(null);
    api.listLoaderVersions(kind, mc).then((l) => {
      l = l ?? [];
      setLoaderList(l);
      // Seçili sürüm bu listede yoksa en son kararlı sürümü öner
      setLv((cur) => (cur && l.some((x) => x.version === cur) ? cur : (l.find((x) => x.stable) ?? l[0])?.version ?? null));
    }).catch(() => setLoaderList([]));
  }, [kind, mc]);

  const changed = mc !== instance.mcVersion || kind !== instance.loader.kind || (lv ?? null) !== (instance.loader.version ?? null);
  const loaderMissing = kind !== "vanilla" && (!lv || (loaderList !== null && loaderList.length === 0));

  const save = async () => {
    const mcChanged = mc !== instance.mcVersion || kind !== instance.loader.kind;
    if (mcChanged && !await askConfirm(tx("Sürüm {0} {1} → {2} {3} olarak değişecek.\n\nBazı modlar yeni sürümle uyumsuz olabilir. Önemli dünyaların varsa önce yedek al. Devam edilsin mi?", LOADER_LABEL[instance.loader.kind], instance.mcVersion, LOADER_LABEL[kind], mc))) return;
    setBusy(true);
    try {
      await api.updateInstance({ ...instance, mcVersion: mc, loader: { kind, version: kind === "vanilla" ? null : lv } });
      await refresh();
      setMsg({ ok: true, text: mcChanged ? tx("Sürüm değişti. İçerik sekmesinde \"Tümünü güncelle\" ile modları yeni sürüme uygun hale getir; oyun ilk açılışta yeni sürümü indirir.") : tx("Yükleyici sürümü değişti; ilk açılışta indirilecek.") });
    } catch (e) { setMsg({ ok: false, text: errorText(e) }); } finally { setBusy(false); }
  };

  const releases = mcList.filter((v) => snapshots || v.type === "release");
  return (
    <section className="card ix-sec">
      <h3>{tx("Sürüm")}</h3>
      <label className="field">
        <span>{tx("Minecraft sürümü")}</span>
        <select value={mc} onChange={(e) => setMc(e.target.value)} disabled={running}>
          {!releases.some((v) => v.id === mc) && <option value={mc}>{mc}</option>}
          {releases.map((v) => <option key={v.id} value={v.id}>{v.id}{v.type !== "release" ? " (snapshot)" : ""}</option>)}
        </select>
      </label>
      <label className="check tiny"><input type="checkbox" checked={snapshots} onChange={(e) => setSnapshots(e.target.checked)} /> {tx("Snapshot'ları göster")}</label>
      <div className="field">
        <span>{tx("Yükleyici")}</span>
        <div className="segmented wrap">
          {(["vanilla", "fabric", "quilt", "forge", "neoforge"] as LoaderKind[]).map((k) => (
            <button key={k} className={clsx(kind === k && "active")} disabled={running} onClick={() => setKind(k)}>{LOADER_LABEL[k]}</button>
          ))}
        </div>
      </div>
      {kind !== "vanilla" && (
        <label className="field">
          <span>{LOADER_LABEL[kind]} {tx("sürümü")}</span>
          {loaderList === null ? <span className="muted small"><Loader2 size={13} className="spin" /> {tx("Sürümler yükleniyor…")}</span>
            : loaderList.length === 0 ? <span className="hint error">{LOADER_LABEL[kind]}{tx(", Minecraft")} {mc} {tx("için mevcut değil.")}</span>
            : (
              <select value={lv ?? ""} onChange={(e) => setLv(e.target.value)} disabled={running}>
                {loaderList.map((v) => <option key={v.version} value={v.version}>{v.version}{v.stable ? "" : " (beta)"}</option>)}
              </select>
            )}
        </label>
      )}
      {running && <p className="muted tiny">{tx("Oyun açıkken sürüm değiştirilemez.")}</p>}
      <p className="muted tiny">{tx("Modlarınla birlikte başka sürüme geçmek mi istiyorsun? Üstteki ⋮ menüsünden")} <strong>{tx("Ashi Taşıyıcı")}</strong>{tx("'yı kullan: her modun yeni sürümünü bulur ve eski instance'a dokunmaz.")}</p>
      {msg && <p className={clsx("hint", !msg.ok && "error")}>{msg.text}</p>}
      <button className="btn btn-primary" style={{ alignSelf: "flex-start" }} disabled={!changed || loaderMissing || busy || running} onClick={() => void save()}>
        {busy && <Loader2 size={15} className="spin" />} {tx("Sürümü değiştir")}
      </button>
    </section>
  );
}

/** Başlıktaki son satır: açılış/oyun sürerken canlı durum, yoksa son oynama zamanı */
function HeadStatus({ inst }: { inst: Instance }) {
  const ph = useLaunchPhase(inst.id);
  if (ph) return <span className="plain"><LaunchLine id={inst.id} /></span>;
  return <span className="plain"><Clock size={13} /> {inst.lastPlayed ? tx("Son oynama: {0}", formatRelative(inst.lastPlayed).toLowerCase()) : tx("Hiç oynanmadı")}</span>;
}
