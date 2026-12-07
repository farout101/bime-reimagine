//! The user's files, all in one folder on their own computer:
//!
//! | File | What | Written by |
//! |---|---|---|
//! | `user.tsv` | learned data (see [`Engine::user_data`]) | the input method |
//! | `custom.tsv` | the user's own words, one per line | the user / settings window |
//! | `import.tsv` | learned data to merge in (deleted once merged) | settings window |
//! | `reset-learning` | request to forget everything learned (deleted once done) | settings window |
//!
//! Settings windows and command-line tools never edit `user.tsv` while the
//! input method may be running: they leave a request file, and every running
//! input method picks it up the next time a text field gets focus
//! ([`UserFiles::refresh`]). The input method also re-reads `user.tsv` when
//! another process (another app on Windows) has saved it.
//! Two processes can still overwrite each other's changes if they both save
//! from the same earlier snapshot.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use crate::Engine;

pub const USER_FILE: &str = "user.tsv";
pub const CUSTOM_FILE: &str = "custom.tsv";
pub const IMPORT_FILE: &str = "import.tsv";
pub const RESET_FILE: &str = "reset-learning";

/// Header written at the top of a new `custom.tsv`.
pub const CUSTOM_HEADER: &str = "\
# Your own words for Burmese (Phonetic): one word per line, in Unicode Burmese.
# They are offered like common words, are never forgotten, and survive
# \"Reset learning\". Lines starting with # are ignored.
";

fn mtime(path: &Path) -> Option<SystemTime> {
    fs::metadata(path).and_then(|m| m.modified()).ok()
}

/// Write `text` to `path` atomically (temporary file, then rename).
fn write_atomic(path: &Path, text: &str) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("tmp");
    fs::write(&tmp, text)?;
    fs::rename(&tmp, path)
}

pub struct UserFiles {
    dir: PathBuf,
    /// Modification times last seen (`None` inside: the file didn't exist).
    user_seen: Option<Option<SystemTime>>,
    custom_seen: Option<Option<SystemTime>>,
}

impl UserFiles {
    pub fn new(dir: impl Into<PathBuf>) -> UserFiles {
        UserFiles {
            dir: dir.into(),
            user_seen: None,
            custom_seen: None,
        }
    }

