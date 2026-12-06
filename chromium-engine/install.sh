#!/bin/sh
# SPDX-License-Identifier: AGPL-3.0-or-later
# SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors
#
# Installs the chromium engine's runtime pieces:
#   - chrome-headless-shell (the headless-only chromium Remotion uses)
#   - a curated OFL display-font set for identical renders everywhere
# Works on PCs, containers and Kaggle (no root needed for the shell).

set -e
HERE="$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)"
OS="$(uname -s)"
ARCH="$(uname -m)"
[ "$ARCH" = "x86_64" ] && SYS="linux64"
[ "$ARCH" = "aarch64" ] && SYS="linux-arm64"

# ---------------------------------------------------------------- chromium
have_chromium() {
  if [ -n "$GC_CHROMIUM" ] && [ -x "$GC_CHROMIUM" ]; then return 0; fi
  for b in chromium chromium-browser google-chrome google-chrome-stable chrome-headless-shell; do
    command -v "$b" >/dev/null 2>&1 && return 0
  done
  [ -x "$HERE/chrome-headless-shell-$SYS/chrome-headless-shell" ] && return 0
  return 1
}

if ! have_chromium; then
  echo "fetching chrome-headless-shell..."
  # The version line: "Stable" names the channel object, and the version
  # key can sit behind any sibling ("channel" comes first today) - the
  # pattern holds on the Stable object's own span ([^}]*) so a reorder
  # on Google's side is still the Stable version, never Beta's.
  VER="$(curl -fsSL https://googlechromelabs.github.io/chrome-for-testing/last-known-good-versions.json \
    | sed -n 's/.*"Stable":[^}]*"version": *"\([^"]*\)".*/\1/p' | head -1)"
  if [ -z "$VER" ]; then
    echo "could not resolve a stable chromium version; install chromium via apt and re-run" >&2
    exit 1
  fi
  curl -sSL -o /tmp/gc-chs.zip \
    "https://storage.googleapis.com/chrome-for-testing-public/${VER}/${SYS}/chrome-headless-shell-${SYS}.zip"
  unzip -oq /tmp/gc-chs.zip -d "$HERE"
  rm -f /tmp/gc-chs.zip
  chmod +x "$HERE/chrome-headless-shell-$SYS/chrome-headless-shell"
  echo "installed chrome-headless-shell $VER"
else
  echo "chromium: found"
fi

# ------------------------------------------------------------------ fonts
# OFL fonts so a render on a laptop, a container and Kaggle looks the same.
FONTS_DIR="$HERE/fonts"
mkdir -p "$FONTS_DIR"
fetch_font() {
  name="$1"; url="$2"
  if [ ! -s "$FONTS_DIR/$name" ]; then
    curl -sSL -o "$FONTS_DIR/$name" "$url" || { rm -f "$FONTS_DIR/$name"; return 1; }
    echo "font: $name"
  fi
}
BASE="https://github.com/google/fonts/raw/main/ofl"
fetch_font Inter.ttf "$BASE/inter/Inter%5Bopsz%2Cwght%5D.ttf" || true
fetch_font Montserrat.ttf "$BASE/montserrat/Montserrat%5Bwght%5D.ttf" || true
fetch_font BebasNeue.ttf "$BASE/bebasneue/BebasNeue-Regular.ttf" || true
fetch_font PlayfairDisplay.ttf "$BASE/playfairdisplay/PlayfairDisplay%5Bwght%5D.ttf" || true
# The file stem IS the @font-face family, and the preset CSS spells the
# families exactly these ways - "JetBrains Mono" for the mono chains,
# "Archivo" (the variable family, weights 100-900) for the display
# chains. The stem-spelled JetBrainsMono.ttf this line used to fetch
# never matched "JetBrains Mono" in a single font-family list, so every
# card's mono type silently fell to DejaVu Sans Mono on exactly the
# machines that ran this installer.
fetch_font "JetBrains Mono.ttf" "$BASE/jetbrainsmono/JetBrainsMono%5Bwght%5D.ttf" || true
fetch_font "Archivo.ttf" "$BASE/archivo/Archivo%5Bwdth%2Cwght%5D.ttf" || true
fetch_font ArchivoBlack.ttf "$BASE/archivoblack/ArchivoBlack-Regular.ttf" || true
fetch_font SpaceGrotesk.ttf "$BASE/spacegrotesk/SpaceGrotesk%5Bwght%5D.ttf" || true

# Script fonts, so every language renders - CJK, Arabic, Hebrew, the
# Indic shelves, Thai - and not tofu. File names carry spaces on
# purpose: the staged @font-face family is the file stem, and the
# runtime's fallback chains spell the families exactly these ways.
# Each is best-effort; a language that cannot download renders with
# the system's own fonts, never a refused render.
fetch_font "Noto Sans SC.ttf" "$BASE/notosanssc/NotoSansSC%5Bwght%5D.ttf" || true
fetch_font "Noto Sans JP.ttf" "$BASE/notosansjp/NotoSansJP%5Bwght%5D.ttf" || true
fetch_font "Noto Sans KR.ttf" "$BASE/notosanskr/NotoSansKR%5Bwght%5D.ttf" || true
fetch_font "Noto Sans Arabic.ttf" "$BASE/notosansarabic/NotoSansArabic%5Bwdth%2Cwght%5D.ttf" || true
fetch_font "Noto Sans Hebrew.ttf" "$BASE/notosanshebrew/NotoSansHebrew%5Bwdth%2Cwght%5D.ttf" || true
fetch_font "Noto Sans Devanagari.ttf" "$BASE/notosansdevanagari/NotoSansDevanagari%5Bwdth%2Cwght%5D.ttf" || true
fetch_font "Noto Sans Bengali.ttf" "$BASE/notosansbengali/NotoSansBengali%5Bwdth%2Cwght%5D.ttf" || true
fetch_font "Noto Sans Thai.ttf" "$BASE/notosansthai/NotoSansThai%5Bwdth%2Cwght%5D.ttf" || true
fetch_font "Noto Sans.ttf" "$BASE/notosans/NotoSans%5Bwdth%2Cwght%5D.ttf" || true

# --------------------------------------------------------------- frameworks
# The vendored JavaScript shelf (~12 MB, sha-pinned): react, three, R3F,
# drei, rapier, pixi, gsap, anime, p5, paper, opentype, tone, d3,
# curtains, lottie, matter, babel (TypeScript/TSX), tailwind. Best-effort
# like the fonts: a machine that cannot reach the CDNs still renders
# timelines and scenes that never name a framework.
if command -v python3 >/dev/null 2>&1; then
  if [ ! -f "$HERE/vendor/manifest.json" ]; then
    echo "pinning the framework shelf..."
    python3 "$HERE/fetch-vendor.py" || echo "framework shelf not fetched (offline?); template/protocol renders still work" >&2
  else
    echo "framework shelf: found"
  fi
else
  echo "python3 not found; skipping the framework shelf" >&2
fi

echo "done. verify with: $HERE/geneva-chromium --version"
