# Testing Burmify on a real computer

Thank you for testing! This takes about **10–15 minutes**. You don't need to be a
programmer. Tick each box; for anything that fails, open a
[bug report](https://github.com/farout101/burmify/issues/new/choose) (or a
"Wrong word" report for wrong suggestions) and say which step failed.

CI installs and types through IBus and Fcitx 5 on Ubuntu, Debian, and Fedora.
It also tests migration from seeded legacy user data and verifies that Linux
upgrades from the pinned release keep learned words, custom words, and settings. Windows CI checks
the TSF DLL under Wine and builds the MSI. macOS CI builds the universal
installer. The checklist below covers native desktop behavior.

* [Linux (Ubuntu, Debian, Fedora)](#linux), including [KDE Plasma (Fcitx 5)](#kde-plasma-fcitx-5)
* [Windows 10 / 11](#windows)
* [macOS](#macos)
* [No spare computer? Use a virtual machine](#virtual-machines)
* [Reporting](#reporting)

Write down your system first: distribution and version (or Windows 10/11 and
its version from **Settings → System → About**), the IME version you installed,
and desktop (GNOME, KDE…) on Linux.

---

## Linux

### Install

- [ ] Download the `.deb` (Ubuntu/Debian) or `.rpm` (Fedora) from the
      [latest release](https://github.com/farout101/burmify/releases/latest).
- [ ] Install it: `sudo apt install ./burmify-ibus_*.deb` or
      `sudo dnf install ./burmify-ibus-*.rpm`. No errors.
- [ ] `ibus restart` (or log out and in).
- [ ] **Settings → Keyboard → Input Sources → +** shows **Burmese → Burmese (Burmify)**. Add it.
- [ ] **Super + Space** switches to it; the top bar shows **မ**.

### Typing

Do these in **Text Editor** (gedit) first, then repeat steps 1–3 in each app below.


1. - [ ] Type `mingalarpar`: underlined **မင်္ဂလာပါ** appears with a list of choices.
2. - [ ] **Enter** puts မင်္ဂလာပါ in the text; the list disappears.
3. - [ ] Type `naykaunglar,` → နေကောင်းလား၊
4. - [ ] Type `sar`, press **Space** a few times: the highlight moves down the list. **Enter** takes the highlighted one.
5. - [ ] Type `kyaungthar`, press **2**: the second choice goes in.
6. - [ ] Type `thwarmalnaw`, press **→ →** (one word highlighted), **↓**, then **Enter**: only that word changed.
7. - [ ] Type `mingalar`, **Backspace** twice, **Esc**: the word disappears, nothing is typed.
8. - [ ] Tap **Shift** alone: icon changes to **A**, typing gives English. Tap Shift again: back to **မ**.
9. - [ ] **Ctrl+S**, **Ctrl+C**, **Ctrl+V** still work normally while Burmese is on.
10. - [ ] Type a word you rarely use, choose the 3rd suggestion, press Enter. Type the same letters again: that word is now **first**.

### Apps (steps 1–3 in each)

- [ ] Firefox (a text box on any website)
- [ ] Chrome or Chromium
- [ ] LibreOffice Writer
- [ ] Terminal
- [ ] A chat app you use (Telegram, Signal, Discord…)
- [ ] A **password** field (e.g. a login page): typing gives plain letters, no Burmese list.

### Settings window

- [ ] Open **Burmify Settings** from the app list (or Input Sources → ⋮ → Preferences).
      (Needs Ubuntu 24.04+, Debian 13+ or Fedora; on older systems skip this section.)
- [ ] Change **Space key** to "Commit the word". In gedit, `sar` + Space now puts စား in directly. Change it back.
- [ ] Switch **Burmese digits** on: typing `123` gives ၁၂၃.
- [ ] Change **Candidates per page** to 5: the list shows 5 items.
- [ ] **Your words → Edit**: add a name (in Burmese) on its own line and save. Click
      into Text Editor, type how it sounds: it's the first suggestion.
- [ ] **Export…** to a file, **Reset learning**, check a word you taught is gone,
      then **Import…** the file: the word is back after you click into a text field.

### Remove

- [ ] `sudo apt remove burmify-ibus` / `sudo dnf remove burmify-ibus`, then
      `ibus restart`: Burmese (Burmify) is gone from Input Sources (remove it from the list if it's still shown).

### KDE Plasma (Fcitx 5)

Install `burmify-fcitx5` instead and follow
[the guide](USER_GUIDE.md#kde-plasma-and-other-fcitx-5-desktops). Then repeat
**Typing** steps 1–10 in Kate and in Firefox, and note whether the suggestion list
appears next to the text.

---

## Windows

### Install

- [ ] Download `Burmify-<version>-x64.msi` from the
      [latest release](https://github.com/farout101/burmify/releases/latest).
- [ ] Run it. If **"Windows protected your PC"** appears: **More info → Run anyway**
      (expected until the installer is signed). Accept the admin prompt. No errors.
- [ ] **Settings → Time & language → Language & region → Add a language → Burmese (Myanmar)**.
- [ ] **Burmese → ⋯ → Language options → Keyboards → Add a keyboard → Burmese (Burmify)** is in the list. Add it.
- [ ] **Win + Space** switches to it (the taskbar shows the Burmese keyboard).
- [ ] Note whether you had to sign out and in before it appeared.

### Upgrade and shared learning

- [ ] Install the previous release, pick a non-default candidate in Notepad,
      and verify the same spelling offers it first in a separate app.
- [ ] Install the new MSI over the previous version. Verify that the keyboard
      stays in the input list and that the learned choice and settings survive.
- [ ] Check the Burmify Settings shortcut and executable icons after upgrading.
- [ ] Choose a different candidate in each of two apps. Restart both and check
      that choices for both spellings were saved.

### Typing

Do steps 1–10 from the [Linux list](#typing)
in **Notepad** first. For step 6 (word-by-word editing), also check that the
unfinished text has a thin underline and the focused word a **thick** underline,
in Notepad, Word and a browser. Apps draw these themselves, so note any app
that shows no underline.

### Apps (steps 1–3 in each)

- [ ] Notepad
- [ ] WordPad or Word
- [ ] Edge (a text box on any website)
- [ ] Chrome
- [ ] Windows search box (Start menu)
- [ ] A chat app (Telegram, Teams, Discord…)
- [ ] An app running **as administrator** (e.g. Notepad → right-click → Run as administrator)
- [ ] A **password** field (e.g. a website login): plain letters, no Burmese list.

### Settings app

- [ ] Start menu → **Burmify Settings** opens.
- [ ] Change **Space key**, **Burmese digits**, **Candidates per page** and **Text size**: each change applies to the next word you type (no restart).
- [ ] **Colours → Dark**: the suggestion window turns dark.
- [ ] **My words…** opens Notepad; add a word, save, and it's offered first in Notepad.
- [ ] **Export…**, **Reset…**, **Import…** as in the Linux list.

### Remove

- [ ] **Settings → Apps → Installed apps → Burmify → Uninstall**. Afterwards
      Burmese (Burmify) is no longer offered as a keyboard.

---

## macOS

- [ ] Record the macOS version and whether the Mac uses Apple silicon or Intel.
- [ ] Download the universal `.pkg` from the [latest release](https://github.com/farout101/burmify/releases/latest)
      and compare its SHA-256 hash with `SHA256SUMS`. Record any Installer or Gatekeeper message.
- [ ] Log out and back in. Add **Burmese (Burmify)** in
      **System Settings → Keyboard → Text Input → Edit** and select it from the input menu.
- [ ] In TextEdit, type `mingalarpar`, check that the candidate list appears,
      navigate with Space, and use Enter to commit **မင်္ဂလာပါ**.
- [ ] Try selecting a candidate with the mouse and switching between two apps
      with an unfinished word. Check whether typing in a secure field bypasses conversion.
- [ ] Learn a candidate in TextEdit, switch to a separate app, and confirm
      the same spelling offers it first.
- [ ] In a field that enables Secure Event Input, verify that Burmify passes
      input through and the typed text does not change learned suggestions.


## Virtual machines

You can test Fedora and Windows on your normal computer in a virtual
machine (VM). Give it 4 GB RAM and 40 GB disk.

**Fedora on Ubuntu:**

1. `sudo apt install gnome-boxes`
2. Open **Boxes → + → Download an operating system → Fedora Workstation**. Boxes
   downloads and installs it.
3. Inside the VM, open Firefox, download the `.rpm` and follow the Linux list.

**Windows on Ubuntu:**

1. Download the free **Windows 11 Enterprise evaluation** ISO (90 days) from
   Microsoft's Evaluation Center: https://www.microsoft.com/evalcenter
2. `sudo apt install gnome-boxes` → **+ → Install from file** → choose the ISO.
   (Windows 11 needs TPM and Secure Boot; Boxes enables both by default. If the
   installer complains, use VirtualBox 7, which offers the same options.)
3. Install Windows, open Edge, download the `.msi` and follow the Windows list.

A VM can't test everything (e.g. some games or apps with anti-cheat), but it
covers everything on this list.

---

## Reporting

Open an issue: https://github.com/farout101/burmify/issues/new/choose

* **Something doesn't work** → which checklist step, system, app, what happened.
* **Wrong word** → what you typed, what you expected, what you got.
* **Everything passed?** Please say so too (an issue titled
  "Tested on <system>: all passed" is perfect). It tells us which systems are known good.