    /// `%APPDATA%\BurmeseIME` on Windows, `~/Library/Application Support/BurmeseIME`
    /// on macOS, `$XDG_DATA_HOME/burmese-ime` (`~/.local/share/burmese-ime`) elsewhere.
    pub fn default_dir() -> Option<PathBuf> {
        let env = |k: &str| {
            std::env::var_os(k)
                .filter(|v| !v.is_empty())
                .map(PathBuf::from)
        };
        if cfg!(windows) {
            env("APPDATA").map(|d| d.join("BurmeseIME"))
        } else if cfg!(target_os = "macos") {
            env("HOME").map(|h| h.join("Library/Application Support/BurmeseIME"))
        } else {
            env("XDG_DATA_HOME")
                .or_else(|| env("HOME").map(|h| h.join(".local/share")))
                .map(|d| d.join("burmese-ime"))
        }
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    pub fn path(&self, file: &str) -> PathBuf {
        self.dir.join(file)
    }

    /// Bring `engine` up to date with the files: learned data saved by
    /// another process, the custom word list, and pending import / reset
    /// requests. Cheap when nothing changed (a few file stats). Returns true
    /// if the engine changed.
    pub fn refresh(&mut self, engine: &mut Engine) -> bool {
        engine.tick();
        let mut changed = false;
        let mut save = false;

        let user = self.path(USER_FILE);
        let stamp = mtime(&user);
        if self.user_seen != Some(stamp) {
            if let Ok(text) = fs::read_to_string(&user) {
                engine.reset_learning();
                engine.load_user_data(&text);
                changed = true;
            }
            self.user_seen = Some(stamp);
        }

        let reset = self.path(RESET_FILE);
        if reset.exists() {
            engine.reset_learning();
            let _ = fs::remove_file(&reset);
            changed = true;
            save = true;
        }

        let import = self.path(IMPORT_FILE);
        if let Ok(text) = fs::read_to_string(&import) {
            let (learned, words) = split_export(&text);
            engine.load_user_data(&learned);
            if !words.is_empty() {
                let _ = self.add_custom_words(&words);
            }
            let _ = fs::remove_file(&import);
            changed = true;
            save = true;
        }

        let custom = self.path(CUSTOM_FILE);
        let stamp = mtime(&custom);
        if self.custom_seen != Some(stamp) {
            engine.set_custom_words(&fs::read_to_string(&custom).unwrap_or_default());
            self.custom_seen = Some(stamp);
            changed = true;
        }

        if save {
            self.save(engine);
        }
        changed
    }

    /// Write the learned data. Returns true on success.
    pub fn save(&mut self, engine: &Engine) -> bool {
        let user = self.path(USER_FILE);
        let ok = write_atomic(&user, &engine.user_data()).is_ok();
        if ok {
            self.user_seen = Some(mtime(&user));
        }
        ok
    }

    /// Everything worth keeping, as one file for another computer or a backup:
    /// the learned data, plus a `+word` line for each custom word.
    pub fn export(&self) -> String {
        let mut out = fs::read_to_string(self.path(USER_FILE)).unwrap_or_default();
        if !out.is_empty() && !out.ends_with('\n') {
            out.push('\n');
        }
        for word in custom_words(&fs::read_to_string(self.path(CUSTOM_FILE)).unwrap_or_default()) {
            out.push('+');
            out.push_str(&word);
            out.push('\n');
        }
        out
    }

    /// Ask the input method to merge an exported file (on its next refresh).
    pub fn request_import(&self, exported: &str) -> io::Result<()> {
        let path = self.path(IMPORT_FILE);
        // Several imports before the input method runs: merge them all.
        let mut text = fs::read_to_string(&path).unwrap_or_default();
        if !text.is_empty() && !text.ends_with('\n') {
            text.push('\n');
        }
        text.push_str(exported);
        write_atomic(&path, &text)
    }

    /// Ask the input method to forget everything it learned (custom words stay).
    pub fn request_reset(&self) -> io::Result<()> {
        let _ = fs::remove_file(self.path(IMPORT_FILE));
        write_atomic(&self.path(RESET_FILE), "")
    }

    /// Append words to `custom.tsv` (creating it with a header), skipping ones
    /// already listed.
    pub fn add_custom_words(&self, words: &[String]) -> io::Result<()> {
        let path = self.path(CUSTOM_FILE);
        let mut text = fs::read_to_string(&path).unwrap_or_else(|_| CUSTOM_HEADER.to_string());
        let have = custom_words(&text);
        if !text.is_empty() && !text.ends_with('\n') {
            text.push('\n');
        }
        for w in words {
            if !have.contains(w) {
                text.push_str(w);
                text.push('\n');
            }
        }
        write_atomic(&path, &text)
    }
}

/// Words listed in a `custom.tsv` (first column, comments and blanks skipped).
pub fn custom_words(text: &str) -> Vec<String> {
    text.lines()
        .map(|l| l.split('\t').next().unwrap_or("").trim())
        .filter(|w| !w.is_empty() && !w.starts_with('#'))
        .map(str::to_string)
        .collect()
}

/// Split an exported file into learned data and custom words (`+word` lines).
pub fn split_export(text: &str) -> (String, Vec<String>) {
    let mut learned = String::new();
    let mut words = Vec::new();
    for line in text.lines() {
        match line.strip_prefix('+') {
            Some(w) if !w.trim().is_empty() => words.push(w.trim().to_string()),
            Some(_) => {}
            None => {
                learned.push_str(line);
                learned.push('\n');
            }
        }
    }
    (learned, words)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("bime-test-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn import_export_reset_and_custom_words() {
        let dir = temp_dir("files");
        let mut files = UserFiles::new(&dir);
        let mut engine = Engine::new();
        files.refresh(&mut engine);
        let pick = engine.convert("thar", 9)[2].clone();
        engine.learn("thar", &pick);
        assert!(files.save(&engine));

        // The settings window adds a custom word; the engine picks it up.
        let spelled = engine
            .convert("zoat", 27)
            .into_iter()
            .find(|c| {
                c.segments
                    .iter()
                    .all(|s| s.source == crate::Source::Spelled)
            })
            .unwrap()
            .text;
        files
            .add_custom_words(std::slice::from_ref(&spelled))
            .unwrap();
        assert!(files.refresh(&mut engine));
        assert_eq!(engine.convert("zoat", 1)[0].text, spelled);

        // Export carries both; reset clears learning but keeps custom words.
        let exported = files.export();
        assert!(exported.contains(&format!("+{spelled}\n")));
        assert!(exported.contains(&pick.text));
        files.request_reset().unwrap();
        assert!(files.refresh(&mut engine));
        assert_ne!(engine.convert("thar", 1)[0].text, pick.text);
        assert_eq!(engine.convert("zoat", 1)[0].text, spelled);
        assert!(!dir.join(RESET_FILE).exists());

        // Import (on another computer: fresh folder) brings everything back.
        let other = temp_dir("files-other");
        let mut files2 = UserFiles::new(&other);
        let mut engine2 = Engine::new();
        files2.refresh(&mut engine2);
        files2.request_import(&exported).unwrap();
        assert!(files2.refresh(&mut engine2));
        assert_eq!(engine2.convert("thar", 1)[0].text, pick.text);
        assert_eq!(engine2.convert("zoat", 1)[0].text, spelled);
        assert!(!other.join(IMPORT_FILE).exists());

        // Another process saving user.tsv is picked up.
        let mut engine3 = Engine::new();
        let mut files3 = UserFiles::new(&other);
        files3.refresh(&mut engine3);
        assert_eq!(engine3.convert("thar", 1)[0].text, pick.text);
        assert!(!files3.refresh(&mut engine3), "nothing changed");

        let _ = fs::remove_dir_all(&dir);
        let _ = fs::remove_dir_all(&other);
    }
}
