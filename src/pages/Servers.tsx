import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { useSearchParams } from "react-router-dom";
import clsx from "clsx";
import { Check, Copy, Plus, RefreshCw, Search, Server, Users, Wifi, WifiOff } from "lucide-react";
import { api, isTauri } from "@/lib/ipc";
import { ServerPrepModal } from "@/components/features/ServerPrepModal";
import { EmptyState } from "@/components/ui/EmptyState";
import { Sk } from "@/components/ui/Skeleton";
import { tx } from "@/lib/i18n";
import type { ListedServer, ServerProbe } from "@/lib/types";

type Region = "all" | "tr" | "global";
type Status = { probe?: ServerProbe; down?: boolean };

/** Aynı anda en fazla 4 sunucu yoklanır; `alive` false olunca (yenile/ayrıl) kalanlar bırakılır */
async function probeAll(list: ListedServer[], onOne: (addr: string, s: Status) => void, alive: () => boolean) {
  let i = 0;
  const worker = async () => {
    while (i < list.length && alive()) {
      const s = list[i++];
      try {
        const probe = await api.serverProbe(s.address);
        if (alive()) onOne(s.address, probe ? { probe } : { down: true });
      } catch {
        if (alive()) onOne(s.address, { down: true });
      }
    }
  };
  await Promise.all(Array.from({ length: Math.min(4, list.length) }, worker));
}

const pingTone = (ms: number) => (ms < 80 ? "good" : ms < 180 ? "ok" : "bad");
const SKELETONS = Array.from({ length: 6 }, (_, i) => i);

