import { useEffect, useState } from "react";
import { AnimatePresence, motion } from "framer-motion";
import { Loader2 } from "lucide-react";
import { useInstances } from "@/stores/instances";
import { STAGE_LABEL } from "@/lib/format";
import { tx } from "@/lib/i18n";

/** Bu kadar süredir haber gelmeyen iş takılmış sayılır, kartı kaybolur */
const STALE_MS = 180_000;

export function ProgressDock() {
  const progress = useInstances((s) => s.progress);
  const instances = useInstances((s) => s.instances);
  // Oyun açılırken ilerleme zaten başlık çubuğunda ve instance'ın üstünde gösterilir; ikinci kart çıkmasın
  const launching = useInstances((s) => s.launching);
  // Takılı kartları ayıklamak için ara sıra yeniden çiz
  const [now, setNow] = useState(() => Date.now());
  const busy = Object.keys(progress).length > 0;
  useEffect(() => {
    if (!busy) return;
    const id = window.setInterval(() => setNow(Date.now()), 10_000);
    return () => window.clearInterval(id);
  }, [busy]);
  // "done" gelmese bile %100'e ulaşan iş kart olarak kalmasın
  const items = Object.values(progress).filter(
    (p) => p.stage !== "done" && !launching[p.task] && !(p.total > 0 && p.current >= p.total && p.stage === "java") && Math.max(now, Date.now()) - p.at < STALE_MS,
  );
  const label = (task: string) => {
    if (task.startsWith("java-")) return tx("Java {0}", task.slice(5));
    if (task.startsWith("pack-")) return tx("Modpack");
    if (task.startsWith("import-")) return task.slice(7);
    const id = task.startsWith("update:") ? task.slice(7) : task;
    return instances.find((i) => i.id === id)?.name ?? id;
  };

  return (
    <AnimatePresence>
        {items.map((p) => {
          const pct = p.total ? Math.min(100, (p.current / p.total) * 100) : 0;
          const name = label(p.task);
          return (
            <motion.div
              key={p.task}
              className="progress-card"
              initial={{ opacity: 0, y: 12, scale: 0.98 }}
              animate={{ opacity: 1, y: 0, scale: 1 }}
              exit={{ opacity: 0, y: 8 }}
            >
              <div className="progress-head">
                <Loader2 size={14} className="spin" />
                <strong>{name}</strong>
                <span className="muted">{STAGE_LABEL[p.stage] ?? p.stage}</span>
                <span className="progress-count">
                  {p.total > 1 ? `${p.current}/${p.total}` : ""}
                </span>
              </div>
              <div className="progress-bar">
                <div style={{ width: `${pct}%` }} />
              </div>
            </motion.div>
          );
        })}
    </AnimatePresence>
  );
}
