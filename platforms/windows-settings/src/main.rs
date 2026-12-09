//! Settings window for Burmify on Windows.
//!
//! Edits `%APPDATA%\Burmify\settings.toml` (format: `core/src/settings.rs`).
//! The input method reads that file again before each new word, so changes
//! apply without restarting apps. Installed with a Start menu shortcut,
//! "Burmify Settings".
#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(windows)]
mod app;

#[cfg(windows)]
fn main() {
    app::run();
}

#[cfg(not(windows))]
fn main() {
    eprintln!("burmify-settings is the Windows settings app; on Linux use ibus-setup-burmify.");
    std::process::exit(1);
}
