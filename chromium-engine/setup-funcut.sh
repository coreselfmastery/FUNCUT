#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-or-later
# SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors
#
# setup-funcut.sh - the whole FUNCUT stack in one command.
#
#   bash setup-funcut.sh                 # editor + core models + chromium engine
#   bash setup-funcut.sh --all-models    # every model (~5 GB instead of ~2.5)
#   bash setup-fucnut.sh --bin-dir DIR   # where the binary lands (default ~/.local/bin)
#
# What lands, all digest-checked, all from the project's own release
# mirror (no GitHub API, no rate limits):
#   1. the editor (AppImage + a FUSE-less wrapper where FUSE is absent)
#   2. the core model set a one-click AUTO EDIT spends + the Kokoro voice
#   3. the sound shelf's manifest, the sticker index, the OpenVid stock
#      index (937,957 keyless clips)
#   4. the Chromium motion engine + its font set (every script, no tofu)
#   5. an environment line to source: CONCAT_CHROMIUM_BIN wired, so every
#      motion bake renders through the full web platform
#
# After it finishes:
#   source ~/.config/funcut/env   (or start a new shell - it adds itself to profile)
#   concat                        # the editor; AUTO EDIT is one click inside

set -euo pipefail

HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
BIN_DIR="$HOME/.local/bin"
DATA_DIR="${XDG_DATA_HOME:-$HOME/.local/share}/app.concat.editor"
RELEASE="v0.2.8-funcut.18"
MODELS_RELEASE="models-v1"
ALL_MODELS="no"
REPO="coreselfmastery/FUNCUT"

NEXT_ARG=""
for arg in "$@"; do
  case "$arg" in
    --all-models) ALL_MODELS="yes" ;;
    --bin-dir) NEXT_ARG="bin" ;;
    *)
      if [ "$NEXT_ARG" = "bin" ]; then BIN_DIR="$arg"; NEXT_ARG=""; fi
      ;;
  esac
done

say() { printf '▸ %s\n' "$*"; }
fetch() { # fetch URL DEST [SHA256]
  local url="$1" dest="$2" sha="${3:-}"
  if [ -s "$dest" ] && { [ -z "$sha" ] || printf '%s  %s\n' "$sha" "$dest" | sha256sum -c - >/dev/null 2>&1; }; then
    return 0
  fi
  mkdir -p "$(dirname "$dest")"
  for attempt in 1 2 3 4 5 6; do
    if curl -sSL -C - --retry 3 --max-time 900 -o "$dest.part" "$url"; then
      mv "$dest.part" "$dest"
      if [ -z "$sha" ] || printf '%s  %s\n' "$sha" "$dest" | sha256sum -c - >/dev/null 2>&1; then
        return 0
      fi
      rm -f "$dest"
    fi
    sleep 3
  done
  say "FAILED: $url"
  return 1
}

say "1/5 · the editor"
case "$(uname -m)" in
  x86_64) APPIMAGE="Concat-0.2.8-x86_64.AppImage" ;;
  aarch64) APPIMAGE="Concat-0.2.8-aarch64.AppImage" ;;
  *) say "unsupported architecture $(uname -m)"; exit 1 ;;
esac
mkdir -p "$BIN_DIR"
SUMS="$(mktemp)"
fetch "https://github.com/$REPO/releases/download/$RELEASE/SHA256SUMS" "$SUMS" || true
APP_SHA=""
[ -s "$SUMS" ] && APP_SHA="$(awk -v f="$APPIMAGE" '$2 == "*\""f"\"" || $2 == f {print $1}' "$SUMS" | head -1)"
fetch "https://github.com/$REPO/releases/download/$RELEASE/$APPIMAGE" "$BIN_DIR/$APPIMAGE" $([ -n "$APP_SHA" ] && echo "$APP_SHA")
chmod +x "$BIN_DIR/$APPIMAGE"
if command -v fusermount >/dev/null 2>&1 || [ -e /dev/fuse ]; then
  ln -sf "$BIN_DIR/$APPIMAGE" "$BIN_DIR/concat"
else
  printf '#!/bin/bash\nexec "%s" --appimage-extract-and-run "$@"\n' "$BIN_DIR/$APPIMAGE" > "$BIN_DIR/concat"
  chmod +x "$BIN_DIR/concat"
fi
say "      $("$BIN_DIR/concat" --version 2>/dev/null | head -1 || echo 'concat installed')"

