#!/usr/bin/env bash
# Print this version's CHANGELOG.md entry as a package changelog.
#
#   packaging/linux/changelog.sh deb <package> <version>   # changelog.gz content
#   packaging/linux/changelog.sh rpm <package> <version>   # %changelog content
#
# The entry is the "## <version> (YYYY-MM-DD)" section of CHANGELOG.md; each
# "- " item (with its indented continuation lines) becomes one change.
set -euo pipefail
FORMAT="$1" PKG="$2" VERSION="$3"
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
MAINTAINER="farout101 <94994299+farout101@users.noreply.github.com>"

section="$(awk -v v="$VERSION" '
    /^## / { inside = (index($0, "## " v " ") == 1); next }
    inside' "$ROOT/CHANGELOG.md")"
day="$(grep -m1 "^## $VERSION (" "$ROOT/CHANGELOG.md" | sed 's/.*(\(.*\)).*/\1/')"
[ -n "$day" ] && [ -n "$section" ] || { echo "no CHANGELOG.md entry for $VERSION" >&2; exit 1; }

# One line per item, plain text (no Markdown backticks or <link> brackets).
items="$(printf '%s\n' "$section" | awk '
    /^- / { if (item != "") print item; item = substr($0, 3); next }
    /^  +[^ ]/ && item != "" { sub(/^ +/, ""); item = item " " $0; next }
    END { if (item != "") print item }' | sed 's/`//g; s/<\(https\?:[^>]*\)>/\1/g; s/%/%%/g')"

case "$FORMAT" in
deb)
    echo "$PKG ($VERSION) stable; urgency=medium"
    echo
    while IFS= read -r item; do
        printf '%s\n' "$item" | fold -s -w 74 | sed '1s/^/  * /; 2,$s/^/    /; s/ *$//'
    done <<< "$items"
    echo
    echo " -- $MAINTAINER  $(LC_ALL=C date -u -R -d "$day 12:00")"
    ;;
rpm)
    echo "* $(LC_ALL=C date -u -d "$day" '+%a %b %d %Y') $MAINTAINER - $VERSION-1"
    while IFS= read -r item; do
        printf '%s\n' "$item" | fold -s -w 74 | sed '1s/^/- /; 2,$s/^/  /; s/ *$//'
    done <<< "$items"
    ;;
*) echo "usage: $0 deb|rpm <package> <version>" >&2; exit 2 ;;
esac
