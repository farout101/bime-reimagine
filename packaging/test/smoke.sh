#!/usr/bin/env bash
# Install the input method on a clean system and type through IBus.
#   packaging/test/smoke.sh <package.deb|package.rpm>
#   packaging/test/smoke.sh <repository URL> [ibus|fcitx5]
#       (…/repo: the apt/dnf repositories, added exactly as the user guide says)
# A burmify-fcitx5 package (or "fcitx5" with a URL) is tested through a
# headless Fcitx 5 instead of IBus.
#
# Upgrades: with UPGRADE_FROM=<older package file or URL, or "latest" for the
# latest GitHub release's package of the same kind>, that package is installed
# first and left with learned words, an own word, settings and an input
# source list as an older version keeps them; the test then installs the new
# package over it and checks they all survive under the new names.
# With a repository URL, OLD_REPO_SETUP=1 first adds the repository under the
# file names used before 0.2.0 and then switches over as the website explains.
#
# Meant for a throwaway container (CI runs it in ubuntu, debian and fedora
# images): it installs packages system-wide.
set -euo pipefail
PKG="$1"
FLAVOR="${2:-ibus}"
case "$(basename "$PKG")" in burmify-fcitx5[-_]*|fcitx5-burmese-phonetic[-_]*) FLAVOR=fcitx5 ;; esac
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

# A package file or URL as a local file (UPGRADE_FROM=latest: the latest
# release's package of the same kind as $PKG).
fetch_old() {
    local from="$1"
    if [ "$from" = latest ]; then
        pkg_install curl ca-certificates
        local tag version kind
        tag="$(curl -fsSI https://github.com/farout101/burmify/releases/latest | tr -d '\r' |
            sed -n 's#^[Ll]ocation: .*/tag/##p')"
        version="${tag#v}"
        if $APT; then kind="${NAME}_${version}_amd64.deb"; else kind="${NAME}-${version}-1.x86_64.rpm"; fi
        from="https://github.com/farout101/burmify/releases/download/$tag/$kind"
    fi
    if [[ "$from" == http* ]]; then
        pkg_install curl ca-certificates
        local file="/tmp/$(basename "$from")"
        curl -fsSL "$from" -o "$file"
        from="$file"
    fi
    echo "$from"
}

# What an older version leaves behind for a user (see upgrade_checks.py).
seed_old_user() {
    mkdir -p "$XDG_DATA_HOME/burmese-ime" "$XDG_CONFIG_HOME/burmese-ime"
    printf 'ဗမာ\t5\t%s\n' "$(($(date +%s) / 3600))" > "$XDG_DATA_HOME/burmese-ime/user.tsv"
    printf '# my words\nမောင်\n' > "$XDG_DATA_HOME/burmese-ime/custom.tsv"
    printf 'page_size = 7\n' > "$XDG_CONFIG_HOME/burmese-ime/settings.toml"
    if [ "$FLAVOR" = ibus ]; then
        if $APT; then pkg_install gsettings-desktop-schemas libglib2.0-bin; else pkg_install gsettings-desktop-schemas glib2; fi
        gsettings set org.gnome.desktop.input-sources sources "[('xkb', 'us'), ('ibus', '$OLD_ENGINE')]"
    fi
}

if [ -n "${UPGRADE_FROM:-}" ] && [[ "$PKG" != http* ]]; then
    OLD="$(fetch_old "$UPGRADE_FROM")"
    pkg_install "$OLD"
    echo "installed the older package: $OLD"
    seed_old_user
fi

if [[ "$PKG" == http* ]]; then
    pkg_install ca-certificates curl
    if [ "${OLD_REPO_SETUP:-}" = 1 ]; then
        # --- the setup the user guide gave before 0.2.0
        if $APT; then
            install -d -m 0755 /etc/apt/keyrings
            curl -fsSL "$PKG/key.asc" -o /etc/apt/keyrings/burmese-phonetic.asc
            curl -fsSL "$PKG/burmese-phonetic.sources" -o /etc/apt/sources.list.d/burmese-phonetic.sources
            apt-get update -qq
        else
            curl -fsSL "$PKG/burmese-phonetic.repo" -o /etc/yum.repos.d/burmese-phonetic.repo
        fi
        pkg_install $NAME
        seed_old_user
        # --- switching over, as in the notice on the website's install page
        if $APT; then
            rm -f /etc/apt/sources.list.d/burmese-phonetic.sources /etc/apt/keyrings/burmese-phonetic.asc
        else
            rm -f /etc/yum.repos.d/burmese-phonetic.repo
        fi
    fi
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
    [ "${OLD_REPO_SETUP:-}" = 1 ] && export UPGRADE_FROM=repository
    PKG="$NAME from $PKG"
else
    case "$PKG" in
        *.deb | *.rpm) pkg_install "$PKG" ;;
        *) echo "unknown package type: $PKG" >&2; exit 2 ;;
    esac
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
    # An upgrade starts from the profile an older version left: it names the
    # old input method, which the migration module renames.
    IM=burmify
    [ -n "${UPGRADE_FROM:-}" ] && IM=$OLD_ENGINE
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
if [ -n "${UPGRADE_FROM:-}" ]; then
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
