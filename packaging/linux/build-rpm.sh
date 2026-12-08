#!/usr/bin/env bash
# Build dist/burmify-ibus-<version>-1.<arch>.rpm for Fedora.
# Needs: cargo, rpmbuild. Easiest in a Fedora container:
#   docker run --rm -v "$PWD":/src -w /src fedora:latest sh -c \
#     'dnf -y -q install cargo rpm-build && packaging/linux/build-rpm.sh'
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
cd "$ROOT"

PKG=burmify-ibus
VERSION="$(sed -n '/^\[workspace.package\]/,/^\[/s/^version = "\(.*\)"/\1/p' Cargo.toml)"
TOP="$ROOT/target/rpm"
STAGE="$TOP/stage"

cargo build --release -p burmese-ime-ffi

rm -rf "$TOP" && mkdir -p "$STAGE" "$TOP"/{BUILD,RPMS,SPECS,SRPMS,SOURCES} dist
install -Dm755 ${CARGO_TARGET_DIR:-target}/release/libburmese_ime.so "$STAGE/usr/lib/ibus-burmese/libburmese_ime.so"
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
install -Dm644 LICENSE "$STAGE/usr/share/licenses/$PKG/LICENSE"
install -Dm644 THIRD_PARTY_NOTICES.txt "$STAGE/usr/share/licenses/$PKG/THIRD_PARTY_NOTICES.txt"

cat > "$TOP/SPECS/$PKG.spec" <<SPEC
# Binary-only package: files are prebuilt by build-rpm.sh and copied in.
%global debug_package %{nil}
%global __brp_check_rpaths %{nil}

Name:           $PKG
Version:        $VERSION
Release:        1
Summary:        Burmify: phonetic Burmese input method for IBus
License:        Apache-2.0 AND MIT
URL:            https://burmify.site
Requires:       ibus >= 1.5.0
Requires:       python3 >= 3.8
Requires:       python3-gobject
Provides:       ibus-burmese-phonetic = %{version}-%{release}
Obsoletes:      ibus-burmese-phonetic < %{version}-%{release}
# For the settings window only.
Recommends:     gtk4
Recommends:     libadwaita >= 1.4

%description
Type Burmese the way it sounds in Latin letters and get Unicode Burmese,
like a Japanese romaji IME: mingalarpar -> မင်္ဂလာပါ. Shows an inline
preedit and a candidate list, learns the words you choose, and toggles
Burmese/English with a single Shift tap. A settings window is included.

The dictionary is derived from myWord by Ye Kyaw Thu
(https://github.com/ye-kyaw-thu/myWord, MIT License).

%install
cp -a $STAGE/. %{buildroot}/

%files
/usr/lib/ibus-burmese/
/usr/libexec/ibus-engine-burmese
/usr/libexec/ibus-setup-burmese
/usr/share/applications/burmese-ime-setup.desktop
/usr/share/ibus/component/burmese-phonetic.xml
/usr/share/ibus-burmese/
%license /usr/share/licenses/%{name}/LICENSE
%license /usr/share/licenses/%{name}/THIRD_PARTY_NOTICES.txt

%post
echo "Burmify installed. Run 'ibus restart' (or log out and in),"
echo "then add it in Settings > Keyboard > Input Sources > + > Burmese."

%changelog
* $(LC_ALL=C date -u +"%a %b %d %Y") Burmify contributors - $VERSION-1
- Release $VERSION
SPEC

rpmbuild --quiet -bb --define "_topdir $TOP" "$TOP/SPECS/$PKG.spec"
cp "$TOP"/RPMS/*/*.rpm dist/
echo "built $(ls dist/$PKG-$VERSION-*.rpm)"
