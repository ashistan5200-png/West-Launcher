import { Suspense, lazy, useEffect, useState } from "react";
import { AnimatePresence } from "framer-motion";
import { ArrowRight, X } from "lucide-react";
import { useWrapped, wrappedSeason } from "@/stores/wrapped";
import { getLang, tx } from "@/lib/i18n";
import { api } from "@/lib/ipc";
import { MIN_TOTAL } from "./facts";
import "@/styles/wrapped.css";

const WrappedStory = lazy(() => import("./WrappedStory"));

export function WrappedHost() {
  const open = useWrapped((s) => s.open);
  return <AnimatePresence>{open && <Suspense fallback={null}><WrappedStory key="wrapped" /></Suspense>}</AnimatePresence>;
}

/** Aralık ve ocakta ana sayfadaki duyuru; izlenince ya da kapatılınca o yıl bir daha çıkmaz */
export function WrappedBanner() {
  const { seen, show, markSeen } = useWrapped();
  const year = wrappedSeason();
  const due = year !== null && seen < year;
  // Anlatacak kadar oynanmadıysa "Yılın hazır" denmez
  const [enough, setEnough] = useState(false);
  useEffect(() => {
    if (due) api.wrapped(year, getLang()).then((w) => setEnough(w.total >= MIN_TOTAL)).catch(() => {});
  }, [due, year]);
  if (!due || !enough) return null;
  return (
    <section className="wr-banner">
      <b>{year}</b>
      <span className="grow">{tx("Yılın hazır. Kaç saat oynadın, kimlerle oynadın, nasıl bir oyuncusun?")}</span>
      <button className="btn btn-primary" onClick={show}>{tx("Özetini aç")} <ArrowRight size={15} /></button>
      <button className="icon-btn" onClick={() => markSeen(year)} aria-label={tx("Kapat")}><X size={15} /></button>
    </section>
  );
}
