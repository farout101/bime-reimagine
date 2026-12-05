# Packaging

One script per package format. CI calls these scripts and you can run the same
ones locally. Every script writes its output to `dist/`.

| Format | OS | Script | Runs on |
|---|---|---|---|
| `.deb` | Ubuntu / Debian | `linux/build-deb.sh` | `ubuntu:24.04` container |
| `.rpm` | Fedora / RHEL / openSUSE | `linux/build-rpm.sh` | `fedora` container |
| `.msi` | Windows 10/11 (x64; includes 32-bit DLL for 32-bit apps) | `windows/build-msi.sh` | Linux: `rust:1` + MinGW + wixl (see `windows/Dockerfile`) |
| `.pkg` | macOS 12+ | `macos/build-pkg.sh` | macOS runner (Xcode, notarytool) |

Version comes from `[workspace.package] version` in the root `Cargo.toml`.
A release is cut by pushing a protected tag `vX.Y.Z`.

## Signing secrets (GitLab CI/CD variables: protected, masked; file-type for certificates)

| Variable | Used by |
|---|---|
| `WINDOWS_SIGN_PFX` (file) / `WINDOWS_SIGN_PASSWORD`, signed with osslsigncode | msi |
| `APPLE_DEVELOPER_ID_APP_P12`, `APPLE_DEVELOPER_ID_INSTALLER_P12`, `APPLE_P12_PASSWORD` | pkg |
| `APPLE_NOTARY_KEY` (App Store Connect API key .p8), `APPLE_NOTARY_KEY_ID`, `APPLE_NOTARY_ISSUER` | pkg |
| `LINUX_GPG_KEY` (optional, for a signed apt/dnf repository) | deb, rpm |

See `docs/PLATFORM_PLAN.md` for what goes into each package.

## Windows .msi locally

```sh
docker build --network host -t bime-win-builder packaging/windows
docker run --rm --network host -u "$(id -u):$(id -g)" -e CARGO_HOME=/src/target/cargo-home \
  -v "$PWD":/src -w /src bime-win-builder packaging/windows/build-msi.sh
# -> dist/BurmesePhoneticIME-<version>-x64.msi
```

The installer puts both DLLs in `C:\Program Files\Burmese Phonetic IME` and
registers them through their `MsiRegister` export (COM class, TSF profile under
Burmese, keyboard categories). Uninstall reverses it. For development without
the installer, `regsvr32 burmese_ime_tsf.dll` (elevated) does the same.
