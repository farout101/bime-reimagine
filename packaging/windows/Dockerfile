# Builder for the Windows input method: cross-compiles the TSF DLL with
# MinGW-w64 and builds the .msi with wixl (msitools), all on Linux.
#   docker build -t burmify-win-builder packaging/windows
#   docker run --rm -v "$PWD":/src -w /src burmify-win-builder packaging/windows/build-msi.sh
FROM rust:1
RUN apt-get update -qq \
 && apt-get install -y -qq --no-install-recommends mingw-w64 msitools wixl osslsigncode >/dev/null \
 && rm -rf /var/lib/apt/lists/* \
 && rustup target add x86_64-pc-windows-gnu i686-pc-windows-gnu \
 && rustup component add clippy rustfmt
