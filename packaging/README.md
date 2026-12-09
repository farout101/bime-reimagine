# Packaging

CI calls these packaging scripts and you can run the same
ones locally. Every script writes its output to `dist/`.

| Format | OS | Script | Runs on |
|---|---|---|---|
| `.deb` | Ubuntu / Debian | `linux/build-deb.sh` | `rust:1` container |
| `.rpm` | Fedora | `linux/build-rpm.sh` | `fedora:latest` container |
| `.deb` (Fcitx 5) | Ubuntu / Debian | `linux/build-fcitx5.sh deb` | Ubuntu 22.04 with Rust and Fcitx 5 development headers |
| `.rpm` (Fcitx 5) | Fedora | `linux/build-fcitx5.sh rpm` | Fedora 42 with Rust and Fcitx 5 development headers |
| `.pkg` | macOS 11+ on Apple silicon and Intel (experimental) | `macos/build-pkg.sh` | macOS with Rust and Xcode Command Line Tools |
| `.msi` | Windows 10/11 (x64; includes 32-bit DLL for 32-bit apps) | `windows/build-msi.sh` | Linux: `rust:1` + MinGW + wixl (see `windows/Dockerfile`) |

Version comes from `[workspace.package] version` in the root `Cargo.toml`.

## Releases

The GitHub Actions workflow (`.github/workflows/ci.yml`) builds all four
package formats, with separate IBus and Fcitx 5 builds for Linux, on pushes to
`master`, pull requests, matching version tags, and
manual runs. Download successful builds from the run's **Artifacts**: this repository
keeps them for **one day** only, so download soon after the run. Published
release files are separate and stay on the releases page. The browser editor and the macOS development ZIP are separate CI
artifacts. To publish a release:

```sh
# 1. bump [workspace.package] version in Cargo.toml to X.Y.Z, and rename
#    "Unreleased" in CHANGELOG.md to "X.Y.Z (YYYY-MM-DD)"; commit, push
git tag -a vX.Y.Z -m "What changed in this release"   # message becomes the release notes
git push origin vX.Y.Z
```

The `release` job (`release.sh`) checks the tag matches `Cargo.toml` and
creates the release at https://github.com/farout101/burmify/releases
with the packages and `SHA256SUMS`. The newest release is always at
https://github.com/farout101/burmify/releases/latest

Protect release tags (Settings → Rules → Rulesets → tag rule for `v*`) so only
maintainers can publish.

## Signing secrets (GitHub → Settings → Secrets and variables → Actions)

| Variable | Used by |
|---|---|
| `WINDOWS_SIGN_PFX_BASE64` (`base64 -w0 cert.pfx`) / `WINDOWS_SIGN_PASSWORD`, signed with osslsigncode | msi |
| `SIGNPATH_API_TOKEN` plus repository variables `SIGNPATH_ORGANIZATION_ID`, `SIGNPATH_PROJECT_SLUG`, and `SIGNPATH_POLICY_SLUG` | Optional SignPath signing for tagged Windows builds |
| `REPO_SIGNING_KEY` | Signs the Linux repositories published by the Pages workflow |

The Pages build publishes `burmify.asc` as **Burmify packages (github.com/farout101/burmify)**.
It sets the display name in its temporary GPG keyring and exports only the
public key. The fingerprint and the stored GitHub signing secret remain the
same. See [Signing](../SECURITY.md#signing) for the fingerprint.

See `docs/PLATFORM_PLAN.md` for what goes into each package.

## macOS installer

With the Xcode Command Line Tools and Rust installed on a Mac, run these commands from the repository root.

```sh
rustup target add aarch64-apple-darwin x86_64-apple-darwin
packaging/macos/build-pkg.sh
```

The script builds one InputMethodKit app for Apple silicon and Intel. The
`.pkg` in `dist/` installs it in `/Library/Input Methods`. The development
`.zip` includes instructions for manual per-user installation. The default
build uses an ad-hoc app signature and an unsigned installer. It needs no
Apple Developer Program account. If macOS blocks a download from CI, use
the local build above.

For a notarized installer, use a Mac with the Developer ID certificates
and their private keys in its keychain, plus a saved `notarytool` profile.
Set all three environment variables when running the build:

```sh
MACOS_APP_SIGN_IDENTITY="Developer ID Application: Your Name (TEAMID)" \
MACOS_INSTALLER_SIGN_IDENTITY="Developer ID Installer: Your Name (TEAMID)" \
MACOS_NOTARY_PROFILE="burmify-notary" \
packaging/macos/build-pkg.sh
```

The build submits the signed `.pkg` to Apple, waits for notarization, and
staples the ticket before writing the installer to `dist/`.

## Windows .msi locally

```sh
docker build --network host -t burmify-win-builder packaging/windows
docker run --rm --network host -u "$(id -u):$(id -g)" -e CARGO_HOME=/src/target/cargo-home \
  -v "$PWD":/src -w /src burmify-win-builder packaging/windows/build-msi.sh
# -> dist/Burmify-<version>-x64.msi
```

The installer puts both DLLs in `C:\Program Files\Burmify` and
registers them through their `MsiRegister` export (COM class, TSF profile under
Burmese, keyboard categories). Uninstall reverses it. For development without
the installer, `regsvr32 burmify_tsf.dll` (elevated) does the same.
