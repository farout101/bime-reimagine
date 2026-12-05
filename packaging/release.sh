#!/usr/bin/env bash
# Called by the `release` job of .github/workflows/ci.yml on a vX.Y.Z tag,
# with the deb, rpm and msi packages in dist/. Creates the GitHub Release.
# Needs: gh (GH_TOKEN), git, sha256sum; TAG=vX.Y.Z.
set -euo pipefail
VERSION="${TAG#v}"
CARGO_VERSION="$(sed -n '/^\[workspace.package\]/,/^\[/s/^version = "\(.*\)"/\1/p' Cargo.toml)"
if [ "$VERSION" != "$CARGO_VERSION" ]; then
    echo "tag $TAG does not match Cargo.toml version $CARGO_VERSION" >&2
    exit 1
fi

cd dist
DEB="$(ls ibus-burmese-phonetic_"$VERSION"_*.deb)"
RPM="$(ls ibus-burmese-phonetic-"$VERSION"-*.rpm)"
MSI="$(ls BurmesePhoneticIME-"$VERSION"-x64.msi)"
sha256sum "$MSI" "$DEB" "$RPM" > SHA256SUMS
cat SHA256SUMS

# The annotated tag's message becomes the top of the release notes.
git fetch -q --force origin "refs/tags/$TAG:refs/tags/$TAG"
MESSAGE="$(git for-each-ref "refs/tags/$TAG" --format='%(contents)' | sed '/-----BEGIN PGP SIGNATURE-----/,$d')"
[ -n "$MESSAGE" ] || MESSAGE="Burmese Phonetic IME $VERSION"

cat > notes.md <<NOTES
$MESSAGE

## Install

| System | File |
|---|---|
| Windows 10/11 (64-bit) | \`$MSI\` |
| Ubuntu / Debian | \`$DEB\` |
| Fedora / RHEL / openSUSE | \`$RPM\` |

**Windows:** run the \`.msi\`, then Settings → Time & language → Language & region → add **Burmese** → Language options → add keyboard **Burmese (Phonetic)**. Switch keyboards with Win+Space.

**Ubuntu / Debian:** \`sudo apt install ./$DEB\`, then \`ibus restart\` (or log out and in) and add **Burmese (Phonetic)** in Settings → Keyboard → Input Sources.

**Fedora:** \`sudo dnf install ./$RPM\`, then \`ibus restart\` and add the input source the same way.

## Typing

Type \`mingalarpar\` → မင်္ဂလာပါ. Space / ↓ / ↑ choose, 1–9 or Enter commit, Esc cancel, tap Shift alone to switch Burmese / English. It learns the words you pick.

Full user guide: https://github.com/farout101/bime-reimagine/blob/master/docs/USER_GUIDE.md

## Thanks

The dictionary comes from [myWord](https://github.com/ye-kyaw-thu/myWord) by **Sayar Ye Kyaw Thu** and the contributors who segmented its corpus (MIT License).

Packages are not code-signed yet: Windows SmartScreen asks you to confirm (More info → Run anyway). Check downloads against \`SHA256SUMS\`.
NOTES

gh release create "$TAG" "$MSI" "$DEB" "$RPM" SHA256SUMS \
    --repo "$GITHUB_REPOSITORY" \
    --title "Burmese Phonetic IME $VERSION" \
    --notes-file notes.md \
    --verify-tag
rm notes.md
