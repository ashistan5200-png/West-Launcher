#!/usr/bin/env bash
# West Client (Rust) .deb paketini üretir. Paket adı, .desktop dosyası ve simgeler klasik sürümün .deb'inden
# okunur; böylece apt eski paketi yerinde günceller (yan yana kurulum olmaz).
#
# Kullanım: build-deb.sh <klasik.deb> <west-client ikilisi> <companion klasörü> <sürüm> <çıktı.deb>
set -euo pipefail

CLASSIC_DEB=$1; CLIENT_BIN=$2; COMPANION_DIR=$3; VERSION=$4; OUT=$5
HERE=$(cd "$(dirname "$0")" && pwd)
WORK=$(mktemp -d)
trap 'rm -rf "$WORK"' EXIT

CL="$WORK/classic"; PKG="$WORK/pkg"
mkdir -p "$CL" "$PKG/DEBIAN"
dpkg-deb -x "$CLASSIC_DEB" "$CL"

NAME=$(dpkg-deb -f "$CLASSIC_DEB" Package)
CLASSIC_DEPENDS=$(dpkg-deb -f "$CLASSIC_DEB" Depends || true)
ARCH=$(dpkg-deb -f "$CLASSIC_DEB" Architecture)
CLASSIC_BIN="$CL/usr/bin/west-launcher"
[ -x "$CLASSIC_BIN" ] || { echo "HATA: klasik .deb içinde usr/bin/west-launcher yok" >&2; exit 1; }

# Klasik uygulamanın kaynak klasörü (Tauri: /usr/lib/<ürün adı>); klasik ikili companion'u burada arar
LIBDIR=$(cd "$CL/usr/lib" && ls -d */ | head -1 | tr -d /)
[ -n "$LIBDIR" ] || LIBDIR="West Client"

install -d "$PKG/usr/bin" "$PKG/usr/lib/$LIBDIR/companion" "$PKG/usr/share/applications"
install -m 0755 "$CLIENT_BIN" "$PKG/usr/bin/west-client"
install -m 0755 "$CLASSIC_BIN" "$PKG/usr/bin/west-launcher"
install -m 0644 "$COMPANION_DIR"/*.jar "$PKG/usr/lib/$LIBDIR/companion/"
# Rust uygulaması kaynakları usr/lib/west-client altında da arar
if [ "$LIBDIR" != "west-client" ]; then
  ln -s "$LIBDIR" "$PKG/usr/lib/west-client"
fi

# Simgeler klasik pakettekiyle aynı adlarla gelir
if [ -d "$CL/usr/share/icons" ]; then
  cp -a "$CL/usr/share/icons" "$PKG/usr/share/icons"
fi

# .desktop: klasik dosyanın adıyla yazılır (aynı yol = yerinde güncelleme); Exec ve MimeType güncellenir
DESKTOP_NAME=$(cd "$CL/usr/share/applications" && ls *.desktop | head -1)
if [ -n "$DESKTOP_NAME" ]; then
  sed -e 's|^Exec=.*|Exec=west-client %u|' \
      -e '/^MimeType=/d' \
      -e '/^StartupWMClass=/d' \
      "$CL/usr/share/applications/$DESKTOP_NAME" > "$PKG/usr/share/applications/$DESKTOP_NAME"
  printf 'MimeType=x-scheme-handler/westclient;\nStartupWMClass=west-client\n' >> "$PKG/usr/share/applications/$DESKTOP_NAME"
else
  DESKTOP_NAME="$NAME.desktop"
  install -m 0644 "$HERE/west-client.desktop" "$PKG/usr/share/applications/$DESKTOP_NAME"
fi

# Bağımlılıklar: klasiğinki + Rust uygulamasınınki
DEPENDS="libxkbcommon0, libfontconfig1, libgl1"
[ -n "$CLASSIC_DEPENDS" ] && DEPENDS="$CLASSIC_DEPENDS, $DEPENDS"
SIZE=$(du -sk "$PKG" | cut -f1)

cat > "$PKG/DEBIAN/control" <<CTL
Package: $NAME
Version: $VERSION
Architecture: $ARCH
Maintainer: West <noreply@users.noreply.github.com>
Installed-Size: $SIZE
Depends: $DEPENDS
Section: games
Priority: optional
Homepage: https://github.com/ashistan5200-png/West-Launcher
Description: West Client - Minecraft launcher
 Surumleri, modlari, skinleri ve ekran goruntulerini tek yerden yoneten Minecraft launcher.
CTL

# Kurulumdan sonra westclient:// bağlantılarını ve menüyü tazele (hata verirse kurulum bozulmaz)
cat > "$PKG/DEBIAN/postinst" <<'SH'
#!/bin/sh
set -e
if command -v update-desktop-database >/dev/null 2>&1; then update-desktop-database -q /usr/share/applications || true; fi
exit 0
SH
chmod 0755 "$PKG/DEBIAN/postinst"

mkdir -p "$(dirname "$OUT")"
dpkg-deb --root-owner-group --build "$PKG" "$OUT" >/dev/null
echo "$OUT yazıldı (paket: $NAME, masaüstü dosyası: $DESKTOP_NAME, kaynak klasörü: usr/lib/$LIBDIR)"
