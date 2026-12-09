//! Where the user's settings and learned data live, and moving them over from
//! the folders older versions (named "Burmese Phonetic IME") used.
//!
//! | OS | Settings (`settings.toml`) | Learned data and word list |
//! |---|---|---|
//! | Linux | `$XDG_CONFIG_HOME/burmify` (`~/.config/burmify`) | `$XDG_DATA_HOME/burmify` (`~/.local/share/burmify`) |
//! | Windows | `%APPDATA%\Burmify` | the same folder |
//! | macOS | `~/Library/Application Support/Burmify` | the same folder |
//!
//! Before 0.2.0 these folders were `burmese-ime` (Linux) and `BurmeseIME`
//! (Windows, macOS). The first time a process asks for a folder, an old
//! folder is renamed to the new name. If both exist (an input method of the
//! old version was still running after the upgrade and saved again), the old
//! learned data is merged in through `import.tsv`, and the old folder's other
//! files are moved only where the new folder has none.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use crate::userfiles::{custom_words, CUSTOM_FILE, IMPORT_FILE, RESET_FILE, USER_FILE};

/// The settings file's name in [`config_dir`].
pub const SETTINGS_FILE: &str = "settings.toml";

const NEW_NAME: &str = "burmify";
const OLD_NAME: &str = "burmese-ime";
const NEW_NAME_APP: &str = "Burmify";
const OLD_NAME_APP: &str = "BurmeseIME";

fn env_dir(key: &str) -> Option<PathBuf> {
    std::env::var_os(key)
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
}

/// The folder settings and data share on Windows and macOS (`None` on Linux).
fn app_base() -> Option<Option<PathBuf>> {
    if cfg!(windows) {
        Some(env_dir("APPDATA"))
    } else if cfg!(target_os = "macos") {
        Some(env_dir("HOME").map(|h| h.join("Library/Application Support")))
    } else {
        None
    }
}

/// `(new, old)` settings folders.
fn config_dirs() -> Option<(PathBuf, PathBuf)> {
    let base = match app_base() {
        Some(base) => return base.map(|b| (b.join(NEW_NAME_APP), b.join(OLD_NAME_APP))),
        None => {
            env_dir("XDG_CONFIG_HOME").or_else(|| env_dir("HOME").map(|h| h.join(".config")))?
        }
    };
    Some((base.join(NEW_NAME), base.join(OLD_NAME)))
}

/// `(new, old)` data folders.
fn data_dirs() -> Option<(PathBuf, PathBuf)> {
    let base = match app_base() {
        Some(base) => return base.map(|b| (b.join(NEW_NAME_APP), b.join(OLD_NAME_APP))),
        None => {
            env_dir("XDG_DATA_HOME").or_else(|| env_dir("HOME").map(|h| h.join(".local/share")))?
        }
    };
    Some((base.join(NEW_NAME), base.join(OLD_NAME)))
}

/// Move the old folders once per process (cheap when there is nothing to move).
fn migrate_once() {
    static DONE: OnceLock<()> = OnceLock::new();
    DONE.get_or_init(|| {
        for (new, old) in [config_dirs(), data_dirs()].into_iter().flatten() {
            let _ = migrate_dir(&old, &new);
        }
    });
}

/// The folder for `settings.toml`, after moving an old one into place.
pub fn config_dir() -> Option<PathBuf> {
    migrate_once();
    config_dirs().map(|(new, _)| new)
}

/// The folder for learned data and the word list, after moving an old one into place.
pub fn data_dir() -> Option<PathBuf> {
    migrate_once();
    data_dirs().map(|(new, _)| new)
}

/// Append `text` to the file at `path` (creating it), on a new line.
fn append(path: &Path, text: &str) -> io::Result<()> {
    let mut all = fs::read_to_string(path).unwrap_or_default();
    if !all.is_empty() && !all.ends_with('\n') {
        all.push('\n');
    }
    all.push_str(text);
    let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
    fs::write(&tmp, all)?;
    fs::rename(&tmp, path)
}

/// Take `from` for this process alone (another process merging the same
/// folder at the same time then skips it), and return its content.
fn claim(from: &Path) -> Option<String> {
    let taken = from.with_extension(format!("{}.claimed", std::process::id()));
    fs::rename(from, &taken).ok()?;
    let text = fs::read_to_string(&taken).ok();
    if text.is_some() {
        let _ = fs::remove_file(&taken);
    } else {
        let _ = fs::rename(&taken, from); // put it back for the next try
    }
    text
}

