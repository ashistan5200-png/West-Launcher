import { NavLink, useNavigate } from "react-router-dom";
import { useEffect, useState } from "react";
import { Home, Library, Settings, Plus, Compass, Shirt, Images, Newspaper, Server, Rocket } from "lucide-react";
import clsx from "clsx";
import { useInstances } from "@/stores/instances";
import { InstanceIcon } from "./InstanceIcon";
import { tx } from "@/lib/i18n";
import { api } from "@/lib/ipc";

const NAV = [
  { to: "/", icon: Home, label: tx("Ana sayfa") },
  { to: "/library", icon: Library, label: tx("Kütüphane") },
  { to: "/browse", icon: Compass, label: tx("Keşfet") },
  { to: "/servers", icon: Server, label: tx("Sunucular") },
  { to: "/skins", icon: Shirt, label: tx("Skinler") },
  { to: "/gallery", icon: Images, label: tx("Galeri") },
  { to: "/news", icon: Newspaper, label: tx("Haberler") },
];

/** Sol gezinme: yüzen cam sütun. Sayfalar, son instance'lar, en altta Ayarlar; dar pencerede yalnızca simgeler. */
export function Sidebar() {
  const navigate = useNavigate();
  const [rust, setRust] = useState(false);
  useEffect(() => { api.rustAvailable().then(setRust).catch(() => {}); }, []);
  const instances = useInstances((s) => s.instances);
  const running = useInstances((s) => s.running);
  const recent = instances
    .filter((i) => !i.isTemplate)
    .sort((a, b) => (b.lastPlayed ?? "").localeCompare(a.lastPlayed ?? ""))
    .slice(0, 6);

  return (
    <nav className="ux-side" aria-label={tx("Gezinme")}>
      <div className="ux-side-group">
        {NAV.map(({ to, icon: Icon, label }) => (
          <NavLink key={to} to={to} end={to === "/"} data-tour={to} className={({ isActive }) => clsx("ux-nav", isActive && "active")} title={label}>
            <Icon size={18} strokeWidth={1.9} />
            <span className="ux-nav-label">{label}</span>
          </NavLink>
        ))}
      </div>

      <div className="ux-side-head">
        <span className="ux-nav-label">{tx("Instance'lar")}</span>
        <button className="ux-side-add" title={tx("Yeni instance")} aria-label={tx("Yeni instance")} onClick={() => navigate("/library?new=1")}><Plus size={15} /></button>
      </div>
      <div className="ux-side-group ux-side-list">
        {recent.map((i) => (
          <NavLink key={i.id} to={`/instance/${i.id}`} className={({ isActive }) => clsx("ux-nav ux-nav-inst", isActive && "active")} title={i.name}>
            <InstanceIcon instance={i} size={24} />
            <span className="ux-nav-label truncate">{i.name}</span>
            {running[i.id] !== undefined && <span className="ux-live" title={tx("Çalışıyor")} />}
          </NavLink>
        ))}
      </div>

      <div className="ux-side-group ux-side-bottom">
        {rust && (
          <button className="ux-nav" title={tx("Rust sürümüne geç")} onClick={() => api.switchLauncher().catch(() => {})}>
            <Rocket size={18} strokeWidth={1.9} />
            <span className="ux-nav-label">{tx("Rust sürümüne geç")}</span>
          </button>
        )}
        <NavLink to="/settings" className={({ isActive }) => clsx("ux-nav", isActive && "active")} title={tx("Ayarlar")}>
          <Settings size={18} strokeWidth={1.9} />
          <span className="ux-nav-label">{tx("Ayarlar")}</span>
        </NavLink>
      </div>
    </nav>
  );
}
