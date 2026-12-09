#!/usr/bin/env bash
# Build the Fcitx 5 add-on package: dist/burmify-fcitx5_<version>_amd64.deb
# or dist/burmify-fcitx5-<version>-1.x86_64.rpm.
#
#   packaging/linux/build-fcitx5.sh deb    (on the oldest Debian/Ubuntu to support)
#   packaging/linux/build-fcitx5.sh rpm    (on the oldest Fedora to support)
#
# Needs: cargo, cmake, g++, Fcitx 5 development files (libfcitx5core-dev /
# fcitx5-devel), and dpkg-dev or rpm-build. The add-on is C++ and is tied to
# the Fcitx 5 and libstdc++ it is built against, so build it on the oldest
# release you support; newer releases keep the ABI.
set -euo pipefail
KIND="${1:?usage: build-fcitx5.sh deb|rpm}"
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
cd "$ROOT"
PKG=burmify-fcitx5
VERSION="$(sed -n '/^\[workspace.package\]/,/^\[/s/^version = "\(.*\)"/\1/p' Cargo.toml)"
TARGET_DIR="${CARGO_TARGET_DIR:-target}"
WORK="$TARGET_DIR/fcitx5"
rm -rf "$WORK" && mkdir -p "$WORK" dist

cargo rustc --release -p burmify-ffi --crate-type staticlib
LIBDIR=lib
[ "$KIND" = rpm ] && LIBDIR=lib64
[ "$KIND" = deb ] && LIBDIR="lib/$(dpkg-architecture -qDEB_HOST_MULTIARCH)"
cmake -S platforms/linux-fcitx5 -B "$WORK/build" -DCMAKE_BUILD_TYPE=Release \
    -DCMAKE_INSTALL_PREFIX=/usr -DCMAKE_INSTALL_LIBDIR="$LIBDIR" \
    -DBURMIFY_STATICLIB="$ROOT/$TARGET_DIR/release/libburmify.a" -DBURMIFY_VERSION="$VERSION"
cmake --build "$WORK/build" --parallel
STAGE="$WORK/stage"
DESTDIR="$ROOT/$STAGE" cmake --install "$WORK/build" --strip
DOC=usr/share/doc/$PKG
[ "$KIND" = rpm ] && DOC=usr/share/licenses/$PKG
install -Dm644 LICENSE "$STAGE/$DOC/LICENSE"
install -Dm644 THIRD_PARTY_NOTICES.txt "$STAGE/$DOC/THIRD_PARTY_NOTICES.txt"

DESCRIPTION="Type Burmese the way it sounds in Latin letters and get Unicode Burmese,
like a Japanese romaji IME: mingalarpar -> မင်္ဂလာပါ. This is the Fcitx 5
version (KDE Plasma and other desktops that use Fcitx 5); the same engine,
learned words and settings as burmify-ibus.

The dictionary is derived from myWord by Ye Kyaw Thu
(https://github.com/ye-kyaw-thu/myWord, MIT License)."

if [ "$KIND" = deb ]; then
    ARCH="$(dpkg --print-architecture)"
    bash packaging/linux/deb-copyright.sh "$STAGE" "$PKG" libburmify.so
    mkdir -p "$STAGE/DEBIAN" "$WORK/debian"
    # dpkg-shlibdeps wants a debian/control; this minimal one is enough.
    printf 'Source: %s\n\nPackage: %s\nArchitecture: any\n' "$PKG" "$PKG" > "$WORK/debian/control"
    SOS=($(find "$ROOT/$STAGE" -name 'libburmify*.so'))
    DEPS="$(cd "$WORK" && dpkg-shlibdeps -O "${SOS[@]}" 2>/dev/null | sed -n 's/^shlibs:Depends=//p')"
    {
        echo "Package: $PKG"
        echo "Version: $VERSION"
        echo "Architecture: $ARCH"
        echo "Maintainer: farout101 <94994299+farout101@users.noreply.github.com>"
        echo "Installed-Size: $(du -sk "$STAGE/usr" | cut -f1)"
        echo "Depends: fcitx5, $DEPS"
        echo "Recommends: fonts-noto-core | fonts-padauk"
        echo "Breaks: fcitx5-burmese-phonetic (<< $VERSION)"
        echo "Replaces: fcitx5-burmese-phonetic (<< $VERSION)"
        echo "Section: utils"
        echo "Priority: optional"
        echo "Homepage: https://burmify.site"
        echo "Description: Burmify: phonetic Burmese input method for Fcitx 5"
        echo "$DESCRIPTION" | sed 's/^$/./; s/^/ /'
    } > "$STAGE/DEBIAN/control"
    OUT="dist/${PKG}_${VERSION}_${ARCH}.deb"
    dpkg-deb --root-owner-group --build "$STAGE" "$OUT"
    bash packaging/linux/build-transition-deb.sh fcitx5-burmese-phonetic "$PKG" "$VERSION" "$ARCH"
else
    TOP="$ROOT/$WORK/rpm"
    mkdir -p "$TOP"/{BUILD,RPMS,SPECS,SRPMS,SOURCES}
    cat > "$TOP/SPECS/$PKG.spec" <<SPEC
%global debug_package %{nil}
Name:           $PKG
Version:        $VERSION
Release:        1
Summary:        Burmify: phonetic Burmese input method for Fcitx 5
License:        Apache-2.0 AND MIT
URL:            https://burmify.site
Requires:       fcitx5
Provides:       fcitx5-burmese-phonetic = %{version}-%{release}
Obsoletes:      fcitx5-burmese-phonetic < %{version}-%{release}

%description
$DESCRIPTION

%install
cp -a $ROOT/$STAGE/. %{buildroot}/

%files
%license /$DOC/LICENSE
%license /$DOC/THIRD_PARTY_NOTICES.txt
/usr/$LIBDIR/fcitx5/libburmify.so
/usr/$LIBDIR/fcitx5/libburmify-migrate.so
/usr/share/fcitx5/addon/burmify.conf
/usr/share/fcitx5/addon/burmify-migrate.conf
/usr/share/fcitx5/inputmethod/burmify.conf
SPEC
    rpmbuild --quiet -bb --define "_topdir $TOP" "$TOP/SPECS/$PKG.spec"
    cp "$TOP"/RPMS/*/*.rpm dist/
fi
ls -la dist/"$PKG"*