/// Bring the files of an old folder `old` into `new`. Safe to run again, and
/// when several processes run it at once: each file is moved in one step, or
/// claimed by one process before its content is merged.
pub fn migrate_dir(old: &Path, new: &Path) -> io::Result<()> {
    if !old.is_dir() {
        return Ok(());
    }
    if !new.exists() {
        if let Some(parent) = new.parent() {
            fs::create_dir_all(parent)?;
        }
        if fs::rename(old, new).is_ok() {
            return Ok(());
        }
        // Another process got there first, or the rename isn't possible: merge.
    }
    fs::create_dir_all(new)?;
    for entry in fs::read_dir(old)? {
        let entry = entry?;
        let from = entry.path();
        let Some(name) = from
            .file_name()
            .and_then(|n| n.to_str())
            .map(str::to_string)
        else {
            continue;
        };
        let to = new.join(&name);
        match name.as_str() {
            // Learned data: combined with what the new folder has.
            USER_FILE | IMPORT_FILE => {
                if name == USER_FILE && !to.exists() && fs::rename(&from, &to).is_ok() {
                    continue;
                }
                if let Some(text) = claim(&from) {
                    append(&new.join(IMPORT_FILE), &text)?;
                }
            }
            CUSTOM_FILE if to.exists() => {
                if let Some(text) = claim(&from) {
                    let have = custom_words(&fs::read_to_string(&to)?);
                    let extra: String = custom_words(&text)
                        .into_iter()
                        .filter(|w| !have.contains(w))
                        .map(|w| w + "\n")
                        .collect();
                    if !extra.is_empty() {
                        append(&to, &extra)?;
                    }
                }
            }
            CUSTOM_FILE | SETTINGS_FILE | RESET_FILE => {
                if to.exists() {
                    fs::remove_file(&from)?; // the newer copy wins
                } else {
                    fs::rename(&from, &to)?;
                }
            }
            _ => {} // temporary files and anything unknown stay behind
        }
    }
    let _ = fs::remove_dir(old); // only if empty
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("burmify-paths-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn renames_an_old_folder() {
        let base = temp("rename");
        let (old, new) = (base.join("burmese-ime"), base.join("burmify"));
        fs::create_dir_all(&old).unwrap();
        fs::write(old.join(USER_FILE), "ကား\t2\t100\n").unwrap();
        fs::write(old.join(SETTINGS_FILE), "page_size = 5\n").unwrap();
        migrate_dir(&old, &new).unwrap();
        assert!(!old.exists());
        assert_eq!(
            fs::read_to_string(new.join(USER_FILE)).unwrap(),
            "ကား\t2\t100\n"
        );
        assert!(new.join(SETTINGS_FILE).exists());
        migrate_dir(&old, &new).unwrap(); // nothing left to do
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn merges_into_an_existing_folder() {
        let base = temp("merge");
        let (old, new) = (base.join("BurmeseIME"), base.join("Burmify"));
        fs::create_dir_all(&old).unwrap();
        fs::create_dir_all(&new).unwrap();
        fs::write(old.join(USER_FILE), "ကား\t2\t100\n").unwrap();
        fs::write(old.join(CUSTOM_FILE), "# words\nမောင်\nဗမာ\n").unwrap();
        fs::write(old.join(SETTINGS_FILE), "page_size = 5\n").unwrap();
        fs::write(old.join("user.tmp"), "half").unwrap();
        fs::write(new.join(USER_FILE), "ပါ\t1\t100\n").unwrap();
        fs::write(new.join(CUSTOM_FILE), "ဗမာ\n").unwrap();
        fs::write(new.join(SETTINGS_FILE), "page_size = 7\n").unwrap();
        migrate_dir(&old, &new).unwrap();
        // The new learned data stays; the old is merged in on the next refresh.
        assert_eq!(
            fs::read_to_string(new.join(USER_FILE)).unwrap(),
            "ပါ\t1\t100\n"
        );
        assert_eq!(
            fs::read_to_string(new.join(IMPORT_FILE)).unwrap(),
            "ကား\t2\t100\n"
        );
        assert_eq!(
            fs::read_to_string(new.join(CUSTOM_FILE)).unwrap(),
            "ဗမာ\nမောင်\n"
        );
        assert_eq!(
            fs::read_to_string(new.join(SETTINGS_FILE)).unwrap(),
            "page_size = 7\n"
        );
        // Only the unknown temporary file is left behind.
        assert!(old.join("user.tmp").exists() && !old.join(USER_FILE).exists());
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn merged_learning_reaches_the_engine() {
        let base = temp("engine");
        let (old, new) = (base.join("old"), base.join("new"));
        fs::create_dir_all(&old).unwrap();
        fs::create_dir_all(&new).unwrap();
        fs::write(new.join(USER_FILE), "").unwrap();
        fs::write(old.join(USER_FILE), ">kar\tကာ\n").unwrap();
        migrate_dir(&old, &new).unwrap();
        let mut engine = crate::Engine::new();
        let mut files = crate::UserFiles::new(&new);
        files.refresh(&mut engine);
        assert_eq!(engine.convert("kar", 1)[0].text, "ကာ");
        assert!(!new.join(IMPORT_FILE).exists());
        let _ = fs::remove_dir_all(&base);
    }
}
