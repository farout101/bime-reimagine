# Burmify user guide

Burmify reimagines Burglish-style typing. Spell Burmese sounds with
your English keyboard to get standard Unicode Burmese.

```
mingalarpar      → မင်္ဂလာပါ
kyayzutinpartal  → ကျေးဇူးတင်ပါတယ်
```

You don't have to learn a keyboard layout. Type the sound, look at the word the
IME suggests, and press **Space** for the next suggestion or **Enter** to accept.

**Contents**

1. [Install and turn it on](#1-install-and-turn-it-on)
2. [Typing basics](#2-typing-basics)
3. [All keys](#3-all-keys)
4. [How to type every sound (romanization reference)](#4-how-to-type-every-sound)
5. [Example words](#5-example-words)
6. [Editing word by word](#6-editing-word-by-word)
7. [Learning, forgetting and privacy](#7-learning-forgetting-and-privacy)
8. [Settings](#8-settings)
9. [Troubleshooting](#9-troubleshooting)
10. [Files, updates and uninstalling](#10-files-updates-and-uninstalling)
11. [Building from source](#building-from-source)
12. [Credits](#credits)

---

## 1. Install and turn it on

### 1.1 Requirements

| System | Supported | What else is needed |
|---|---|---|
| **Ubuntu 22.04+, Debian 12+, Linux Mint 21+** (64-bit PC) | ✔ `.deb` | IBus, Python 3, PyGObject: installed automatically by `apt` |
| **Fedora** (64-bit PC) | ✔ `.rpm` | IBus, Python 3, PyGObject: installed automatically by `dnf` |
| **Windows 10 / 11** (64-bit) | ✔ `.msi` | nothing |
| Other Linux (Arch, openSUSE…) or Linux on ARM | build from source, see [Building](#building-from-source) | |
| Windows on ARM | no native ARM64 build | |
| macOS 11+ (Apple silicon and Intel) | experimental `.pkg` | |

Details of the Linux packages:

| Needed for | Ubuntu / Debian package | Fedora package |
|---|---|---|
| typing (required) | `ibus` ≥ 1.5, `python3` ≥ 3.8, `python3-gi`, `gir1.2-ibus-1.0` | `ibus` ≥ 1.5, `python3` ≥ 3.8, `python3-gobject` |
| the settings window (recommended) | `gir1.2-gtk-4.0`, `gir1.2-adw-1` ≥ 1.4 | `gtk4`, `libadwaita` ≥ 1.4 |
| showing Burmese text | a Unicode Burmese font: `fonts-noto-core` or `fonts-padauk` | `google-noto-sans-myanmar-fonts` or `padauk-fonts` |

* `apt` and `dnf` install the required dependencies. The settings window needs
  the recommended GTK and libadwaita packages. Install a Burmese font separately
  if your desktop is missing one.
* libadwaita 1.4 comes with **Ubuntu 24.04+, Debian 13+ and Fedora 39+**. On older
  systems (Ubuntu 22.04, Debian 12) typing works fully, but the settings window
  can't open; edit the settings file by hand instead ([section 8](#8-settings)).
* GNOME (Ubuntu, Fedora) uses IBus already. On **KDE Plasma**, use the
  [Fcitx 5 package](#kde-plasma-and-other-fcitx-5-desktops); on Xfce, Cinnamon and others, see
  [Other desktops](#other-linux-desktops-kde-xfce-cinnamon).
* Windows 10 and 11 already include a Burmese font ("Myanmar Text").

Download the file for your system from the
[latest release](https://github.com/farout101/burmify/releases/latest):

| File | For |
|---|---|
| `burmify-ibus_<version>_amd64.deb` | Ubuntu, Debian, Linux Mint |
| `burmify-ibus-<version>-1.x86_64.rpm` | Fedora |
| `Burmify-<version>-x64.msi` | Windows 10 / 11 |
| `Burmify-<version>-macOS-universal.pkg` | macOS |
| `SHA256SUMS` | optional: check the download with `sha256sum -c SHA256SUMS --ignore-missing` |

### 1.2 Ubuntu, Debian, Linux Mint

1. Install it **from the project's package repository** (recommended: new
   versions then arrive with your normal system updates). Paste this into a terminal:

   ```sh
   sudo install -d -m 0755 /etc/apt/keyrings
   sudo curl -fsSL https://burmify.site/repo/burmify.asc -o /etc/apt/keyrings/burmify.asc
   sudo curl -fsSL https://burmify.site/repo/burmify.sources -o /etc/apt/sources.list.d/burmify.sources
   sudo apt update
   sudo apt install burmify-ibus
   ```

   (If `curl` is missing: `sudo apt install curl`.) Added the repository
   before version 0.2.0, under the name `burmese-phonetic`? Switch it over as in
   [Moving from Burmese Phonetic](#moving-from-burmese-phonetic-versions-before-020).
   APT verifies the repository metadata and checks package hashes against it.
   The repository key is **Burmify packages (github.com/farout101/burmify)**
   with fingerprint `804B F84A 904D E698 4493 BE1A 1A7E 4780 97D1 956F`.

   **Or** install a downloaded file once (no automatic updates). In the folder with
   the download, keep the `./` so apt uses the file:

   ```sh
   cd ~/Downloads
   sudo apt install ./burmify-ibus_*_amd64.deb
   ```
2. Install a Burmese font if Burmese text shows as boxes:
   `sudo apt install fonts-noto-core`
3. Restart IBus so it sees the new input method: `ibus restart`
   (or log out and back in).
4. **Settings → Keyboard → Input Sources → + (Add Input Source) → Burmese →
   Burmese (Burmify) → Add**. If Burmese isn't in the list, click **⋮** at the
   bottom to show all languages.
5. Switch to it with **Super + Space** and start typing.

### 1.3 Fedora

1. Install it **from the project's package repository** (recommended: new
   versions arrive with your normal system updates):

   ```sh
   sudo curl -fsSL https://burmify.site/repo/burmify.repo -o /etc/yum.repos.d/burmify.repo
   sudo dnf install burmify-ibus
   ```

   dnf asks you to accept the repository signing key on first use.
   **Burmify packages (github.com/farout101/burmify)** has fingerprint
   `804B F84A 904D E698 4493 BE1A 1A7E 4780 97D1 956F`.

   **Or** install a downloaded file once (no automatic updates):

   ```sh
   cd ~/Downloads
   sudo dnf install ./burmify-ibus-*.x86_64.rpm
   ```
2. If Burmese text shows as boxes: `sudo dnf install google-noto-sans-myanmar-fonts`
3. `ibus restart` (or log out and back in).
4. **Settings → Keyboard → Input Sources → + → Burmese → Burmese (Burmify)**.
5. Switch with **Super + Space**.

### Other Linux desktops (KDE, Xfce, Cinnamon…)

This input method runs inside **IBus**. After installing the package:

1. Make IBus your input method framework. On Debian/Ubuntu: `im-config -n ibus`.
   On other systems, set these in `~/.profile` (or your desktop's environment
   settings) and log out and back in:

   ```sh
   export GTK_IM_MODULE=ibus
   export QT_IM_MODULE=ibus
   export XMODIFIERS=@im=ibus
   ```
2. Run `ibus-setup` → **Input Method → Add → Burmese → Burmese (Burmify)**.
3. Switch with the shortcut shown in `ibus-setup` (default **Super + Space**).

KDE Plasma (especially on Wayland) works best with Fcitx 5: use the next section instead.

### KDE Plasma and other Fcitx 5 desktops

There is a separate package for **Fcitx 5**, with the same engine, learned words
and settings as the IBus version.

1. Install `burmify-fcitx5`. From the package repository (set it up as in
   [1.2](#12-ubuntu-debian-linux-mint) / [1.3](#13-fedora), then):

   ```sh
   sudo apt install burmify-fcitx5     # Ubuntu, Debian, KDE neon, Kubuntu
   sudo dnf install burmify-fcitx5     # Fedora KDE
   ```

   or download `burmify-fcitx5_*.deb` / `burmify-fcitx5-*.rpm`
   from the release and install the file the same way.
2. Make Fcitx 5 your input method framework:
   * **KDE Plasma on Wayland:** System Settings → Keyboard → **Virtual Keyboard** → **Fcitx 5**, then log out and in.
   * **Others (Ubuntu/Debian):** `im-config -n fcitx5`, then log out and in.
3. **System Settings → Input Method** (or run `fcitx5-configtool`) → **Add Input
   Method** → untick "Only show current language" → search **Burmese** →
   **Burmese (Burmify)** → Add.
4. Switch with **Ctrl + Space** (Fcitx 5's default) or the keyboard icon in the panel.

The settings window comes with the IBus package; with Fcitx 5 only, edit
`~/.config/burmify/settings.toml` ([section 8](#8-settings)). Changes apply
when you next switch to Burmese (Burmify).

### 1.4 Windows 10 / 11

Burmify isn't in WinGet yet: the `farout101.Burmify` submission is still
under review, so `winget install` doesn't find it. Download the `.msi`
installer from the
[latest release](https://github.com/farout101/burmify/releases/latest):

1. Double-click `Burmify-<version>-x64.msi`.
   * If Windows says **"Windows protected your PC"**, click **More info → Run anyway**.
     The installer isn't code-signed yet; this warning is expected.
   * Accept the administrator prompt: input methods are installed for the whole PC.
2. **Settings → Time & language → Language & region → Add a language → Burmese
   (Myanmar) → Next → Install** (the extra language features are optional).
3. Next to **Burmese**, click **⋯ → Language options → Keyboards → Add a keyboard →
   Burmese (Burmify)**. You can remove the other Burmese keyboard Windows added
   if you don't use it.
4. Switch with **Win + Space**. If the keyboard doesn't appear, sign out and in once.

The installer adds the input method for both 64-bit and 32-bit apps, plus a Start
menu item **Burmify Settings**.

### 1.5 macOS (experimental)

Download the experimental macOS installer from the
[latest release](https://github.com/farout101/burmify/releases/latest).

1. Double-click `Burmify-<version>-macOS-universal.pkg` and follow
   Installer. An administrator approves the installation into `/Library/Input Methods`.
2. Log out and back in. In **System Settings → Keyboard → Text Input → Edit**,
   add **Burmese (Burmify)** and select it in the input menu.
   On older macOS versions, use **System Preferences → Keyboard → Input Sources**.
3. In TextEdit, type `mingalarpar` and press Enter to commit `မင်္ဂလာပါ`.

The CI installer has no Apple notarization ticket.
If macOS blocks it, follow the [Mac source build instructions](../packaging/README.md#macos-installer).
Settings and learned words live in `~/Library/Application Support/Burmify`.
To uninstall, switch to another input source, remove Burmese (Burmify) from
your input sources, remove the app from `/Library/Input Methods`, and log out.
For a manual ZIP install, remove the app from `~/Library/Input Methods` instead.

### Switching keyboards

| System | Shortcut |
|---|---|
| GNOME (Ubuntu, Fedora) | **Super + Space** |
| Windows | **Win + Space** |
| macOS | Use the input menu |

Inside Burmify you can also flip to plain English for a moment by
**tapping Shift on its own** (see [Settings](#8-settings) to use Ctrl or nothing instead).
On Linux, the icon shows **မ** in Burmese mode and **A** in English mode.

---

## 2. Typing basics

1. **Type the sound** of a word or a whole phrase: `kyaungthar`.
2. The best guess appears **in your text** (ကျောင်းသား) along with a
   **list of other choices**. Linux underlines the draft. Its appearance varies
   by platform and app.
3. Then:
   * **Enter** (or **1**–**9**) puts the word in your text;
   * **Space** or **↓** moves to the next choice, **↑** to the previous one;
   * **Backspace** removes the last letter you typed; **Esc** throws the word away.
4. In the normal candidate list, `,`, `?`, and `!` accept the current choice and
   enter the punctuation. During composition, `.` and `:` are tone marks and
   `'` and `-` can separate syllables. Press **Enter** before typing a sentence-ending period.

You can type a whole sentence without stopping: `kyayzutinpartal` gives
ကျေးဇူးတင်ပါတယ်. Short pieces are often easier to check, though.

**Punctuation and digits** (when not in the middle of a word):

| Type | Get |
|---|---|
| `,` | ၊ |
| `.` | ။ |
| `0`–`9` | 0–9 (or ၀–၉ if "Burmese digits" is on in [Settings](#8-settings)) |

---

## 3. All keys

While a word is being composed:

| Key | What it does |
|---|---|
| letters, `.` `:` `'` `-` | add to the word |
| **Space** | next choice by default, or commit if configured |
| **↓**, **Tab** | next choice |
| **↑** | previous choice |
| **Page Down / Page Up** | next / previous page of choices |
| **1**–**9** | take that choice from the current page |
| **Enter** | take the highlighted choice |
| **Backspace** | delete the last typed letter |
| **Esc** | cancel the word |
| **← / →** | edit word by word ([section 6](#6-editing-word-by-word)) |
| **Shift + ← / →** | make the focused word shorter / longer |
| **Ctrl + Delete** | forget the highlighted choice ([section 7](#7-learning-forgetting-and-privacy)) |
| a click on a choice | take it on Linux or in the browser editor. On Windows use the keyboard. macOS click handling still needs testing. |

Any time:

| Key | What it does |
|---|---|
| **Shift** tapped alone | switch Burmese ↔ English on desktop by default (finishes the word first) |
| **Ctrl + Space** | switch Burmese ↔ English in the browser editor |
| **Ctrl / Alt / Super shortcuts** (Ctrl+S, Ctrl+C…) | standard app shortcuts pass through on desktop. The IME handles its own shortcuts, such as Ctrl+Delete. |

---

## 4. How to type every sound

> **For the most consistent results, follow the
> [spelling rules](https://burmify.site/typing.html#rules)** on the
> website: one spelling per sound and the tone always marked (`.` creaky, `:` high). Typed
> that way, the intended word comes first about 95% of the time and is on the first page
> 99.99% of the time. The website's [typing guide](https://burmify.site/typing.html)
> also explains how to tell similar sounds apart, and
> [how it chooses words](https://burmify.site/engine.html) explains the scoring.

A Burmese syllable = **consonant** (+ optional **w** / **y** / **h** sound) + **vowel**
+ **tone**. Type them in that order: `k` + `y` + `aung` + `:` → ကျောင်း.

You rarely need to be exact. The IME knows the common spellings people use in chat
(`par`, `pa`, `bar` for ပါ; `htarr`, `htrr`, `htar:` for ထား) and picks the real
word from its dictionary of about 44,000 entries. When the first guess is wrong, press Space.

### 4.1 Consonants

| Burmese | Type | Also accepted |
|---|---|---|
| က | `k` | |
| ခ | `kh` | `k` |
| ဂ ဃ | `g` | `k` |
| င | `ng` | |
| စ | `s` | |
| ဆ | `hs` | `ss`, `s` |
| ဇ ဈ | `z` | `j`, `s` |
| ည ဉ | `ny` | |
| တ ဋ | `t` | |
| ထ ဌ | `ht` | `th`, `t` |
| ဒ ဍ ဓ ဎ | `d` | `t` |
| န ဏ | `n` | |
| ပ | `p` | |
| ဖ | `hp` | `ph`, `f`, `p` |
| ဗ ဘ | `b` | `bh`, `v`, `p` |
| မ | `m` | |
| ယ ရ | `y` | `r` |
| လ ဠ | `l` | |
| ဝ | `w` | |
| သ | `th` | `s` |
| ဟ | `h` | |
| အ (no consonant) | nothing: just type the vowel | `ah` for the အ- prefix: `ahmay` → အမေ |

### 4.2 Consonant + y / r / w / h

| Burmese | Type | Also accepted |
|---|---|---|
| ကျ ကြ | `ky` | `kr`, `c`, `ch` |
| ချ ခြ | `ch` | `c`, `ky` |
| ဂျ ဂြ | `gy` | `j`, `gr` |
| ပျ ပြ | `py` | `pr` |
| ဖျ ဖြ | `hpy` | `phy`, `phr` |
| ဗျ ဘြ | `by` | `br` |
| မျ မြ | `my` | `mr` |
| လျ | `ly` | |
| ရှ သျှ လျှ | `sh` | `shy` |
| မှ | `hm` | `mh` |
| နှ | `hn` | `nh` |
| လှ | `hl` | `lh` |
| ညှ | `hny` | `nyh` |
| ငှ | `hng` | `ngh` |
| ဝှ | `hw` | `wh` |
| မျှ မြှ | `hmy` | `mhy` |
| ◌ွ (w sound) | add `w` after the consonant: `thwar` → သွား | |

The ျ/ြ and ဘ/ဗ-type pairs sound the same, so the dictionary decides which one
you get. If you need the other one, it is in the list.

### 4.3 Vowels and tones

Burmese has three tones on open syllables. Each row shows how the tone is chosen:

* **creaky** (short, with ့ or no mark): add `.` (`nay.` → နေ့)
* **low** (plain): the usual spelling
* **high** (with း): add `:` (`kar:` → ကား) or use a spelling that already means
  high: `arr` / `rr`, `onee`, `ell`, `aww`, `inn`

Without a tone mark the IME picks the tone that makes a real word, so you can
usually leave tones out.

| Sound | Type | Also accepted | creaky | low | high |
|---|---|---|---|---|---|
| a | `a` / `ar` | `ah`, `aa`, `arr` (high), `r`/`rr` after a consonant (`mhr`, `htrr`) | က | ကာ | ကား |
| i | `i` / `ee` | `ii` | ကိ | ကီ | ကီး |
| u | `u` / `oo` | `uu` | ကု | ကူ | ကူး |
| ay | `ay` | `ey`, `ei` | ကေ့ | ကေ | ကေး |
| e | `e` / `al` | `eh`, `ae`, `el`, `ell` (high) | ကဲ့ | ကယ် | ကဲ |
| aw | `aw` | `or`, `aww` (high) | ကော့ | ကော် | ကော |
| o | `o` | `oh`, `oe`, `ou` | ကို့ | ကို | ကိုး |
| an | `an` | `arn`, `am` | ကန့် | ကန် | ကန်း |
| un (w + an) | `un` / `on` | | ကွန့် | ကွန် | ကွန်း |
| in | `in` | `ing`, `inn` (high) | ကင့် | ကင် | ကင်း |
| ein | `ein` | `ane`, `ain`, `ayn` | ကိန့် | ကိန် | ကိန်း |
| oun | `oun` / `one` | `ohn`, `own`, `ome`, `onee` (high), `on` | ကုန့် | ကုန် | ကုန်း |
| aing | `aing` | `ine`, `ai`, `ain` | ကိုင့် | ကိုင် | ကိုင်း |
| aung | `aung` | `ong`, `aun` | ကောင့် | ကောင် | ကောင်း |

Words spelled with ည် / ံ / မ် (e.g. ပြည်, ကံ, လမ်း) are found from the same sounds:
`lan:` → လမ်း, `kan` offers ကန် and ကံ, and `pyi` gives ပြည် after မြန်မာ.

### 4.4 Stopped endings (no tone)

| Sound | Type | Also accepted | Burmese |
|---|---|---|---|
| at | `at` | `ap` | ကတ် ကပ် |
| ut (w + at) | `ut` | | ကွတ် |
| et | `et` | `ek` | ကက် |
| it | `it` | `ik` | ကစ် |
| eik | `eik` | `ate`, `ake`, `eit` | ကိတ် ကိပ် |
| oat | `oat` | `ote`, `oke`, `ok`, `ot` | ကုတ် ကုပ် |
| aik | `aik` | `ike`, `ite`, `ait` | ကိုက် |
| auk | `auk` | `out`, `ouk` | ကောက် |

### 4.5 Separating syllables

Usually the IME finds the syllable boundaries itself. Put an apostrophe or hyphen
between syllables to mark a boundary while composing. The one-shot terminal tool
also accepts spaces inside a quoted input phrase.

```
ka'ar  → ကအား (two syllables: က + အား), not kar (ကာ / ကား)
```

### 4.6 Words the dictionary doesn't know

Names and new words are spelled out syllable by syllable from the tables above.
Commit a Burmese spelling to add it to your learned dictionary when learning
is enabled.

---

## 5. Example words

<!-- Every row here is checked by the test suite: typing the left column must give
     the middle column as the first choice. -->
<!-- examples:start -->
| Type | First choice | Meaning |
|---|---|---|
| `mingalarpar` | မင်္ဂလာပါ | hello |
| `kyayzutinpartal` | ကျေးဇူးတင်ပါတယ် | thank you |
| `naykaunglar` | နေကောင်းလား | how are you? |
| `sarr` | စား | eat |
| `thwarmal` | သွားမယ် | (I) will go |
| `mhar` | မှာ | at; to order |
| `htarr` | ထား | put, keep |
| `lote` | လုပ် | do |
| `ahlote` | အလုပ် | work |
| `kyaungthar` | ကျောင်းသား | student |
| `myanmar` | မြန်မာ | Myanmar |
| `yangon` | ရန်ကုန် | Yangon |
| `mandalay` | မန္တလေး | Mandalay |
| `pyaw` | ပြော | speak |
| `nay.` | နေ့ | day |
| `kar:` | ကား | car |
| `eik` | အိပ် | sleep |
| `bhone` | ဘုန်း | glory (ဘုန်းကြီး monk) |
| `mon` | မွန် | Mon |
| `mone` | မုန် | (as in မုန်တိုင်း storm) |
| `monee` | မုန်း | hate |
| `ngar` | ငါ | I |
| `chit` | ချစ် | love |
| `myit` | မြစ် | river |
| `ahmay` | အမေ | mother |
| `ahpay` | အဖေ | father |
| `thamee` | သမီး | daughter |
| `kalay` | ကလေး | child |
| `mhan` | မှန် | correct; glass |
| `kaung` | ကောင်း | good |
| `shi` | ရှိ | have, exist |
| `nyi` | ညီ | younger brother |
| `hlay` | လှေ | boat |
| `hnit` | နှစ် | year; two |
| `htamin` | ထမင်း | rice, meal |
| `hin` | ဟင်း | curry |
<!-- examples:end -->

---

## 6. Editing word by word

When you type a phrase and only one word is wrong, you don't have to start again:

1. Press **←** or **→** while the phrase is underlined. The phrase splits into
   words and one word is **highlighted** (on Windows it gets a thick underline,
   and the choice list shows the letters of the focused word).
2. **←** / **→** move between words.
3. **Space**, **↓**, **↑** or **1**–**9** choose a different word for the
   highlighted part only. The rest stays as it is. (A number picks and moves on to the
   next word.)
4. If a word boundary is in the wrong place, **Shift + ←** makes the highlighted
   word one letter shorter (the letter goes to the next word), **Shift + →** one
   letter longer.
5. **Enter** puts the whole phrase in. **Esc** goes back to the normal list.
   Typing a letter or Backspace also goes back.

Example: `thwarmalnaw` gives သွားမယ်နော်. Press **→ →** to highlight မယ်, then
**↓** to choose မည်, and **Enter** to get သွားမည်နော်. The IME remembers this
choice for `thwarmalnaw`.

---

## 7. Learning, forgetting and privacy

Everything it learns stays in a small file on your computer. See also
[How it learns](https://burmify.site/learning.html) on the website.

**What it learns:**

* **Your choices:** the word you pick for an input comes **first next time** you
  type that input, and ranks higher everywhere.
* **Words in context:** it remembers which words *you* write after which (one or
  two words back), and prefers them there.
* **Old habits fade:** a word's learned weight halves every 90 days you don't use
  it. A word chosen once and never again is forgotten after about a year.
* **Recent words first:** words used in the last few days get an extra push.
* **New words:** words you spell out yourself (names, new words) are **added to its
  dictionary**.
* **Across desktop apps:** choices you teach Burmify are shared across the apps
  in your OS user account. The web editor keeps its own browser storage.

It also uses the corpus statistics: after မြန်မာ, `pyi` gives ပြည်, and common
three-word sequences are recognised.

**Your own words:** a list of names, places and terms, one word per line in
Unicode Burmese (`custom.tsv`). They're offered like common words, never fade,
and stay when you reset. Open it from the settings window (**Your words → Edit** on
Linux, **My words…** on Windows) or edit the file directly; changes apply the next
time you click into a text field.

**Export / import:** **Export…** in the settings window saves what it learned
plus your own words to one file; **Import…** on another computer merges them with
what that keyboard knows. The file works across Linux,
Windows and the web editor.

**Forgetting:**

* One word: highlight it in the list and press **Ctrl + Delete**. This removes the
  saved choice and any learned dictionary entry. Standard dictionary entries can
  still appear.
* Everything: **Reset learning** in the settings window (your own words stay).
* Pause desktop learning: switch off **Learn from typing**.

**Privacy:**

* Conversion, ranking, and learning run on your device. The web editor stores
  its draft and learned choices in browser storage. Clicking **Google** opens
  a search with the editor text as its query.
* **Linux and Windows:** when an app identifies a password or PIN field, keys
  go straight to the field. When an app identifies a private field, conversion
  works with learning disabled.
* **macOS:** the adapter pauses conversion while macOS Secure Event Input is
  active. For private browsing, turn learning off in the settings file.
* It keeps at most 20,000 learned words, 20,000 word pairs, 10,000 word triples,
  20 apps and the last 5,000 inputs, and drops what has faded when it saves.

---

## 8. Settings

How to open settings on each platform:

* **Linux:** Settings → Keyboard → Burmese (Burmify) → ⋮ → **Preferences**, or
  "Burmify Settings" in the app list.
* **Windows:** Start menu → **Burmify Settings** (also offered as the
  keyboard's Options in Windows language settings, where Windows shows that button).
* **macOS:** edit `~/Library/Application Support/Burmify/settings.toml`, then
  switch to another input source and back to apply the settings. Create the file
  if needed. For example, use `learn = false` to turn off learning.

Apps do not need to be restarted.

| Setting | Choices | Default |
|---|---|---|
| Space key | **Next candidate** (Japanese style), or **Commit the word** | Next candidate |
| Switch to English | lone tap of **Shift**, **Ctrl**, or **None** | Shift |
| Burmese punctuation | `,` `.` → ၊ ။ | on |
| Burmese digits | `0`–`9` → ၀–၉ | off |
| Candidates per page | 1–9 | 9 |
| Layout | Vertical or Horizontal list | Vertical |
| Learn from typing | on / off | on |
| Text size (Windows) | 10–32 pt | 14 pt |
| Colours (Windows) | Same as Windows, Light, Dark | Same as Windows |

On Linux the candidate list's font and colours follow your desktop theme.

The settings window also has **Your words**: edit your own word list, export,
import and reset learning ([section 7](#7-learning-forgetting-and-privacy)).

The settings are a small text file you can also edit by hand:
`~/.config/burmify/settings.toml` (Linux) or
`%APPDATA%\Burmify\settings.toml` (Windows).

---

## 9. Troubleshooting

**"Burmese (Burmify)" isn't in the input source list (Linux).**
Run `ibus restart`, or log out and back in. Check that IBus is your input
method: `im-config -n ibus` (Debian/Ubuntu), then log out and in.

**Nothing happens when I type.** Check that **Burmese (Burmify)** is selected.
On Linux, the engine’s **A** indicator means English mode. Tap **Shift** once
if you’re using the default toggle. In the browser editor, check the **Burmese on**
button or press **Ctrl + Space**.

**Burmese text shows as boxes or broken letters.** Install a Unicode Burmese
font: on Linux `sudo apt install fonts-noto-core` (Noto Sans Myanmar) or
`fonts-padauk`; Windows 10/11 already include "Myanmar Text". This IME writes
standard Unicode only, never Zawgyi. Text written for Zawgyi fonts looks wrong
with Unicode fonts and the other way round.

**The word I want is not first.** Press Space or ↓ to find it and choose it.
Next time it comes first. If it is missing completely, type it syllable by
syllable with tone marks (`.` `:`). It is learned from then on.

**A wrong word keeps coming first.** Highlight it and press **Ctrl + Delete**.

**Shift no longer types capitals / Shift switches modes by mistake.** Change
"Switch to English" to Ctrl or None in [Settings](#8-settings).

**Windows: "Windows protected your PC" when installing.** The installer isn't
code-signed yet. Click **More info → Run anyway**.

**Windows: no Burmese (Burmify) under Keyboards.** Sign out and in once after
installing, and check you added it under the **Burmese (Myanmar)** language.

Still stuck? Open an issue at
https://github.com/farout101/burmify/issues with what you typed, what you
expected and what you got.

---

## 10. Files, updates and uninstalling

| What | Linux | Windows | macOS |
|---|---|---|---|
| Learned words | `~/.local/share/burmify/user.tsv` | `%APPDATA%\Burmify\user.tsv` | `~/Library/Application Support/Burmify/user.tsv` |
| Your own words | `~/.local/share/burmify/custom.tsv` | `%APPDATA%\Burmify\custom.tsv` | `~/Library/Application Support/Burmify/custom.tsv` |
| Settings | `~/.config/burmify/settings.toml` | `%APPDATA%\Burmify\settings.toml` | `~/Library/Application Support/Burmify/settings.toml` |

To **back up or move** what it learned, use **Export…** / **Import…** in the
settings window, or copy the folder. To **start fresh**, use **Reset learning**
(or delete `user.tsv` while the keyboard isn't in use).

**Update:** if you installed from the package repository (Linux), updates
come with your normal system updates (Software Updater, `sudo apt upgrade` or
`sudo dnf upgrade`). Otherwise download the new release and install it the same
way. Learned words and settings are kept. On Linux, restart IBus or Fcitx 5
afterwards, depending on which package you use.

Install the latest release over the old one. Compare the download with that
release’s `SHA256SUMS`. If you reinstall the same version on Linux, use
`apt install --reinstall` or `dnf reinstall` with the local package. For a
same-version Windows reinstall, remove the existing installer via
**Installed apps** first.

**One learned-words file per OS user:** on Linux, Windows, and macOS, the
desktop keyboard and the `burmify` command share one `user.tsv`. A save merges
with changes already on disk. If a save is busy, Burmify keeps the pending
changes in memory and retries when the keyboard next refreshes or saves.
Reset applies across the account and preserves your own word list. The web
editor keeps separate browser data and can exchange it through Export and Import.

**Uninstall:**

* Ubuntu/Debian: `sudo apt remove burmify-ibus`
* Fedora: `sudo dnf remove burmify-ibus`
* To also remove the package repository: Ubuntu/Debian
  `sudo rm /etc/apt/sources.list.d/burmify.sources /etc/apt/keyrings/burmify.asc`,
  Fedora `sudo rm /etc/yum.repos.d/burmify.repo`
* Windows: Settings → Apps → Installed apps → **Burmify** → Uninstall

Your learned words and settings stay in the folders above until you delete them.

### Moving from Burmese Phonetic (versions before 0.2.0)

Version 0.2.0 finished renaming the project from "Burmese Phonetic IME" to
**Burmify**. The packages are `burmify-ibus` and `burmify-fcitx5`, the Windows
and macOS installers are `Burmify-<version>-…`, and **the old names are no
longer published**. If you installed an earlier version, do these steps once.

The new version moves your learned words, own words and settings to the
folders in the table above by itself the first time it runs, and renames the
keyboard in your input source list when you next log in (Linux). On Windows
the new installer replaces the old one; on macOS it removes the old app, and
you add **Burmese (Burmify)** to your input sources again.

**1. Remove the old packages.** Versions up to 0.1.2 were packaged as
`ibus-burmese-phonetic` and `fcitx5-burmese-phonetic`. The new packages don't
replace them, so with both installed you get two Burmese keyboards. Your
learned words stay in your home folder.

```sh
# Ubuntu, Debian, Linux Mint (safe to run even if they aren't installed)
sudo dpkg --remove ibus-burmese-phonetic fcitx5-burmese-phonetic
# Fedora
sudo dnf remove ibus-burmese-phonetic fcitx5-burmese-phonetic
```

* Windows: if **Installed apps** still lists *Burmese Phonetic IME*, uninstall
  it, then run the Burmify `.msi` again.
* macOS: if *Burmese Phonetic IME* is still in the input menu, delete
  `/Library/Input Methods/Burmese Phonetic IME.app` (and the same under
  `~/Library/Input Methods`), then log out and back in.
* Delete old installer files you downloaded (`ibus-burmese-phonetic_*.deb`,
  `*.rpm`, `BurmesePhoneticIME-*.msi`, `BurmesePhoneticIME-*.pkg`) so you don't
  install them again by mistake.

**2. Switch the package repository** (only if you added it before). The old
`burmese-phonetic` setup files are no longer published, so you get no updates
until you switch. With both setups in place apt stops with "Conflicting values
set for option Signed-By".

Ubuntu, Debian, Linux Mint:

```sh
sudo rm -f /etc/apt/sources.list.d/burmese-phonetic.sources
sudo rm -f /etc/apt/keyrings/burmese-phonetic.asc
sudo install -d -m 0755 /etc/apt/keyrings
sudo curl -fsSL https://burmify.site/repo/burmify.asc -o /etc/apt/keyrings/burmify.asc
sudo curl -fsSL https://burmify.site/repo/burmify.sources -o /etc/apt/sources.list.d/burmify.sources
sudo apt update --allow-releaseinfo-change
sudo apt install burmify-ibus      # or burmify-fcitx5
```

`--allow-releaseinfo-change` is needed once: the repository's name changed
from "Bime" to "Burmify", and without it apt stops with "changed its 'Origin'
value".

Fedora:

```sh
sudo rm -f /etc/yum.repos.d/burmese-phonetic.repo
sudo curl -fsSL https://burmify.site/repo/burmify.repo -o /etc/yum.repos.d/burmify.repo
sudo dnf upgrade --refresh
sudo dnf install burmify-ibus      # or burmify-fcitx5
```

The repository key now displays **Burmify packages (github.com/farout101/burmify)**.
Its fingerprint is still `804B F84A 904D E698 4493 BE1A 1A7E 4780 97D1 956F`.
An existing copy with the earlier name continues to verify repository updates.

**3. Fix it by hand** if something still looks wrong after logging out and back in:

* **Two Burmese keyboards, or one that types nothing:** remove every Burmese
  entry from your input sources and add **Burmese (Burmify)** again. On GNOME,
  `/usr/libexec/burmify-migrate-input-sources && ibus restart` does the
  rename for you; on Fcitx 5, run `fcitx5 -r` afterwards.
* **Burmify isn't listed (Linux):** check step 1, then
  `ibus write-cache; ibus restart`.
* **Learned words, own words or settings are missing:** copy them over;
  learned words are merged in the next time you type:

  ```sh
  mkdir -p ~/.local/share/burmify ~/.config/burmify
  cp ~/.local/share/burmese-ime/user.tsv ~/.local/share/burmify/import.tsv
  cat ~/.local/share/burmese-ime/custom.tsv >> ~/.local/share/burmify/custom.tsv
  cp -n ~/.config/burmese-ime/settings.toml ~/.config/burmify/
  ```

  On Windows do the same in `%APPDATA%`, from `BurmeseIME` to `Burmify`
  (copy `user.tsv` as `import.tsv`); on macOS in
  `~/Library/Application Support`, from `BurmeseIME` to `Burmify`.
* **apt: "Conflicting values set for option Signed-By":** remove the old
  setup files (first two lines of step 2).
* **apt: "changed its 'Origin' value from 'Bime' to 'Burmify'":**
  `sudo apt update --allow-releaseinfo-change`.

---

## Building from source

For systems without a package (Arch, openSUSE, ARM, …) or for development.

**You need:** a recent stable [Rust](https://rustup.rs) (`rustup update stable`), `git`, a C linker (`gcc` /
`build-essential`), and for the Linux input method the same runtime packages as
above (IBus ≥ 1.5, Python 3 with PyGObject; GTK 4 + libadwaita ≥ 1.4 for the
settings window).

```sh
git clone https://github.com/farout101/burmify
cd burmify
cargo build --release -p burmify-ffi            # → target/release/libburmify.so

# install for IBus (system-wide): the same files as the packages
sudo packaging/linux/stage-ibus.sh / dev
ibus restart
```

(On distributions that keep helper programs elsewhere, adjust `/usr/libexec` in
the component file accordingly.)

See [the packaging guide](../packaging/README.md) for Linux packages, the
Windows cross-build, and the native macOS build.

---

## Credits

* **Dictionary:** the corpus entries, word pairs, and three-word statistics come from
  [myWord](https://github.com/ye-kyaw-thu/myWord) by **Sayar Ye Kyaw Thu**,
  built from a corpus of about 12 million words that he and his students and
  colleagues (the NLP Lab., UTYCC, and the other contributors listed in the
  myWord README) segmented by hand. Used under the MIT License, with our thanks.
  See [Dictionary data](../core/data/README.md) for how we filter and embed it.
  Citation requested by the author:

  ```
  myWord: Syllable, Word and Phrase Segmenter for Burmese, Ye Kyaw Thu, Sept 2021, GitHub Link: https://github.com/ye-kyaw-thu/myWord
  ```
* **Burmify:** Apache License 2.0, see
  [`LICENSE`](../LICENSE) and [`THIRD_PARTY_NOTICES.txt`](../THIRD_PARTY_NOTICES.txt).

