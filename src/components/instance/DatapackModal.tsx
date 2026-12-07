import { useCallback, useEffect, useState } from "react";
import { open as openDialog } from "@tauri-apps/plugin-dialog";
import { FilePlus2, Loader2, Search, Trash2, Download } from "lucide-react";
import clsx from "clsx";
import { Modal } from "@/components/Modal";
import { askConfirm } from "@/components/ConfirmDialog";
import { api } from "@/lib/ipc";
import { errorText, formatBytes } from "@/lib/format";
import type { ContentHit, DataPack } from "@/lib/types";
import { tx } from "@/lib/i18n";

/** Bir dünyanın veri paketleri: aç/kapat, kaldır, dosyadan ekle, Modrinth'ten kur. */
export function DatapackModal({ instanceId, world, locked, onClose }: { instanceId: string; world: string; locked: boolean; onClose: () => void }) {
  const [packs, setPacks] = useState<DataPack[] | null>(null);
  const [msg, setMsg] = useState<{ ok: boolean; text: string } | null>(null);
  const [busy, setBusy] = useState<string | null>(null);
  const [query, setQuery] = useState("");
  const [hits, setHits] = useState<ContentHit[] | null>(null);
  const [searching, setSearching] = useState(false);

  const load = useCallback(() => api.listDatapacks(instanceId, world).then(setPacks).catch((e) => { setPacks([]); setMsg({ ok: false, text: errorText(e) }); }), [instanceId, world]);
  useEffect(() => { void load(); }, [load]);

  const run = async (key: string, fn: () => Promise<unknown>, ok?: string) => {
    setBusy(key);
    setMsg(null);
    try {
      await fn();
      if (ok) setMsg({ ok: true, text: ok });
      await load();
    } catch (e) {
      setMsg({ ok: false, text: errorText(e) });
    } finally {
      setBusy(null);
    }
  };

  const addFile = async () => {
    const sel = await openDialog({ multiple: false, filters: [{ name: tx("Veri paketi"), extensions: ["zip"] }] });
    if (typeof sel === "string") await run("add", () => api.addDatapack(instanceId, world, sel), tx("Veri paketi eklendi."));
  };
  const remove = async (p: DataPack) => {
    if (await askConfirm(tx("\"{0}\" veri paketi bu dünyadan kaldırılsın mı?", p.name), { confirmLabel: tx("Kaldır") })) await run(p.file, () => api.removeDatapack(instanceId, world, p.file));
  };
  const search = async () => {
    setSearching(true);
    setMsg(null);
    try {
      setHits(await api.searchDatapacks(instanceId, query));
    } catch (e) {
      setMsg({ ok: false, text: errorText(e) });
    } finally {
      setSearching(false);
    }
  };

  return (
    <Modal open title={tx("Veri paketleri · {0}", world)} onClose={onClose} width={620}>
      <div className="feat">
        <p className="feat-lead">{tx("Kapalı veri paketleri oyunda yüklenmez. Değişiklikler dünya bir sonraki açılışında geçerli olur.")}</p>
        {locked && <p className="feat-note">{tx("Oyun açıkken eklenen ya da değiştirilen veri paketleri için dünyayı yeniden açmak gerekir.")}</p>}
        {msg && <p className={msg.ok ? "feat-note" : "feat-error"}>{msg.text}</p>}

        {packs === null ? (
          <p className="muted"><Loader2 size={14} className="spin" /> {tx("Yükleniyor…")}</p>
        ) : packs.length === 0 ? (
          <p className="muted">{tx("Bu dünyada veri paketi yok.")}</p>
        ) : (
          <ul className="trash-list">
            {packs.map((p) => (
              <li key={p.file}>
                <span className="trash-text">
                  <strong className="truncate">{p.name}</strong>
                  <span className="truncate muted small">{[p.description, formatBytes(p.size)].filter(Boolean).join(" · ")}</span>
                </span>
                <button
                  type="button" role="switch" aria-checked={p.enabled} aria-label={p.enabled ? tx("Kapat") : tx("Aç")}
                  className={clsx("switch", p.enabled && "on")} disabled={busy !== null}
                  onClick={() => void run(p.file, () => api.toggleDatapack(instanceId, world, p.file, !p.enabled))}
                />
                <button className="icon-btn danger" disabled={busy !== null} title={tx("Kaldır")} aria-label={tx("Kaldır")} onClick={() => void remove(p)}><Trash2 size={15} /></button>
              </li>
            ))}
          </ul>
        )}

        <div className="feat-row">
          <button className="btn btn-ghost btn-sm" disabled={busy !== null} onClick={() => void addFile()}>
            {busy === "add" ? <Loader2 size={14} className="spin" /> : <FilePlus2 size={14} />} {tx("Dosyadan ekle (.zip)")}
          </button>
        </div>

        <form className="feat-row" onSubmit={(e) => { e.preventDefault(); void search(); }}>
          <input placeholder={tx("Modrinth'te veri paketi ara…")} value={query} onChange={(e) => setQuery(e.target.value)} />
          <button className="btn btn-ghost" disabled={searching}>{searching ? <Loader2 size={15} className="spin" /> : <Search size={15} />} {tx("Ara")}</button>
        </form>
        {hits && (hits.length === 0 ? <p className="muted">{tx("Bu Minecraft sürümüne uyan veri paketi bulunamadı.")}</p> : (
          <ul className="trash-list">
            {hits.map((h) => (
              <li key={h.id}>
                {h.icon && <img src={h.icon} alt="" width={32} height={32} style={{ borderRadius: 6 }} />}
                <span className="trash-text">
                  <strong className="truncate">{h.title}</strong>
                  <span className="truncate muted small">{h.description}</span>
                </span>
                <button className="btn btn-ghost btn-sm" disabled={busy !== null} onClick={() => void run(h.id, () => api.installDatapack(instanceId, world, h.id), tx("\"{0}\" kuruldu.", h.title))}>
                  {busy === h.id ? <Loader2 size={14} className="spin" /> : <Download size={14} />} {tx("Kur")}
                </button>
              </li>
            ))}
          </ul>
        ))}
      </div>
    </Modal>
  );
}
