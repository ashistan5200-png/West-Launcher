import { useEffect, useMemo, useState } from "react";
import clsx from "clsx";
import { Check, Copy, Plus, RefreshCw, Search, Server, Users, Wifi, WifiOff } from "lucide-react";
import { api, isTauri } from "@/lib/ipc";
import { ServerPrepModal } from "@/components/features/ServerPrepModal";
import { tx } from "@/lib/i18n";
import type { ListedServer, ServerProbe } from "@/lib/types";

type Region = "all" | "tr" | "global";
type Status = { probe?: ServerProbe; down?: boolean };

/** Aynı anda en fazla 4 sunucu yoklanır */
async function probeAll(list: ListedServer[], onOne: (addr: string, s: Status) => void) {
  let i = 0;
  const worker = async () => {
    while (i < list.length) {
      const s = list[i++];
      try {
        onOne(s.address, { probe: await api.serverProbe(s.address) });
      } catch {
        onOne(s.address, { down: true });
      }
    }
  };
  await Promise.all(Array.from({ length: Math.min(4, list.length) }, worker));
}

const pingTone = (ms: number) => (ms < 80 ? "good" : ms < 180 ? "ok" : "bad");

/** Sunucu keşfet: popüler Türk ve dünya sunucuları; canlı oyuncu sayısı, sürüm ve gecikme */
export function ServersPage() {
  const [list, setList] = useState<ListedServer[] | null>(null);
  const [status, setStatus] = useState<Record<string, Status>>({});
  const [region, setRegion] = useState<Region>("all");
  const [query, setQuery] = useState("");
  const [prep, setPrep] = useState<string | null>(null);
  const [copied, setCopied] = useState<string | null>(null);

  const refresh = async (servers: ListedServer[]) => {
    setStatus({});
    await probeAll(servers, (addr, s) => setStatus((old) => ({ ...old, [addr]: s })));
  };
  useEffect(() => {
    if (!isTauri()) return;
    void api.serverList().then((l) => {
      setList(l);
      void refresh(l);
    });
  }, []);

  const shown = useMemo(() => {
    const q = query.trim().toLocaleLowerCase("tr");
    const rows = (list ?? []).filter((s) => (region === "all" || s.region === region) && (!q || `${s.name} ${s.address} ${s.tags.join(" ")}`.toLocaleLowerCase("tr").includes(q)));
    // Açık olanlar önce, kalabalıktan aza
    return rows.sort((a, b) => (status[b.address]?.probe?.online ?? -1) - (status[a.address]?.probe?.online ?? -1));
  }, [list, region, query, status]);

  const count = (r: Region) => (list ?? []).filter((s) => r === "all" || s.region === r).length;

  return (
    <div className="srv">
      <header className="rota-page-head">
        <div>
          <h1>{tx("Sunucular")}</h1>
          <span className="muted small">{tx("Popüler sunucular; oyuncu sayısı, sürüm ve gecikme canlı. \"Hazırla ve oyna\" doğru sürümü ve gereken modları kurar.")}</span>
        </div>
        <div className="rota-actions">
          <button className="btn btn-ghost btn-sm" disabled={!list} onClick={() => list && void refresh(list)}><RefreshCw size={15} /> {tx("Yenile")}</button>
          <button className="btn btn-primary btn-sm" onClick={() => setPrep("")}><Plus size={15} /> {tx("Adresle bağlan")}</button>
        </div>
      </header>

      <div className="rota-toolbar">
        <label className="rota-search grow">
          <Search size={14} />
          <input placeholder={tx("Sunucu, adres ya da tür ara")} value={query} onChange={(e) => setQuery(e.target.value)} />
        </label>
        <div className="rota-seg" role="group" aria-label={tx("Bölge")}>
          {(["all", "tr", "global"] as Region[]).map((r) => (
            <button key={r} className={clsx(region === r && "active")} aria-pressed={region === r} onClick={() => setRegion(r)}>
              {r === "all" ? tx("Tümü") : r === "tr" ? tx("Türkiye") : tx("Dünya")} <span className="srv-n">{count(r)}</span>
            </button>
          ))}
        </div>
      </div>

      <div className="srv-grid">
        {shown.map((s) => {
          const st = status[s.address];
          const p = st?.probe;
          return (
            <article className={clsx("srv-card", st?.down && "down")} key={s.address}>
              <div className="srv-top">
                {p?.favicon ? <img className="srv-icon" src={p.favicon} alt="" /> : <div className="srv-icon ph"><Server size={18} /></div>}
                <div className="srv-title">
                  <strong>{s.name}</strong>
                  <span className="srv-addr">{s.address}</span>
                </div>
                {s.region === "tr" && <span className="srv-flag" title={tx("Türk sunucusu")}>TR</span>}
              </div>
              <p className="srv-desc">{p?.motd?.trim() ? p.motd.split("\n")[0] : s.desc}</p>
              <div className="srv-meta">
                {p ? (
                  <>
                    <span className="srv-online"><Users size={13} /> {p.online.toLocaleString("tr")}{p.max > 0 ? ` / ${p.max.toLocaleString("tr")}` : ""}</span>
                    <span className={clsx("srv-ping", pingTone(p.pingMs))}><Wifi size={13} /> {p.pingMs} ms</span>
                    <span>{p.mcVersion ?? p.versionName}</span>
                  </>
                ) : st?.down ? (
                  <span className="srv-off"><WifiOff size={13} /> {tx("Şu an yanıt vermiyor")}</span>
                ) : (
                  <span className="srv-wait">{tx("Yoklanıyor…")}</span>
                )}
              </div>
              <div className="srv-tags">{s.tags.slice(0, 3).map((t) => <span key={t}>{t}</span>)}</div>
              <div className="srv-actions">
                <button className="btn btn-ghost btn-sm grow" onClick={() => setPrep(s.address)}>{tx("Hazırla ve oyna")}</button>
                <button className="icon-btn" title={copied === s.address ? tx("Kopyalandı") : tx("Adresi kopyala")} onClick={() => void navigator.clipboard.writeText(s.address).then(() => { setCopied(s.address); setTimeout(() => setCopied(null), 1500); })}>{copied === s.address ? <Check size={15} /> : <Copy size={15} />}</button>
              </div>
            </article>
          );
        })}
      </div>
      {list && shown.length === 0 && <div className="rota-empty-box">{tx("Aramana uyan sunucu yok.")}</div>}
      <p className="feat-note srv-foot">{tx("Liste westclient.app üzerinden güncellenir. CraftRise gibi kendi launcher'ını isteyen sunucular burada yok.")}</p>
      {prep !== null && <ServerPrepModal initialAddress={prep || undefined} onClose={() => setPrep(null)} />}
    </div>
  );
}
