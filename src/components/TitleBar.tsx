import { getCurrentWindow } from "@tauri-apps/api/window";
import { useNavigate } from "react-router-dom";
import { Minus, Square, X } from "lucide-react";
import { isTauri } from "@/lib/ipc";
import { useAccounts } from "@/stores/accounts";
import { useWest } from "@/stores/west";
import { useProfile } from "@/stores/profile";
import { useEffect } from "react";
import { Logo } from "./Logo";
import { UpdateButton } from "./UpdateCenter";
import { PaletteButton } from "./CommandPalette";
import { LaunchPill } from "./LaunchStatus";
import { tx } from "@/lib/i18n";

const win = () => (isTauri() ? getCurrentWindow() : null);

export function TitleBar() {
  const navigate = useNavigate();
  const account = useAccounts((s) => s.accounts.find((a) => a.active) ?? null);
  const west = useWest((s) => s.account);
  const loadWest = useWest((s) => s.load);
  useEffect(() => void loadWest(), [loadWest]);
  const me = useProfile((s) => s.me);
  const name = west ? me?.display_name || west.username : account?.username;
  const loadMe = useProfile((s) => s.loadMe);
  useEffect(() => { if (west) void loadMe(); }, [west, loadMe]);
  return (
    <header className="titlebar" data-tauri-drag-region>
      <div className="titlebar-brand" data-tauri-drag-region>
        <Logo size={26} />
        <span className="wordmark" data-tauri-drag-region>{tx("West")}<b>{tx("Client")}</b></span>
      </div>
      <div className="titlebar-mid" data-tauri-drag-region>
        <PaletteButton />
      </div>
      <div className="titlebar-actions">
        <LaunchPill />
        <UpdateButton />
        <button className="tb-account" onClick={() => navigate("/account")} title={tx("Hesabım ve profilim")}>
          {me?.avatar_url ? <img className="tb-avatar" src={me.avatar_url} alt="" /> : <span className="tb-avatar">{(name ?? "?").slice(0, 1).toUpperCase()}</span>}
          <span className="truncate">{name ?? tx("Giriş yap")}</span>
          {west ? <span className="tb-kind west">{tx("West")}</span> : account && <span className={`tb-kind ${account.kind}`}>{account.kind === "microsoft" ? "MS" : tx("Offline")}</span>}
        </button>
        <span className="tb-sep" />
        <button className="tb-btn" aria-label={tx("Küçült")} onClick={() => win()?.minimize()}>
          <Minus size={14} />
        </button>
        <button className="tb-btn" aria-label={tx("Büyüt")} onClick={() => win()?.toggleMaximize()}>
          <Square size={12} />
        </button>
        <button className="tb-btn tb-close" aria-label={tx("Kapat")} onClick={() => win()?.close()}>
          <X size={14} />
        </button>
      </div>
    </header>
  );
}
