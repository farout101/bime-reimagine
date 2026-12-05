# Packaging

One script per package format. CI calls these scripts and you can run the same
ones locally. Every script writes its output to `dist/`.

| Format | OS | Script | Runs on |
|---|---|---|---|
| `.deb` | Ubuntu / Debian | `linux/build-deb.sh` | `rust:1` container |
| `.rpm` | Fedora / RHEL / openSUSE | `linux/build-rpm.sh` | `fedora:latest` container |
| `.msi` | Windows 10/11 (x64; includes 32-bit DLL for 32-bit apps) | `windows/build-msi.sh` | Linux: `rust:1` + MinGW + wixl (see `windows/Dockerfile`) |

Version comes from `[workspace.package] version` in the root `Cargo.toml`.

## Releases

CI runs on GitHub Actions (`.github/workflows/ci.yml`). Every push builds all
three packages; download them from the run page under **Artifacts** (kept 30
days). To publish a release:

```sh
# 1. bump [workspace.package] version in Cargo.toml, commit, push
git tag -a v0.2.0 -m "What changed in this release"   # message becomes the release notes
git push origin v0.2.0
```

The `release` job (`release.sh`) checks the tag matches `Cargo.toml` and
creates the release at https://github.com/farout101/bime-reimagine/releases
with the packages and `SHA256SUMS`. The newest release is always at
https://github.com/farout101/bime-reimagine/releases/latest

Protect release tags (Settings → Rules → Rulesets → tag rule for `v*`) so only
maintainers can publish.

## Signing secrets (GitHub → Settings → Secrets and variables → Actions)

| Variable | Used by |
|---|---|
| `WINDOWS_SIGN_PFX_BASE64` (`base64 -w0 cert.pfx`) / `WINDOWS_SIGN_PASSWORD`, signed with osslsigncode | msi |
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
