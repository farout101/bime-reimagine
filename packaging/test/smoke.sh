#!/usr/bin/env bash
# Install the input method on a clean system and type through IBus.
#   packaging/test/smoke.sh <package.deb|package.rpm>
#   packaging/test/smoke.sh <repository URL> [ibus|fcitx5]
#       (…/repo: the apt/dnf repositories, added exactly as the user guide says)
# A burmify-fcitx5 package (or "fcitx5" with a URL) is tested through a
# headless Fcitx 5 instead of IBus.
#
# Upgrades: with OLD_USER=1 the user starts out with learned words, an own
# word, settings and an input source list where Burmese Phonetic IME (before
# 0.2.0) kept them; the test checks Burmify moves them all to its own names.
#
# Meant for a throwaway container (CI runs it in ubuntu, debian and fedora
# images): it installs packages system-wide.
set -euo pipefail
PKG="$1"
FLAVOR="${2:-ibus}"
case "$(basename "$PKG")" in burmify-fcitx5[-_]*) FLAVOR=fcitx5 ;; esac
NAME=burmify-ibus
[ "$FLAVOR" = fcitx5 ] && NAME=burmify-fcitx5
OLD_ENGINE=burmese-phonetic
cd "$(dirname "$0")"
export HOME="$(mktemp -d)" XDG_CONFIG_HOME="$HOME/.config" XDG_DATA_HOME="$HOME/.local/share"
# gsettings without a desktop session: a plain file under $XDG_CONFIG_HOME.
export GSETTINGS_BACKEND=keyfile
APT=false
command -v apt-get >/dev/null && APT=true
if $APT; then export DEBIAN_FRONTEND=noninteractive; apt-get update -qq; fi
pkg_install() {
    if $APT; then apt-get install -y -qq "$@" >/dev/null; else dnf install -y -q "$@" >/dev/null; fi
}

seed_user_files() {
    local folder="$1"
    mkdir -p "$XDG_DATA_HOME/$folder" "$XDG_CONFIG_HOME/$folder"
    printf 'ဗမာ\t5\t%s\n' "$(( $(date +%s) / 3600 ))" > "$XDG_DATA_HOME/$folder/user.tsv"
    printf '# my words\nမောင်\n' > "$XDG_DATA_HOME/$folder/custom.tsv"
    printf 'page_size = 7\n' > "$XDG_CONFIG_HOME/$folder/settings.toml"
}

# What Burmese Phonetic IME left behind for a user (see upgrade_checks.py).
seed_old_user() {
    seed_user_files burmese-ime
    if [ "$FLAVOR" = ibus ]; then
        if $APT; then pkg_install gsettings-desktop-schemas libglib2.0-bin; else pkg_install gsettings-desktop-schemas glib2; fi
        gsettings set org.gnome.desktop.input-sources sources "[('xkb', 'us'), ('ibus', '$OLD_ENGINE')]"
    fi
}

[ "${OLD_USER:-}" = 1 ] && seed_old_user

if [ -n "${PREVIOUS_RELEASE:-}" ]; then
    previous_version="${PREVIOUS_RELEASE#v}"
    case "$PKG" in
        *.deb)
            new_version="$(dpkg-deb -f "$PKG" Version)"
            previous_asset="${NAME}_${previous_version}_$(dpkg --print-architecture).deb"
            installed_version() { dpkg-query -W -f='${Version}' "$NAME"; }
            ;;
        *.rpm)
            new_version="$(rpm -qp --qf '%{VERSION}' "$PKG")"
            previous_asset="${NAME}-${previous_version}-1.$(rpm --eval '%{_arch}').rpm"
            installed_version() { rpm -q --qf '%{VERSION}' "$NAME"; }
            ;;
        *) echo "Upgrade tests need a local package" >&2; exit 1 ;;
    esac

    # The pinned baseline becomes a real upgrade once the workspace version bumps.
    if [ "$new_version" != "$previous_version" ]; then
        pkg_install ca-certificates curl
        previous="$HOME/$previous_asset"
        curl -fsSL --retry 3 \
            "https://github.com/${RELEASE_REPOSITORY:?}/releases/download/$PREVIOUS_RELEASE/$previous_asset" \
            -o "$previous"
        pkg_install "$previous"
        test "$(installed_version)" = "$previous_version"
        seed_user_files burmify
        export CHECK_UPGRADE_DATA=1
        echo "installed upgrade baseline: $NAME $previous_version"
    else
        echo "upgrade baseline matches package version; testing a fresh install"
    fi
