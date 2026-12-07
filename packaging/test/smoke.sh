#!/usr/bin/env bash
# Install a built package on a clean system and type through IBus.
#   packaging/test/smoke.sh <package.deb|package.rpm>
# Meant for a throwaway container (CI runs it in ubuntu and fedora images):
# it installs packages system-wide.
set -euo pipefail
PKG="$1"
cd "$(dirname "$0")"
case "$PKG" in
    *.deb)
        export DEBIAN_FRONTEND=noninteractive
        apt-get update -qq
        apt-get install -y -qq "$PKG" dbus-daemon >/dev/null
        ;;
    *.rpm)
        dnf install -y -q "$PKG" dbus-daemon >/dev/null
        ;;
    *) echo "unknown package type: $PKG" >&2; exit 2 ;;
esac
echo "installed: $PKG"
test -x /usr/libexec/ibus-engine-burmese
test -f /usr/share/ibus/component/burmese-phonetic.xml
test -f /usr/lib/ibus-burmese/libburmese_ime.so
export HOME="$(mktemp -d)" XDG_CONFIG_HOME="$HOME/.config" XDG_DATA_HOME="$HOME/.local/share"
dbus-run-session -- sh -c '
    ibus-daemon --daemonize --panel=disable --xim --replace
    sleep 2
    python3 ./ibus-smoke.py
'
