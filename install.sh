#!/usr/bin/env bash
# RustBook installer — native Linux app (egui/eframe).
#   ./install.sh                  build + install to ~/.local (binary, data, menu entry)
#   ./install.sh --with-data      also download voices + build the offline book library
#   ./install.sh --no-build       use existing target/release/rust-book
#   PREFIX=/usr/local ./install.sh --with-data
set -euo pipefail
cd "$(dirname "$0")"
PREFIX="${PREFIX:-$HOME/.local}"
WITH_DATA=0; NO_BUILD=0
for a in "$@"; do
  case "$a" in
    --with-data) WITH_DATA=1 ;;
    --no-build) NO_BUILD=1 ;;
    *) echo "unknown option: $a" >&2; exit 2 ;;
  esac
done
DATA_DIR="$PREFIX/share/rust-book"
BIN_DIR="$PREFIX/bin"
APP_DIR="$PREFIX/share/applications"
ICON_DIR="$PREFIX/share/icons/hicolor/scalable/apps"

echo "==> Building RustBook (release)"
if [ "$NO_BUILD" = 0 ]; then
  cargo build --release
fi
test -x target/release/rust-book || { echo "error: target/release/rust-book missing (drop --no-build)" >&2; exit 1; }

if [ "$WITH_DATA" = 1 ]; then
  echo "==> Fetching offline data (voices + books) into $DATA_DIR"
  # fetch-data works relative to a checkout layout; run it in-repo then copy below.
  bash scripts/fetch-data.sh "$PWD"
fi

echo "==> Installing binary -> $BIN_DIR/rust-book"
mkdir -p "$BIN_DIR" "$DATA_DIR"
rm -f "$BIN_DIR/rust-book"
install -m 755 target/release/rust-book "$BIN_DIR/rust-book"

echo "==> Installing offline data -> $DATA_DIR"
# runtime needs only the built library (not the cloned sources) + tts/
mkdir -p "$DATA_DIR/library"
if [ -f library/index.json ]; then
  cp library/index.json library/texts.json "$DATA_DIR/library/" 2>/dev/null || true
  [ -d library/html ] && cp -a library/html "$DATA_DIR/library/"
  echo "    library (built books + index) copied"
else
  echo "    WARNING: library/index.json not found — run: bash scripts/fetch-data.sh $DATA_DIR" >&2
fi
if [ -d tts ]; then
  mkdir -p "$DATA_DIR/tts"
  cp -a tts/. "$DATA_DIR/tts/"
  echo "    tts (offline voices) copied"
else
  echo "    WARNING: tts/ not found — run: bash scripts/fetch-data.sh $DATA_DIR" >&2
fi

echo "==> Desktop entry + icon"
mkdir -p "$APP_DIR" "$ICON_DIR"
sed -e "s|@EXEC@|$BIN_DIR/rust-book|" packaging/rust-book.desktop > "$APP_DIR/rust-book.desktop"
chmod 644 "$APP_DIR/rust-book.desktop"
cp assets/icon.svg "$ICON_DIR/rust-book.svg"
command -v gtk-update-icon-cache >/dev/null && gtk-update-icon-cache -q "$PREFIX/share/icons/hicolor" 2>/dev/null || true
command -v update-desktop-database >/dev/null && update-desktop-database "$APP_DIR" 2>/dev/null || true

echo
echo "✅ RustBook installed. Run it with:  rust-book"
echo "   (or find “RustBook” in your application menu)"
