import { useEffect, useRef } from "react";
import { Route, Routes, useLocation, useNavigate } from "react-router-dom";
import { MotionConfig, motion } from "framer-motion";
import { TitleBar } from "@/components/TitleBar";
import { Sidebar } from "@/components/Sidebar";
import { ProgressDock } from "@/components/ProgressDock";
import { ErrorToast } from "@/components/ErrorToast";
import { AshiDock } from "@/components/AshiDock";
import { AshiPet } from "@/components/AshiPet";
import { AshiConfirmModal } from "@/components/AshiConfirmModal";
import { useAshi } from "@/stores/ashi";
import { HomePage } from "@/pages/Home";
import { AccountPage } from "@/pages/Account";
import { LibraryPage } from "@/pages/Library";
import { InstancePage } from "@/pages/Instance";
import { SettingsPage } from "@/pages/Settings";
import { BrowsePage } from "@/pages/Browse";
import { SkinsPage } from "@/pages/Skins";
import { GalleryPage } from "@/pages/Gallery";
import { NewsPage } from "@/pages/News";
import { ServersPage } from "@/pages/Servers";
import { Splash } from "@/components/Splash";
import { api } from "@/lib/ipc";
import { InviteHost } from "@/components/features/InviteModal";
import { TooltipLayer } from "@/components/TooltipLayer";
import { UpdateBanner, UpdateModal } from "@/components/UpdateCenter";
import { LockScreen, SetupWizard } from "@/components/SetupWizard";
import { LoginModal } from "@/components/LoginModal";
import { ContextMenu } from "@/components/ContextMenu";
import { AshiTour } from "@/components/AshiTour";
import { ImportWizard } from "@/components/ImportWizard";
import { useAccounts } from "@/stores/accounts";
import { ImageCropperHost } from "@/components/ImageCropper";
import { ConfirmHost } from "@/components/ConfirmDialog";
import { CursorTrail } from "@/components/CursorTrail";
import { BackgroundMusic } from "@/components/BackgroundMusic";
import { ContentToasts } from "@/components/ContentToasts";
import { AshiSolver } from "@/components/AshiSolver";
import { useSettings } from "@/stores/settings";
import { useInstances } from "@/stores/instances";
import { Sky } from "@/components/Sky";
import { AppCrash, Boundary, PageCrash, Quiet } from "@/components/ErrorBoundary";
import { usePalette } from "@/stores/palette";
import { WrappedHost } from "@/components/wrapped/Wrapped";
import { useWrapped } from "@/stores/wrapped";
import { CommandPalette, PaletteHotkey } from "@/components/CommandPalette";

