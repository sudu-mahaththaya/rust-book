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

# Binary resolution: source checkout (cargo build) or release tarball (bin/)
BIN_SRC=""
if [ "$NO_BUILD" = 0 ] && [ -f Cargo.toml ]; then
  echo "==> Building RustBook (release)"
  cargo build --release
  BIN_SRC="target/release/rust-book"
elif [ -x target/release/rust-book ]; then
  BIN_SRC="target/release/rust-book"
elif [ -x bin/rust-book ]; then
  echo "==> Using prebuilt binary from release tarball"
  BIN_SRC="bin/rust-book"
else
  echo "error: no binary found — build from a checkout (cargo) or use the release tarball" >&2; exit 1
fi

if [ "$WITH_DATA" = 1 ]; then
  echo "==> Fetching offline data (voices + books) into $DATA_DIR"
  if [ -f scripts/fetch-data.sh ]; then
    bash scripts/fetch-data.sh "$DATA_DIR"
  else
    echo "    WARNING: scripts/fetch-data.sh missing in this package" >&2
  fi
fi

echo "==> Installing binary -> $BIN_DIR/rust-book"
mkdir -p "$BIN_DIR" "$DATA_DIR"
rm -f "$BIN_DIR/rust-book"
install -m 755 "$BIN_SRC" "$BIN_DIR/rust-book"

echo "==> Installing offline data -> $DATA_DIR"
# runtime needs only the built library (not the cloned sources) + tts/
# (--with-data already placed everything in $DATA_DIR; local copies are the fallback)
mkdir -p "$DATA_DIR/library"
if [ -f "$DATA_DIR/library/index.json" ]; then
  echo "    library already in place (fetched)"
elif [ -f library/index.json ]; then
  cp library/index.json library/texts.json "$DATA_DIR/library/" 2>/dev/null || true
  [ -d library/html ] && cp -a library/html "$DATA_DIR/library/"
  echo "    library (built books + index) copied"
else
  echo "    WARNING: library/index.json not found — run: bash scripts/fetch-data.sh $DATA_DIR" >&2
fi
if [ -d "$DATA_DIR/tts/piper" ]; then
  echo "    tts already in place (fetched)"
elif [ -d tts ]; then
  mkdir -p "$DATA_DIR/tts"
  cp -a tts/. "$DATA_DIR/tts/"
  echo "    tts (offline voices) copied"
else
  echo "    WARNING: tts/ not found — run: bash scripts/fetch-data.sh $DATA_DIR" >&2
fi

echo "==> Desktop entry + icon"
mkdir -p "$APP_DIR" "$ICON_DIR"
DESK_SRC="packaging/rust-book.desktop"; [ -f "$DESK_SRC" ] || DESK_SRC="share/applications/rust-book.desktop"
sed -e "s|@EXEC@|$BIN_DIR/rust-book|" "$DESK_SRC" > "$APP_DIR/rust-book.desktop"
chmod 644 "$APP_DIR/rust-book.desktop"
if [ -f assets/icon.svg ]; then cp assets/icon.svg "$ICON_DIR/rust-book.svg";
elif [ -f share/icons/hicolor/scalable/apps/rust-book.svg ]; then cp share/icons/hicolor/scalable/apps/rust-book.svg "$ICON_DIR/rust-book.svg"; fi
command -v gtk-update-icon-cache >/dev/null && gtk-update-icon-cache -q "$PREFIX/share/icons/hicolor" 2>/dev/null || true
command -v update-desktop-database >/dev/null && update-desktop-database "$APP_DIR" 2>/dev/null || true

echo
echo "✅ RustBook installed. Run it with:  rust-book"
echo "   (or find “RustBook” in your application menu)"
