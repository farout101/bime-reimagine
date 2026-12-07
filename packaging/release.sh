#!/usr/bin/env bash
# Called by the `release` job of .github/workflows/ci.yml on a vX.Y.Z tag,
# with the IBus and Fcitx 5 deb/rpm, macOS pkg and msi packages in dist/. Creates the GitHub Release.
# Needs: gh (GH_TOKEN), git, sha256sum; TAG=vX.Y.Z.
set -euo pipefail
VERSION="${TAG#v}"
CARGO_VERSION="$(sed -n '/^\[workspace.package\]/,/^\[/s/^version = "\(.*\)"/\1/p' Cargo.toml)"
if [ "$VERSION" != "$CARGO_VERSION" ]; then
    echo "tag $TAG does not match Cargo.toml version $CARGO_VERSION" >&2
    exit 1
fi

# Tagged runs must never overwrite assets on an already published release.
if gh release view "$TAG" --repo "$GITHUB_REPOSITORY" >/dev/null; then
    echo "Release $TAG already exists. Leaving its assets intact."
    exit 0
fi

cd dist
DEB="$(ls ibus-burmese-phonetic_"$VERSION"_*.deb)"
RPM="$(ls ibus-burmese-phonetic-"$VERSION"-*.rpm)"
FDEB="$(ls fcitx5-burmese-phonetic_"$VERSION"_*.deb)"
FRPM="$(ls fcitx5-burmese-phonetic-"$VERSION"-*.rpm)"
MAC="BurmesePhoneticIME-$VERSION-macOS-universal.pkg"
MSI="$(ls BurmesePhoneticIME-"$VERSION"-x64.msi)"
sha256sum "$DEB" "$RPM" "$FDEB" "$FRPM" "$MAC" "$MSI" > SHA256SUMS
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
| Fedora | \`$RPM\` |
| KDE Plasma and other Fcitx 5 desktops | \`$FDEB\` (Ubuntu / Debian), \`$FRPM\` (Fedora) |
| macOS 11+ (Apple silicon and Intel, experimental) | \`$MAC\` |

**Windows:** \`winget install farout101.BurmesePhoneticIME\` (once Microsoft has approved the package), or run the \`.msi\`, then Settings → Time & language → Language & region → add **Burmese** → Language options → add keyboard **Burmese (Phonetic)**. Switch keyboards with Win+Space.

**Ubuntu / Debian:** \`sudo apt install ./$DEB\`, then \`ibus restart\` (or log out and in) and add **Burmese (Phonetic)** in Settings → Keyboard → Input Sources.

**Fedora:** \`sudo dnf install ./$RPM\`, then \`ibus restart\` and add the input source the same way.

**Fcitx 5 (KDE Plasma):** install the \`fcitx5-burmese-phonetic\` package instead, restart Fcitx 5, and add **Burmese (Phonetic)** in System Settings → Input Method.

**Automatic updates on Linux:** install from the project's signed apt/dnf repository instead. See [Install](https://github.com/farout101/bime-reimagine/blob/master/docs/USER_GUIDE.md#12-ubuntu-debian-linux-mint) in the user guide.

**macOS:** open the installer, then log out and back in and add **Burmese (Phonetic)** under Keyboard → Input Sources. The CI installer has no Apple notarization ticket. If macOS blocks it, build it locally using the repository's packaging guide.

## Typing

Type \`mingalarpar\` → မင်္ဂလာပါ. Space / ↓ / ↑ choose, 1–9 or Enter commit, Esc cancel, tap Shift alone to switch Burmese / English. It learns the words you pick.

Full user guide: https://github.com/farout101/bime-reimagine/blob/master/docs/USER_GUIDE.md

## Thanks

The dictionary comes from [myWord](https://github.com/ye-kyaw-thu/myWord) by **Sayar Ye Kyaw Thu** and the contributors who segmented its corpus (MIT License).

If the Windows package is unsigned, SmartScreen may ask you to confirm. Check downloads against \`SHA256SUMS\`.
NOTES

gh release create "$TAG" "$DEB" "$RPM" "$FDEB" "$FRPM" "$MAC" "$MSI" SHA256SUMS \
    --repo "$GITHUB_REPOSITORY" \
    --title "Burmese Phonetic IME $VERSION" \
    --notes-file notes.md \
    --verify-tag
rm notes.md
