import { useEffect, useMemo, useState } from "react";
import { open as openUrl } from "@tauri-apps/plugin-shell";
import { ExternalLink, Loader2, X } from "lucide-react";
import { AnimatePresence, motion } from "framer-motion";
import clsx from "clsx";
import { api, isTauri } from "@/lib/ipc";
import { formatCount, errorText } from "@/lib/format";
import type { ModUpdate, PatchNote } from "@/lib/types";
import { ContentIcon } from "@/components/ContentIcon";
import { locale, tx } from "@/lib/i18n";
import { PageHead } from "@/components/PageHead";

type Tab = "minecraft" | "mods";
const dateTR = (iso: string) => new Date(iso).toLocaleDateString(locale(), { day: "numeric", month: "long", year: "numeric" });

/** Mojang'ın sürüm notu HTML'ini güvenli hale getirir: betik, iframe ve olay öznitelikleri atılır. */
function sanitize(html: string): string {
  const doc = new DOMParser().parseFromString(html, "text/html");
  doc.querySelectorAll("script, style, iframe, object, embed, form, link, meta").forEach((n) => n.remove());
  doc.querySelectorAll("*").forEach((el) => {
    for (const a of [...el.attributes]) {
      const v = a.value.trim().toLowerCase();
      if (a.name.startsWith("on") || ((a.name === "href" || a.name === "src") && v.startsWith("javascript:"))) el.removeAttribute(a.name);
    }
    if (el.tagName === "IMG") {
      const src = el.getAttribute("src") ?? "";
      if (src.startsWith("/")) el.setAttribute("src", `https://launchercontent.mojang.com${src}`);
      el.setAttribute("loading", "lazy");
    }
    if (el.tagName === "A") el.setAttribute("data-external", el.getAttribute("href") ?? "");
  });
  return doc.body.innerHTML;
}

export function NewsPage() {
  const [tab, setTab] = useState<Tab>("minecraft");
  return (
    <div className="rota-page ux-page">
      <PageHead title={tx("Haberler")} sub={tx("Minecraft sürüm notları ve kurduğun modların güncellemeleri")} />
      <div className="ix-tabs" role="tablist">
        {([["minecraft", tx("Minecraft")], ["mods", tx("Mod güncellemeleri")]] as const).map(([id, label]) => (
          <button key={id} role="tab" aria-selected={tab === id} className={clsx("ix-tab", tab === id && "on")} onClick={() => setTab(id)}>{label}</button>
        ))}
      </div>
      {tab === "minecraft" && <PatchNotes />}
      {tab === "mods" && <ModUpdates />}
    </div>
  );
}

// ───────── Minecraft sürüm notları ─────────

function PatchNotes() {
  const [notes, setNotes] = useState<PatchNote[] | null>(null);
  const [filter, setFilter] = useState<"all" | "release" | "snapshot">("all");
  const [reading, setReading] = useState<PatchNote | null>(null);
  const [error, setError] = useState<string | null>(null);
  useEffect(() => {
    if (isTauri()) api.newsPatchNotes().then(setNotes).catch((e) => setError(errorText(e)));
  }, []);
  const list = useMemo(() => (notes ?? []).filter((n) => filter === "all" || n.kind === filter), [notes, filter]);

  return (
    <>
      <div className="ux-chips">
        {(["all", "release", "snapshot"] as const).map((f) => (
          <button key={f} className={clsx(filter === f && "active")} onClick={() => setFilter(f)}>
            {f === "all" ? tx("Tümü") : f === "release" ? tx("Tam sürümler") : tx("Snapshot'lar")}
          </button>
        ))}
      </div>
      {error && <div className="banner banner-error">{error}</div>}
      {!notes && !error && <div className="center pad muted"><Loader2 className="spin" size={18} /></div>}
      {notes && !error && list.length === 0 && <div className="rota-empty-box"><strong>{notes.length ? tx("Bu filtrede sürüm notu yok") : tx("Sürüm notları şu an alınamadı")}</strong>{!notes.length && <span>{tx("İnternet bağlantını kontrol et; biraz sonra tekrar bak.")}</span>}</div>}
      <div className="note-grid">
        {list.map((n) => (
          <button key={n.id} className="note-card" onClick={() => setReading(n)}>
            {n.image ? <img src={n.image} alt="" loading="lazy" /> : <div className="note-img-blank" />}
            <div className="note-meta">
              <span className={clsx("chip", n.kind === "release" && "chip-accent")}>{n.kind === "release" ? tx("Tam sürüm") : tx("Snapshot")}</span>
              <span className="muted tiny">{dateTR(n.date)}</span>
            </div>
            <strong>{n.title}</strong>
            <p className="clamp-3">{n.summary}</p>
          </button>
        ))}
      </div>
      <AnimatePresence>{reading && <NoteReader key={reading.id} note={reading} onClose={() => setReading(null)} />}</AnimatePresence>
    </>
  );
}

