# Platforms: status and roadmap

Goal: "Burmese (Phonetic)" in each OS's own keyboard list, typing romanized Burmese
in every app with an inline preedit, a candidate window, and Unicode output.
Targets are **Linux**, **Windows**, and **experimental macOS**.

```
core/ (Rust) ── Session · engine · dictionary · learning
  ├── ffi/  C ABI ── platforms/linux-ibus   (Python, IBus)     → .deb .rpm
  ├── ffi/  C ABI ── platforms/macos-imk   (InputMethodKit) → .pkg
  ├── platforms/windows-tsf  (Rust, TSF COM DLL)               → .msi
  ├── wasm/ ── web/  (browser editor)
  └── cli/  (terminal)
```

The session shares conversion and composition rules. The frontends translate
local key events, render preedit and candidates, commit text, and handle
platform-specific focus and input-field signals.

## Linux: IBus (done)

- `platforms/linux-ibus/ibus-engine-burmese`: Python (PyGObject) engine started by
  `ibus-daemon`, calling `libburmese_ime.so` through ctypes.
- Underlined preedit, lookup table, Shift-tap toggle, Ctrl/Alt/Super pass through.
- Field purpose from IBus `set_content_type`: password/PIN fields get no IME,
  `INPUT_HINT_PRIVATE` fields convert but never learn.
- Settings window `ibus-setup-burmese` (GTK 4 + libadwaita), opened from the
  engine's Preferences in GNOME; the engine re-reads `settings.toml` on focus.
- Registered by `/usr/share/ibus/component/burmese-phonetic.xml`
  (GNOME shows it as "Burmese (Phonetic)").
- Packages: `.deb` (`packaging/linux/build-deb.sh`), `.rpm` (`build-rpm.sh`).

Open: test in Firefox, Chromium/Electron, LibreOffice, terminals; candidate
position on Wayland.

## Windows: TSF (first version, untested on real Windows)

- `platforms/windows-tsf`: COM in-process DLL in Rust (`windows` crate), uses
  `core` directly. Implements `ITfTextInputProcessorEx`, `ITfKeyEventSink`,
  `ITfCompositionSink`; synchronous edit sessions; own candidate popup placed
  with `ITfContextView::GetTextExt`.
- Registered under LANGID 0x0455 as "Burmese (Phonetic)". x64 + x86 DLLs.
- Field purpose (`purpose.rs`): keyboard-disabled / empty-context compartments
  and password/PIN input scopes → no IME; `IS_PRIVATE` → convert, never learn.
- `platforms/windows-settings`: Win32 settings app (Start menu shortcut, and the
  text service's `ITfFnConfigure` opens it from Windows' keyboard options); the
  DLL re-reads `settings.toml` before each new word. Candidate window honours
  text size, light/dark/system colours and horizontal layout.
- Built on Linux with MinGW; `.msi` with wixl; the DLL's `MsiRegister` export
  does registration (`packaging/windows/`).

Open: confirm the keyboard's Options/Properties entry (`ITfFnConfigure`, starts
the settings app) shows up in Windows 10 and 11 language settings; test matrix (Notepad, Word, Chrome, Edge, Firefox, Terminal, a Store app,
Windows 10 and 11); mouse clicks in the candidate window; display-attribute
underline; language-bar mode button; confirm password/private detection in
Edge, Chrome and Win32 password boxes; ARM64; read ACLs for sandboxed apps; code signing (SignPath / Certum).

## macOS: InputMethodKit (experimental)

- `platforms/macos-imk` uses one Rust engine per process and a Rust session for
  each InputMethodKit controller. It uses marked text for the live composition
  and the system candidate panel for alternatives.
- The installer places the app in `/Library/Input Methods`. A development ZIP
  supports manual installation in `~/Library/Input Methods`. Settings and learned
  words live in `~/Library/Application Support/BurmeseIME`. Edit
  `settings.toml` there using the shared settings format.
- The macOS CI job builds an Apple silicon and Intel app, packages it in a native
  Installer package, and uploads a development ZIP separately. CI uses an
  ad-hoc signature for the app. The build script can sign and notarize a package
  when Developer ID identities and a notary profile are configured.

Open for runtime testing on a Mac: registration, focus changes, candidate
clicks and keyboard navigation, and secure fields. The adapter checks whether
macOS Secure Event Input is active. Private-field hints are currently handled
by the Linux and Windows adapters.

## Done since the first release

- **Fcitx 5 add-on** (KDE Plasma and others): C++ `InputMethodEngineV2` in
  `platforms/linux-fcitx5`, Rust engine linked statically; `.deb` built on
  Ubuntu 22.04 and `.rpm` on Fedora 42.
- **Signed apt/dnf repositories** on the project site (`packaging/repo`), once the
  `REPO_SIGNING_KEY` secret is set.
- **Install tests in CI** for IBus and Fcitx 5 on Ubuntu 22.04/24.04, Debian 12/13
  and Fedora 42/latest (`packaging/test`), and a Wine COM check of the Windows DLL.
- **Windows:** underlines for the unfinished text and the word being edited
  (TSF display attributes); version information; SignPath signing ready
  (docs/CODE_SIGNING.md); winget manifests (docs/WINGET.md).

## Engine roadmap

1. Dictionary: ~43k indexed corpus entries and ~28k source word pairs from myWord (MIT).
   Next: user-pair learning, a tool to report words the syllable reader rejects.
2. Word-pair ranking of phrases and of the word after the last commit — done.
   Open: a prediction list shown before typing (needs per-platform UI).
3. Segment editing (← → focus a word, Shift+← → resize it) — done. Open:
   highlight the focused word inline on Windows (TSF display attributes; the
   candidate window shows the focused word's input meanwhile).
4. Learned-word management: user dictionary editor, import/export
   (Ctrl+Delete to forget a candidate is done).
