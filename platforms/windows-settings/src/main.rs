//! Settings window for the Burmese phonetic IME on Windows.
//!
//! Edits `%APPDATA%\BurmeseIME\settings.toml` (format: `core/src/settings.rs`).
//! The input method reads that file again before each new word, so changes
//! apply without restarting apps. Installed with a Start menu shortcut,
//! "Burmese (Phonetic) Settings".
#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(windows)]
mod app;

#[cfg(windows)]
fn main() {
    app::run();
}

#[cfg(not(windows))]
fn main() {
    eprintln!("bime-settings is the Windows settings app; on Linux use ibus-setup-burmese.");
    std::process::exit(1);
}