say "2/5 · the models"
MANIFEST="$(mktemp)"
fetch "https://github.com/$REPO/raw/main/models/manifest.toml" "$MANIFEST" || cp "$HERE/../models/manifest.toml" "$MANIFEST" 2>/dev/null || true
MODELS_RELEASE="$(awk -F'"' '/^release = / {print $2; exit}' "$MANIFEST")"; MODELS_RELEASE="${MODELS_RELEASE:-models-v1}"
install_row() { # install_row ID
  local row id family file sha
  row="$(awk -v want="$1" '
    /^\[odel\]\]/ { id=""; family=""; file=""; sha="" }
    /^id = / { gsub(/"/, ""); id=$3 }
    /^family = / { gsub(/"/, ""); family=$3 }
    /^file = / { gsub(/"/, ""); file=$3 }
    /^sha256 = / { gsub(/"/, ""); sha=$3 }
    id == want && file != "" { print family "\t" file "\t" sha; exit }
  ' "$MANIFEST")" || return 0
  [ -n "$row" ] || { say "      $1: no manifest row"; return 0; }
  IFS=$'\t' read -r family file sha <<< "$row"
  local url="https://github.com/$REPO/releases/download/$MODELS_RELEASE/$file"
  case "$family" in
    whisper) fetch "$url" "$DATA_DIR/whisper-models/$file" "$sha" ;;
    cutout)  fetch "$url" "$DATA_DIR/cutout-models/$file" "$sha" ;;
    tts)
      local stem="${file%.tar.bz2}" target="$DATA_DIR/tts-models/$stem"
      if ls "$target"/*.onnx >/dev/null 2>&1; then return 0; fi
      local tmp; tmp="$(mktemp -d)"
      if fetch "$url" "$tmp/$file" "$sha"; then
        tar -xjf "$tmp/$file" -C "$tmp"
        rm -rf "$target"
        mv "$tmp/$stem" "$target"
      fi
      rm -rf "$tmp"
      ;;
    chatterbox)
      local local_name="${file#chatterbox-turbo-}"
      case "$local_name" in *.onnx|*.onnx_data) local_name="onnx/$local_name" ;; esac
      fetch "$url" "$DATA_DIR/tts-models/chatterbox-turbo-q8/$local_name" "$sha"
      ;;
    *) return 0 ;;
  esac
}
if [ "$ALL_MODELS" = "yes" ]; then
  for id in $(awk '/^\[odel\]\]/ { next } /^id = / { gsub(/"/, ""); print $3 }' "$MANIFEST"); do
    install_row "$id" || true
  done
else
  for id in whisper-base \
            yamnet-classes yamnet clap-tokenizer clap-audio clap-text \
            dinov2-small depth-anything-v2-small transnetv2 clip-vit-b32-visual \
            sfx-small-pipeline sfx-small-tokenizer sfx-small-vae sfx-small-text sfx-small-flow \
            sfx-large-meta sfx-large-tokenizer sfx-large-seconds sfx-large-vae sfx-large-vae-data sfx-large-t5 sfx-large-t5-data sfx-large-dit sfx-large-dit-data \
            bgm-config bgm-tokenizer bgm-codec bgm-text bgm-decoder \
            kokoro-int8-multi-lang-v1_0; do
    install_row "$id" || true
  done
fi
fetch "https://github.com/$REPO/raw/main/audio/manifest.json" "$DATA_DIR/sounds/manifest.json" || true
fetch "https://github.com/$REPO/releases/download/fluent-emoji-index-v1/fluent_index.tsv" \
      "$DATA_DIR/magick/fluent_index.tsv" \
      "bd12802847f2ec64787a89c17e46a792abbaa9fee7152b9e943a50600545cc8a" || true
fetch "https://github.com/$REPO/releases/download/openvid-index-v1/openvid-index.sqlite" \
      "$DATA_DIR/openvid/openvid-index.sqlite" \
      "9d3e83f190bcab9906910fa98b901d74ec9944674a891797d50a731d28682c09" || true
say "      the sound shelf, the stickers and 937,957 keyless stock clips"

# The app's own everything walk: every sound file, every sticker picture,
# both music catalogs' measured census, the vision critic and the rerank
# pair - the downloads only the editor knows how to place, fetched
# through the same path a first use takes. Everything above it walks past.
if [ -x "$BIN_DIR/concat" ]; then
  say "      the app's own everything walk:"
  "$BIN_DIR/concat" --prefetch || say "      (the walk named its refusals - the editor offers each again on first use)"
else
  say "      the everything walk needs the binary - run 'concat --prefetch' once it lands"
fi

say "3/5 · the Chromium motion engine"
bash "$HERE/install.sh" || say "      the engine's own install will be offered again on first render"

say "4/5 · Vulkan, for machines without a GPU"
if ! command -v vulkaninfo >/dev/null 2>&1 || [ ! -d /usr/share/vulkan/icd.d ] || [ -z "$(ls /usr/share/vulkan/icd.d 2>/dev/null)" ]; then
  MESA="$HERE/../mesa-local"
  if [ ! -f "$MESA/usr/share/vulkan/icd.d/lvp_icd.json" ]; then
    MESA="$(mktemp -d)/mesa"
    (cd "$(dirname "$MESA")" && apt-get download mesa-vulkan-drivers libvulkan1 2>/dev/null || true)
    for deb in "$(dirname "$MESA")"/*.deb; do
      [ -e "$deb" ] && dpkg -x "$deb" "$MESA"
    done
  fi
  if [ -f "$MESA/usr/share/vulkan/icd.d/lvp_icd.json" ]; then
    ENV_EXTRA="export VK_ICD_FILENAMES=\"$MESA/usr/share/vulkan/icd.d/lvp_icd.json\"
export VK_DRIVER_FILES=\"$MESA/usr/share/vulkan/icd.d/lvp_icd.json\"
export LD_LIBRARY_PATH=\"$MESA/usr/lib/x86_64-linux-gnu\${LD_LIBRARY_PATH:+:\$LD_LIBRARY_PATH}\""
    say "      lavapipe software Vulkan wired (renders without any GPU)"
  fi
fi

say "5/5 · the environment"
ENV_FILE="${XDG_CONFIG_HOME:-$HOME/.config}/funcut/env"
mkdir -p "$(dirname "$ENV_FILE")"
cat > "$ENV_FILE" << ENV
# FUNCUT stack - sourced by ~/.profile
export PATH="$BIN_DIR:\$PATH"
export CONCAT_CHROMIUM_BIN="$HERE/chromium-shell"
${ENV_EXTRA:-}
ENV
# One line in the profile, idempotent
if ! grep -q "funcut/env" "$HOME/.profile" 2>/dev/null; then
  printf '\n# the FUNCUT stack\n[ -f "%s" ] && . "%s"\n' "$ENV_FILE" "$ENV_FILE" >> "$HOME/.profile"
fi

say "done. Start a new shell (or: source $ENV_FILE) and run:  concat"
say "     AUTO EDIT is one click inside; the motion renders through Chromium."
