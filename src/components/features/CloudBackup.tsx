import { useEffect, useState } from "react";
import { useNavigate } from "react-router-dom";
import { Cloud, CloudDownload, CloudUpload, Globe2, Loader2, Package, Trash2 } from "lucide-react";
import { Modal } from "@/components/Modal";
import { askConfirm } from "@/components/ConfirmDialog";
import { api, isTauri } from "@/lib/ipc";
import { errorText, formatBytes, formatRelative, LOADER_LABEL } from "@/lib/format";
import { useInstances } from "@/stores/instances";
import { tx } from "@/lib/i18n";
import type { CloudItem, CloudList, Instance, World } from "@/lib/types";

/** Kullanım çubuğu: 34 MB / 250 MB */
function Usage({ list }: { list: CloudList }) {
  const pct = Math.min(100, Math.round((list.used / list.limit) * 100));
  return (
    <div className="cloud-usage">
      <div className="cloud-bar"><i style={{ width: `${pct}%` }} /></div>
      <span>{tx("{0} / {1} kullanılıyor", formatBytes(list.used), formatBytes(list.limit))}</span>
    </div>
  );
}

/** West hesabı yoksa ya da SQL çalıştırılmamışsa açıklama */
function useCloud() {
  const [list, setList] = useState<CloudList | null>(null);
  const [error, setError] = useState<string | null>(null);
  const load = async () => {
    if (!isTauri()) return;
    try {
      setList(await api.cloudBackupList());
      setError(null);
    } catch (e) {
      setError(errorText(e));
    }
  };
  useEffect(() => void load(), []);
  return { list, error, load };
}

/** Paket sayfası → Paylaş: bu paketi ve dünyalarını buluta yedekle */
export function CloudBackupCard({ instance }: { instance: Instance }) {
  const { list, error, load } = useCloud();
  const [worlds, setWorlds] = useState<World[]>([]);
  const [busy, setBusy] = useState<string | null>(null);
  const [msg, setMsg] = useState<{ ok: boolean; text: string } | null>(null);
  useEffect(() => {
    if (isTauri()) void api.listWorlds(instance.id).then(setWorlds).catch(() => setWorlds([]));
  }, [instance.id]);

  const mine = (list?.items ?? []).filter((i) => i.instanceKey === instance.id);
  const packItem = mine.find((i) => i.kind === "instance");
  const worldItem = (folder: string) => mine.find((i) => i.kind === "world" && i.world === folder);

  const run = async (key: string, fn: () => Promise<void>, ok: string) => {
    setBusy(key);
    setMsg(null);
    try {
      await fn();
      setMsg({ ok: true, text: ok });
      await load();
    } catch (e) {
      setMsg({ ok: false, text: errorText(e) });
    } finally {
      setBusy(null);
    }
  };

  return (
    <section className="card stack">
      <h3><Cloud size={17} /> {tx("Bulut yedeği")}</h3>
      <p className="muted small">{tx("Paketin (mod listesi, ayarlar) ve dünyaların West hesabına yedeklenir. Başka bir bilgisayarda giriş yapıp Kütüphane → Buluttan geri yükle ile hepsini geri alırsın.")}</p>
      {error ? (
        <p className="feat-error">{error}</p>
      ) : (
        <>
          {list && <Usage list={list} />}
          <div className="cloud-rows">
            <div className="cloud-row">
              <Package size={16} />
              <div className="grow">
                <strong>{tx("Paket")}</strong>
                <span>{packItem ? tx("Son yedek {0} · {1}", formatRelative(packItem.updatedAt), formatBytes(packItem.size)) : tx("Henüz yedeklenmedi")}</span>
              </div>
              <button className="btn btn-ghost btn-sm" disabled={!!busy} onClick={() => void run("pack", () => api.cloudBackupInstance(instance.id), tx("Paket buluta yedeklendi"))}>
                {busy === "pack" ? <Loader2 size={14} className="spin" /> : <CloudUpload size={14} />} {tx("Yedekle")}
              </button>
            </div>
            {worlds.map((w) => {
              const it = worldItem(w.folder);
              return (
                <div className="cloud-row" key={w.folder}>
                  <Globe2 size={16} />
                  <div className="grow">
                    <strong>{w.folder}</strong>
                    <span>{it ? tx("Son yedek {0} · {1}", formatRelative(it.updatedAt), formatBytes(it.size)) : tx("Diskte {0}", formatBytes(w.size))}</span>
                  </div>
                  <button className="btn btn-ghost btn-sm" disabled={!!busy} onClick={() => void run(w.folder, () => api.cloudBackupWorld(instance.id, w.folder), tx("\"{0}\" buluta yedeklendi", w.folder))}>
                    {busy === w.folder ? <Loader2 size={14} className="spin" /> : <CloudUpload size={14} />} {tx("Yedekle")}
                  </button>
                </div>
              );
            })}
          </div>
          <p className="feat-note">{tx("Dünya başına en fazla 50 MB (sıkıştırılmış). Ayarlar → Dünyalar'dan oyun kapanınca otomatik yedeklemeyi açabilirsin.")}</p>
        </>
      )}
      {msg && <p className={msg.ok ? "feat-done" : "feat-error"}>{msg.text}</p>}
    </section>
  );
}

