#!/usr/bin/env bash
# Build dist/BurmesePhoneticIME-<version>-x64.msi (64-bit + 32-bit DLLs, settings app).
# Needs: cargo with x86_64/i686-pc-windows-gnu targets, mingw-w64, wixl.
# Easiest: run inside the builder image (packaging/windows/Dockerfile):
#   docker build -t bime-win-builder packaging/windows
#   docker run --rm -u "$(id -u):$(id -g)" -e CARGO_HOME=/src/target/cargo-home \
#     -v "$PWD":/src -w /src bime-win-builder packaging/windows/build-msi.sh
# Optional signing: set WINDOWS_SIGN_PFX (path) and WINDOWS_SIGN_PASSWORD.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
cd "$ROOT"

VERSION="$(sed -n '/^\[workspace.package\]/,/^\[/s/^version = "\(.*\)"/\1/p' Cargo.toml)"
STAGE="$ROOT/target/msi"
OUT="$ROOT/dist/BurmesePhoneticIME-$VERSION-x64.msi"

for target in x86_64-pc-windows-gnu i686-pc-windows-gnu; do
    cargo build --release -p burmese-ime-tsf --target "$target"
done
cargo build --release -p burmese-ime-settings --target x86_64-pc-windows-gnu

rm -rf "$STAGE" && mkdir -p "$STAGE" dist
cp target/x86_64-pc-windows-gnu/release/burmese_ime_tsf.dll "$STAGE/burmese_ime_tsf64.dll"
cp target/i686-pc-windows-gnu/release/burmese_ime_tsf.dll "$STAGE/burmese_ime_tsf32.dll"
x86_64-w64-mingw32-strip "$STAGE/burmese_ime_tsf64.dll"
i686-w64-mingw32-strip "$STAGE/burmese_ime_tsf32.dll"
cp target/x86_64-pc-windows-gnu/release/bime-settings.exe "$STAGE/"
x86_64-w64-mingw32-strip "$STAGE/bime-settings.exe"
cp packaging/windows/burmese.ico packaging/windows/README.txt packaging/windows/burmese-ime.wxs "$STAGE/"
cp LICENSE "$STAGE/LICENSE.txt"
cp THIRD_PARTY_NOTICES.txt "$STAGE/"

sign() {
    [ -n "${WINDOWS_SIGN_PFX:-}" ] || return 0
    osslsigncode sign -pkcs12 "$WINDOWS_SIGN_PFX" -pass "${WINDOWS_SIGN_PASSWORD:-}" \
        -n "Burmese Phonetic IME" -t http://timestamp.digicert.com -in "$1" -out "$1.signed"
    mv "$1.signed" "$1"
}
sign "$STAGE/burmese_ime_tsf64.dll"
sign "$STAGE/burmese_ime_tsf32.dll"
sign "$STAGE/bime-settings.exe"

(cd "$STAGE" && wixl -a x64 -D Version="$VERSION" -o "$OUT" burmese-ime.wxs)
sign "$OUT"
echo "built $OUT"