fi

if [[ "$PKG" == http* ]]; then
    pkg_install ca-certificates curl
    if $APT; then
        # --- as in docs/USER_GUIDE.md
        install -d -m 0755 /etc/apt/keyrings
        curl -fsSL "$PKG/burmify.asc" -o /etc/apt/keyrings/burmify.asc
        curl -fsSL "$PKG/burmify.sources" -o /etc/apt/sources.list.d/burmify.sources
        apt-get update -qq
        apt-get install -y -qq $NAME >/dev/null
        # ---
    else
        # --- as in docs/USER_GUIDE.md
        curl -fsSL "$PKG/burmify.repo" -o /etc/yum.repos.d/burmify.repo
        dnf upgrade -y -q --refresh >/dev/null
        dnf install -y -q $NAME >/dev/null
        # ---
        rpm -q --qf '%{NAME} signed: %{SIGPGP:pgpsig}%{RSAHEADER:pgpsig}\n' $NAME
    fi
    PKG="$NAME from $PKG"
else
    case "$PKG" in
        *.deb | *.rpm) pkg_install "$PKG" ;;
        *) echo "unknown package type: $PKG" >&2; exit 2 ;;
    esac
fi
if [ -n "${new_version:-}" ]; then
    test "$(installed_version)" = "$new_version"
fi
echo "installed: $PKG"
pkg_install dbus-daemon
if [ "$FLAVOR" = fcitx5 ]; then
    # The test talks D-Bus from Python.
    if $APT; then pkg_install python3-gi; else pkg_install python3-gobject; fi
    test -f /usr/share/fcitx5/inputmethod/burmify.conf
    test -f /usr/share/fcitx5/addon/burmify.conf
    test -f /usr/share/fcitx5/addon/burmify-migrate.conf
    test ! -e /usr/share/fcitx5/inputmethod/$OLD_ENGINE.conf
    # An older version's profile names the old input method, which the
    # migration module renames.
    IM=burmify
    [ "${OLD_USER:-}" = 1 ] && IM=$OLD_ENGINE
    mkdir -p "$XDG_CONFIG_HOME/fcitx5"
    printf '%s\n' '[Groups/0]' 'Name=Default' 'Default Layout=us' "DefaultIM=$IM" '' \
        '[Groups/0/Items/0]' 'Name=keyboard-us' 'Layout=' '' \
        '[Groups/0/Items/1]' "Name=$IM" 'Layout=' '' \
        '[GroupOrder]' '0=Default' > "$XDG_CONFIG_HOME/fcitx5/profile"
    dbus-run-session -- sh -c '
        fcitx5 --disable=all --enable=dbus,dbusfrontend,keyboard,burmify,burmify-migrate >"$HOME/fcitx5.log" 2>&1 &
        sleep 3
        python3 ./fcitx5-smoke.py || { tail -20 "$HOME/fcitx5.log"; exit 1; }
    '
    if grep -q "$OLD_ENGINE" "$XDG_CONFIG_HOME/fcitx5/profile"; then
        echo "FAIL: the Fcitx 5 profile still names $OLD_ENGINE" >&2
        cat "$XDG_CONFIG_HOME/fcitx5/profile" >&2
        exit 1
    fi
    echo "ok   Fcitx 5 profile names burmify only"
    exit 0
fi
test -x /usr/libexec/ibus-engine-burmify
test -f /usr/share/ibus/component/burmify.xml
test -f /usr/lib/burmify/libburmify.so
test ! -e /usr/share/ibus/component/$OLD_ENGINE.xml
if [ "${OLD_USER:-}" = 1 ]; then
    # What the login script does for each user (/etc/xdg/autostart).
    test -f /etc/xdg/autostart/burmify-migrate-input-sources.desktop
    /usr/libexec/burmify-migrate-input-sources
    got="$(gsettings get org.gnome.desktop.input-sources sources)"
    want="[('xkb', 'us'), ('ibus', 'burmify')]"
    if [ "$got" != "$want" ]; then
        echo "FAIL: input sources after the upgrade: $got (want $want)" >&2
        exit 1
    fi
    echo "ok   input sources renamed: $got"
fi
dbus-run-session -- sh -c '
    ibus-daemon --daemonize --panel=disable --xim --replace
    sleep 2
    python3 ./ibus-smoke.py
'
