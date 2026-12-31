import {
  Accessibility as AccessIcon, ArrowUpCircle, Coffee, Gamepad2, HardDrive, Palette, Shield, SlidersHorizontal, Terminal, Volume2, Wrench,
} from "lucide-react";
import { tx } from "@/lib/i18n";

/** Ayarlar sayfasının bölümleri ve aranabilir satırları (komut paleti de kullanır) */
export const SETTINGS_TABS = [
  { id: "genel", label: tx("Genel"), icon: SlidersHorizontal },
  { id: "gorunum", label: tx("Görünüm"), icon: Palette },
  { id: "ses", label: tx("Ses"), icon: Volume2 },
  { id: "oyun", label: tx("Oyun"), icon: Gamepad2 },
  { id: "java", label: tx("Java ve bellek"), icon: Coffee },
  { id: "baslatma", label: tx("Başlatma"), icon: Terminal },
  { id: "performans", label: tx("Performans"), icon: AccessIcon },
  { id: "indirme", label: tx("İndirmeler ve depolama"), icon: HardDrive },
  { id: "gizlilik", label: tx("Gizlilik ve güvenlik"), icon: Shield },
  { id: "guncelleme", label: tx("Güncellemeler"), icon: ArrowUpCircle },
  { id: "gelismis", label: tx("Gelişmiş"), icon: Wrench },
] as const;
export type SettingsTab = (typeof SETTINGS_TABS)[number]["id"];

/** Ayar araması: başlık → bölüm (satır başlıklarıyla aynı metin) */
export const SETTINGS_INDEX: [SettingsTab, string, string?][] = [
  ["genel", tx("Dil"), "language"], ["genel", tx("Açılış sayfası")], ["genel", tx("Oyun açılınca launcher")], ["genel", tx("Offline kullanıcı adı")],
  ["genel", tx("Discord'da göster"), "discord rich presence"], ["genel", tx("Tanıtım turu")], ["genel", tx("Photoshop modu (WestPhoto)"), "galeri düzenleyici katman"],
  ["gorunum", tx("Vurgu rengi"), "tema renk"], ["gorunum", tx("Yoğunluk")], ["gorunum", tx("Animasyonları azalt")], ["gorunum", tx("İmleç parçacıkları")],
  ["gorunum", tx("Pencere efekti"), "mica acrylic"], ["gorunum", tx("Bulanıklık")], ["gorunum", tx("Yüzey opaklığı")],
  ["ses", tx("Arka plan müziği")], ["ses", tx("Oyun içinde de çal")],
  ["oyun", tx("Pencere boyutu"), "çözünürlük resolution"], ["oyun", tx("Tam ekran başlat"), "fullscreen"], ["oyun", tx("West Companion"), "hud"],
  ["oyun", tx("Dünyaları yedekle"), "backup"], ["oyun", tx("Saklanacak yedek")], ["oyun", tx("Yedek klasörü")],
  ["java", tx("Java'yı otomatik kur")], ["java", tx("Varsayılan bellek"), "ram memory xmx"], ["java", tx("JVM argümanları"), "java flags"],
  ["baslatma", tx("Başlatma öncesi komut"), "pre-launch hook"], ["baslatma", tx("Oyun sonrası komut"), "post-exit hook"], ["baslatma", tx("Sarmalayıcı komut"), "wrapper gamemode prime-run mangohud"],
  ["performans", tx("Performans modu")], ["performans", tx("Optimizasyon modlarını kur"), "sodium lithium"], ["performans", tx("Grafikleri hafiflet")],
  ["indirme", tx("Aynı anda indirme")], ["indirme", tx("İndirme önbelleği"), "cache"], ["indirme", tx("Depolama"), "disk boyut storage yer çöp"],
  ["gizlilik", tx("Launcher kilidi"), "şifre password"], ["gizlilik", tx("Hata raporu gönder"), "çökme crash rapor"],
  ["guncelleme", tx("Otomatik indir"), "update"], ["gelismis", tx("Veri klasörü")], ["gelismis", tx("Discord uygulama kimliği")], ["gelismis", tx("Ayarları sıfırla"), "reset"],
];
