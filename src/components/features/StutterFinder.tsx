import { useEffect, useState } from "react";
import { Check, Loader2, Search } from "lucide-react";
import { Modal } from "@/components/Modal";
import { api } from "@/lib/ipc";
import { errorText } from "@/lib/format";
import type { Instance, StutterReport } from "@/lib/types";
import { tx } from "@/lib/i18n";
import { FpsPackModal } from "./FpsPackModal";

/** Takılma Bulucu: FPS düşüşlerinin olası nedenlerini sıralar, uygun olanlara tek tıkla düzeltme önerir. */
export function StutterFinder({ instance, onClose }: { instance: Instance; onClose: () => void }) {
  const [rep, setRep] = useState<StutterReport | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState<string | null>(null);
  const [done, setDone] = useState<Set<string>>(new Set());
  const [fps, setFps] = useState(false);

  useEffect(() => {
    api.diagnoseStutter(instance.id).then(setRep).catch((e) => setError(errorText(e)));
  }, [instance.id]);

  const fix = async (key: string, kind: string) => {
    if (kind === "fps-pack") { setFps(true); return; }
    setBusy(key);
    setError(null);
    try {
      await api.applyStutterFix(instance.id, kind);
      setDone((d) => new Set(d).add(key));
    } catch (e) {
      setError(errorText(e));
    } finally {
      setBusy(null);
    }
  };

  return (
    <Modal open title={tx("Takılma Bulucu")} onClose={onClose} width={560}>
      <div className="feat">
        {error && <p className="feat-error">{error}</p>}
        {!rep && !error && <p className="feat-lead"><Loader2 size={14} className="spin" /> {tx("Ölçümler inceleniyor…")}</p>}
        {rep && <p className="feat-lead">{rep.summary}</p>}
        {rep && rep.causes.length > 0 && (
          <ul className="feat-list">
            {rep.causes.map((c) => (
              <li key={c.kind} className="feat-item">
                <span className="grow">
                  <strong>{c.title} <small>({c.confidence === "high" ? tx("güçlü kanıt") : tx("kesin değil")})</small></strong>
                  <span>{c.detail}</span>
                  {c.evidence.map((e) => <span key={e}><Search size={11} /> {e}</span>)}
                </span>
                {c.fix && (
                  <button className="btn btn-primary btn-sm" disabled={busy !== null || done.has(c.kind)} onClick={() => void fix(c.kind, c.fix!.kind)}>
                    {done.has(c.kind) ? <><Check size={13} /> {tx("Uygulandı")}</> : busy === c.kind ? <Loader2 size={13} className="spin" /> : c.fix.label}
                  </button>
                )}
              </li>
            ))}
          </ul>
        )}
        {done.size > 0 && <p className="feat-done"><Check size={15} /> {tx("Değişiklik kaydedildi. Oyunu yeniden başlatınca etkili olur.")}</p>}
      </div>
      {fps && <FpsPackModal instance={instance} onClose={() => setFps(false)} />}
    </Modal>
  );
}
