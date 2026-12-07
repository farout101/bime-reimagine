//! User settings, shared by every frontend and the settings windows.
//!
//! Stored as a small TOML file (`key = value` lines):
//! * Linux: `$XDG_CONFIG_HOME/burmese-ime/settings.toml` (`~/.config/…`)
//! * Windows: `%APPDATA%\BurmeseIME\settings.toml`
//!
//! Unknown keys and bad values are ignored (the default is kept), so files
//! written by newer or older versions always load.

use std::path::PathBuf;

use crate::session::Config;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToggleKey {
    /// A lone tap of either Shift key.
    Shift,
    /// A lone tap of either Ctrl key.
    Ctrl,
    /// No key: stay in Burmese mode.
    None,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Theme {
    System,
    Light,
    Dark,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    /// Candidates per page, 1–9.
    pub page_size: usize,
    /// Candidate list layout.
    pub horizontal: bool,
    /// Space commits the highlighted candidate instead of moving to the next.
    pub space_commits: bool,
    pub burmese_punctuation: bool,
    pub burmese_digits: bool,
    pub toggle_key: ToggleKey,
    /// Learn from what is typed (off: nothing is remembered anywhere).
    pub learn: bool,
    /// Also learn separately for each app (technical vs. chat vocabulary).
    pub app_learning: bool,
    /// Candidate window text size in points (Windows; GNOME draws its own list).
    pub font_size: u32,
    /// Candidate window colours (Windows).
    pub theme: Theme,
}

impl Default for Settings {
    fn default() -> Self {
        let c = Config::default();
        Settings {
            page_size: c.page_size,
            horizontal: false,
            space_commits: c.space_commits,
            burmese_punctuation: c.burmese_punctuation,
            burmese_digits: c.burmese_digits,
            toggle_key: ToggleKey::Shift,
            learn: c.learn,
            app_learning: c.app_learning,
            font_size: 14,
            theme: Theme::System,
        }
    }
}

impl Settings {
    /// Where the settings file lives on this OS, if a home folder is known.
    pub fn default_path() -> Option<PathBuf> {
        if cfg!(windows) {
            let dir = std::env::var_os("APPDATA")?;
            return Some(PathBuf::from(dir).join("BurmeseIME").join("settings.toml"));
        }
        let config = std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))?;
        Some(config.join("burmese-ime").join("settings.toml"))
    }

    /// Read the file at `path`; a missing or unreadable file gives the defaults.
    pub fn load(path: &std::path::Path) -> Self {
        std::fs::read_to_string(path)
            .map(|s| Self::parse(&s))
            .unwrap_or_default()
    }

    /// Write to `path` (creating its folder), replacing the file atomically.
    pub fn save(&self, path: &std::path::Path) -> std::io::Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let tmp = path.with_extension("toml.tmp");
        std::fs::write(&tmp, self.to_toml())?;
        std::fs::rename(&tmp, path)
    }

    pub fn parse(src: &str) -> Self {
        let mut s = Settings::default();
        for line in src.lines() {
            let line = line.split('#').next().unwrap_or("").trim();
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            let value = value.trim().trim_matches('"');
            let flag = match value {
                "true" => Some(true),
                "false" => Some(false),
                _ => None,
            };
            match key.trim() {
                "page_size" => {
                    if let Ok(n) = value.parse::<usize>() {
                        s.page_size = n.clamp(1, 9);
                    }
                }
                "orientation" => match value {
                    "horizontal" => s.horizontal = true,
                    "vertical" => s.horizontal = false,
                    _ => {}
                },
                "space" => match value {
                    "commit" => s.space_commits = true,
                    "next" => s.space_commits = false,
                    _ => {}
                },
                "burmese_punctuation" => {
                    s.burmese_punctuation = flag.unwrap_or(s.burmese_punctuation)
                }
                "burmese_digits" => s.burmese_digits = flag.unwrap_or(s.burmese_digits),
                "learn" => s.learn = flag.unwrap_or(s.learn),
                "app_learning" => s.app_learning = flag.unwrap_or(s.app_learning),
                "toggle_key" => match value {
                    "shift" => s.toggle_key = ToggleKey::Shift,
                    "ctrl" => s.toggle_key = ToggleKey::Ctrl,
                    "none" => s.toggle_key = ToggleKey::None,
                    _ => {}
                },
                "font_size" => {
                    if let Ok(n) = value.parse::<u32>() {
                        s.font_size = n.clamp(8, 48);
                    }
                }
                "theme" => match value {
                    "system" => s.theme = Theme::System,
                    "light" => s.theme = Theme::Light,
                    "dark" => s.theme = Theme::Dark,
                    _ => {}
                },
                _ => {}
            }
        }
        s
    }

    pub fn to_toml(&self) -> String {
        format!(
            "# Burmese Phonetic IME settings (written by the settings window).\n\
             page_size = {}            # candidates per page, 1-9\n\
             orientation = \"{}\"   # vertical | horizontal\n\
             space = \"{}\"              # next: Space moves to the next candidate | commit\n\
             burmese_punctuation = {}  # , . -> ၊ ။ outside a word\n\
             burmese_digits = {}      # 0-9 -> ၀-၉ outside a word\n\
             toggle_key = \"{}\"       # lone tap that switches Burmese/English: shift | ctrl | none\n\
             learn = {}                # remember the words you choose\n\
             app_learning = {}        # also learn separately for each app\n\
             font_size = {}            # candidate window text size (Windows)\n\
             theme = \"{}\"           # candidate window colours (Windows): system | light | dark\n",
            self.page_size,
            if self.horizontal { "horizontal" } else { "vertical" },
            if self.space_commits { "commit" } else { "next" },
            self.burmese_punctuation,
            self.burmese_digits,
            match self.toggle_key {
                ToggleKey::Shift => "shift",
                ToggleKey::Ctrl => "ctrl",
                ToggleKey::None => "none",
            },
            self.learn,
            self.app_learning,
            self.font_size,
            match self.theme {
                Theme::System => "system",
                Theme::Light => "light",
                Theme::Dark => "dark",
            },
        )
    }

    /// The session part of the settings.
    pub fn config(&self) -> Config {
        Config {
            page_size: self.page_size,
            space_commits: self.space_commits,
            burmese_punctuation: self.burmese_punctuation,
            burmese_digits: self.burmese_digits,
            learn: self.learn,
            app_learning: self.app_learning,
            ..Config::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips() {
        let s = Settings {
            page_size: 5,
            horizontal: true,
            space_commits: true,
            burmese_punctuation: false,
            burmese_digits: true,
            toggle_key: ToggleKey::Ctrl,
            learn: false,
            app_learning: true,
            font_size: 20,
            theme: Theme::Dark,
        };
        assert_eq!(Settings::parse(&s.to_toml()), s);
        assert_eq!(
            Settings::parse(&Settings::default().to_toml()),
            Settings::default()
        );
    }

    #[test]
    fn bad_or_unknown_values_keep_defaults() {
        let s = Settings::parse(
            "page_size = 40\nspace = \"sideways\"\nlearn = maybe\nfuture_option = 1\nnot a line\n",
        );
        assert_eq!(s.page_size, 9, "clamped");
        assert_eq!(
            Settings {
                page_size: 9,
                ..s.clone()
            },
            Settings::default()
        );
        assert_eq!(Settings::parse(""), Settings::default());
    }

    #[test]
    fn save_and_load() {
        let dir = std::env::temp_dir().join(format!("bime-settings-{}", std::process::id()));
        let path = dir.join("settings.toml");
        let s = Settings {
            page_size: 7,
            ..Settings::default()
        };
        s.save(&path).unwrap();
        assert_eq!(Settings::load(&path), s);
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(Settings::load(&path), Settings::default(), "missing file");
    }
}
