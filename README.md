# Burmese IME (reimagined)

A phonetic Burmese input method, in the spirit of Japanese IMEs: type how it sounds,
get Burmese script.

```
mingalarpar          → မင်္ဂလာပါ
kyay zu tin par tal  → ကျေးဇူးတင်ပါတယ်
naykaunglar          → နေကောင်းလား
```

## Architecture

```
core/      burmese-ime-core: the engine, pure Rust, no dependencies
  phonology.rs   onset/rhyme/tone tables, shared by both conversion directions
  syllable.rs    romanized input → syllable lattice;  Burmese word → syllables
  dict.rs        dictionary indexed by phonetic syllable keys (BTreeMap, prefix search)
  engine.rs      beam search over the lattice: dictionary words, prediction,
                 rule-based spelling fallback, learning from user choices
  session.rs     keystroke state machine (preedit, candidate paging, commit)
  data/base.tsv  seed dictionary: plain Burmese words + frequencies
cli/       bime: terminal frontend for testing
```

**Key idea:** typed romanization and dictionary spellings are both reduced to the same
phonetic keys (onset + medial w + rhyme, with tone kept separately). The dictionary only needs Burmese
words. Every romanization variant (`par`/`pa`/`bar`, `tal`/`tae`/`dal`, `kyun`) is
handled by the tables. Any Unicode Burmese word list can be dropped into
`base.tsv`.

**Multiplatform:** each OS has its own IME API, so each platform gets a thin adapter
that forwards keys to `Session::process_key` and draws `preedit()` / `candidates()`.
All behaviour lives in `core`.

## Usage

```sh
cargo test                       # engine tests
cargo run --release -p burmese-ime-cli                 # line mode
cargo run --release -p burmese-ime-cli -- --live       # live IME in the terminal
cargo run --release -p burmese-ime-cli -- mingalarpar  # one-shot
```

Live mode keys: Space/↓/Tab next candidate, ↑ previous, 1–9 or Enter commit,
Backspace edit, Esc cancel. Outside composition `,` → ၊ and `.` → ။.
Tone marks while composing: `.` creaky (`nay.` → နေ့), `:` high (`kar:` → ကား).
Learned words are saved to `~/.local/share/burmese-ime/user.tsv`.

## Web version

`web/build.sh` compiles the engine to WebAssembly and writes a single self-contained
`web/index.html` (a romaji editor with inline conversion and a candidate popup).
CI builds it on every push as a downloadable artifact.

## Windows

`platforms/windows-tsf/` is a TSF text service written in Rust on top of the
same core. Install `BurmesePhoneticIME-<version>-x64.msi` (from [Releases](https://github.com/farout101/bime-reimagine/releases/latest), CI artifacts
or `packaging/windows/build-msi.sh`), then add the keyboard:
Settings → Time & language → Language & region → add **Burmese** →
Language options → add keyboard **Burmese (Phonetic)**. Switch with Win+Space.
Learned words go to `%APPDATA%\BurmeseIME\user.tsv`.

## Roadmap

Targets: **Linux, Windows, macOS** as native input methods. Details in
[`docs/PLATFORM_PLAN.md`](docs/PLATFORM_PLAN.md), packaging in [`packaging/`](packaging/README.md).

1. C ABI crate (`ffi/`), Shift toggle, larger dictionary + bigram ranking
2. Linux: IBus engine (`.deb`, `.rpm`), then Fcitx5
3. macOS: InputMethodKit (`.pkg`)
4. Windows: TSF text service (`.msi`) — first version done; needs testing on real Windows
