# West Client

## Sürüm yayınlama (her sürümde, eksiksiz)

1. Sürümü yükselt: `package.json`, `src-tauri/tauri.conf.json`, kök `Cargo.toml` içindeki `[workspace.package] version` ve kök `Cargo.lock` içindeki `west-launcher` (`cargo build` günceller).
2. Companion değiştiyse iki jar'ı da derleyip `src-tauri/resources/companion/` altına kopyala (`companion/build-all.sh`).
3. Geliştirme logları: `git restore companion/versions/fabric-26.2/logs` ve `git clean -fq companion/versions/fabric-26.2/logs` (yalnızca izlenmeyen yeni loglar silinir; izlenenlere dokunma).
   Sürüm commit'ine kök dizindeki `package.json` da girmeli (`git add package.json`); `release.yml` sürümü oradan okur.
4. Commit mesajı kullanıcıya yönelik sürüm notu olsun (iç jargon değil), sonra `git push -u origin main`. `release.yml` önce `ci.yml`'deki testleri çalıştırır (launcher, mod, üç sürümde gerçek oyun, kurulumun kurulup güncellenip kaldırılması); hepsi geçerse GitHub Releases'e yükler. Göndermeden önce yerelde: `cargo test -p west-launcher`, `npx tsc --noEmit`, `node scripts/check-i18n.mjs`, mod değiştiyse `companion/test-game.sh fabric-26.3`.
5. **Siteyi aynı sürümde güncelle (`site/`), atlanmaz:**
   - Yeni ya da değişen özellikleri `site/index.html`'e yansıt: hero'daki `#verText` satırı, ilgili bölüm metinleri, "Ve geri kalan her şey" listesi, gerekirse menü bağlantısı.
   - Görünüşü değişen ekranların görüntülerini yeniden çek ve `site/assets/shots/*.webp` dosyalarını değiştir (launcher sayfaları 1600×1000; oyun içi 960×540).
   - Kaldırılan özellikleri siteden de kaldır.
   - Siteyi tarayıcıda açıp değişen bölümleri kontrol et.
6. **Artifact önizlemesini güncelle (atlanmaz):** https://claude.ai/artifact/HcBZVXf4d4pQbcsQ3TXUem — ekranları tarayıcıda (vite geliştirme sunucusu + sahte Tauri verisiyle Playwright) 1600×1000 yeniden çek, webp yapıp aynı URL'ye yayınla; başlık ve metindeki sürüm numarasını yükselt.
7. **Graphify'ı güncelle (atlanmaz):** `graphify update .` (yaklaşık 10 saniye, ücretsiz; yalnızca kod). Belge ve görsel taraması çok token harcar, kullanıcı istemeden yapılmaz. `graphify-out/` depoya girmez; klasör yoksa aynı komut baştan kurar.

## Kurallar

- Sohbet yanıtlarında `caveman` becerisi her oturumda açıktır (oturum başında yükle); kullanıcı "stop caveman" ya da "normal mode" diyene kadar sürer. Arayüz metinleri, sürüm notları, site ve belgeler normal dille yazılır.
- Ana mesaj: "Minecraft'ın yeni rotası". Site, README ve ilk açılış aynı cümleyi kullanır.
- Tek launcher vardır (`src/` + `src-tauri/`); eski Rust arayüzü kaldırıldı.
- Arayüz metinleri Türkçe yazılır; yeni metinlerin İngilizce/Almanca çevirisi `src/i18n/*.json` (launcher), `src-tauri/i18n/*.json` (Rust) ve companion çevirilerine eklenir.
- Tasarım dili "Ufuk": indigo zemin, cam yüzeyler, pill düğmeler, turuncu (#ff8a4c) yalnızca asıl eylem ve seçili durum; arka planda piksel gökyüzü. Logo "Batan güneş". Launcher, site ve oyun içi menü aynı dili paylaşır (`src/styles/ufuk.css`, `companion/core/.../ui/Rota.java`).
- Commit ve sürüm notlarında model kimliği yazılmaz.

## Ajan kullanımı

- Zor işlerde (tasarım kararı, karmaşık hata, büyük değişiklik) önce `planner` ajanından (Opus) plan al; önemli değişikliklerden sonra gerekirse `reviewer` ile gözden geçir.
- Basit okuma işlerini (dosya/kullanım arama, log tarama, dosya özetleme) `scout` ajanına (Haiku) ver.
- Kod yazma ve düzenleme ana oturumda (Sonnet) yapılır; küçük değişikliklerde ajan çağırma.
- Ajan tanımları `.claude/agents/` altında durur.
