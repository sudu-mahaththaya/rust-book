#!/usr/bin/env bash
# Remove RustBook. Default keeps your offline library; pass --purge-data to delete it too.
set -euo pipefail
PREFIX="${PREFIX:-$HOME/.local}"
rm -f "$PREFIX/bin/rust-book"
rm -f "$PREFIX/share/applications/rust-book.desktop"
rm -f "$PREFIX/share/icons/hicolor/scalable/apps/rust-book.svg"
if [ "${1:-}" = "--purge-data" ]; then
  rm -rf "$PREFIX/share/rust-book"
  echo "Removed app + offline data ($PREFIX/share/rust-book)"
else
  echo "Removed app. Offline data kept in $PREFIX/share/rust-book (use --purge-data to delete)"
fi
command -v gtk-update-icon-cache >/dev/null && gtk-update-icon-cache -q "$PREFIX/share/icons/hicolor" 2>/dev/null || true