/** Kütüphane → Buluttan geri yükle */
export function CloudRestoreModal({ onClose }: { onClose: () => void }) {
  const navigate = useNavigate();
  const { list, error, load } = useCloud();
  const instances = useInstances((s) => s.instances);
  const refresh = useInstances((s) => s.refresh);
  const [busy, setBusy] = useState<string | null>(null);
  const [msg, setMsg] = useState<{ ok: boolean; text: string } | null>(null);
  const [targets, setTargets] = useState<Record<string, string>>({});

  const packs = (list?.items ?? []).filter((i) => i.kind === "instance");
  const worlds = (list?.items ?? []).filter((i) => i.kind === "world");
  const defaultTarget = (w: CloudItem) => (w.local ? w.instanceKey : instances.find((i) => i.mcVersion === w.mc)?.id ?? instances[0]?.id ?? "");

  const act = async (key: string, fn: () => Promise<string | void>) => {
    setBusy(key);
    setMsg(null);
    try {
      const text = await fn();
      if (text) setMsg({ ok: true, text });
    } catch (e) {
      setMsg({ ok: false, text: errorText(e) });
    } finally {
      setBusy(null);
    }
  };

  return (
    <Modal open title={tx("Buluttan geri yükle")} onClose={onClose} width={560}>
      <div className="feat">
        {!list && !error && <p className="feat-lead"><Loader2 size={15} className="spin" /> {tx("Yedekler yükleniyor…")}</p>}
        {error && <p className="feat-error">{error}</p>}
        {list && (
          <>
            <Usage list={list} />
            {list.items.length === 0 && <p className="feat-lead">{tx("Henüz bulutta yedek yok. Bir paketin Paylaş sekmesinden yedekleyebilirsin.")}</p>}
            {packs.length > 0 && <h4 className="cloud-h">{tx("Paketler")}</h4>}
            <div className="cloud-rows">
              {packs.map((p) => (
                <div className="cloud-row" key={p.id}>
                  <Package size={16} />
                  <div className="grow">
                    <strong>{p.instanceName}</strong>
                    <span>{LOADER_LABEL[p.loader] ?? p.loader} {p.mc} · {formatRelative(p.updatedAt)}{p.local ? ` · ${tx("bu bilgisayarda da var")}` : ""}</span>
                  </div>
                  <button className="btn btn-primary btn-sm" disabled={!!busy} onClick={() => void act(p.id, async () => {
                    const inst = await api.cloudRestoreInstance(p.id);
                    await refresh();
                    onClose();
                    navigate(`/instance/${inst.id}`);
                  })}>
                    {busy === p.id ? <Loader2 size={14} className="spin" /> : <CloudDownload size={14} />} {tx("Geri yükle")}
                  </button>
                  <DeleteBtn item={p} busy={!!busy} onDone={load} />
                </div>
              ))}
            </div>
            {worlds.length > 0 && <h4 className="cloud-h">{tx("Dünyalar")}</h4>}
            <div className="cloud-rows">
              {worlds.map((w) => {
                const target = targets[w.id] ?? defaultTarget(w);
                return (
                  <div className="cloud-row" key={w.id}>
                    <Globe2 size={16} />
                    <div className="grow">
                      <strong>{w.world}</strong>
                      <span>{w.instanceName} · {w.mc} · {formatBytes(w.size)} · {formatRelative(w.updatedAt)}</span>
                    </div>
                    <select className="cloud-select" value={target} onChange={(e) => setTargets({ ...targets, [w.id]: e.target.value })} title={tx("Hangi pakete")}>
                      {instances.map((i) => <option key={i.id} value={i.id}>{i.name}</option>)}
                    </select>
                    <button className="btn btn-primary btn-sm" disabled={!!busy || !target} onClick={() => void act(w.id, async () => {
                      const name = await api.cloudRestoreWorld(w.id, target);
                      return tx("\"{0}\" geri yüklendi", name);
                    })}>
                      {busy === w.id ? <Loader2 size={14} className="spin" /> : <CloudDownload size={14} />} {tx("Geri yükle")}
                    </button>
                    <DeleteBtn item={w} busy={!!busy} onDone={load} />
                  </div>
                );
              })}
            </div>
          </>
        )}
        {msg && <p className={msg.ok ? "feat-done" : "feat-error"}>{msg.text}</p>}
      </div>
    </Modal>
  );
}

function DeleteBtn({ item, busy, onDone }: { item: CloudItem; busy: boolean; onDone: () => Promise<void> }) {
  return (
    <button className="icon-btn" disabled={busy} title={tx("Buluttan sil")} onClick={async () => {
      if (!(await askConfirm(tx("\"{0}\" yedeği buluttan silinsin mi? Bu bilgisayardaki dosyalara dokunulmaz.", item.world ?? item.instanceName), { danger: true }))) return;
      await api.cloudBackupDelete(item.id).catch(() => {});
      await onDone();
    }}><Trash2 size={15} /></button>
  );
}