function NoteReader({ note, onClose }: { note: PatchNote; onClose: () => void }) {
  const [html, setHtml] = useState<string | null>(null);
  useEffect(() => {
    api.newsPatchBody(note.contentPath).then((b) => setHtml(sanitize(b))).catch((e) => setHtml(`<p>${errorText(e).replace(/[<>&]/g, (c) => ({ "<": "&lt;", ">": "&gt;", "&": "&amp;" })[c]!)}</p>`));
    const k = (e: KeyboardEvent) => e.key === "Escape" && onClose();
    window.addEventListener("keydown", k);
    return () => window.removeEventListener("keydown", k);
  }, [note, onClose]);
  return (
    <motion.div className="reader-backdrop" initial={{ opacity: 0 }} animate={{ opacity: 1 }} exit={{ opacity: 0 }} onMouseDown={onClose}>
      <motion.article className="reader" initial={{ y: 12, opacity: 0 }} animate={{ y: 0, opacity: 1 }} transition={{ duration: 0.22, ease: [0.22, 1, 0.36, 1] }} onMouseDown={(e) => e.stopPropagation()}>
        <header className="reader-head">
          <div className="grow">
            <span className="muted tiny">{note.kind === "release" ? tx("Tam sürüm") : tx("Snapshot")} · {dateTR(note.date)}</span>
            <h2>{note.title}</h2>
          </div>
          <button className="icon-btn" title={tx("Kapat")} onClick={onClose}><X size={17} /></button>
        </header>
        {note.image && <img className="reader-hero" src={note.image} alt="" />}
        {html === null ? (
          <div className="center pad muted"><Loader2 className="spin" size={18} /></div>
        ) : (
          <div
            className="reader-body"
            dangerouslySetInnerHTML={{ __html: html }}
            onClick={(e) => {
              const a = (e.target as Element).closest("a[data-external]");
              if (a) {
                e.preventDefault();
                const href = a.getAttribute("data-external") ?? "";
                if (/^https?:\/\//.test(href)) void openUrl(href);
              }
            }}
          />
        )}
      </motion.article>
    </motion.div>
  );
}

// ───────── Bilinen modların güncellemeleri ─────────

function ModUpdates() {
  const [mods, setMods] = useState<ModUpdate[] | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [open, setOpen] = useState<string | null>(null);
  useEffect(() => {
    if (isTauri()) api.newsModUpdates().then(setMods).catch((e) => setError(errorText(e)));
  }, []);
  return (
    <>
      <p className="muted tiny">{tx("Modrinth'te en çok indirilen 40 modun en son yayınlanan sürümleri, yeniden eskiye.")}</p>
      {error && <div className="banner banner-error">{error}</div>}
      {!mods && !error && <div className="center pad muted"><Loader2 className="spin" size={18} /></div>}
      {mods && !error && mods.length === 0 && <div className="rota-empty-box"><strong>{tx("Mod güncellemesi yok")}</strong><span>{tx("Kurduğun modların yeni sürümleri çıktığında burada görünür.")}</span></div>}
      <div className="content-list">
        {(mods ?? []).map((m) => (
          <div key={m.projectId} className="content-row mod-update">
            <ContentIcon src={m.icon} title={m.title} kind="mod" size={44} />
            <div className="content-meta">
              <div className="content-title">
                <strong className="truncate">{m.title}</strong>
                <span className="chip">{m.versionNumber}</span>
              </div>
              <span className="muted tiny">
                {dateTR(m.date)} {tx("· Minecraft")} {m.gameVersions.join(", ")} · {m.loaders.join(", ")} · {tx("{0} indirme", formatCount(m.downloads))}
              </span>
              {m.changelog && (
                <button className="link tiny" style={{ alignSelf: "flex-start" }} onClick={() => setOpen(open === m.projectId ? null : m.projectId)}>
                  {open === m.projectId ? tx("Değişiklikleri gizle") : tx("Neler değişti?")}
                </button>
              )}
              {open === m.projectId && <pre className="changelog">{m.changelog}</pre>}
            </div>
            <button className="icon-btn" title={tx("Modrinth'te aç")} onClick={() => openUrl(m.url)}><ExternalLink size={15} /></button>
          </div>
        ))}
      </div>
    </>
  );
}
