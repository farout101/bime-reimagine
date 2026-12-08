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

cargo build --release -p burmese-ime-ffi

rm -rf "$STAGE"
install -Dm644 target/release/libburmese_ime.so "$STAGE/usr/lib/ibus-burmese/libburmese_ime.so"
strip --strip-unneeded "$STAGE/usr/lib/ibus-burmese/libburmese_ime.so"
install -Dm755 platforms/linux-ibus/ibus-engine-burmese "$STAGE/usr/libexec/ibus-engine-burmese"
sed -i "s/@VERSION@/$VERSION/" "$STAGE/usr/libexec/ibus-engine-burmese"
install -Dm755 platforms/linux-ibus/ibus-setup-burmese "$STAGE/usr/libexec/ibus-setup-burmese"
sed -i "s/@VERSION@/$VERSION/" "$STAGE/usr/libexec/ibus-setup-burmese"
install -Dm644 web/site/logo.png "$STAGE/usr/share/ibus-burmese/settings-logo.png"
install -Dm644 platforms/linux-ibus/burmese-ime-setup.desktop "$STAGE/usr/share/applications/burmese-ime-setup.desktop"
install -Dm644 platforms/linux-ibus/burmese-phonetic.xml.in "$STAGE/usr/share/ibus/component/burmese-phonetic.xml"
sed -i "s/@VERSION@/$VERSION/" "$STAGE/usr/share/ibus/component/burmese-phonetic.xml"
install -Dm644 platforms/linux-ibus/icon.svg "$STAGE/usr/share/ibus-burmese/icon.svg"
install -Dm644 /dev/stdin "$STAGE/usr/share/doc/$PKG/copyright" <<COPYRIGHT
Format: https://www.debian.org/doc/packaging-manuals/copyright-format/1.0/
Upstream-Name: burmify
Source: https://github.com/farout101/burmify

Files: *
Copyright: 2026 Mg Pyue
License: Apache-2.0
 On Debian systems, the full text of the Apache License 2.0 can be found
 in /usr/share/common-licenses/Apache-2.0.

Files: core/data/corpus.tsv core/data/bigrams.tsv core/data/trigrams.tsv
Copyright: 2021 Ye Kyaw Thu
Comment: Word and word-pair lists derived from myWord
 (https://github.com/ye-kyaw-thu/myWord), built into libburmese_ime.so.
License: MIT
$(sed -n '/^MIT License/,$p' THIRD_PARTY_NOTICES.txt | tail -n +2 | sed 's/^$/./; s/^/ /')
COPYRIGHT

INSTALLED_KB=$(du -sk "$STAGE/usr" | cut -f1)
GLIBC_MIN=$(objdump -T "$STAGE/usr/lib/ibus-burmese/libburmese_ime.so" | grep -oE 'GLIBC_[0-9.]+' | sed 's/GLIBC_//' | sort -Vu | tail -1)
mkdir -p "$STAGE/DEBIAN"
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
fi
exit 0
POSTINST
chmod 755 "$STAGE/DEBIAN/postinst"

mkdir -p dist
dpkg-deb --root-owner-group --build "$STAGE" "$OUT"
bash packaging/linux/build-transition-deb.sh "$OLD_PKG" "$PKG" "$VERSION" "$ARCH"
echo "built $OUT"
