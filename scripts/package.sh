#!/usr/bin/env bash
# West Client kurulum dosyalarını üretir ve dist-kurulum/ altına sabit adlarla koyar.
#
#   scripts/package.sh windows   West-Client-Setup.exe
#   scripts/package.sh linux     West-Client-Linux.deb + West-Client-Linux.AppImage
#
# Her dosya West-Launcher-* adıyla da yüklenir: kurulu uygulamalar güncellemeyi bu adla arar.
# Depo kökünden, hedef işletim sisteminde çalıştırılır (çapraz derleme yok).
set -euo pipefail

OS=${1:?kullanım: package.sh <windows|linux>}
cd "$(dirname "$0")/.."
DIST=dist-kurulum
rm -rf "$DIST"
mkdir -p "$DIST"
ls src-tauri/resources/companion/*.jar >/dev/null  # companion jar'ları yoksa burada dur

publish() { # <bulunacak klasör> <desen> <ad>
  local f
  f=$(find "$1" -name "$2" -print -quit)
  [ -n "$f" ] || { echo "HATA: $1/$2 üretilmedi" >&2; exit 1; }
  cp "$f" "$DIST/West-Client-$3"
  cp "$f" "$DIST/West-Launcher-$3"
}

npm ci
rm -rf target/release/bundle
case "$OS" in
  windows)
    npx tauri build --bundles nsis
    publish target/release/bundle/nsis '*-setup.exe' Setup.exe
    ;;
  linux)
    npx tauri build --bundles deb,appimage
    publish target/release/bundle/deb '*.deb' Linux.deb
    publish target/release/bundle/appimage '*.AppImage' Linux.AppImage
    ;;
  *) echo "bilinmeyen işletim sistemi: $OS" >&2; exit 2 ;;
esac
ls -l "$DIST"
