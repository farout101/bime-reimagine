#!/usr/bin/env bash
# Install the input method on a clean system and type through IBus.
#   packaging/test/smoke.sh <package.deb|package.rpm>
#   packaging/test/smoke.sh <repository URL> [ibus|fcitx5]
#       (…/repo: the apt/dnf repositories, added exactly as the user guide says)
# A burmify-fcitx5 package (or "fcitx5" with a URL) is tested through a
# headless Fcitx 5 instead of IBus.
# Meant for a throwaway container (CI runs it in ubuntu, debian and fedora
# images): it installs packages system-wide.
set -euo pipefail
PKG="$1"
FLAVOR="${2:-ibus}"
case "$(basename "$PKG")" in burmify-fcitx5[-_]*|fcitx5-burmese-phonetic[-_]*) FLAVOR=fcitx5 ;; esac
NAME=burmify-ibus
[ "$FLAVOR" = fcitx5 ] && NAME=burmify-fcitx5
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
        apt-get install -y -qq $NAME >/dev/null
        # ---
    else
        dnf install -y -q dbus-daemon >/dev/null
        # --- as in docs/USER_GUIDE.md
        curl -fsSL "$PKG/burmese-phonetic.repo" -o /etc/yum.repos.d/burmese-phonetic.repo
        dnf install -y -q $NAME >/dev/null
        # ---
        rpm -q --qf '%{NAME} signed: %{SIGPGP:pgpsig}%{RSAHEADER:pgpsig}\n' $NAME
    fi
    PKG="$NAME from $PKG"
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
export HOME="$(mktemp -d)" XDG_CONFIG_HOME="$HOME/.config" XDG_DATA_HOME="$HOME/.local/share"
if [ "$FLAVOR" = fcitx5 ]; then
    # The test talks D-Bus from Python.
    if command -v apt-get >/dev/null; then
        apt-get install -y -qq python3-gi >/dev/null
    else
        dnf install -y -q python3-gobject >/dev/null
    fi
    test -f /usr/share/fcitx5/inputmethod/burmese-phonetic.conf
    test -f /usr/share/fcitx5/addon/burmese-phonetic.conf
    mkdir -p "$XDG_CONFIG_HOME/fcitx5"
    printf '%s\n' '[Groups/0]' 'Name=Default' 'Default Layout=us' 'DefaultIM=burmese-phonetic' '' \
        '[Groups/0/Items/0]' 'Name=keyboard-us' 'Layout=' '' \
        '[Groups/0/Items/1]' 'Name=burmese-phonetic' 'Layout=' '' \
        '[GroupOrder]' '0=Default' > "$XDG_CONFIG_HOME/fcitx5/profile"
    dbus-run-session -- sh -c '
        fcitx5 --disable=all --enable=dbus,dbusfrontend,keyboard,burmese-phonetic >"$HOME/fcitx5.log" 2>&1 &
        sleep 3
        python3 ./fcitx5-smoke.py || { tail -20 "$HOME/fcitx5.log"; exit 1; }
    '
    exit 0
fi
test -x /usr/libexec/ibus-engine-burmese
test -f /usr/share/ibus/component/burmese-phonetic.xml
test -f /usr/lib/ibus-burmese/libburmese_ime.so
dbus-run-session -- sh -c '
    ibus-daemon --daemonize --panel=disable --xim --replace
    sleep 2
    python3 ./ibus-smoke.py
'
