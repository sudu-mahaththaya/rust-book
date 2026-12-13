#!/usr/bin/env bash
# Fetch everything the app needs at runtime — into DATA_DIR (default: repo root).
#   • On-device AI voice models (tiny neural nets): Ryan ♂ high, Lily ♀ high, Mika 🌸 cute girl (LibriTTS speaker 100), Lessac ♀ medium — offline after this
#   • The 6 mdBook sources, built into library/html with the search index
# Works from a repo checkout (in-place) AND from an installed/curl layout:
# if DATA_DIR has no build_library.py, a shallow clone is used as a build
# workspace and only the runtime files are copied into DATA_DIR.
# rustdoc (std/core/cargo/…) is linked live from your local rustup toolchain by the app.
set -euo pipefail
DATA_DIR="${1:-$(cd "$(dirname "$0")/.." && pwd)}"
mkdir -p "$DATA_DIR"
REPO_URL="${RUSTBOOK_REPO_URL:-https://github.com/sudu-mahaththaya/rust-book.git}"
TMP_WORK=""

build_in() { # $1 = workspace dir containing build_library.py
  local W="$1"
  cd "$W"
  mkdir -p tts/voice library/src-books
  echo "==> Piper TTS binary"
  if [ ! -x tts/piper/piper ]; then
    curl -L --fail -o /tmp/piper.tar.gz \
      https://github.com/rhasspy/piper/releases/download/2023.11.14-2/piper_linux_x86_64.tar.gz
    tar -xzf /tmp/piper.tar.gz -C tts/ && rm -f /tmp/piper.tar.gz
  fi
  dl_voice() {
    local name="$1" rel="$2"
    [ -s "tts/voice/$name.onnx" ] && return 0
    echo "==> Voice $name"
    curl -L --fail -C - -o "tts/voice/$name.onnx" \
      "https://huggingface.co/rhasspy/piper-voices/resolve/main/en/$rel/$name.onnx"
    curl -L --fail -o "tts/voice/$name.onnx.json" \
      "https://huggingface.co/rhasspy/piper-voices/resolve/main/en/$rel/$name.onnx.json"
  }
  dl_voice en_US-ryan-high    en_US/ryan/high
  dl_voice en_US-lessac-medium en_US/lessac/medium
  dl_voice en_US-ljspeech-high en_US/ljspeech/high
  dl_voice en_US-libritts_r-medium en_US/libritts_r/medium   # Mika 🌸 cute girl (speaker 100)
  echo "==> Book sources (shallow clones)"
  for spec in \
    "book https://github.com/rust-lang/book" \
    "rust-by-example https://github.com/rust-lang/rust-by-example" \
    "nomicon https://github.com/rust-lang/nomicon" \
    "reference https://github.com/rust-lang/reference" \
    "edition-guide https://github.com/rust-lang/edition-guide" \
    "embedded-book https://github.com/rust-embedded/book"; do
    set -- $spec
    [ -d "library/src-books/$1/.git" ] || git clone --depth 1 -q "$2" "library/src-books/$1"
  done
  echo "==> Building books with mdbook"
  command -v mdbook >/dev/null || cargo install mdbook --locked -q
  command -v python3 >/dev/null || { echo "error: python3 required for build_library.py" >&2; exit 1; }
  python3 build_library.py
}

if [ -f "$DATA_DIR/build_library.py" ]; then
  build_in "$DATA_DIR"
else
  BASE_TMP="${TMPDIR:-$HOME/.cache/rust-book}"; mkdir -p "$BASE_TMP"
  TMP_WORK="$(mktemp -d -p "$BASE_TMP")"
  trap 'rm -rf "$TMP_WORK"' EXIT
  echo "==> No checkout in $DATA_DIR — cloning RustBook as a build workspace…"
  git clone --depth 1 -q "$REPO_URL" "$TMP_WORK/repo"
  build_in "$TMP_WORK/repo"
  echo "==> Installing runtime data -> $DATA_DIR"
  mkdir -p "$DATA_DIR/library" "$DATA_DIR/tts"
  cp "$TMP_WORK/repo/library/index.json" "$TMP_WORK/repo/library/texts.json" "$DATA_DIR/library/"
  cp -a "$TMP_WORK/repo/library/html" "$DATA_DIR/library/"
  cp -a "$TMP_WORK/repo/tts/." "$DATA_DIR/tts/"
fi
echo "✅ Done. Offline data ready in $DATA_DIR"
