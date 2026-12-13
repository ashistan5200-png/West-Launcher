import { Component, useState, type ErrorInfo, type ReactNode } from "react";
import { useNavigate } from "react-router-dom";
import { getVersion } from "@tauri-apps/api/app";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { Check, Copy, House, RotateCcw, X } from "lucide-react";
import { AshiHead } from "@/components/AshiHead";
import { describeError, reportError } from "@/lib/report";
import { isTauri } from "@/lib/ipc";
import { tx } from "@/lib/i18n";
import { useInstances } from "@/stores/instances";

type FallbackProps = { error: Error; stack?: string; reset: () => void };
type Props = {
  /** Günlükte hatanın nerede çıktığını söyler */
  name: string;
  children: ReactNode;
  /** Değişince hata unutulur ve içerik yeniden denenir (ör. sayfa değişimi) */
  resetKey?: unknown;
  /** Verilmezse bileşen sessizce kaybolur */
  fallback?: (p: FallbackProps) => ReactNode;
  /** Sessiz sınırda kullanıcıya kısa bir uyarı gösterilsin mi */
  notice?: boolean;
  /** Hata yakalanınca çalışır (ör. açık bir katmanı kapatmak için) */
  onCatch?: () => void;
};
type State = { error: Error | null; stack?: string; key: unknown };

/**
 * Bir bileşen ağacındaki çökme bütün launcher'ı karartmasın: hata yakalanır, günlüğe yazılır,
 * yerine kurtarma ekranı (ya da hiçbir şey) çizilir.
 */
export class Boundary extends Component<Props, State> {
  state: State = { error: null, key: this.props.resetKey };

  static getDerivedStateFromError(error: unknown): Partial<State> {
    return { error: error instanceof Error ? error : new Error(String(error)) };
  }

  static getDerivedStateFromProps(p: Props, s: State): Partial<State> | null {
    return Object.is(p.resetKey, s.key) ? null : { error: null, stack: undefined, key: p.resetKey };
  }

  componentDidCatch(error: Error, info: ErrorInfo) {
    const stack = info.componentStack ?? undefined;
    this.setState({ stack });
    reportError(this.props.name, error, stack);
    try {
      this.props.onCatch?.();
    } catch {
      /* geri çağrı da çökerse sınır bozulmasın */
    }
    if (this.props.notice) useInstances.setState({ error: tx("Bir pencere açılırken sorun çıktı. Tekrar dene; sürerse launcher'ı yeniden başlat.") });
  }

  reset = () => this.setState({ error: null, stack: undefined });

  render() {
    const { error, stack } = this.state;
    if (!error) return this.props.children;
    return this.props.fallback ? this.props.fallback({ error, stack, reset: this.reset }) : null;
  }
}

/** Süs ve yardımcı katmanlar için: çökerse yalnızca kendisi kaybolur */
export function Quiet({ name, children, resetKey, notice, onCatch }: { name: string; children: ReactNode; resetKey?: unknown; notice?: boolean; onCatch?: () => void }) {
  return (
    <Boundary name={name} resetKey={resetKey} notice={notice} onCatch={onCatch}>
      {children}
    </Boundary>
  );
}

let versionP: Promise<string> | null = null;
const appVersion = () => (versionP ??= isTauri() ? getVersion().catch(() => "?") : Promise.resolve("dev"));

async function detailText(error: Error, stack?: string) {
  return `West Client ${await appVersion()} · ${location.hash || "#/"}\n${describeError(error, stack)}`;
}

function useCopyDetail(error: Error, stack?: string) {
  const [copied, setCopied] = useState(false);
  const copy = async () => {
    try {
      await navigator.clipboard.writeText(await detailText(error, stack));
      setCopied(true);
      setTimeout(() => setCopied(false), 1600);
    } catch {
      /* pano yoksa ayrıntı aşağıda zaten görünüyor */
    }
  };
  return { copied, copy };
}

function Detail({ error }: { error: Error }) {
  return (
    <details className="crash-detail">
      <summary>{tx("Teknik ayrıntı")}</summary>
      <pre>{`${error.name}: ${error.message}`}</pre>
    </details>
  );
}

/** Sayfa çökünce: launcher'ın geri kalanı çalışmaya devam eder */
export function PageCrash({ error, stack, reset }: FallbackProps) {
  const navigate = useNavigate();
  const { copied, copy } = useCopyDetail(error, stack);
  const [tries, setTries] = useState(0);
  const atHome = location.hash === "" || location.hash === "#/" || location.hash === "#";
  const retry = () => {
    // İkinci denemede de çöküyorsa arayüzü baştan yüklemek daha iyi sonuç verir
    if (tries >= 1) location.reload();
    else {
      setTries((n) => n + 1);
      reset();
    }
  };
  return (
    <div className="crash" role="alert">
      <AshiHead size={40} className="crash-ashi" />
      <h2>{tx("Bu sayfa açılamadı")}</h2>
      <p>{tx("Launcher'ın geri kalanı çalışıyor. Sayfayı yeniden deneyebilir ya da ana sayfaya dönebilirsin; sorun sürerse ayrıntıyı kopyalayıp bize gönder.")}</p>
      <div className="crash-actions">
        <button className="btn btn-primary" onClick={retry}>
          <RotateCcw size={15} /> {tries >= 1 ? tx("Arayüzü yeniden yükle") : tx("Yeniden dene")}
        </button>
        {!atHome && (
          <button className="btn btn-ghost" onClick={() => navigate("/")}>
            <House size={15} /> {tx("Ana sayfa")}
          </button>
        )}
        <button className="btn btn-ghost" onClick={() => void copy()}>
          {copied ? <Check size={15} /> : <Copy size={15} />} {copied ? tx("Kopyalandı") : tx("Ayrıntıyı kopyala")}
        </button>
      </div>
      <Detail error={error} />
    </div>
  );
}

/** Kenar çubuğu, başlık çubuğu gibi iskelet parçaları çökerse: tam ekran kurtarma */
export function AppCrash({ error, stack }: FallbackProps) {
  const { copied, copy } = useCopyDetail(error, stack);
  return (
    <div className="crash-app" data-tauri-drag-region>
      {isTauri() && (
        <button className="icon-btn crash-close" aria-label={tx("Kapat")} title={tx("Kapat")} onClick={() => void getCurrentWindow().close()}>
          <X size={16} />
        </button>
      )}
      <div className="crash" role="alert">
        <AshiHead size={40} className="crash-ashi" />
        <h2>{tx("Arayüz bir sorunla karşılaştı")}</h2>
        <p>{tx("Oyunların ve dosyaların güvende; yalnızca launcher penceresi takıldı. Arayüzü yeniden yüklemek çoğu zaman yeter.")}</p>
        <div className="crash-actions">
          <button className="btn btn-primary" onClick={() => location.reload()}>
            <RotateCcw size={15} /> {tx("Arayüzü yeniden yükle")}
          </button>
          <button className="btn btn-ghost" onClick={() => void copy()}>
            {copied ? <Check size={15} /> : <Copy size={15} />} {copied ? tx("Kopyalandı") : tx("Ayrıntıyı kopyala")}
          </button>
        </div>
        <Detail error={error} />
      </div>
    </div>
  );
}
