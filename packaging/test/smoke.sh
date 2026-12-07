#!/usr/bin/env bash
# Install the input method on a clean system and type through IBus.
#   packaging/test/smoke.sh <package.deb|package.rpm>
#   packaging/test/smoke.sh <repository URL>   (…/repo: the apt/dnf repositories,
#                                               added exactly as the user guide says)
# Meant for a throwaway container (CI runs it in ubuntu, debian and fedora
# images): it installs packages system-wide.
set -euo pipefail
PKG="$1"
cd "$(dirname "$0")"
if [[ "$PKG" == http* ]]; then
    if command -v apt-get >/dev/null; then
        export DEBIAN_FRONTEND=noninteractive
        apt-get update -qq && apt-get install -y -qq ca-certificates curl dbus-daemon >/dev/null
        # --- as in docs/USER_GUIDE.md
        install -d -m 0755 /etc/apt/keyrings
        curl -fsSL "$PKG/key.asc" -o /etc/apt/keyrings/burmese-phonetic.asc
        curl -fsSL "$PKG/burmese-phonetic.sources" -o /etc/apt/sources.list.d/burmese-phonetic.sources
        apt-get update -qq
        apt-get install -y -qq ibus-burmese-phonetic >/dev/null
        # ---
    else
        dnf install -y -q dbus-daemon >/dev/null
        # --- as in docs/USER_GUIDE.md
        curl -fsSL "$PKG/burmese-phonetic.repo" -o /etc/yum.repos.d/burmese-phonetic.repo
        dnf install -y -q ibus-burmese-phonetic >/dev/null
        # ---
        rpm -q --qf '%{NAME} signed: %{SIGPGP:pgpsig}%{RSAHEADER:pgpsig}\n' ibus-burmese-phonetic
    fi
    PKG="ibus-burmese-phonetic from $PKG"
else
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
fi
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
