# SignPath Foundation başvurusu

Ücretsiz kod imzası için. Kabul edilirse Windows'taki "bilgisayarınızı korudu" uyarısı zamanla kalkar; yayıncı adı "SignPath Foundation" görünür.

## Göndermeden önce (sende)

- [ ] GitHub hesabında iki adımlı doğrulama açık olsun (SignPath şart koşuyor).
- [ ] `src/assets/west_lobby.mp3` müziğinin kaynağını ve lisansını yaz. Kurulum dosyasında açık lisanslı olmayan parça bulunamaz; lisansı belli değilse müziği değiştirmemiz gerekir.
- [ ] Bu değişiklikler yayında olsun: sitedeki "Code signing policy" bölümü başvuruda aranıyor.
- [ ] Başvuru: https://signpath.org/apply

## Forma yazılacaklar

**Project name:** West Client

**Repository:** https://github.com/ashistan5200-png/West-Launcher

**Homepage:** https://westclient.app

**Download page:** https://github.com/ashistan5200-png/West-Launcher/releases

**Privacy policy:** https://westclient.app/gizlilik.html

**License:** MIT

**Tagline:** A free, open source Minecraft launcher.

**Description:**

> West Client is a free, open source Minecraft launcher for Windows and Linux, built with Tauri (Rust) and React. It installs and runs isolated game profiles with Vanilla, Fabric, Quilt, Forge and NeoForge, finds mods on Modrinth and CurseForge, explains crashes, and backs up worlds. It includes an open source companion mod that adds an in-game menu and HUD. There are no ads and no usage analytics; crash reports are off by default.

**What will be signed:** The Windows installer (`West-Client-Setup.exe`, NSIS, per-user install with an uninstaller). It is built only from this repository by GitHub Actions. The build runs automated tests and then installs, upgrades, starts and uninstalls the result before anything is published.

**Team:** One maintainer (author, reviewer and approver): https://github.com/ashistan5200-png

## Kabul edilince

`site/gizlilik.html` içindeki "Code signing policy" bölümüne şu cümle eklenir (SignPath istiyor): "Free code signing provided by SignPath.io, certificate by SignPath Foundation".

SignPath'te proje adı `west-client`, imza ilkesi `release-signing`, yapı tanımı `.signpath/artifact-configuration.xml` olsun. Sonra GitHub'da depo ayarlarından (Settings → Secrets and variables → Actions):

- **Variables:** `SIGNPATH_ORGANIZATION_ID`
- **Secrets:** `SIGNPATH_API_TOKEN`

Anahtarı sohbete yazma; doğrudan GitHub'a gir. Değişken eklenince yayın hattı kurulum dosyasını kendiliğinden imzaya gönderir, sen SignPath'te onaylayınca yayınlar. Değişken yokken yayın bugünkü gibi imzasız çalışır.
