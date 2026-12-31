<div align="center">

<img src="site/assets/logo.svg" width="96" alt="">

# West Client

**Minecraft'ın yeni rotası.**

Paketini kuran, eksiğini onaran, oyunun içine kadar aynı görünen ücretsiz ve açık kaynak Minecraft launcher'ı.

[![Windows için indir](https://img.shields.io/badge/Windows-indir-ff8a4c?style=for-the-badge)](https://github.com/ashistan5200-png/West-Launcher/releases/latest/download/West-Client-Setup.exe)
[![Linux AppImage](https://img.shields.io/badge/Linux-AppImage-2a1c5a?style=for-the-badge)](https://github.com/ashistan5200-png/West-Launcher/releases/latest/download/West-Client-Linux.AppImage)
[![Linux deb](https://img.shields.io/badge/Linux-.deb-2a1c5a?style=for-the-badge)](https://github.com/ashistan5200-png/West-Launcher/releases/latest/download/West-Client-Linux.deb)

[westclient.app](https://westclient.app) · [Sürümler](https://github.com/ashistan5200-png/West-Launcher/releases) · [Hata bildir](https://github.com/ashistan5200-png/West-Launcher/issues)

<img src="site/assets/shots/home.webp" width="820" alt="West Client ana sayfası">

</div>

> Windows "bilgisayarınızı korudu" derse **Ek bilgi → Yine de çalıştır**'a tıkla. Kurulum dosyası henüz imzalı değil.

## Neler yapar

| | |
|---|---|
| **Sunucuya göre hazırlar** | Adresi yaz; doğru sürümde paketi kurar, sunucuyu ekler, seni içeri alır. |
| **Çökmeyi çözer** | Çökme raporunu okur, nedenini söyler. Suçlu belli değilse Ashi modları ikiye bölerek bulur. |
| **Discord'dan çağırır** | "Birlikte oyna"ya basan arkadaşın aynı paketle aynı sunucuya gelir. |
| **Oyunu kapattırmaz** | Mod Merkezi ile oyunun içinden mod ara, kur, aç ya da kapat. |
| **Yılını anlatır** | Yıl sonunda kaç saat oynadığın, ne kazdığın ve nasıl bir oyuncu olduğun; paylaşılacak bir kartla. |

Vanilla, Fabric, Quilt, Forge ve NeoForge. Modrinth ve CurseForge. Türkçe, English, Deutsch.

<p align="center"><img src="site/assets/shots/ingame.webp" width="405" alt="Uzaydaki ana menü"> <img src="site/assets/shots/multiverse.webp" width="405" alt="Çoklu evren"></p>

Oyun içi menü ve HUD, Fabric ile Minecraft **26.3, 26.2 ve 1.21.11**'de çalışır.

## Gizlilik

Reklam ve kullanım istatistiği yok. Hata raporu varsayılan olarak kapalı; açarsan yalnızca hatanın kendisi gider. Ayrıntılar: [Gizlilik ve KVKK](https://westclient.app/gizlilik.html).

## Geliştirme

Gerekenler: Node 22, Rust (stable) ve [Tauri ön koşulları](https://tauri.app/start/prerequisites/). Oyun içi mod için Java 25.

```bash
npm install
npm run tauri:dev
```

| Klasör | İçerik |
|---|---|
| `src/` | Arayüz: React ve TypeScript |
| `src-tauri/` | Launcher'ın motoru: Rust ve Tauri 2 |
| `companion/` | Oyun içi mod: ortak `core/`, her Minecraft sürümü için `versions/` |
| `site/` | westclient.app |
| `bot/` | Discord botu |
| `supabase/` | West hesabı, davet, yedek ve hata raporu tabloları |

### Testler

```bash
npx tsc --noEmit && node scripts/check-i18n.mjs
```

```bash
cargo test -p west-launcher
```

```bash
companion/test-game.sh fabric-26.3
```

Son komut oyunu gerçekten açar, menüleri gezer ve ekran görüntüsü alır. Aynı testler, kurulum dosyasının kurulup güncellenmesi ve kaldırılmasıyla birlikte GitHub'da her gönderimde çalışır; biri kalırsa sürüm yayınlanmaz.

## Lisans

[MIT](LICENSE). Minecraft, Mojang AB'nin ticari markasıdır; West Client resmî bir Minecraft ürünü değildir, Mojang ya da Microsoft ile ilişkisi yoktur.
