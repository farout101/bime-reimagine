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
//! ([`UserFiles::refresh`]).
//!
//! `user.tsv` is one file for everything the computer's user taught the
//! keyboard, shared by every process that has an engine (each app on
//! Windows, the input method and the command line on Linux). Each engine
//! keeps a log of what it learned since it last saved; when another process
//! has saved in the meantime, the engine re-reads the file and replays its
//! log on top before saving, under a lock file (`user.lock`), so no process
//! overwrites what another one learned.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use crate::Engine;

pub const USER_FILE: &str = "user.tsv";
pub const CUSTOM_FILE: &str = "custom.tsv";
pub const IMPORT_FILE: &str = "import.tsv";
pub const RESET_FILE: &str = "reset-learning";

/// Header written at the top of a new `custom.tsv`.
pub const CUSTOM_HEADER: &str = "\
# Your own words for Burmify: one word per line, in Unicode Burmese.
# They are offered like common words, are never forgotten, and survive
# \"Reset learning\". Lines starting with # are ignored.
";

/// When a file last changed, and its size (`None`: it doesn't exist). The
/// size catches changes within one tick of a coarse file-system clock.
type Stamp = Option<(SystemTime, u64)>;

fn stamp(path: &Path) -> Stamp {
    let m = fs::metadata(path).ok()?;
    Some((m.modified().ok()?, m.len()))
}

const LOCK_FILE: &str = "user.lock";
/// A lock older than this was left by a process that died: taken over.
const STALE_LOCK: Duration = Duration::from_secs(10);

/// Holds `user.lock` while one process reads, merges and writes `user.tsv`.
struct Lock(PathBuf);

impl Lock {
    /// Wait up to about two seconds for the lock; `None` if it can't be had
    /// (read-only folder, or a stuck lock): the caller goes on without it.
    fn take(dir: &Path) -> Option<Lock> {
        let path = dir.join(LOCK_FILE);
        for _ in 0..100 {
            match fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&path)
            {
                Ok(_) => return Some(Lock(path)),
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {
                    let stale = fs::metadata(&path)
                        .and_then(|m| m.modified())
                        .ok()
                        .and_then(|t| t.elapsed().ok())
                        .is_some_and(|age| age > STALE_LOCK);
                    if stale {
                        let _ = fs::remove_file(&path);
                    } else {
                        std::thread::sleep(Duration::from_millis(20));
                    }
                }
                Err(_) => return None,
            }
        }
        None
    }
}

impl Drop for Lock {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

/// Write `text` to `path` atomically (temporary file, then rename).
fn write_atomic(path: &Path, text: &str) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
    fs::write(&tmp, text)?;
    fs::rename(&tmp, path).inspect_err(|_| {
        let _ = fs::remove_file(&tmp);
    })
}

pub struct UserFiles {
    dir: PathBuf,
    /// The files as last seen (`None`: not yet looked at).
    user_seen: Option<Stamp>,
    custom_seen: Option<Stamp>,
}

impl UserFiles {
    pub fn new(dir: impl Into<PathBuf>) -> UserFiles {
        UserFiles {
            dir: dir.into(),
            user_seen: None,
            custom_seen: None,
        }
    }