/** Sunucu keşfet: popüler Türk ve dünya sunucuları; canlı oyuncu sayısı, sürüm ve gecikme */
export function ServersPage() {
  /** null: liste yükleniyor */
  const [list, setList] = useState<ListedServer[] | null>(null);
  const [failed, setFailed] = useState(false);
  const [status, setStatus] = useState<Record<string, Status>>({});
  const [params, setParams] = useSearchParams();
  const [region, setRegion] = useState<Region>("all");
  const [query, setQuery] = useState(params.get("q") ?? "");
  // ?connect=1 (komut paleti): "Adresle bağlan" penceresi açık gelsin
  const [prep, setPrep] = useState<string | null>(params.get("connect") === "1" ? "" : null);
  // Sayfa açıkken de çalışsın (palet aynı sayfaya yeni parametreyle gelebilir)
  const qParam = params.get("q"), connectParam = params.get("connect");
  useEffect(() => {
    if (qParam === null && connectParam === null) return;
    if (qParam !== null) setQuery(qParam);
    if (connectParam === "1") setPrep("");
    setParams({}, { replace: true });
  }, [qParam, connectParam]); // eslint-disable-line react-hooks/exhaustive-deps
  const [copied, setCopied] = useState<string | null>(null);
  /** Her yenilemede artar; eski yoklamaların sonuçları yeni listeye karışmaz */
  const gen = useRef(0);

  const probe = useCallback((servers: ListedServer[]) => {
    const mine = ++gen.current;
    setStatus({});
    void probeAll(servers, (addr, s) => setStatus((old) => ({ ...old, [addr]: s })), () => gen.current === mine);
  }, []);

  const load = useCallback(() => {
    setFailed(false);
    setList(null);
    if (!isTauri()) {
      setList([]);
      return;
    }
    const mine = ++gen.current;
    api
      .serverList()
      .then((l) => {
        if (gen.current !== mine) return;
        const rows = Array.isArray(l) ? l.filter((s) => s && typeof s.address === "string") : [];
        setList(rows);
        probe(rows);
      })
      .catch(() => {
        if (gen.current !== mine) return;
        setList([]);
        setFailed(true);
      });
  }, [probe]);

  useEffect(() => {
    load();
    return () => {
      gen.current++;
    };
  }, [load]);

  useEffect(() => {
    if (!copied) return;
    const t = setTimeout(() => setCopied(null), 1500);
    return () => clearTimeout(t);
  }, [copied]);

  const shown = useMemo(() => {
    const q = query.trim().toLocaleLowerCase("tr");
    const rows = (list ?? []).filter((s) => (region === "all" || s.region === region) && (!q || `${s.name} ${s.address} ${(s.tags ?? []).join(" ")}`.toLocaleLowerCase("tr").includes(q)));
    // Açık olanlar önce, kalabalıktan aza
    return rows.sort((a, b) => (status[b.address]?.probe?.online ?? -1) - (status[a.address]?.probe?.online ?? -1));
  }, [list, region, query, status]);

  const count = (r: Region) => (list ?? []).filter((s) => r === "all" || s.region === r).length;
  const copy = (address: string) => {
    void navigator.clipboard
      .writeText(address)
      .then(() => setCopied(address))
      .catch(() => {});
  };

  return (
    <div className="srv">
      <header className="rota-page-head">
        <div>
          <h1>{tx("Sunucular")}</h1>
          <span className="muted small">{tx("Popüler sunucular; oyuncu sayısı, sürüm ve gecikme canlı. \"Hazırla ve oyna\" doğru sürümü ve gereken modları kurar.")}</span>
        </div>
        <div className="rota-actions">
          <button className="btn btn-ghost btn-sm" disabled={!list || list.length === 0} onClick={() => list && probe(list)}><RefreshCw size={15} /> {tx("Yenile")}</button>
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
              {r === "all" ? tx("Tümü") : r === "tr" ? tx("Türkiye") : tx("Dünya")} <span className="srv-n">{list ? count(r) : "·"}</span>
            </button>
          ))}
        </div>
      </div>

      {failed ? (
        <EmptyState
          error
          icon={<WifiOff size={22} />}
          title={tx("Sunucu listesi alınamadı")}
          action={<button className="btn btn-ghost btn-sm" onClick={load}><RefreshCw size={14} /> {tx("Tekrar dene")}</button>}
        >
          {tx("İnternet bağlantını kontrol edip tekrar dene. Bir adresin varsa \"Adresle bağlan\" yine çalışır.")}
        </EmptyState>
      ) : (
        <div className="srv-grid" aria-busy={list === null}>
          {list === null
            ? SKELETONS.map((i) => (
                <div className="srv-card skel" key={i} aria-hidden>
                  <div className="srv-top">
                    <Sk className="sk-icon" />
                    <div className="srv-title"><Sk className="sk-line w60" /><Sk className="sk-line w40" /></div>
                  </div>
                  <Sk className="sk-line" />
                  <Sk className="sk-line w80" />
                  <Sk className="sk-btn" />
                </div>
              ))
            : shown.map((s) => {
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
                    <div className="srv-tags">{(s.tags ?? []).slice(0, 3).map((t) => <span key={t}>{t}</span>)}</div>
                    <div className="srv-actions">
                      <button className="btn btn-ghost btn-sm grow" onClick={() => setPrep(s.address)}>{tx("Hazırla ve oyna")}</button>
                      <button className="icon-btn" title={copied === s.address ? tx("Kopyalandı") : tx("Adresi kopyala")} aria-label={tx("Adresi kopyala")} onClick={() => copy(s.address)}>{copied === s.address ? <Check size={15} /> : <Copy size={15} />}</button>
                    </div>
                  </article>
                );
              })}
        </div>
      )}
      {list && !failed && shown.length === 0 && (
        <EmptyState icon={<Search size={22} />}>
          {list.length === 0 ? tx("Şu an gösterilecek sunucu yok.") : tx("Aramana uyan sunucu yok.")}
        </EmptyState>
      )}
      <p className="feat-note srv-foot">{tx("Liste westclient.app üzerinden güncellenir. CraftRise gibi kendi launcher'ını isteyen sunucular burada yok.")}</p>
      {prep !== null && <ServerPrepModal initialAddress={prep || undefined} onClose={() => setPrep(null)} />}
    </div>
  );
}
