# Changelog

What changed in each version of Burmify. The newest version is first.
Packages carry the entry of their own version (`/usr/share/doc/burmify-*/changelog.gz`
on Ubuntu and Debian, `rpm -q --changelog burmify-ibus` on Fedora).

## Unreleased

- Removed the leftover per-app learning code. Per-app entries in learned-data
  files from older versions are skipped when loading.

## 0.2.1 (2026-12-09)

- Learned words are shared across desktop apps in the same OS user account.
  The old per-app setting is retired. The command-line tool uses the same file.
- A save waits for a later retry if another process holds the learning file
  lock. Failed imports and resets remain queued. A reset also discards changes
  that another app had queued before the reset.
- Windows uses separate icons for the input method and Settings. The website
  favicon uses the Settings artwork.

## 0.2.0 (2026-12-09)

- The project is now called Burmify everywhere: packages, installers, the
  package repository, folders and keyboard names. Earlier versions were called
  Burmese Phonetic IME, and their releases are no longer published.
- Upgrading from Burmese Phonetic IME keeps your learned words, your own words
  and your settings: they move to the new `burmify` / `Burmify` folders the
  first time the new version runs. On Linux the keyboard is renamed in your
  input source list when you next log in, so you don't get two Burmese entries.
- Repository setup files are now `burmify.asc`, `burmify.sources` and
  `burmify.repo`. Switching from the old setup needs
  `sudo apt update --allow-releaseinfo-change` once. See
  <https://burmify.site/install.html#rename>.
- The Fcitx 5 packages include a copyright file.

## 0.1.x (Burmese Phonetic IME, 2026-12-05 to 2026-12-08)

- 0.1.3: Linux packages renamed to `burmify-ibus` and `burmify-fcitx5`.
- 0.1.2: learning in context (word pairs and triples), fading of old habits,
  learning per app, your own word list with import, export and reset, `-ak`
  spellings, a dictionary audit and the typing guide.
- 0.1.1: Fcitx 5 add-on for KDE Plasma, signed apt and dnf repositories, and
  underlines for unfinished text on Windows.
- 0.1.0: first release: IBus on Linux, a Windows text service and `.msi`,
  an experimental macOS input method, settings windows and the web editor.
