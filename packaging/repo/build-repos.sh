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
# and, for setups and instructions from before 0.2.0, the same files under
# their old names: key.asc, burmese-phonetic.repo, burmese-phonetic.sources.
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

rm -rf "$OUT" && mkdir -p "$OUT/apt/pool/main" "$OUT/apt/dists/stable/main/binary-amd64" "$OUT/rpm"
gpg --batch --armor --export "$KEYID" > "$OUT/burmify.asc"
cp "$OUT/burmify.asc" "$OUT/key.asc"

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
    # Origin and Label stay "Bime", an earlier name of the project: apt
    # refuses a repository whose Origin or Label changed
    # until the user accepts it by hand (apt update --allow-releaseinfo-change),
    # which would stop automatic updates for everyone who added it.
    apt-ftparchive \
        -o APT::FTPArchive::Release::Origin="Bime" \
        -o APT::FTPArchive::Release::Label="Bime" \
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
for name in burmify burmese-phonetic; do
    cat > "$OUT/$name.sources" <<SRC
Types: deb
URIs: $URL/apt
Suites: stable
Components: main
Signed-By: /etc/apt/keyrings/$name.asc
SRC
done

# ---- dnf
cp "${rpms[@]}" "$OUT/rpm/"
rpmsign --addsign \
    --define "_gpg_name $KEYID" --define "_gpg_path $GNUPGHOME" --define "__gpg $(command -v gpg)" \
    --define "__gpg_sign_cmd %{__gpg} gpg --batch --no-armor --pinentry-mode loopback --digest-algo sha256 -u \"%{_gpg_name}\" -sbo %{__signature_filename} %{__plaintext_filename}" \
    "$OUT"/rpm/*.rpm >/dev/null
createrepo_c --quiet "$OUT/rpm"
"${SIGN[@]}" --armor --detach-sign -o "$OUT/rpm/repodata/repomd.xml.asc" "$OUT/rpm/repodata/repomd.xml"
for name in burmify burmese-phonetic; do
    cat > "$OUT/$name.repo" <<REPO
[$name]
name=Burmify (phonetic Burmese input method)
baseurl=$URL/rpm
enabled=1
gpgcheck=1
repo_gpgcheck=1
gpgkey=$URL/burmify.asc
REPO
done

echo "repositories in $OUT (key $KEYID): ${#debs[@]} deb, ${#rpms[@]} rpm" >&2