export default function App() {
  const location = useLocation();
  const navigate = useNavigate();
  // Açılış sayfası (Ayarlar → Genel): yalnızca ilk açılışta, ana sayfadaysak
  const startPage = useSettings((s) => (s.loaded ? s.settings.startPage : null));
  const startDone = useRef(false);
  useEffect(() => {
    if (!startPage || startDone.current) return;
    startDone.current = true;
    // Kaldırılan sayfalar (ör. eski Sosyal) açılış sayfası olarak kalmışsa ana sayfada kal
    if (startPage !== "/" && !startPage.startsWith("/social") && location.pathname === "/") navigate(startPage, { replace: true });
  }, [startPage]); // eslint-disable-line react-hooks/exhaustive-deps
  // Discord durumu: launcher'da hangi sayfada olunduğu (oyun sürerken Rust tarafı yok sayar)
  useEffect(() => {
    const seg = location.pathname.split("/")[1] || "home";
    void api.discordPage(seg).catch(() => {});
  }, [location.pathname]);
  const loadSettings = useSettings((s) => s.load);
  const reduceMotion = useSettings((s) => s.settings.theme.reduceMotion);
  // Seçicilerle: log satırları ve ilerleme olayları kökü (dolayısıyla bütün arayüzü) yeniden çizdirmesin
  const refresh = useInstances((s) => s.refresh);
  const bindEvents = useInstances((s) => s.bindEvents);
  // Oyun açıkken launcher dinlenir: animasyonlar, geçişler ve bulanıklık durur (ekran kartı/işlemci oyuna kalır)
  const gameRunning = useInstances((s) => Object.keys(s.running).length > 0);
  useEffect(() => {
    if (gameRunning) document.documentElement.dataset.game = "1";
    else delete document.documentElement.dataset.game;
  }, [gameRunning]);
  const bindAshi = useAshi((s) => s.bindEvents);
  const loadSkin = useAshi((s) => s.loadSkin);

  useEffect(() => {
    void loadSettings();
    void refresh();
    void loadSkin();
    void useAccounts.getState().load();
    const un = bindEvents();
    const nameOf = (id: string) => useInstances.getState().instances.find((i) => i.id === id)?.name ?? id;
    const unAshi = bindAshi(nameOf);
    const unLogin = useAccounts.getState().bindEvents();
    return () => {
      void un.then((f) => f());
      void unLogin.then((f) => f());
      void unAshi.then((f) => f());
    };
  }, [loadSettings, refresh, bindEvents, bindAshi, loadSkin]);

  // Yardımcı pencereler çökerse sayfa değişince yeniden denenir
  const route = location.pathname;
  // Yeni sayfa en üstten açılsın (içerik alanı tek kaydırma kabı)
  const contentRef = useRef<HTMLElement>(null);
  useEffect(() => {
    contentRef.current?.scrollTo({ top: 0 });
  }, [route]);

  return (
    <MotionConfig reducedMotion={reduceMotion ? "always" : "never"} transition={{ type: "spring", stiffness: 420, damping: 34 }}>
      <Boundary name="uygulama" fallback={(p) => <AppCrash {...p} />}>
        <div className="shell">
          <Quiet name="gökyüzü"><Sky /></Quiet>
          <TitleBar />
          <Quiet name="güncelleme şeridi"><UpdateBanner /></Quiet>
          <div className="shell-body">
            <Sidebar />
            <main className="content" ref={contentRef}>
              {/* Yeni sayfa beklemeden gelir (çıkış animasyonu yok), yalnızca yumuşakça belirir */}
              <motion.div
                key={route}
                className="page"
                initial={{ opacity: 0, y: 6 }}
                animate={{ opacity: 1, y: 0 }}
                transition={{ duration: 0.18, ease: [0.22, 1, 0.36, 1] }}
              >
                <Boundary name={`sayfa ${route}`} fallback={(p) => <PageCrash {...p} />}>
                  <Routes location={location}>
                    <Route path="/" element={<HomePage />} />
                    <Route path="/library" element={<LibraryPage />} />
                    <Route path="/instance/:id" element={<InstancePage />} />
                    <Route path="/browse" element={<BrowsePage />} />
                    <Route path="/servers" element={<ServersPage />} />
                    <Route path="/skins" element={<SkinsPage />} />
                    <Route path="/gallery" element={<GalleryPage />} />
                    <Route path="/news" element={<NewsPage />} />
                    <Route path="/account" element={<AccountPage />} />
                    <Route path="/settings" element={<SettingsPage />} />
                  </Routes>
                </Boundary>
              </motion.div>
            </main>
          </div>
          <div className="dock">
            <Quiet name="Ashi rıhtımı" resetKey={route}><AshiDock /></Quiet>
            <Quiet name="içerik bildirimleri" resetKey={route}><ContentToasts /></Quiet>
            <Quiet name="ilerleme" resetKey={route}><ProgressDock /></Quiet>
          </div>
          <Quiet name="Ashi onayı" resetKey={route} notice><AshiConfirmModal /></Quiet>
          <Quiet name="davet" resetKey={route} notice><InviteHost /></Quiet>
          <Quiet name="Ashi Çözücü" resetKey={route} notice><AshiSolver /></Quiet>
          <Quiet name="görsel kırpıcı" resetKey={route} notice><ImageCropperHost /></Quiet>
          <Quiet name="onay" resetKey={route} notice><ConfirmHost /></Quiet>
          <Quiet name="imleç izi"><CursorTrail /></Quiet>
          <Quiet name="Ashi köşe"><AshiPet /></Quiet>
          <Quiet name="müzik"><BackgroundMusic /></Quiet>
          <Quiet name="içe aktarma" resetKey={route} notice><ImportWizard /></Quiet>
          <Quiet name="Ashi turu"><AshiTour /></Quiet>
          <Quiet name="güncelleme" resetKey={route} notice><UpdateModal /></Quiet>
          <SetupWizard />
          <LoginModal />
          <PaletteHotkey />
          <Quiet name="komut paleti" resetKey={route} notice onCatch={() => usePalette.getState().hide()}><CommandPalette /></Quiet>
          <Quiet name="sağ tık menüsü" resetKey={route}><ContextMenu /></Quiet>
          <Quiet name="yıl özeti" resetKey={route} notice onCatch={() => useWrapped.getState().hide()}><WrappedHost /></Quiet>
          <LockScreen />
          <Quiet name="ipuçları"><TooltipLayer /></Quiet>
          <Quiet name="açılış"><Splash /></Quiet>
          <ErrorToast />
        </div>
      </Boundary>
    </MotionConfig>
  );
}
