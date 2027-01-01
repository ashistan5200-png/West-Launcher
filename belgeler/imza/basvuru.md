# SignPath Foundation başvurusu

> **1 Ocak 2027: kabul edilmedi.** Gerekçe proje kalitesi değil, henüz yeterince tanınmaması (GitHub yıldızı, katkıcı, bağımsız yazı ve videolar). Proje tanınınca yeniden başvurulabilir; aşağıdaki hazırlık o zaman için duruyor.

Ücretsiz kod imzası için. Kabul edilirse Windows'taki "bilgisayarınızı korudu" uyarısı zamanla kalkar; yayıncı adı "SignPath Foundation" görünür.

## Göndermeden önce (sende)

- [ ] GitHub hesabında iki adımlı doğrulama açık olsun (SignPath şart koşuyor).
- [x] Lobi müziği (`src/assets/west_lobby.mp3`) bu proje için Claude'a yaptırıldı; depoyla birlikte MIT lisansında.
- [ ] Bu değişiklikler yayında olsun: sitedeki "Code signing policy" bölümü başvuruda aranıyor.
- [ ] GitHub'da deponun açıklamasını ve site adresini doldur (Settings yanındaki dişli: "A free, open source Minecraft launcher", https://westclient.app); şu an ikisi de boş.
- [ ] Başvuru: https://signpath.org/apply

## Koşullar: durum

| SignPath'in şartı | Durum |
|---|---|
| Açık kaynak lisansı (MIT), tüm kütüphaneler açık lisanslı | Tamam (npm ve Rust paketleri tarandı) |
| Kurulumda gizlilik bilgisi, veri gönderimi kapatılabilir | Tamam (kurulum sayfası; "Birlikte oyna" ve hata raporu izinle açılır) |
| Kaldırma programı, yayınlanmış sürüm, otomatik derleme | Tamam |
| Sitede "Code signing policy" | Yayınlanınca tamam |
| Müziğin lisansı | Tamam (proje için üretildi) |
| İki adımlı doğrulama | **Sende** |
| Bilinirlik ("a certain verifiable reputation") | **Zayıf:** depo yeni, 1 yıldız, sürüm başına en çok 26 indirme |

Bilinirlik yüzünden reddedilme ihtimali yüksek. Başvuru ücretsiz; reddedilirse yıldız ve indirme artınca yeniden denenir.

## Reddedilirse

1. **Certum Open Source Code Signing:** ücretli (mağazada 69 €'dan başlıyor, 1 yıl), kimlik doğrulaması ister, bireylere verilir. İmzada "Open Source Developer" ve gerçek adın görünür. https://shop.certum.eu/open-source-code-signing-on-simplysign.html
2. **Microsoft Store:** bireysel kayıt ücretsiz; MSIX paketini Microsoft imzalar. Ayrı bir paket biçimi ve mağaza incelemesi gerekir.

## Forma yazılacaklar

**Project name:** West Client

**Repository:** https://github.com/ashistan5200-png/West-Launcher

**Homepage:** https://westclient.app

**Download page:** https://github.com/ashistan5200-png/West-Launcher/releases

**Privacy policy:** https://westclient.app/gizlilik.html

**License:** MIT

**Tagline:** A free, open source Minecraft launcher.

**Description:**

> West Client is a free, open source Minecraft launcher for Windows and Linux, built with Tauri (Rust) and React. It installs and runs isolated game profiles with Vanilla, Fabric, Quilt, Forge and NeoForge, finds mods on Modrinth and CurseForge, explains crashes, and backs up worlds. It includes an open source companion mod that adds an in-game menu and HUD. There are no ads and no usage analytics; crash reports and invite sharing are off unless the user turns them on.

**Reputation:**

> West Client is a young project with a small but growing user base. It has been public and actively developed since November 2026, with more than 80 releases and over 700 release downloads (including automatic updates). Releases and download counts: https://github.com/ashistan5200-png/West-Launcher/releases. Every release is built and tested on GitHub Actions: https://github.com/ashistan5200-png/West-Launcher/actions

**Maintainer type:** Individual · **Build system:** GitHub Actions · **Company:** boş

**What will be signed:** The Windows installer (`West-Client-Setup.exe`, NSIS, per-user install with an uninstaller). It is built only from this repository by GitHub Actions. The build runs automated tests and then installs, upgrades, starts and uninstalls the result before anything is published.

**Team:** One maintainer (author, reviewer and approver): https://github.com/ashistan5200-png

## Kabul edilince

`site/gizlilik.html` içindeki "Code signing policy" bölümüne şu cümle eklenir (SignPath istiyor): "Free code signing provided by SignPath.io, certificate by SignPath Foundation".

SignPath'te proje adı `west-client`, imza ilkesi `release-signing`, yapı tanımı `.signpath/artifact-configuration.xml` olsun. Sonra GitHub'da depo ayarlarından (Settings → Secrets and variables → Actions):

- **Variables:** `SIGNPATH_ORGANIZATION_ID`
- **Secrets:** `SIGNPATH_API_TOKEN`

Anahtarı sohbete yazma; doğrudan GitHub'a gir. Değişken eklenince yayın hattı kurulum dosyasını kendiliğinden imzaya gönderir, sen SignPath'te onaylayınca yayınlar. Değişken yokken yayın bugünkü gibi imzasız çalışır.
