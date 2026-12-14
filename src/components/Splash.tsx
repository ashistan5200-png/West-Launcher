import { useEffect } from "react";
import { AnimatePresence, motion } from "framer-motion";
import { useOnboarding } from "@/stores/onboarding";
import { useSettings } from "@/stores/settings";
import { tx } from "@/lib/i18n";
import { Logo } from "./Logo";

/** Hızlı başlayıp güçlü yavaşlayan eğri: logo yerine "oturur". */
const SETTLE = [0.12, 0.85, 0.16, 1] as const;
const DURATION_MS = 2300;

/**
 * Açılış: gün batımı karosu aşağıdan yükselip yerine oturur, ardından "West Client"
 * yazısı belirir ve ekran yumuşakça arayüze geçer. Tıklayınca atlanır.
 */
export function Splash() {
  const { splashDone, finishSplash } = useOnboarding();
  const reduce = useSettings((s) => s.settings.theme.reduceMotion);

  useEffect(() => {
    const t = window.setTimeout(finishSplash, reduce ? 500 : DURATION_MS);
    return () => window.clearTimeout(t);
  }, [finishSplash, reduce]);

  return (
    <AnimatePresence>
      {!splashDone && (
        <motion.div
          className="splash"
          onClick={finishSplash}
          exit={{ opacity: 0, scale: 1.015 }}
          transition={{ duration: 0.45, ease: [0.4, 0, 0.2, 1] }}
          aria-label={tx("West Client açılıyor")}
        >
          <motion.div
            className="splash-mark"
            initial={{ opacity: 0, y: 18, scale: 0.88 }}
            animate={{ opacity: 1, y: 0, scale: 1 }}
            transition={{ duration: reduce ? 0 : 0.9, ease: SETTLE }}
          >
            <Logo size={112} />
          </motion.div>
          <div className="splash-title-row">
            <motion.h1
              className="splash-title"
              initial={{ opacity: 0, y: 8, letterSpacing: "0.18em" }}
              animate={{ opacity: 1, y: 0, letterSpacing: "0.04em" }}
              transition={{ duration: 0.9, delay: reduce ? 0 : 1.1, ease: [0.22, 1, 0.36, 1] }}
            >
              {tx("West Client")}
            </motion.h1>
          </div>
          <motion.span className="splash-sub" initial={{ opacity: 0 }} animate={{ opacity: 1 }} transition={{ duration: 0.6, delay: reduce ? 0 : 1.5 }}>
            {tx("Minecraft, kendi tarzında.")}
          </motion.span>
        </motion.div>
      )}
    </AnimatePresence>
  );
}
