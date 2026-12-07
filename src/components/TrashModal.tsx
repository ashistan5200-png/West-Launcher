import { useCallback, useEffect, useState } from "react";
import { Loader2, RotateCcw, Trash2 } from "lucide-react";
import { Modal } from "@/components/Modal";
import { askConfirm } from "@/components/ConfirmDialog";
import { api } from "@/lib/ipc";
import { errorText, formatBytes, LOADER_LABEL } from "@/lib/format";
import type { TrashItem } from "@/lib/types";
import { useInstances } from "@/stores/instances";
import { tx } from "@/lib/i18n";

/** Silinen paketler 30 gün burada bekler; geri alınabilir ya da kalıcı silinebilir. */
export function TrashModal({ onClose }: { onClose: () => void }) {
  const refresh = useInstances((s) => s.refresh);
  const [items, setItems] = useState<TrashItem[] | null>(null);
  const [busy, setBusy] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  const load = useCallback(async () => {
    try {
      setItems(await api.listTrash());
    } catch (e) {
      setError(errorText(e));
      setItems([]);
    }
  }, []);
  useEffect(() => { void load(); }, [load]);

  const run = async (key: string, fn: () => Promise<unknown>) => {
    setBusy(key);
    setError(null);
    try {
      await fn();
      await load();
      await refresh();
    } catch (e) {
      setError(errorText(e));
    } finally {
      setBusy(null);
    }
  };

  const purge = async (it: TrashItem) => {
    if (await askConfirm(tx("\"{0}\" kalıcı olarak silinsin mi? Bu geri alınamaz.", it.name), { confirmLabel: tx("Kalıcı sil") })) {
      await run(it.key, () => api.purgeTrash(it.key));
    }
  };
  const empty = async () => {
    if (await askConfirm(tx("Çöp Kutusu'ndaki {0} paket kalıcı olarak silinsin mi? Bu geri alınamaz.", items?.length ?? 0), { confirmLabel: tx("Kalıcı sil") })) {
      await run("*", () => api.purgeTrash(null));
    }
  };

  return (
    <Modal open title={tx("Çöp Kutusu")} onClose={onClose} width={560}>
      <div className="feat">
        <p className="feat-lead">{tx("Sildiğin paketler dünyalarıyla birlikte 30 gün burada saklanır, sonra kendiliğinden silinir.")}</p>
        {error && <p className="feat-error">{error}</p>}
        {!items ? (
          <p className="muted"><Loader2 size={14} className="spin" /> {tx("Yükleniyor…")}</p>
        ) : items.length === 0 ? (
          <p className="muted">{tx("Çöp Kutusu boş.")}</p>
        ) : (
          <>
            <ul className="trash-list">
              {items.map((it) => (
                <li key={it.key}>
                  <span className="trash-text">
                    <strong className="truncate">{it.name}</strong>
                    <span className="truncate muted small">
                      {[LOADER_LABEL[it.loader.toLowerCase() as keyof typeof LOADER_LABEL] ?? it.loader, it.mcVersion].filter(Boolean).join(" ")} · {formatBytes(it.size)} · {it.daysLeft > 0 ? tx("{0} gün sonra silinir", it.daysLeft) : tx("Bugün silinecek")}
                    </span>
                  </span>
                  <button className="btn btn-ghost btn-sm" disabled={busy !== null} onClick={() => void run(it.key, () => api.restoreTrash(it.key))}>
                    {busy === it.key ? <Loader2 size={14} className="spin" /> : <RotateCcw size={14} />} {tx("Geri al")}
                  </button>
                  <button className="icon-btn danger" disabled={busy !== null} title={tx("Kalıcı sil")} aria-label={tx("Kalıcı sil")} onClick={() => void purge(it)}><Trash2 size={15} /></button>
                </li>
              ))}
            </ul>
            <div className="feat-row" style={{ justifyContent: "flex-end" }}>
              <button className="btn btn-danger-ghost btn-sm" disabled={busy !== null} onClick={() => void empty()}><Trash2 size={14} /> {tx("Çöp Kutusu'nu boşalt")}</button>
            </div>
          </>
        )}
      </div>
    </Modal>
  );
}
