#!/usr/bin/env bash
# Build signed apt and dnf repositories from released packages, for GitHub Pages.
#
#   packaging/repo/build-repos.sh <dir with .deb/.rpm files> <output dir>
#
# Needs: apt-ftparchive (apt-utils), createrepo_c, rpmsign (rpm), gpg.
# The signing key comes from REPO_SIGNING_KEY (ASCII-armored secret key, no
# passphrase; a GitHub Actions secret). Output layout, under <output dir>:
#   burmify.asc                   public key
#   apt/dists/stable/…            apt: deb [signed-by=…] <url>/apt stable main
#   apt/pool/main/*.deb
#   rpm/*.rpm, rpm/repodata/…     dnf (packages and metadata signed)
#   burmify.repo                  dnf repo file
#   burmify.sources               apt source (deb822)
set -euo pipefail
IN="$(cd "$1" && pwd)"
OUT="$2"
URL="${REPO_URL:-https://burmify.site/repo}"
: "${REPO_SIGNING_KEY:?REPO_SIGNING_KEY (armored secret key) is not set}"

export GNUPGHOME="$(mktemp -d)"
trap 'rm -rf "$GNUPGHOME"' EXIT
chmod 700 "$GNUPGHOME"
echo "$REPO_SIGNING_KEY" | gpg --batch --quiet --import
KEYID="$(gpg --batch --with-colons --list-secret-keys | awk -F: '/^fpr/ {print $10; exit}')"
SIGN=(gpg --batch --yes --pinentry-mode loopback --local-user "$KEYID" --digest-algo SHA256)
KEY_UID="Burmify packages (github.com/farout101/burmify)"

# Update the public identity in this temporary keyring. Existing installations
# can keep verifying repository signatures with the same signing key.
if ! gpg --batch --with-colons --list-keys "$KEYID" | awk -F: -v uid="$KEY_UID" '
    $1 == "uid" && $10 == uid { found = 1 }
    END { exit !found }
'; then
    gpg --batch --pinentry-mode loopback --passphrase '' --quick-add-uid "$KEYID" "$KEY_UID"
fi
gpg --batch --pinentry-mode loopback --passphrase '' --quick-set-primary-uid "$KEYID" "$KEY_UID"

rm -rf "$OUT" && mkdir -p "$OUT/apt/pool/main" "$OUT/apt/dists/stable/main/binary-amd64" "$OUT/rpm"
gpg --batch --armor --export-filter "keep-uid=uid = $KEY_UID" --export "$KEYID" > "$OUT/burmify.asc"
test -s "$OUT/burmify.asc"

# ---- apt
shopt -s nullglob
debs=("$IN"/*.deb)
rpms=("$IN"/*.rpm)
[ ${#debs[@]} -gt 0 ] || { echo "no .deb files in $IN" >&2; exit 1; }
[ ${#rpms[@]} -gt 0 ] || { echo "no .rpm files in $IN" >&2; exit 1; }
cp "${debs[@]}" "$OUT/apt/pool/main/"
(
    cd "$OUT/apt"
    apt-ftparchive packages pool > dists/stable/main/binary-amd64/Packages
    gzip -9kn dists/stable/main/binary-amd64/Packages
    apt-ftparchive \
        -o APT::FTPArchive::Release::Origin="Burmify" \
        -o APT::FTPArchive::Release::Label="Burmify" \
        -o APT::FTPArchive::Release::Suite=stable \
        -o APT::FTPArchive::Release::Codename=stable \
        -o APT::FTPArchive::Release::Architectures=amd64 \
        -o APT::FTPArchive::Release::Components=main \
        -o APT::FTPArchive::Release::Description="Burmify: phonetic Burmese input method" \
        release dists/stable > dists/Release.new
    # Written outside dists/stable, or the index would list its own half-written file.
    mv dists/Release.new dists/stable/Release
    "${SIGN[@]}" --clearsign -o dists/stable/InRelease dists/stable/Release
    "${SIGN[@]}" --armor --detach-sign -o dists/stable/Release.gpg dists/stable/Release
)
cat > "$OUT/burmify.sources" <<SRC
Types: deb
URIs: $URL/apt
Suites: stable
Components: main
Signed-By: /etc/apt/keyrings/burmify.asc
SRC

# ---- dnf
cp "${rpms[@]}" "$OUT/rpm/"
rpmsign --addsign \
    --define "_gpg_name $KEYID" --define "_gpg_path $GNUPGHOME" --define "__gpg $(command -v gpg)" \
    --define "__gpg_sign_cmd %{__gpg} gpg --batch --no-armor --pinentry-mode loopback --digest-algo sha256 -u \"%{_gpg_name}\" -sbo %{__signature_filename} %{__plaintext_filename}" \
    "$OUT"/rpm/*.rpm >/dev/null
createrepo_c --quiet "$OUT/rpm"
"${SIGN[@]}" --armor --detach-sign -o "$OUT/rpm/repodata/repomd.xml.asc" "$OUT/rpm/repodata/repomd.xml"
cat > "$OUT/burmify.repo" <<REPO
[burmify]
name=Burmify (phonetic Burmese input method)
baseurl=$URL/rpm
enabled=1
gpgcheck=1
repo_gpgcheck=1
gpgkey=$URL/burmify.asc
REPO

echo "repositories in $OUT (key $KEYID): ${#debs[@]} deb, ${#rpms[@]} rpm" >&2
