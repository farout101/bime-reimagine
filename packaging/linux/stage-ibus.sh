#!/usr/bin/env bash
# Install the IBus version's files under <stage dir> (shared by build-deb.sh
# and build-rpm.sh). The Rust library must already be built.
#   packaging/linux/stage-ibus.sh <stage dir> <version>
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
STAGE="$1"
VERSION="$2"
cd "$ROOT"
LIB="${CARGO_TARGET_DIR:-target}/release/libburmify.so"
IBUS=platforms/linux-ibus
install -Dm644 "$LIB" "$STAGE/usr/lib/burmify/libburmify.so"
strip --strip-unneeded "$STAGE/usr/lib/burmify/libburmify.so"
for exe in ibus-engine-burmify ibus-setup-burmify burmify-migrate-input-sources; do
    install -Dm755 "$IBUS/$exe" "$STAGE/usr/libexec/$exe"
    sed -i "s/@VERSION@/$VERSION/" "$STAGE/usr/libexec/$exe"
done
install -Dm644 "$IBUS/burmify.xml.in" "$STAGE/usr/share/ibus/component/burmify.xml"
sed -i "s/@VERSION@/$VERSION/" "$STAGE/usr/share/ibus/component/burmify.xml"
install -Dm644 "$IBUS/burmify-settings.desktop" "$STAGE/usr/share/applications/burmify-settings.desktop"
# Once per login: rename the input source of versions before 0.2.0.
install -Dm644 "$IBUS/burmify-migrate-input-sources.desktop" \
    "$STAGE/etc/xdg/autostart/burmify-migrate-input-sources.desktop"
install -Dm644 "$IBUS/icon.svg" "$STAGE/usr/share/burmify/icon.svg"
install -Dm644 web/site/logo.png "$STAGE/usr/share/burmify/settings-logo.png"
