import { useEffect, useState } from "react";
import { useNavigate } from "react-router-dom";
import clsx from "clsx";
import { useShallow } from "zustand/react/shallow";
import { Loader2 } from "lucide-react";
import { useInstances } from "@/stores/instances";
import { clock, phaseOf, phaseText, useLaunchPhase, type LaunchPhase } from "@/lib/launchPhase";
import { tx } from "@/lib/i18n";

/** Oyun sürerken saniyede bir yeniden çiz (süre sayacı) */
function useTicking(on: boolean) {
  const [, tick] = useState(0);
  useEffect(() => {
    if (!on) return;
    const t = window.setInterval(() => tick((n) => n + 1), 1000);
    return () => window.clearInterval(t);
  }, [on]);
}

/** İlerleme çubuğu: oranı bilinmiyorsa kayan şerit */
function Bar({ frac }: { frac: number | null }) {
  return (
    <span className={clsx("ls-bar", frac === null && "indet")} aria-hidden>
      <i style={frac === null ? undefined : { transform: `scaleX(${Math.max(0.02, frac)})` }} />
    </span>
  );
}

const RANK: Record<LaunchPhase["kind"], number> = { prepare: 0, boot: 1, playing: 2 };

/** Başlık çubuğu: hazırlanan, açılan ya da oynanan instance (en çok ilgi isteyen önde) */
export function LaunchPill() {
  const navigate = useNavigate();
  const pick = useInstances(
    useShallow((s) => {
      const ids = Array.from(new Set([...Object.keys(s.launching), ...Object.keys(s.running)]));
      let id: string | null = null;
      let rank = 9;
      for (const x of ids) {
        const ph = phaseOf(x, s);
        if (ph && RANK[ph.kind] < rank) {
          rank = RANK[ph.kind];
          id = x;
        }
      }
      return { id, count: ids.length };
    }),
  );
  const ph = useLaunchPhase(pick.id);
  const inst = useInstances((s) => (pick.id ? s.instances.find((i) => i.id === pick.id) : undefined));
  useTicking(ph?.kind === "playing" && ph.since > 0);
  if (!pick.id || !ph) return null;
  const name = inst?.name ?? tx("Oyun");
  const state = phaseText(ph);
  return (
    <button
      className={clsx("tb-run", ph.kind)}
      onClick={() => navigate(`/instance/${pick.id}`)}
      title={ph.kind === "playing" ? tx("{0} açık · instance'a git", name) : `${name} · ${state}`}
    >
      {ph.kind === "playing" ? <span className="tb-run-dot" /> : <Loader2 size={13} className="spin" />}
      <span className="tb-run-name">{name}</span>
      <span className="tb-run-state">{state}</span>
      {pick.count > 1 && <span className="tb-more">+{pick.count - 1}</span>}
      {ph.kind !== "playing" && <Bar frac={ph.kind === "prepare" ? ph.frac : null} />}
    </button>
  );
}

/** Instance başlığı ve ana sayfa için tek satırlık açılış/oyun durumu; boştayken hiçbir şey çizmez */
export function LaunchLine({ id, className }: { id: string; className?: string }) {
  const ph = useLaunchPhase(id);
  useTicking(ph?.kind === "playing" && ph.since > 0);
  if (!ph) return null;
  return (
    <div className={clsx("launch-line", ph.kind, className)} role="status" aria-live="polite">
      {ph.kind === "playing" ? <span className="tb-run-dot" /> : <Loader2 size={14} className="spin" />}
      {ph.kind === "prepare" && (
        <>
          <span className="ll-main">{ph.label}</span>
          {ph.detail && <span className="ll-sub">{ph.detail}</span>}
        </>
      )}
      {ph.kind === "boot" && (
        <>
          <span className="ll-main">{tx("Oyun açılıyor")}</span>
          <span className="ll-sub">{ph.mods ? tx("{0} mod yükleniyor", ph.mods) : tx("Minecraft başlatılıyor")}</span>
        </>
      )}
      {ph.kind === "playing" && (
        <>
          <span className="ll-main">{tx("Oyunda")}</span>
          {ph.since > 0 && <span className="ll-sub ll-clock">{clock((Date.now() - ph.since) / 1000)}</span>}
        </>
      )}
      {ph.kind !== "playing" && <Bar frac={ph.kind === "prepare" ? ph.frac : null} />}
    </div>
  );
}
