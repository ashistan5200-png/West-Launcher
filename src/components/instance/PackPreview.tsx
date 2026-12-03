import { useEffect, useState } from "react";
import { ChevronLeft, ChevronRight, ImageOff, Loader2 } from "lucide-react";
import { Modal } from "@/components/Modal";
import { api } from "@/lib/ipc";
import { tx } from "@/lib/i18n";
import type { ContentFile, ProjectDetail } from "@/lib/types";

type Shot = ProjectDetail["gallery"][number];

/** Bir paketin Modrinth galerisi: büyük görsel + oklar */
function Pane({ item }: { item: ContentFile }) {
  const [shots, setShots] = useState<Shot[] | null>(null);
  const [i, setI] = useState(0);
  useEffect(() => {
    setShots(null); setI(0);
    if (!item.projectId || item.source !== "modrinth") return setShots([]);
    api.contentProject(item.projectId)
      .then((p) => setShots([...p.gallery].sort((a, b) => Number(b.featured) - Number(a.featured))))
      .catch(() => setShots([]));
  }, [item.projectId, item.source]);
  const go = (d: number) => shots && shots.length && setI((x) => (x + d + shots.length) % shots.length);
  const s = shots?.[i];
  return (
    <div className="pp-pane">
      <div className="pp-title"><strong className="truncate">{item.title}</strong>{shots && shots.length > 1 && <span className="muted tiny">{i + 1}/{shots.length}</span>}</div>
      <div className="pp-img">
        {shots === null ? <Loader2 className="spin" size={18} /> : s ? (
          <>
            <img src={s.raw_url || s.url} alt={s.title ?? ""} referrerPolicy="no-referrer" />
            {shots.length > 1 && <>
              <button className="pp-nav left" onClick={() => go(-1)} aria-label={tx("Önceki")}><ChevronLeft size={18} /></button>
              <button className="pp-nav right" onClick={() => go(1)} aria-label={tx("Sonraki")}><ChevronRight size={18} /></button>
            </>}
          </>
        ) : (
          <span className="muted small pp-empty"><ImageOff size={18} /> {tx("Bu paketin önizleme görseli yok.")}</span>
        )}
      </div>
      {s?.title && <p className="muted tiny truncate">{s.title}</p>}
    </div>
  );
}

/** Doku paketi / shader önizlemesi; iki paket seçiliyse yan yana karşılaştırma */
export function PackPreview({ items, onClose }: { items: ContentFile[]; onClose: () => void }) {
  const two = items.length === 2;
  return (
    <Modal open={items.length > 0} onClose={onClose} width={two ? 1180 : 820}
      title={two ? tx("Karşılaştır: {0} · {1}", items[0].title, items[1].title) : items[0] ? tx("Önizleme: {0}", items[0].title) : ""}>
      <div className={two ? "pp-grid two" : "pp-grid"}>
        {items.slice(0, 2).map((it) => <Pane key={it.id} item={it} />)}
      </div>
      <p className="muted tiny">{tx("Görseller paketin Modrinth sayfasından gelir.")}</p>
    </Modal>
  );
}
