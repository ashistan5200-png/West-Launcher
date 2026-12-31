#!/usr/bin/env bash
# Gerçek oyun testi (ekransız makinede de çalışır). Ekran görüntüleri versions/<sürüm>/build/run/clientGameTest/screenshots altında kalır.
#   companion/test-game.sh fabric-26.3
set -euo pipefail
cd "$(dirname "$0")/versions/${1:?kullanım: test-game.sh <fabric-26.3|fabric-26.2|fabric-1.21.11>}"
export LIBGL_ALWAYS_SOFTWARE=1 SDL_VIDEO_FORCE_EGL=1
export XDG_RUNTIME_DIR=${XDG_RUNTIME_DIR:-$(mktemp -d)}
rm -rf build/run/clientGameTest
timeout "${TEST_TIMEOUT:-900}" xvfb-run -a -s "-screen 0 1280x720x24" ./gradlew --no-daemon ${GRADLE_ARGS:-} runClientGameTest
