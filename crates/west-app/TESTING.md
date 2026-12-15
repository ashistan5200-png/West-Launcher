# West Client (Rust) — elle test listesi

Bu liste Windows ve macOS'ta denenmemiş yolları kapsar. Linux'ta headless
ekran görüntüleri ve birim testleri geçti; gerçek oyun, ağ ve işletim sistemi
bütünleşmesi denenmedi.

Her satırda: yaptığın şey → beklenen sonuç. Bozuk olanı sürümüyle birlikte not et.

## Kurulum ve güncelleme
- [ ] Windows: 0.8.x klasik kurulu iken yeni kurulumu çalıştır → eski sürümün üstüne kurulur, kısayollar çalışır, ayarlar ve instance'lar korunur.
- [ ] Kurulum sonrası ilk açılış → sihirbaz yalnızca hesap yoksa çıkar.
- [ ] Ayarlar > Hakkında > Denetle → yeni sürüm yoksa "güncel" der; sahte eski sürümle (`WEST_FAKE_VERSION` yoksa eski kurulumdan) güncelleme penceresi ilerler ve uygulama yeniden açılır.
- [ ] Linux: `.deb` ve `.AppImage` açılır; AppImage `westclient://` bağlantısını kaydeder.
- [ ] macOS: `.dmg` açılır, uygulama imzasız uyarısından sonra çalışır.

## Pencere ve yaşam döngüsü
- [ ] Pencere X → uygulama tamamen kapanır (görev yöneticisinde süreç kalmaz).
- [ ] Oyun açılınca "launcher'ı gizle" seçiliyken oyun kapanınca launcher geri gelir.
- [ ] İkinci kez başlat → mevcut pencere öne gelir, ikinci süreç çıkar.
- [ ] DPI %150 ve %200 → metinler ve ikonlar bulanık değil, taşma yok.
- [ ] İşletim sistemi koyu/açık tema → arayüz aynı kalır (Ufuk indigo).

## Derin bağlantılar
- [ ] Tarayıcıdan `westclient://katil/<kod>` → davet penceresi açılır.
- [ ] `westclient://oyna/<id>` → onay penceresi çıkar, onaylayınca oyun başlar; oyun çalışırken oyunu kapatmaz.
- [ ] macOS: bağlantı uygulama kapalıyken ve açıkken çalışır (Apple-event).
- [ ] Klasik ve yeni launcher birlikte kuruluysa son başlatılan bağlantıyı alır.

## Hesap ve oyun
- [ ] Microsoft girişi (cihaz kodu) → hesap eklenir, skin görünür.
- [ ] Offline hesap → ad Ayarlar'dan değişince oyunda yansır.
- [ ] Vanilla ve Fabric instance oluştur → oyun açılır, Companion jar'ı yüklü (oyun içi menü).
- [ ] Oyun çökünce Ashi çözücü açılır; "Modu düzelt" ve "Geri al" çalışır.
- [ ] Oyun çalışırken Durdur → oyun kapanır; sunucuya katıl oyunu kapatmaz.
- [ ] Bildirimler: oyun açıldı, ekran görüntüsü alındı, güncelleme.

## Sayfalar
- [ ] Keşfet: Modrinth ara, filtrele, mod kur, modpack kur, CurseForge anahtarsız kartı.
- [ ] Kütüphane: sağ tık menüsü, klonla, yeniden adlandır, sil (çöp), geri al.
- [ ] Ayrıntı: içerik güncelle, dünya yedekle/geri yükle, log canlı akışı, dosya düzenle.
- [ ] Galeri: lightbox okları, kopyala, paylaş, dışa aktar, sil, çoklu seçim.
- [ ] WestPhoto: katman, fırça, metin, kırp, kaydet (kopya), dışa aktar, panoya kopyala.
- [ ] Skinler: 3B önizleme, düzenleyici, kaydet, oyuncudan al, uygula.
- [ ] Ayarlar: her sekme; dil değişince tüm metinler anında değişir; kilit parolası koy/kaldır.
- [ ] Komut paleti (Ctrl/Cmd+K) ve tanıtım turu.

## Klasik sürümle geçiş
- [ ] Ayarlar > Klasik sürüme geç → klasik launcher açılır; klasikten yeniye dönülür; veriler ortak.

## Performans
- [ ] Soğuk açılış süresi klasikten kısa; boşta CPU ~%0; Skinler sayfası açıkken kare hızı akıcı.
