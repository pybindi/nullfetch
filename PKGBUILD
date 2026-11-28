# Maintainer: pybindi <322216534+pybindi@users.noreply.github.com>
pkgname=nullfetch
pkgver=3.1.0
pkgrel=1
pkgdesc="Fast system fetch tool written in Rust"
arch=('x86_64')
url="https://github.com/pybindi/nullfetch"
license=('MIT')
makedepends=('cargo')
depends=('gcc-libs')
source=("$pkgname-$pkgver.tar.gz::$url/archive/refs/tags/v$pkgver.tar.gz")
sha256sums=('SKIP')

build() {
  cd "$srcdir/$pkgname-$pkgver"
  cargo build --release --locked
}

check() {
  cd "$srcdir/$pkgname-$pkgver"
  cargo test --locked
}

package() {
  cd "$srcdir/$pkgname-$pkgver"
  install -Dm755 target/release/nullfetch "$pkgdir/usr/bin/nullfetch"
  install -Dm644 LICENSE "$pkgdir/usr/share/licenses/$pkgname/LICENSE"
  install -Dm644 README.md "$pkgdir/usr/share/doc/$pkgname/README.md"
  install -Dm644 nullfetch.1 "$pkgdir/usr/share/man/man1/nullfetch.1"
  install -Dm644 schema.json "$pkgdir/usr/share/doc/$pkgname/schema.json"
  install -Dm644 scripts/completions/nullfetch.bash "$pkgdir/usr/share/bash-completion/completions/nullfetch"
  install -Dm644 scripts/completions/_nullfetch "$pkgdir/usr/share/zsh/site-functions/_nullfetch"
  install -Dm644 scripts/completions/nullfetch.fish "$pkgdir/usr/share/fish/vendor_completions.d/nullfetch.fish"
}