    /// `%APPDATA%\Burmify` on Windows, `~/Library/Application Support/Burmify`
    /// on macOS, `$XDG_DATA_HOME/burmify` (`~/.local/share/burmify`) elsewhere
    /// (see [`crate::paths`]; an older version's folder is moved there first).
    pub fn default_dir() -> Option<PathBuf> {
        crate::paths::data_dir()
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
        engine.record_changes(true);
        let mut changed = false;
        let mut save = false;

        if self.reload_if_changed(engine) {
            changed = true;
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
        let stamp = stamp(&custom);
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

    /// If another process saved `user.tsv` since this engine last read or
    /// wrote it, load that and replay this engine's unsaved changes on top.
    fn reload_if_changed(&mut self, engine: &mut Engine) -> bool {
        let user = self.path(USER_FILE);
        let now = stamp(&user);
        if self.user_seen == Some(now) {
            return false;
        }
        self.user_seen = Some(now);
        let Ok(text) = fs::read_to_string(&user) else {
            return false;
        };
        let unsaved = engine.take_changes();
        engine.reset_learning();
        engine.load_user_data(&text);
        engine.replay(unsaved);
        true
    }

    /// Write the learned data, merged with what other processes saved
    /// meanwhile. Returns true on success.
    pub fn save(&mut self, engine: &mut Engine) -> bool {
        engine.record_changes(true);
        let _ = fs::create_dir_all(&self.dir);
        let _lock = Lock::take(&self.dir);
        self.reload_if_changed(engine);
        let user = self.path(USER_FILE);
        let ok = write_atomic(&user, &engine.user_data()).is_ok();
        if ok {
            engine.take_changes();
            self.user_seen = Some(stamp(&user));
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
        let dir = std::env::temp_dir().join(format!("burmify-test-{name}-{}", std::process::id()));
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
        assert!(files.save(&mut engine));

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

    /// Two apps (two engines, one folder), as on Windows: each learns a
    /// different word from the same starting file and saves; the file keeps
    /// both, and each engine sees the other's word after a refresh.
    #[test]
    fn engines_sharing_one_file_keep_each_others_words() {
        let dir = temp_dir("shared");
        let (mut a, mut b) = (Engine::new(), Engine::new());
        let (mut fa, mut fb) = (UserFiles::new(&dir), UserFiles::new(&dir));
        fa.refresh(&mut a);
        fb.refresh(&mut b);
        let thar = a.convert("thar", 9)[3].clone();
        let sar = b.convert("sar", 9)[3].clone();
        assert_ne!(a.convert("thar", 1)[0].text, thar.text);
        assert_ne!(b.convert("sar", 1)[0].text, sar.text);

        a.learn("thar", &thar);
        b.learn("sar", &sar);
        assert!(fa.save(&mut a));
        assert!(fb.save(&mut b), "b saves from the same earlier state");

        let saved = fs::read_to_string(dir.join(USER_FILE)).unwrap();
        assert!(
            saved.contains(&format!("\n{}\t", thar.text)),
            "a's word kept"
        );
        assert!(
            saved.contains(&format!("\n{}\t", sar.text)),
            "b's word kept"
        );
        assert_eq!(b.convert("thar", 1)[0].text, thar.text, "b merged a's word");
        assert!(fa.refresh(&mut a));
        assert_eq!(a.convert("sar", 1)[0].text, sar.text, "a picks up b's word");
        assert_eq!(a.convert("thar", 1)[0].text, thar.text);

        // An unsaved change survives another process's save being reloaded.
        let tea = a.convert("lahpet", 9)[2].clone();
        a.learn("lahpet", &tea);
        b.forget(&sar.text);
        assert!(fb.save(&mut b));
        assert!(fa.refresh(&mut a));
        assert_eq!(
            a.convert("lahpet", 1)[0].text,
            tea.text,
            "unsaved word kept"
        );
        assert_ne!(a.convert("sar", 1)[0].text, sar.text, "b's forget applied");
        assert!(fa.save(&mut a));
        let saved = fs::read_to_string(dir.join(USER_FILE)).unwrap();
        assert!(saved.contains(&format!("\n{}\t", tea.text)));
        assert!(!dir.join(LOCK_FILE).exists(), "lock released");

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_stale_lock_is_taken_over() {
        let dir = temp_dir("lock");
        fs::write(dir.join(LOCK_FILE), "").unwrap();
        let old = SystemTime::now() - STALE_LOCK - Duration::from_secs(5);
        fs::File::options()
            .write(true)
            .open(dir.join(LOCK_FILE))
            .unwrap()
            .set_modified(old)
            .unwrap();
        let lock = Lock::take(&dir);
        assert!(lock.is_some());
        drop(lock);
        assert!(!dir.join(LOCK_FILE).exists());
        let _ = fs::remove_dir_all(&dir);
    }
}
