# West Client (Rust) paketleme

Bu belge Rust uygulamasının (`west-client`) kurulum dosyalarının nasıl üretildiğini ve klasik 0.8.x kurulumlarıyla
neden uyumlu kaldığını anlatır. Derleme yalnızca CI'da (gerçek Windows/macOS/Linux makineleri) çalışır.

## Her kurulumun içeriği

| Dosya | Ne |
|---|---|
| `west-client` | Rust uygulaması (ana program; kısayollar, `/R` ile yeniden açma ve `westclient://` bağlantısı bunu açar) |
| `west-launcher` | Klasik Tauri uygulaması ("Klasik sürüme geç" için yanında durur) |
| `companion/*.jar` | Oyun içi eşlikçi mod dosyaları (`src-tauri/resources/companion/`) |

`resource_dir()` (host.rs) bu klasörü şu sırayla arar: ikilinin klasörü (Windows), `../Resources` (macOS .app), `../lib/west-client`
ve `../lib/West Client` (deb), `$APPDIR/usr/lib/west-client` (AppImage).

## Üretim

```
scripts/package-rust.sh windows|macos|linux      # çıktı: dist-rust/
```

Çıktı adları sabittir ve her dosya iki adla üretilir (0.8.x güncelleyicisi `West-Launcher-*` arar, yeni indirme sayfası `West-Client-*`):
`West-Launcher-Setup.exe`, `West-Launcher-macOS.dmg`, `West-Launcher-Linux.deb`, `West-Launcher-Linux.AppImage` ve `West-Client-…` karşılıkları.
`WEST_FEATURES=skia` verilirse Rust uygulaması bu özellikle derlenir.

### Windows (NSIS)

Kurulum penceresi, kısayollar, kaldırıcı ve bayraklar klasik sürümle birebir aynı kalsın diye ayrı bir NSIS betiği çatallanmaz:

1. `npx tauri build --bundles nsis` klasik uygulamayı derler. Bu sırada Tauri, `src-tauri/installer/installer.nsi` şablonunu doldurup
   `target/release/nsis/x64/installer.nsi` olarak yazar ve NSIS araçlarını (`%LOCALAPPDATA%\tauri\NSIS`: makensis, `nsis_tauri_utils` eklentisi, `utils.nsh`) indirir.
2. `installer/make-installer.py` o dolu betiği alır ve yalnızca şunları değiştirir: ana program `west-client.exe` olur, klasik ikili
   (`west-launcher.exe`) ayrıca kopyalanır, kurulum/kaldırma sırasında çalışan klasik kopya kapatılır, çıktı yolu verilir.
3. Tauri'nin makensis'i ile derlenir.

Böylece değişmeden kalanlar (şablondan geldiği için klasikle aynı): kurulum yeri `%LOCALAPPDATA%\West Client` (currentUser), kaldırma kaydı
`HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\West Client`, Başlat menüsü klasörü ve kısayol adı `West Client`, masaüstü kısayolu, `/P` (ilerleme
çubuğuyla sessiz), `/R` (bitince uygulamayı aç; artık `west-client.exe`), `/S` (tam sessiz), `/UPDATE`, `westclient://` kaydı (artık `west-client.exe`'ye),
Türkçe/İngilizce/Almanca kurulum penceresi.

Klasik kurulumun üzerine kurulum: şablon, kayıttaki eski `MainBinaryName` (`west-launcher.exe`) ana ikilinin adı değiştiği için eski kısayolları
`west-client.exe`'ye çevirir; `west-launcher.exe` ise kurulumun sonunda yeniden kopyalanır (şablonun "eski ana ikiliyi sil" adımından sonra).

WebView2: klasik ikili için gerekli olduğundan şablondaki WebView2 bölümü olduğu gibi kalır (yalnızca eksikse küçük bir önyükleyici indirir).
İleride klasik ikili bırakılırsa `tauri.conf.json` içindeki `webviewInstallMode` ile kapatılır.

MSI üretilmez (güncelleyici yalnızca `.exe` kullanır). İleride istenirse cargo-packager `wix` biçimi eklenir.

### macOS (cargo-packager)

`Packager.toml` (bu klasörde) ile `cargo packager --formats app,dmg`. Önce iki hedef (aarch64, x86_64) için `west-client` derlenip `lipo` ile evrensel yapılır;
klasik `west-launcher` `tauri build --target universal-apple-darwin --no-bundle` ile evrensel gelir. `packaging/macos/Info.plist` `westclient` URL
şemasını (`CFBundleURLTypes`) ekler. İmzasız ve noter onaysız (klasik sürümle aynı).

### Linux

* `.deb`: `packaging/linux/build-deb.sh` ile elle üretilir (cargo-packager değil), çünkü paket adı klasikle birebir aynı olmalı ki `apt` eskisini yerinde güncellesin.
  Paket adı, `.desktop` dosyasının adı, simgeler ve bağımlılıklar CI'da derlenen klasik `.deb`'den okunur; `Exec=west-client %u` ve
  `MimeType=x-scheme-handler/westclient;` yazılır. İçerik: `/usr/bin/west-client`, `/usr/bin/west-launcher`, `/usr/lib/<klasikteki klasör>/companion/*.jar`
  (+ `/usr/lib/west-client` bağlantısı).
* `.AppImage`: cargo-packager (`Packager.toml`).

## İş akışları

* `.github/workflows/rust-beta.yml`: yalnızca elle (`gh workflow run rust-beta.yml --ref <dal>`), her işletim sisteminde `scripts/package-rust.sh`, çıktı **Artifacts**. Yayın yok.
* `.github/workflows/release-rust.yml`: yalnızca elle ve yalnızca `main` dalından (`github.ref` koruması); hiçbir `push` tetiklemez. Üç sistemde derler,
  sonra `v<package.json sürümü>` için **taslak** sürüm oluşturur/günceller ve dosyaları yükler. Yayınlanmış bir sürümün üzerine yazmaz. Yayına almak elle yapılır.
  `release.yml` bu aşamada değişmez; sonraki aşamada bu dosya onun yerine geçer.

## Doğrulanmadı (yalnızca CI ve gerçek makinelerde denenebilir)

* Windows: Tauri'nin doldurduğu `installer.nsi` üzerindeki değişikliklerin (dört `!define`, iki `taskkill`, bir `File`, bir `Delete`) gerçek makensis ile derlenmesi;
  `taskkill` ile klasik kopyanın kapanması; 0.8.2 kurulumunun üzerine kurulum (kısayol geçişi, kaldırma kaydı); `/P /R` ile güncelleme; `westclient://` kaydı.
* macOS: cargo-packager'ın `Info.plist` dosyasını üretilen plist ile birleştirmesi, evrensel ikili, `.dmg`.
* Linux: gerçek klasik `.deb` ile `build-deb.sh` (betik burada yapay bir klasik `.deb` ile denendi), `apt` ile yerinde güncelleme, AppImage içinde klasik ikilinin
  (webkit2gtk gerektirir) çalışıp çalışmadığı.
* Hiçbiri gerçek bir yayında denenmedi.
