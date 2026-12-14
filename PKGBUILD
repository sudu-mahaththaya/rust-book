# Maintainer: RustBook contributors
pkgname=rust-book
pkgver=1.0.15
pkgrel=1
pkgdesc="Complete offline Rust library with word-focus reading and human offline narration"
arch=('x86_64')
url="https://github.com/sudu-mahaththaya/rust-book"
license=('MIT' 'Apache-2.0')
depends=('libxkbcommon' 'libwayland' 'mesa' 'pipewire-pulse')
makedepends=('cargo' 'git' 'mdbook' 'python')
source=("git+$url.git#tag=v$pkgver")
sha256sums=('SKIP')

build() {
  cd "$srcdir/rust-book"
  cargo build --release
}

package() {
  cd "$srcdir/rust-book"
  install -Dm755 target/release/rust-book "$pkgdir/usr/bin/rust-book"
  install -Dm644 assets/icon.svg "$pkgdir/usr/share/icons/hicolor/scalable/apps/rust-book.svg"
  sed "s|@EXEC@|/usr/bin/rust-book|" packaging/rust-book.desktop > "$pkgdir/usr/share/applications/rust-book.desktop"
  install -Dm644 LICENSE-MIT "$pkgdir/usr/share/licenses/$pkgname/LICENSE-MIT"
  install -Dm644 LICENSE-APACHE "$pkgdir/usr/share/licenses/$pkgname/LICENSE-APACHE"
  # Offline library + voices (built/fetched data, if present in the source tree):
  install -dm755 "$pkgdir/usr/share/rust-book"
  if [ -f library/index.json ]; then
    cp library/index.json "$pkgdir/usr/share/rust-book/library/" 2>/dev/null || true
    cp library/texts.json "$pkgdir/usr/share/rust-book/library/" 2>/dev/null || true
    [ -d library/html ] && cp -a library/html "$pkgdir/usr/share/rust-book/library/"
  else
    echo "Run scripts/fetch-data.sh /usr/share/rust-book after install" >&2
  fi
  [ -d tts ] && cp -a tts "$pkgdir/usr/share/rust-book/" || true
}
