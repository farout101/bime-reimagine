#!/usr/bin/env bash
# Build dist/burmify-ibus_<version>_<arch>.deb
# Needs: cargo, dpkg-deb. Run from anywhere: packaging/linux/build-deb.sh
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
cd "$ROOT"

PKG=burmify-ibus
OLD_PKG=ibus-burmese-phonetic
VERSION="$(sed -n '/^\[workspace.package\]/,/^\[/s/^version = "\(.*\)"/\1/p' Cargo.toml)"
ARCH="$(dpkg --print-architecture)"
STAGE="$ROOT/target/deb/${PKG}_${VERSION}_${ARCH}"
OUT="$ROOT/dist/${PKG}_${VERSION}_${ARCH}.deb"

cargo build --release -p burmify-ffi

rm -rf "$STAGE"
bash packaging/linux/stage-ibus.sh "$STAGE" "$VERSION"
bash packaging/linux/deb-copyright.sh "$STAGE" "$PKG" libburmify.so

INSTALLED_KB=$(du -sk "$STAGE/usr" | cut -f1)
GLIBC_MIN=$(objdump -T "$STAGE/usr/lib/burmify/libburmify.so" | grep -oE 'GLIBC_[0-9.]+' | sed 's/GLIBC_//' | sort -Vu | tail -1)
mkdir -p "$STAGE/DEBIAN"
echo /etc/xdg/autostart/burmify-migrate-input-sources.desktop > "$STAGE/DEBIAN/conffiles"
cat > "$STAGE/DEBIAN/control" <<CONTROL
Package: $PKG
Version: $VERSION
Architecture: $ARCH
Maintainer: farout101 <94994299+farout101@users.noreply.github.com>
Installed-Size: $INSTALLED_KB
Depends: ibus (>= 1.5.0), python3 (>= 3.8), python3-gi, gir1.2-ibus-1.0, libc6 (>= $GLIBC_MIN), libgcc-s1
Recommends: gir1.2-gtk-4.0, gir1.2-adw-1 (>= 1.4)
Breaks: $OLD_PKG (<< $VERSION)
Replaces: $OLD_PKG (<< $VERSION)
Section: utils
Priority: optional
Homepage: https://burmify.site
Description: Burmify: phonetic Burmese input method for IBus
 Type Burmese the way it sounds in Latin letters and get Unicode Burmese,
 like a Japanese romaji IME: mingalarpar -> မင်္ဂလာပါ. Shows an inline
 preedit and a candidate list, learns the words you choose, and toggles
 Burmese/English with a single Shift tap. A settings window is included.
 .
 The dictionary is derived from myWord by Ye Kyaw Thu
 (https://github.com/ye-kyaw-thu/myWord, MIT License).
CONTROL
cat > "$STAGE/DEBIAN/postinst" <<'POSTINST'
#!/bin/sh
set -e
if [ "$1" = "configure" ]; then
    echo "Burmify installed. Run 'ibus restart' (or log out and in),"
    echo "then add it in Settings > Keyboard > Input Sources > + > Burmese."
    if [ -n "$2" ] && dpkg --compare-versions "$2" lt 0.2.0; then
        echo "Upgrading from an older version: log out and back in. Your input"
        echo "source is renamed to the new Burmify one then (learned words are kept)."
    fi
fi
exit 0
POSTINST
chmod 755 "$STAGE/DEBIAN/postinst"

mkdir -p dist
dpkg-deb --root-owner-group --build "$STAGE" "$OUT"
bash packaging/linux/build-transition-deb.sh "$OLD_PKG" "$PKG" "$VERSION" "$ARCH"
echo "built $OUT"
