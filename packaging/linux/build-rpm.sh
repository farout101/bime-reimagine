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

cargo build --release -p burmify-ffi

rm -rf "$TOP" && mkdir -p "$STAGE" "$TOP"/{BUILD,RPMS,SPECS,SRPMS,SOURCES} dist
bash packaging/linux/stage-ibus.sh "$STAGE" "$VERSION"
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
/usr/lib/burmify/
/usr/libexec/ibus-engine-burmify
/usr/libexec/ibus-setup-burmify
/usr/libexec/burmify-migrate-input-sources
/usr/share/applications/burmify-settings.desktop
/usr/share/ibus/component/burmify.xml
/usr/share/burmify/
%config(noreplace) /etc/xdg/autostart/burmify-migrate-input-sources.desktop
%license /usr/share/licenses/%{name}/LICENSE
%license /usr/share/licenses/%{name}/THIRD_PARTY_NOTICES.txt

%post
echo "Burmify installed. Run 'ibus restart' (or log out and in),"
echo "then add it in Settings > Keyboard > Input Sources > + > Burmese."
if [ "\$1" -gt 1 ]; then
    echo "Upgrading: log out and back in. An input source of a version before"
    echo "0.2.0 is renamed to the new Burmify one then (learned words are kept)."
fi

%changelog
* $(LC_ALL=C date -u +"%a %b %d %Y") Burmify contributors - $VERSION-1
- Release $VERSION
SPEC

rpmbuild --quiet -bb --define "_topdir $TOP" "$TOP/SPECS/$PKG.spec"
cp "$TOP"/RPMS/*/*.rpm dist/
echo "built $(ls dist/$PKG-$VERSION-*.rpm)"
