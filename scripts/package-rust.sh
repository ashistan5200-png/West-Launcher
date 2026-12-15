#!/usr/bin/env bash
# West Client (Rust) kurulum dosyalarını üretir ve dist-rust/ altına sabit adlarla koyar.
#
#   scripts/package-rust.sh windows   West-Launcher-Setup.exe + West-Client-Setup.exe
#   scripts/package-rust.sh macos     West-Launcher-macOS.dmg + West-Client-macOS.dmg
#   scripts/package-rust.sh linux     West-Launcher-Linux.deb/.AppImage + West-Client-Linux.deb/.AppImage
#
# Her kurulum iki ikili taşır: west-client (Rust, ana) ve west-launcher (klasik Tauri, "Klasik sürüme geç" için).
# İki ad birden yüklenir: 0.8.x güncelleyicisi West-Launcher-*, yeni indirme sayfası West-Client-* arar.
# Depo kökünden çalıştırılır; CI'da runner'ın kendi işletim sistemi gerekir (çapraz derleme yok).
set -euo pipefail
export PYTHONUTF8=1

OS=${1:?kullanım: package-rust.sh <windows|macos|linux>}
ROOT=$(cd "$(dirname "$0")/.." && pwd)
cd "$ROOT"
DIST="$ROOT/dist-rust"
STAGE="$DIST/stage"
VERSION=$(node -p "require('./package.json').version")
rm -rf "$DIST"
mkdir -p "$DIST" "$STAGE/bin"
COMPANION="$ROOT/src-tauri/resources/companion"
ls "$COMPANION"/*.jar >/dev/null  # companion jar'ları yoksa burada dur

# Fazladan özellik (örn. skia) verilirse Rust derlemesine geçer: WEST_FEATURES=skia
FEATURES=()
[ -n "${WEST_FEATURES:-}" ] && FEATURES=(--features "$WEST_FEATURES")

# Her platformda aynı iki adlı kopya
publish() { # <üretilen dosya> <West-Launcher-… adı>
  cp "$1" "$DIST/$2"
  cp "$1" "$DIST/${2/West-Launcher/West-Client}"
}

# Paketleme için sürümü yazılmış geçici Packager yapılandırması (cargo-packager kökten çalışır)
packager_cfg() {
  sed "s/^version = .*/version = \"$VERSION\"/" crates/west-app/Packager.toml > "$ROOT/Packager.generated.toml"
}

ensure_packager() {
  command -v cargo-packager >/dev/null 2>&1 || cargo install cargo-packager --locked
}

case "$OS" in
  windows)
    cargo build --release -p west-app ${FEATURES[@]+"${FEATURES[@]}"}
    # Klasik uygulama NSIS paketiyle derlenir: hem ikilisi hem Tauri'nin NSIS araçları (makensis, eklentiler) buradan gelir
    npm ci
    npx tauri build --bundles nsis
    TAURI_NSI=$(find target -path '*nsis/x64/installer.nsi' -print -quit)
    [ -n "$TAURI_NSI" ] || { echo "HATA: Tauri'nin ürettiği installer.nsi bulunamadı" >&2; exit 1; }
    NSIS_DIR=$(dirname "$TAURI_NSI")
    NSIS_HOME="${LOCALAPPDATA:-$HOME/AppData/Local}/tauri/NSIS"
    [ -f "$NSIS_HOME/makensis.exe" ] || { echo "HATA: $NSIS_HOME/makensis.exe yok" >&2; exit 1; }
    win() { cygpath -w "$1"; }
    OUT="$DIST/West-Client-Setup.exe"
    PY=$(command -v python3 || command -v python)
    "$PY" crates/west-app/installer/make-installer.py "$TAURI_NSI" "$(win "$ROOT/target/release/west-client.exe")" "$(win "$OUT")" "$NSIS_DIR/west-client.nsi"
    (cd "$NSIS_DIR" && NSISDIR="$(win "$NSIS_HOME")" NSISCONFDIR="$(win "$NSIS_HOME")" "$NSIS_HOME/makensis.exe" -INPUTCHARSET UTF8 -V3 west-client.nsi)
    cp "$OUT" "$DIST/West-Launcher-Setup.exe"
    ;;

  macos)
    for t in aarch64-apple-darwin x86_64-apple-darwin; do
      cargo build --release -p west-app --target "$t" ${FEATURES[@]+"${FEATURES[@]}"}
    done
    lipo -create -output "$STAGE/bin/west-client" \
      target/aarch64-apple-darwin/release/west-client target/x86_64-apple-darwin/release/west-client
    npm ci
    npx tauri build --target universal-apple-darwin --no-bundle
    cp target/universal-apple-darwin/release/west-launcher "$STAGE/bin/west-launcher"
    chmod +x "$STAGE/bin/"*
    ensure_packager
    packager_cfg
    cargo packager --config Packager.generated.toml --formats app,dmg --release
    rm -f Packager.generated.toml
    DMG=$(find "$DIST/packager" -name '*.dmg' -print -quit)
    [ -n "$DMG" ] || { echo "HATA: .dmg üretilmedi" >&2; exit 1; }
    publish "$DMG" West-Launcher-macOS.dmg
    ;;

  linux)
    cargo build --release -p west-app ${FEATURES[@]+"${FEATURES[@]}"}
    npm ci
    npx tauri build --bundles deb   # klasik .deb: paket adı, .desktop ve simgeler buradan okunur
    CLASSIC_DEB=$(find target/release/bundle/deb -name '*.deb' -print -quit)
    [ -n "$CLASSIC_DEB" ] || { echo "HATA: klasik .deb bulunamadı" >&2; exit 1; }
    install -m 0755 target/release/west-client "$STAGE/bin/west-client"
    install -m 0755 target/release/west-launcher "$STAGE/bin/west-launcher"
    bash crates/west-app/packaging/linux/build-deb.sh "$CLASSIC_DEB" "$STAGE/bin/west-client" "$COMPANION" "$VERSION" "$STAGE/west-client.deb"
    publish "$STAGE/west-client.deb" West-Launcher-Linux.deb

    ensure_packager
    packager_cfg
    # cargo-packager AppRun'ı 0764 izniyle yazar; appimagetool "diğerleri çalıştıramaz" diye reddeder.
    # İlk deneme AppRun'ı indirir ve başarısız olur; izni düzeltip yeniden denenir.
    if ! cargo packager --config Packager.generated.toml --formats appimage --release; then
      find "$HOME/.cache" "$HOME/.local/share" -name 'AppRun-*' -exec chmod a+rx {} + 2>/dev/null || true
      rm -rf "$DIST/packager/.cargo-packager/appimage"
      cargo packager --config Packager.generated.toml --formats appimage --release
    fi
    rm -f Packager.generated.toml
    APPIMAGE=$(find "$DIST/packager" -name '*.AppImage' -print -quit)
    [ -n "$APPIMAGE" ] || { echo "HATA: .AppImage üretilmedi" >&2; exit 1; }
    publish "$APPIMAGE" West-Launcher-Linux.AppImage
    ;;

  *) echo "bilinmeyen işletim sistemi: $OS" >&2; exit 2 ;;
esac

rm -f "$ROOT/Packager.generated.toml"
echo "--- dist-rust ---"
ls -l "$DIST" | grep -v '^d' || true
