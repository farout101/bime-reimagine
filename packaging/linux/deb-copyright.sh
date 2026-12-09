#!/usr/bin/env bash
# Write the Debian copyright file (usr/share/doc/<package>/copyright) that every
# .deb must carry, in machine-readable DEP-5 format.
#   packaging/linux/deb-copyright.sh <stage dir> <package> <engine file>
# <engine file> names the installed binary the myWord data is built into.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
STAGE="$1"
PKG="$2"
BINARY="$3"
install -Dm644 /dev/stdin "$STAGE/usr/share/doc/$PKG/copyright" <<COPYRIGHT
Format: https://www.debian.org/doc/packaging-manuals/copyright-format/1.0/
Upstream-Name: burmify
Source: https://github.com/farout101/burmify

Files: *
Copyright: 2026 Mg Pyue
License: Apache-2.0
 On Debian systems, the full text of the Apache License 2.0 can be found
 in /usr/share/common-licenses/Apache-2.0.

Files: core/data/corpus.tsv core/data/bigrams.tsv core/data/trigrams.tsv
Copyright: 2021 Ye Kyaw Thu
Comment: Word and word-pair lists derived from myWord
 (https://github.com/ye-kyaw-thu/myWord), built into $BINARY.
License: MIT
$(sed -n '/^MIT License/,$p' "$ROOT/THIRD_PARTY_NOTICES.txt" | tail -n +2 | sed 's/^$/./; s/^/ /')
COPYRIGHT
