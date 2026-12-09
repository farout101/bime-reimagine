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
use std::hash::{DefaultHasher, Hash, Hasher};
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
const RESET_EPOCH: &str = "# learning-reset ";
// Every process locks the same file. The OS releases the lock on exit.
pub(crate) fn lock(dir: &Path) -> io::Result<fs::File> {
    fs::create_dir_all(dir)?;
    let file = fs::File::options()
        .write(true)
        .create(true)
        .truncate(false)
        .open(dir.join(LOCK_FILE))?;
    file.try_lock().map_err(io::Error::from)?;
    Ok(file)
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
    save_pending: bool,
    reset_epoch: Option<String>,
}

impl UserFiles {
    pub fn new(dir: impl Into<PathBuf>) -> UserFiles {
        UserFiles {
            dir: dir.into(),
            user_seen: None,
            custom_seen: None,
            save_pending: false,
            reset_epoch: None,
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
        let mut changed = self.reload_if_changed(engine).unwrap_or(false);

        if self.path(RESET_FILE).exists() || self.path(IMPORT_FILE).exists() {
            if let Ok(_lock) = lock(&self.dir) {
                changed |= self.apply_requests(engine).unwrap_or(false);
            }
        } else if self.save_pending {
            self.save(engine);
        }

        let custom = self.path(CUSTOM_FILE);
        let stamp = stamp(&custom);
        if self.custom_seen != Some(stamp) {
            engine.set_custom_words(&fs::read_to_string(&custom).unwrap_or_default());
            self.custom_seen = Some(stamp);
            changed = true;
        }

        changed
    }

    fn apply_requests(&mut self, engine: &mut Engine) -> io::Result<bool> {
        let reset = self.path(RESET_FILE);
        let import = self.path(IMPORT_FILE);
        let reset_text = read_optional(&reset)?;
        let imported = read_optional(&import)?;
        if reset_text.is_none() && imported.is_none() {
            return Ok(false);
        }

        self.reload_if_changed(engine)?;
        let user = read_optional(&self.path(USER_FILE))?.unwrap_or_default();
        let reset_marker = request_marker(&reset, reset_text.as_deref());
        let import_marker = request_marker(&import, imported.as_deref());
        let was_applied = |marker: &str| user.lines().any(|line| line == marker);
        let reset_requested = reset_marker.as_deref().is_some_and(|m| !was_applied(m));
        let import_requested = import_marker.as_deref().is_some_and(|m| !was_applied(m));
        if reset_requested || import_requested {
            let (learned, words) = if import_requested {
                split_export(imported.as_deref().unwrap_or_default())
            } else {
                Default::default()
            };
            if !words.is_empty() {
                self.append_custom_words(&words)?;
            }
            let previous = engine.user_data();
            let pending = engine.take_changes();
            if reset_requested {
                engine.reset_learning();
            }
            engine.load_user_data(&learned);
            let epoch = reset_marker
                .as_deref()
                .filter(|_| reset_requested)
                .and_then(|m| m.strip_prefix("# applied-request "))
                .or(self.reset_epoch.as_deref())
                .map(str::to_owned);
            let markers = [reset_marker, import_marker];
            if let Err(err) = self.write_learned(engine, &markers, epoch) {
                engine.reset_learning();
                engine.load_user_data(&previous);
                engine.restore_changes(pending);
                return Err(err);
            }
        }
        // A crash or cleanup error after saving must not replay these requests.
        if imported.is_some() {
            fs::remove_file(import)?;
        }
        if reset_text.is_some() {
            fs::remove_file(reset)?;
        }
        Ok(reset_requested || import_requested)
    }

    /// If another process saved `user.tsv` since this engine last read or
    /// wrote it, load that and replay this engine's unsaved changes on top.
    fn reload_if_changed(&mut self, engine: &mut Engine) -> io::Result<bool> {
        let user = self.path(USER_FILE);
        let now = stamp(&user);
        if self.user_seen == Some(now) {
            return Ok(false);
        }
        let text = read_optional(&user)?.unwrap_or_default();
        self.user_seen = Some(now);
        let epoch = text.lines().find_map(|line| line.strip_prefix(RESET_EPOCH));
        let unsaved = engine.take_changes();
        engine.reset_learning();
        engine.load_user_data(&text);
        // Changes queued before a reset in another app must stay forgotten.
        if epoch == self.reset_epoch.as_deref() {
            engine.replay(unsaved);
        }
        self.reset_epoch = epoch.map(str::to_owned);
        Ok(true)
    }

    /// Write the learned data, merged with what other processes saved
    /// meanwhile. Returns true on success.
    pub fn save(&mut self, engine: &mut Engine) -> bool {
        engine.record_changes(true);
        self.save_pending = true;
        let Ok(_lock) = lock(&self.dir) else {
            return false;
        };
        match self.apply_requests(engine) {
            Ok(true) => true,
            Ok(false) => {
                self.reload_if_changed(engine).is_ok()
                    && self
                        .write_learned(engine, &[], self.reset_epoch.clone())
                        .is_ok()
            }
            Err(_) => false,
        }
    }

    fn write_learned(
        &mut self,
        engine: &mut Engine,
        markers: &[Option<String>],
        epoch: Option<String>,
    ) -> io::Result<()> {
        let user = self.path(USER_FILE);
        let mut text = engine.user_data();
        for marker in markers.iter().flatten() {
            text.push_str(marker);
            text.push('\n');
        }
        if let Some(epoch) = &epoch {
            text.push_str(RESET_EPOCH);
            text.push_str(epoch);
            text.push('\n');
        }
        write_atomic(&user, &text)?;
        self.reset_epoch = epoch;
        engine.take_changes();
        self.user_seen = Some(stamp(&user));
        self.save_pending = false;
        Ok(())
    }

    /// Everything worth keeping, as one file for another computer or a backup:
    /// the learned data, plus a `+word` line for each custom word.
    pub fn export(&self) -> String {
        let saved = fs::read_to_string(self.path(USER_FILE)).unwrap_or_default();
        let mut out = String::new();
        for line in saved.lines().filter(|line| {
            !line.starts_with("# applied-request ") && !line.starts_with(RESET_EPOCH)
        }) {
            out.push_str(line);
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
        let _lock = lock(&self.dir)?;
        let path = self.path(IMPORT_FILE);
        // Several imports before the input method runs: merge them all.
        let previous = read_optional(&path)?;
        let marker = request_marker(&path, previous.as_deref());
        let mut text = previous.unwrap_or_default();
        if let Some(marker) = marker {
            if read_optional(&self.path(USER_FILE))?
                .is_some_and(|user| user.lines().any(|line| line == marker))
            {
                text.clear();
            }
        }
        if !text.is_empty() && !text.ends_with('\n') {
            text.push('\n');
        }
        text.push_str(exported);
        write_atomic(&path, &text)
    }

    /// Ask the input method to forget everything it learned (custom words stay).
    pub fn request_reset(&self) -> io::Result<()> {
        let _lock = lock(&self.dir)?;
        write_atomic(&self.path(RESET_FILE), "")?;
        match fs::remove_file(self.path(IMPORT_FILE)) {
            Ok(()) => Ok(()),
            Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
            Err(err) => Err(err),
        }
    }

    /// Append words to `custom.tsv` (creating it with a header), skipping ones
    /// already listed.
    pub fn add_custom_words(&self, words: &[String]) -> io::Result<()> {
        let _lock = lock(&self.dir)?;
        self.append_custom_words(words)
    }

    fn append_custom_words(&self, words: &[String]) -> io::Result<()> {
        let path = self.path(CUSTOM_FILE);
        let mut text = read_optional(&path)?.unwrap_or_else(|| CUSTOM_HEADER.to_string());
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

// Store the identity with the learned data in the same atomic replacement.
fn request_marker(path: &Path, content: Option<&str>) -> Option<String> {
    let mut key = DefaultHasher::new();
    path.file_name().hash(&mut key);
    stamp(path).hash(&mut key);
    content?.hash(&mut key);
    Some(format!("# applied-request {:016x}", key.finish()))
}

fn read_optional(path: &Path) -> io::Result<Option<String>> {
    match fs::read_to_string(path) {
        Ok(text) => Ok(Some(text)),
        Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(err) => Err(err),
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
        assert!(lock(&dir).is_ok(), "lock released");

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn contended_save_is_retried_on_refresh() {
        let dir = temp_dir("contended");
        let mut files = UserFiles::new(&dir);
        let mut engine = Engine::new();
        files.refresh(&mut engine);
        let choice = engine.convert("thar", 9)[2].clone();
        engine.learn("thar", &choice);
        let held = lock(&dir).unwrap();

        assert!(!files.save(&mut engine));
        assert!(!dir.join(USER_FILE).exists());

        drop(held);
        files.refresh(&mut engine);
        assert!(files.export().contains(&choice.text));
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn failed_requests_remain_pending() {
        let dir = temp_dir("failed-requests");
        let mut files = UserFiles::new(&dir);
        let mut source = Engine::new();
        let choice = source.convert("thar", 9)[2].clone();
        source.learn("thar", &choice);
        files.request_import(&source.user_data()).unwrap();

        let mut engine = Engine::new();
        let temp = dir
            .join(USER_FILE)
            .with_extension(format!("{}.tmp", std::process::id()));
        fs::create_dir(&temp).unwrap();
        files.refresh(&mut engine);
        assert!(dir.join(IMPORT_FILE).exists());
        assert_ne!(engine.convert("thar", 1)[0].text, choice.text);

        fs::remove_dir(&temp).unwrap();
        files.refresh(&mut engine);
        assert!(!dir.join(IMPORT_FILE).exists());
        assert_eq!(engine.convert("thar", 1)[0].text, choice.text);

        files.request_reset().unwrap();
        fs::create_dir(&temp).unwrap();
        files.refresh(&mut engine);
        assert!(dir.join(RESET_FILE).exists());
        assert_eq!(engine.convert("thar", 1)[0].text, choice.text);

        fs::remove_dir(&temp).unwrap();
        files.refresh(&mut engine);
        assert!(!dir.join(RESET_FILE).exists());
        assert_ne!(engine.convert("thar", 1)[0].text, choice.text);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_committed_import_is_not_replayed_if_cleanup_was_interrupted() {
        let dir = temp_dir("import-cleanup");
        let mut files = UserFiles::new(&dir);
        let mut source = Engine::new();
        let choice = source.convert("thar", 9)[2].clone();
        source.learn("thar", &choice);
        let data = source.user_data();
        files.request_import(&data).unwrap();
        let marker = request_marker(&dir.join(IMPORT_FILE), Some(&data)).unwrap();
        let committed = format!("{data}{marker}\n");
        fs::write(dir.join(USER_FILE), &committed).unwrap();

        let mut engine = Engine::new();
        files.refresh(&mut engine);
        assert!(!dir.join(IMPORT_FILE).exists());
        assert_eq!(fs::read_to_string(dir.join(USER_FILE)).unwrap(), committed);
        assert_eq!(engine.convert("thar", 1)[0].text, choice.text);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn reset_discards_changes_queued_in_another_app() {
        let dir = temp_dir("sharing-reset");
        let mut files = UserFiles::new(&dir);
        let mut other_files = UserFiles::new(&dir);
        let mut engine = Engine::new();
        let mut other = Engine::new();
        files.refresh(&mut engine);
        other_files.refresh(&mut other);
        let choice = other.convert("thar", 9)[2].clone();
        other.learn("thar", &choice);
        let held = lock(&dir).unwrap();
        assert!(!other_files.save(&mut other));
        drop(held);

        files.request_reset().unwrap();
        assert!(files.refresh(&mut engine));
        // An ordinary save after the reset still carries the reset epoch.
        assert!(files.save(&mut engine));
        other_files.refresh(&mut other);
        assert_ne!(other.convert("thar", 1)[0].text, choice.text);
        assert!(!other_files.export().contains(&choice.text));
        fs::remove_dir_all(dir).unwrap();
    }
}
