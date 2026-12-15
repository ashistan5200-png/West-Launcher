# Paket B: uygulama içi güncelleme penceresi, entegratör için

Bu klasördeki dosyalar P0 iskeletinin (ana çalışma kopyasındaki `crates/west-app`) üzerinde derleme denetiminden geçti
(bir kopya üzerinde: `cargo build -p west-app`, `cargo test -p west-app` (update birim testleri + i18n_keys geçti) ve `WEST_OVERLAY=update` ekran görüntüleri 0..4 incelendi).
Paylaşılan hiçbir dosya (`app.slint`, `main.rs`, `host.rs`, `Cargo.toml`, `build.rs`) düzenlenmesin diye değişiklikler burada listelendi.

## 1. Hazır dosyalar (üstüne yaz)

| Buradan | Buraya |
|---|---|
| `pending/update/ui/overlays/update.slint` | `crates/west-app/ui/overlays/update.slint` |
| `pending/update/src/update.rs` | `crates/west-app/src/update.rs` |
| `pending/update/src/svc/update.rs` | `crates/west-app/src/svc/update.rs` |

`crates/west-app/i18n/update.{en,de}.json` zaten yerinde (yeni dosyalar, çakışma yok). `pending/` klasörü sonra silinebilir.

P0'da zaten var olduğu için dokunulmayanlar: `mod update;` ve `update::wire/demo/shot` çağrıları (`main.rs`), `update-status` -> `crate::update::on_status`
(`host.rs`), `UpdateState` yeniden dışa aktarımı ve `UpdateOverlay` yerleşimi (`app.slint`), `commands::updater::spawn_background` (lifecycle).

## 2. Gerekli tek çekirdek değişikliği (west-core, "İndir" düğmesi için)

`crates/west-core/src/commands/updater.rs` dosyasının sonuna:

```rust
/// Yeni sürümü indirir (kurmaz); ilerleme `update-status` olaylarıyla bildirilir.
pub async fn download_update(app: AppHandle) -> Result<UpdateStatus> {
    fetch(&app).await?;
    Ok(status(&app.state::<AppState>()))
}
```

`src-tauri` bunu kullanmaz, eklemek klasik derlemeyi bozmaz (`cargo build -p west-launcher` etkilenmez; `src-tauri/src/commands/updater.rs` aynı dosyanın kopyasıysa
orada eklenmesine gerek yok). Eklenmezse `svc/update.rs` içindeki `update_download` derlenmez: o durumda `update_download` gövdesini
`self.update_install()` yerine bir toast ile ("Kur'a bas, önce indirir") değiştir ve `update.slint`'teki "İndir" düğmesini sil.

## 3. Ayarlar > Hakkında "Denetle" (Paket J)

Şu an `app.slint`'te `toggle("check_update")` -> `root.check-update()` -> `Services::check_update` (durum satırına yazar).
J bunu şöyle değiştirir: `check_update` tuşu `crate::update::open(&app)` çağırır (pencereyi açar ve denetler).
Böylece `Services::check_update` (svc/core.rs) ve `App.check-update` geri çağırması kaldırılabilir.

## 4. Üst köşedeki çip

`UpdateOverlay` yeni sürüm varken (`UpdateState.available`) pencere kapalıysa sağ üstte küçük bir "Yeni sürüm X" çipi çizer (x: genişlik - 206px, y: 12px).
`app.slint`'te ayrı bir değişiklik gerekmez. Başka bir yere (kenar çubuğu) taşımak için `update.slint` içindeki ilk `if` bloğunun `x`/`y` değerleri değiştirilir.

## 5. Doğrulama

Ek: kök `.gitignore`'a `dist-rust/` ve `Packager.generated.toml` eklenmeli (paketleme çıktıları).

* `WEST_OVERLAY=update WEST_T=0..4 target/debug/west-client --shot out.png 1600 1000 --page 0`
  (`WEST_T` burada adım seçer: 0 yeni sürüm, 1 indiriliyor %40, 2 indirildi, 3 güncelsin, 4 hata).
* Birim testleri: `cargo test -p west-app update::` (markdown -> bloklar, satır tahmini, çekirdek JSON'u).
* Yerelleştirme: `@tr(...)` metinleri `i18n/update.{en,de}.json` içinde; `trf` anahtarı `Yeni sürüm {0} hazır; …`.
* Gerçek akış (Windows'ta uçtan uca) doğrulanamadı: `install_update` -> `Setup.exe /P /R` -> yeni `west-client.exe` açılır.
