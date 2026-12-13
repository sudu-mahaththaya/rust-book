#!/usr/bin/env bash
# 🦀 RustBook — one-line installer
#   curl -fsSL https://rust-book.sudu-mahaththaya.pages.dev  (see site)
#   curl -fsSL https://raw.githubusercontent.com/sudu-mahaththaya/rust-book/main/install-curl.sh | bash
# Downloads the latest release, installs the native app, and (by default)
# fetches the complete offline library + human voices (~300 MB, one time).
# Options: RB_NO_DATA=1 (skip data) · RUSTBOOK_TARBALL_URL=… (mirror/testing)
#          PREFIX=/usr/local (install location, default ~/.local)
set -euo pipefail
REPO="${RUSTBOOK_REPO:-sudu-mahaththaya/rust-book}"
echo "🦀 RustBook — read at the speed of focus"
URL="${RUSTBOOK_TARBALL_URL:-}"
if [ -z "$URL" ]; then
  echo "==> Finding the latest release…"
  URL="$(curl -fsSL "https://api.github.com/repos/$REPO/releases/latest" \
    | grep -o 'https://[^"]*linux-x86_64\.tar\.gz' | head -n1 || true)"
fi
[ -n "$URL" ] || { echo "error: could not find a release tarball (offline?). Try: git clone https://github.com/$REPO && ./install.sh --with-data" >&2; exit 1; }
BASE_TMP="${TMPDIR:-$HOME/.cache/rust-book}"; mkdir -p "$BASE_TMP"
TMP="$(mktemp -d -p "$BASE_TMP")"
trap 'rm -rf "$TMP"' EXIT
echo "==> Downloading $URL"
curl -fL --progress-bar -o "$TMP/pkg.tar.gz" "$URL"
tar -xzf "$TMP/pkg.tar.gz" -C "$TMP"
PKG="$(dirname "$(find "$TMP" -maxdepth 3 -name install.sh | head -n1)")"
[ -n "$PKG" ] && [ -f "$PKG/install.sh" ] || { echo "error: install.sh not found in tarball" >&2; exit 1; }
cd "$PKG"
if [ "${RB_NO_DATA:-0}" = "1" ]; then
  echo "==> Installing app only (RB_NO_DATA=1)…"
  bash ./install.sh
else
  echo "==> Installing app + complete offline library (one-time download)…"
  bash ./install.sh --with-data
fi
