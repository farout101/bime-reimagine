#!/usr/bin/env bash
# Preserve upgrades from a previous apt package name.
set -euo pipefail
old="$1"
new="$2"
version="$3"
arch="$4"
stage="$(mktemp -d)"
trap 'rm -rf "$stage"' EXIT
mkdir -p "$stage/DEBIAN"
bash "$(dirname "$0")/deb-copyright.sh" "$stage" "$old" "the $new package"
cat > "$stage/DEBIAN/control" <<CONTROL
Package: $old
Version: $version
Architecture: $arch
Maintainer: farout101 <94994299+farout101@users.noreply.github.com>
Depends: $new (= $version)
Section: oldlibs
Priority: optional
Description: transitional package for $new
 This package can be removed once $new is installed.
CONTROL
dpkg-deb --root-owner-group --build "$stage" "dist/${old}_${version}_${arch}.deb"
