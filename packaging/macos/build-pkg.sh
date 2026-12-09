#!/usr/bin/env bash
# Build a universal macOS input method, native installer and development ZIP.
set -euo pipefail
cd "$(dirname "$0")/../.."

if [ "$(uname -s)" != Darwin ]; then
    echo "The Mac input method build requires macOS and the Apple command-line tools." >&2
    exit 1
fi

app_identity="${MACOS_APP_SIGN_IDENTITY:-}"
installer_identity="${MACOS_INSTALLER_SIGN_IDENTITY:-}"
notary_profile="${MACOS_NOTARY_PROFILE:-}"
if [ -n "$app_identity$installer_identity$notary_profile" ] &&
    { [ -z "$app_identity" ] || [ -z "$installer_identity" ] || [ -z "$notary_profile" ]; }; then
    echo "For a notarized build, set both signing identities and MACOS_NOTARY_PROFILE." >&2
    exit 1
fi

VERSION="$(sed -n '/^\[workspace.package\]/,/^\[/s/^version = "\(.*\)"/\1/p' Cargo.toml)"
CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-target}"
mkdir -p "$CARGO_TARGET_DIR/macos" dist
WORK="$(mktemp -d "$CARGO_TARGET_DIR/macos/build.XXXXXX")"
trap 'rm -rf "$WORK"' EXIT
STAGE="$WORK/package"
APP="$STAGE/Burmify.app"
EXEC="$APP/Contents/MacOS/burmify"
OUT="dist/Burmify-$VERSION-macOS-universal"
export CARGO_TARGET_DIR MACOSX_DEPLOYMENT_TARGET=11.0
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
install -m644 platforms/macos-imk/Info.plist "$APP/Contents/Info.plist"
plutil -replace CFBundleShortVersionString -string "$VERSION" "$APP/Contents/Info.plist"
plutil -replace CFBundleVersion -string "$VERSION" "$APP/Contents/Info.plist"
plutil -lint "$APP/Contents/Info.plist"
install -m644 LICENSE "$APP/Contents/Resources/LICENSE.txt"
install -m644 THIRD_PARTY_NOTICES.txt "$APP/Contents/Resources/THIRD_PARTY_NOTICES.txt"
install -m644 packaging/macos/README.txt "$STAGE/README.txt"

for arch in arm64 x86_64; do
    case "$arch" in
        arm64) target=aarch64-apple-darwin ;;
        x86_64) target=x86_64-apple-darwin ;;
    esac
    cargo rustc --locked --release -p burmify-ffi --target "$target" --crate-type staticlib
    xcrun clang -arch "$arch" -mmacosx-version-min="$MACOSX_DEPLOYMENT_TARGET" -fobjc-arc \
        -I ffi/include platforms/macos-imk/main.m "$CARGO_TARGET_DIR/$target/release/libburmify.a" \
        -framework Cocoa -framework Carbon -framework InputMethodKit \
        -o "$WORK/burmify-$arch"
done

xcrun lipo -create "$WORK/burmify-arm64" "$WORK/burmify-x86_64" -output "$EXEC"
xcrun lipo "$EXEC" -verify_arch arm64 x86_64
if [ -n "$app_identity" ]; then
    codesign --force --sign "$app_identity" --options runtime --timestamp "$APP"
else
    codesign --force --sign - "$APP"
fi
codesign --verify --strict "$APP"

PAYLOAD="$WORK/payload"
mkdir -p "$PAYLOAD"
ditto "$APP" "$PAYLOAD/$(basename "$APP")"
# The postinstall script removes the "Burmese Phonetic IME.app" of versions before 0.2.0.
pkgbuild --root "$PAYLOAD" --component-plist packaging/macos/components.plist \
    --scripts packaging/macos/scripts \
    --identifier site.burmify.pkg --version "$VERSION" \
    --install-location "/Library/Input Methods" "$WORK/input-method.pkg"
pkgutil --payload-files "$WORK/input-method.pkg" > "$WORK/payload-files.txt"
grep -F 'Burmify.app/Contents/MacOS/burmify' "$WORK/payload-files.txt" > /dev/null
if [ -n "$installer_identity" ]; then
    productbuild --package "$WORK/input-method.pkg" --sign "$installer_identity" "$WORK/installer.pkg"
    pkgutil --check-signature "$WORK/installer.pkg"
    xcrun notarytool submit "$WORK/installer.pkg" --keychain-profile "$notary_profile" --wait
    xcrun stapler staple "$WORK/installer.pkg"
    xcrun stapler validate "$WORK/installer.pkg"
else
    productbuild --package "$WORK/input-method.pkg" "$WORK/installer.pkg"
fi

# ditto preserves macOS bundle metadata.
ditto -c -k --sequesterRsrc "$STAGE" "$WORK/archive.zip"
mv -f "$WORK/installer.pkg" "$OUT.pkg"
mv -f "$WORK/archive.zip" "$OUT.zip"
echo "built $OUT.pkg and $OUT.zip"
