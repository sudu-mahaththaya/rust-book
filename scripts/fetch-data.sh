#!/usr/bin/env bash
# Fetch everything the app needs at runtime — into DATA_DIR (default: repo root).
#   • Piper TTS binary + voices (Ryan ⭐ high quality, Lessac medium) — offline after this
#   • The 6 mdBook sources, built into library/html with the search index
# Book content is built from the official public sources (see NOTICE.md);
# rustdoc (std/core/cargo/…) is linked live from your local rustup toolchain by the app.
set -euo pipefail
DATA_DIR="${1:-$(cd "$(dirname "$0")/.." && pwd)}"
cd "$DATA_DIR"
mkdir -p tts/voice library/src-books

echo "==> Piper TTS binary"
if [ ! -x tts/piper/piper ]; then
  curl -L --fail -o /tmp/piper.tar.gz \
    https://github.com/rhasspy/piper/releases/download/2023.11.14-2/piper_linux_x86_64.tar.gz
  tar -xzf /tmp/piper.tar.gz -C tts/ && rm -f /tmp/piper.tar.gz
fi

dl_voice() { # name path-under-en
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
[ -f build_library.py ] || { echo "error: build_library.py not found in $DATA_DIR (run from a repo checkout)" >&2; exit 1; }
python3 build_library.py
echo "Done. Data ready in $DATA_DIR"
