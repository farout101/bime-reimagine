# Burmify

Burmify is a free, open-source phonetic Burmese keyboard, a modern reimagining of Burglish-style typing.
Spell Burmese sounds using your English keyboard and get Unicode Burmese.

```
mingalarpar          → မင်္ဂလာပါ
kyay zu tin par tal  → ကျေးဇူးတင်ပါတယ်
naykaunglar          → နေကောင်းလား
mhar / htarr         → မှာ / ထား
```

**Install** (full steps: [installation guide](https://burmify.site/install.html)):

* **Ubuntu / Debian / Fedora:** from the signed package repository, so updates come
  with your system updates; or download the `.deb` / `.rpm`.
* **KDE Plasma:** the Fcitx 5 package `burmify-fcitx5`.
* **Windows 10/11 (x64):** download the `.msi` from the releases page. Burmify isn't
  in WinGet yet (the `farout101.Burmify` submission is under review).
* **macOS:** an experimental universal `.pkg`.

For the Linux repository key name and fingerprint, see [Signing](SECURITY.md#signing).

All files are on the [releases page](https://github.com/farout101/burmify/releases/latest).

> [!WARNING]
> **Installed Burmese Phonetic IME (before 0.2.0)?** The project is now Burmify and
> the old package, installer and repository names are no longer published.
> * **Remove the old packages** first, or you get two Burmese keyboards:
>   `sudo dpkg --remove ibus-burmese-phonetic fcitx5-burmese-phonetic` (Ubuntu/Debian) or
>   `sudo dnf remove ibus-burmese-phonetic fcitx5-burmese-phonetic` (Fedora).
> * **Switch the package repository** if you added it, or you stop getting updates:
>   remove the `burmese-phonetic` setup files, add the `burmify` ones, and run
>   `sudo apt update --allow-releaseinfo-change` once.
> * Learned words and settings move over by themselves. If they don't, or you see two
>   keyboards, follow [fix it by hand](https://burmify.site/install.html#fix-by-hand).
>
> Full steps: [Moving from Burmese Phonetic](https://burmify.site/install.html#rename).

**[User guide](docs/USER_GUIDE.md)**: installing, every key, how to type every
Burmese sound, word-by-word editing, settings and troubleshooting.

## Typing

| Key | Action |
|---|---|
| letters | compose; the best candidate shows inline, the list below |
| Space / ↓ / Tab, ↑ | next / previous candidate |
| 1–9, Enter | commit that candidate / the selected one |
| Backspace, Esc | edit / cancel |
| ← / → while typing | edit word by word: focus a word, then Space / ↓ / 1–9 choose for it |
| Shift+← / Shift+→ | make the focused word one letter shorter / longer |
| Ctrl+Delete | forget the highlighted candidate (undo what it learned) |
| Shift (tap alone) | switch Burmese ↔ English (can be Ctrl or off) |
| `.` `:` after a syllable | creaky / high tone (`nay.` → နေ့, `kar:` → ကား) |
| `,` `.` outside a word | ၊ ။ |

**Settings:** on Linux, GNOME Settings → Keyboard → Burmese (Burmify) → Preferences
(or "Burmify Settings" in the app list); on Windows, "Burmify Settings" in
the Start menu. They cover the Space key, the toggle key, Burmese
digits and punctuation, candidates per page, list layout, learning on/off, and on
Windows the candidate text size and colours. Stored in
`~/.config/burmify/settings.toml` / `%APPDATA%\Burmify\settings.toml`.

On macOS the [settings file](docs/USER_GUIDE.md#8-settings) is edited directly.
The browser editor has its own controls and uses **Ctrl+Space** to switch modes.

It learns: the candidate you pick for an input comes first next time, words you use
rank higher everywhere and especially after the words you usually put before them,
old habits fade (half-life 90 days) and recent words come first. You can keep your
own word list, export and import what it learned, share choices across desktop apps, and reset.
The dictionary has about 44,000 entries; word pairs and three-word sequences from the
same corpus rank phrases and the next word (`myanmar` then `pyi` → ပြည်). Conversion
is incremental: each key press reuses the previous search. Learned words stay on your
computer. See [privacy and learning](docs/USER_GUIDE.md#7-learning-forgetting-and-privacy)
for how each platform handles secure and private fields.

## Layout

```
core/            burmify-core: the engine, pure Rust, no dependencies
  phonology.rs     onset/rhyme/tone tables, shared by both conversion directions
  syllable.rs      romanized input → syllable lattice;  Burmese word → syllables
  dict.rs          dictionary indexed by phonetic syllable keys
  engine.rs        beam search: dictionary words, prediction, spelled fallback, learning
  session.rs       keystroke state machine every frontend drives
  settings.rs      the settings file shared by all frontends
  bigram.rs        word-pair and triple scores for phrases and the next word
  learn.rs         contextual learning and frequency decay
  userfiles.rs     desktop files for personal words, imports, and resets
  paths.rs         where settings and data live; moves pre-0.2.0 folders
  data/            myWord corpus data and curated base.tsv
cli/             burmify: terminal frontend for testing
wasm/ + web/     WebAssembly build and a single-file web editor
ffi/             C ABI (libburmify.so + burmify.h) for non-Rust frontends
platforms/
  linux-ibus/      IBus engine (Python + ffi) and GTK settings window
  linux-fcitx5/    Fcitx 5 add-on (C++, Rust engine linked statically) for KDE Plasma
  windows-tsf/     Windows TSF text service (Rust, cross-built on Linux)
  windows-settings/ Windows settings app (Rust, Win32)
  macos-imk/       macOS InputMethodKit adapter over the Rust C ABI
packaging/       Linux, Windows and macOS builds, signed apt/dnf repositories,
                 install tests (packaging/test) and the release script
tools/           dictionary importer, benchmark (tools/bench) and website metrics
docs/            user guide, testing checklist, platform status and roadmap
```

**Key idea:** typed romanization and dictionary spellings are both reduced to the
same phonetic keys (onset + medial w + rhyme, tone kept separately). The dictionary
only needs Burmese words; every romanization variant (`par`/`pa`/`bar`,
`mhar`/`hmar`, `htarr`/`htar:`) is handled by the tables.

**One engine, thin frontends:** `core` shares composition, ranking, and learning
across platforms. The frontends handle platform key events, composition and
candidate display, text insertion, and secure-field signals.

## Development

```sh
cargo test --workspace
cargo run --release -p burmify-cli -- --live      # live IME in the terminal
cargo run --release -p burmify-cli -- mingalarpar # one-shot conversion
web/build.sh                                      # → web/index.html
packaging/linux/build-deb.sh                      # → dist/*.deb
```

Packaging, Windows cross-builds and releases: [`packaging/README.md`](packaging/README.md).
Platform status and roadmap: [`docs/PLATFORM_PLAN.md`](docs/PLATFORM_PLAN.md).

Run `web/build-site.sh` to build the project website into `dist/site/`. Preview
it with `python3 -m http.server --directory dist/site`. The
[Pages workflow](.github/workflows/pages.yml) deploys from `master` when the
repository's GitHub Pages publishing source is set to **GitHub Actions**.

## Help test it

Ubuntu gets everyday testing. Release CI installs and tests both IBus and Fcitx 5
on Ubuntu, Debian, and Fedora. Desktop apps on Linux, Windows, and macOS still
need hands-on testing. The [testing checklist](docs/TESTING.md) takes 10–15 minutes and explains how to
use a virtual machine if you don't have a spare computer. Report problems or
wrong words with the [issue forms](https://github.com/farout101/burmify/issues/new/choose).
To contribute code, data or docs, see [CONTRIBUTING.md](CONTRIBUTING.md); report
security problems privately as [SECURITY.md](SECURITY.md) explains. What changed
in each version: [CHANGELOG.md](CHANGELOG.md).

## Acknowledgements

This input method stands on the work of **Sayar Ye Kyaw Thu** (NLP researcher, and
leader of the [myWord](https://github.com/ye-kyaw-thu/myWord) project). The
corpus entries, word pairs, and three-word statistics that rank suggestions
come from the myWord dictionaries, built from a corpus of about
12 million words that he and his students and colleagues (the NLP Lab., UTYCC, and
the other contributors listed in the myWord README) segmented by hand over several
years. The importer normalizes Burmese spelling encodings and keeps entries
seen at least three times and word pairs seen at least forty times. It derives
three-word statistics from adjacent phrase pairs. The Rust
engine indexes the spellings it can parse and embeds the same data in every
build. See [Dictionary data](core/data/README.md) for the source files and counts.

If you use this project's dictionary in research, please cite myWord as its author asks:

```
myWord: Syllable, Word and Phrase Segmenter for Burmese, Ye Kyaw Thu, Sept 2021, GitHub Link: https://github.com/ye-kyaw-thu/myWord
```

## License

Copyright 2026 Mg Pyue. Licensed under the Apache License 2.0, see
[`LICENSE`](LICENSE). The dictionary is built from the
[myWord](https://github.com/ye-kyaw-thu/myWord) word lists by Ye Kyaw Thu (MIT),
see [`THIRD_PARTY_NOTICES.txt`](THIRD_PARTY_NOTICES.txt) and
[`core/data/README.md`](core/data/README.md).
