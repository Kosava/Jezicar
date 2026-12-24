# Maintainer: Alen
#
# Gradi paket iz foldera u kome se nalazi ovaj fajl:  makepkg -si
# Za objavu na AUR-u dodaj source=() sa arhivom izdanja i sha256sums,
# a "$startdir" zameni sa "$srcdir/$pkgname-$pkgver".

pkgname=jezicar
url="https://github.com/Kosava/Jezicar"
pkgver=2.4.0
pkgrel=1
pkgdesc='Offline alat za srpski jezik: ijekavica/ekavica, latinica/ćirilica, titlovi i rečnici'
arch=('x86_64' 'aarch64')
license=('GPL-3.0-or-later')
depends=('xdg-utils' 'curl' 'libarchive' 'gcc-libs' 'glibc' 'dbus' 'fontconfig' 'hicolor-icon-theme' 'libgl' 'libxkbcommon' 'libxkbcommon-x11'
         'libx11' 'libxcursor' 'libxi' 'wayland' 'xdg-desktop-portal')
makedepends=('cargo' 'pkgconf')
optdepends=('xdg-desktop-portal-impl: dijalozi za otvaranje i snimanje fajlova'
            'zenity: rezervni dijalozi ako portal ne radi'
            'ttf-dejavu: font sa svim srpskim slovima')
options=('!lto')

_cargo_env() {
  export RUSTUP_TOOLCHAIN=stable
  export CARGO_TARGET_DIR="$srcdir/target"
  cd "$startdir"
}

prepare() {
  _cargo_env
  cargo fetch --locked --target "$(rustc -vV | sed -n 's/host: //p')"
}

build() {
  _cargo_env
  cargo build --frozen --release -p jezicar
}

check() {
  _cargo_env
  cargo test --frozen --release -p jezicar-core
}

package() {
  _cargo_env
  install -Dm755 "$CARGO_TARGET_DIR/release/jezicar" "$pkgdir/usr/bin/jezicar"
  install -Dm644 paket/jezicar.desktop "$pkgdir/usr/share/applications/jezicar.desktop"
  install -Dm644 crates/jezicar-gui/ui/icons/jezicar.svg "$pkgdir/usr/share/icons/hicolor/scalable/apps/jezicar.svg"
  install -Dm644 README.md TODO.md -t "$pkgdir/usr/share/doc/jezicar"
  install -Dm644 dodaci/sr-en/* -t "$pkgdir/usr/share/doc/jezicar/dodaci/sr-en"
}
