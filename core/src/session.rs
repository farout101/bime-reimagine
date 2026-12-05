//! Platform-independent IME state machine.
//!
//! Each platform frontend (IBus, Windows TSF, web, CLI) just forwards
//! key presses to [`Session::process_key`] and draws [`Session::preedit`] and
//! [`Session::candidates`]. Every input behaviour lives here, so it is the same
//! on every platform.

use crate::engine::{Candidate, Engine, Source};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Char(char),
    Space,
    Enter,
    Backspace,
    Escape,
    Up,
    Down,
    Tab,
    PageUp,
    PageDown,
    /// Switch between Burmese and plain English input (frontends send this on a
    /// lone Shift tap). Any composition in progress is committed first.
    ToggleMode,
    /// Forget the highlighted candidate (Ctrl+Delete): undo what was learned
    /// about it. Only acts while composing.
    DeleteCandidate,
}

/// What kind of field has focus. Frontends set it from what the OS reports
/// (IBus input purpose / hints, Windows TSF input scope).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Purpose {
    /// Ordinary text: convert and learn.
    #[default]
    Normal,
    /// The app asked for privacy (incognito window, private field): convert as
    /// usual but learn nothing from what is typed.
    Private,
    /// Password or PIN: the IME stays out of the way, every key goes to the app
    /// untouched, nothing is shown, converted or learned.
    Password,
}

/// What the frontend should do after a key press.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct KeyResult {
    /// The IME consumed the key. If false, pass the key on to the application
    /// (after inserting `commit`, if any).
    pub handled: bool,
    /// Text to insert into the application.
    pub commit: Option<String>,
}

impl KeyResult {
    fn handled() -> Self {
        KeyResult {
            handled: true,
            commit: None,
        }
    }
    fn pass() -> Self {
        KeyResult {
            handled: false,
            commit: None,
        }
    }
    fn commit(text: String) -> Self {
        KeyResult {
            handled: true,
            commit: Some(text),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Config {
    /// Candidates per page (number keys 1..=page_size select).
    pub page_size: usize,
    /// Candidates computed per conversion.
    pub max_candidates: usize,
    /// Space commits the highlighted candidate (pinyin style) instead of
    /// moving to the next one (Japanese style).
    pub space_commits: bool,
    /// When not composing, `,` → ၊ and `.` → ။
    pub burmese_punctuation: bool,
    /// When not composing, 0-9 → ၀-၉
    pub burmese_digits: bool,
    /// Learn from committed candidates.
    pub learn: bool,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            page_size: 9,
            max_candidates: 27,
            space_commits: false,
            burmese_punctuation: true,
            burmese_digits: false,
            learn: true,
        }
    }
}

#[derive(Default)]
pub struct Session {
    pub config: Config,
    buffer: String,
    candidates: Vec<Candidate>,
    selected: usize,
    english: bool,
    purpose: Purpose,
    /// The word just committed, used to rank the next one. Dropped when
    /// anything else is typed in between or the session is reset.
    context: Option<String>,
}

impl Session {
    /// True while in plain English mode (every key passes through).
    pub fn is_english(&self) -> bool {
        self.english
    }

    pub fn new(config: Config) -> Self {
        Session {
            config,
            ..Default::default()
        }
    }

    pub fn purpose(&self) -> Purpose {
        self.purpose
    }

    /// Tell the session what kind of field has focus. Switching to a password
    /// field drops any unfinished composition (it is never committed there).
    pub fn set_purpose(&mut self, purpose: Purpose) {
        if purpose == Purpose::Password {
            self.reset();
        }
        self.purpose = purpose;
    }

    pub fn is_composing(&self) -> bool {
        !self.buffer.is_empty()
    }

    /// The romanized text typed so far.
    pub fn raw_input(&self) -> &str {
        &self.buffer
    }

    /// Text to show inline at the cursor: the highlighted candidate (live conversion).
    pub fn preedit(&self) -> &str {
        self.candidates
            .get(self.selected)
            .map_or(self.buffer.as_str(), |c| c.text.as_str())
    }

    pub fn candidates(&self) -> &[Candidate] {
        &self.candidates
    }

    pub fn selected(&self) -> usize {
        self.selected
    }

    /// Index of the first candidate on the current page.
    pub fn page_start(&self) -> usize {
        let size = self.config.page_size.max(1);
        self.selected / size * size
    }

    /// Candidates on the current page.
    pub fn page(&self) -> &[Candidate] {
        let start = self.page_start().min(self.candidates.len());
        let end = (start + self.config.page_size.max(1)).min(self.candidates.len());
        &self.candidates[start..end]
    }

    pub fn reset(&mut self) {
        self.clear_composition();
        self.context = None;
    }

    fn clear_composition(&mut self) {
        self.buffer.clear();
        self.candidates.clear();
        self.selected = 0;
    }

    /// Whether [`Session::process_key`] would consume `key`, without changing
    /// anything. Frontends whose OS asks first (Windows TSF `OnTestKeyDown`)
    /// use this. While composing every key is consumed: a character that ends
    /// the word is returned unhandled with a commit, and the frontend then
    /// inserts the word and the character itself.
    pub fn would_handle(&self, key: Key) -> bool {
        if self.purpose == Purpose::Password {
            return false;
        }
        if key == Key::ToggleMode {
            return true;
        }
        if self.english {
            return false;
        }
        if self.is_composing() {
            return true;
        }
        match key {
            Key::Char(c) => c.is_ascii_alphabetic() || self.direct(c).is_some(),
            _ => false,
        }
    }

    pub fn process_key(&mut self, engine: &mut Engine, key: Key) -> KeyResult {
        if self.purpose == Purpose::Password {
            return KeyResult::pass();
        }
        if key == Key::ToggleMode {
            let commit = self.is_composing().then(|| self.commit_selected(engine));
            self.english = !self.english;
            return KeyResult {
                handled: true,
                commit,
            };
        }
        if self.english {
            return KeyResult::pass();
        }
        if !self.is_composing() {
            if !matches!(key, Key::Char(c) if c.is_ascii_alphabetic()) {
                // Space, punctuation, Enter…: the next word is not a continuation.
                self.context = None;
            }
            return match key {
                Key::Char(c) if c.is_ascii_alphabetic() => {
                    self.buffer.push(c.to_ascii_lowercase());
                    self.refresh(engine);
                    KeyResult::handled()
                }
                Key::Char(c) => self
                    .direct(c)
                    .map_or_else(KeyResult::pass, KeyResult::commit),
                _ => KeyResult::pass(),
            };
        }

        match key {
            Key::Char(c) if c.is_ascii_alphabetic() || matches!(c, '.' | ':' | '\'' | '-') => {
                self.buffer.push(c.to_ascii_lowercase());
                self.refresh(engine);
                KeyResult::handled()
            }
            Key::Char(c @ '1'..='9') => {
                let idx = self.page_start() + (c as usize - '1' as usize);
                let on_page = (c as usize - '1' as usize) < self.config.page_size;
                if on_page && idx < self.candidates.len() {
                    self.selected = idx;
                    KeyResult::commit(self.commit_selected(engine))
                } else {
                    KeyResult::handled()
                }
            }
            Key::Char(c) => {
                // Any other character ends the composition first.
                let mut text = self.commit_selected(engine);
                self.context = None;
                match self.direct(c) {
                    Some(d) => {
                        text.push_str(&d);
                        KeyResult::commit(text)
                    }
                    None => KeyResult {
                        handled: false,
                        commit: Some(text),
                    },
                }
            }
            Key::Space if self.config.space_commits => {
                KeyResult::commit(self.commit_selected(engine))
            }
            Key::Space | Key::Tab | Key::Down => {
                self.move_selection(1);
                KeyResult::handled()
            }
            Key::Up => {
                self.move_selection(-1);
                KeyResult::handled()
            }
            Key::PageDown => {
                self.move_selection(self.config.page_size as isize);
                KeyResult::handled()
            }
            Key::PageUp => {
                self.move_selection(-(self.config.page_size as isize));
                KeyResult::handled()
            }
            Key::Enter => KeyResult::commit(self.commit_selected(engine)),
            Key::Backspace => {
                self.buffer.pop();
                if self.buffer.is_empty() {
                    self.reset();
                } else {
                    self.refresh(engine);
                }
                KeyResult::handled()
            }
            Key::DeleteCandidate => {
                if let Some(c) = self.candidates.get(self.selected) {
                    let text = c.text.clone();
                    engine.forget(&text);
                    let keep = self.selected;
                    self.refresh(engine);
                    self.selected = keep.min(self.candidates.len().saturating_sub(1));
                }
                KeyResult::handled()
            }
            Key::ToggleMode => KeyResult::handled(), // handled above
            Key::Escape => {
                self.reset();
                KeyResult::handled()
            }
        }
    }

    /// Commit candidate `index` (e.g. clicked with the mouse or tapped).
    pub fn select(&mut self, engine: &mut Engine, index: usize) -> KeyResult {
        if index >= self.candidates.len() {
            return KeyResult::pass();
        }
        self.selected = index;
        KeyResult::commit(self.commit_selected(engine))
    }

    fn refresh(&mut self, engine: &Engine) {
        self.candidates = engine.convert_after(
            self.context.as_deref(),
            &self.buffer,
            self.config.max_candidates,
        );
        self.selected = 0;
    }

    fn move_selection(&mut self, delta: isize) {
        let n = self.candidates.len() as isize;
        if n > 0 {
            self.selected = (self.selected as isize + delta).rem_euclid(n) as usize;
        }
    }

    fn commit_selected(&mut self, engine: &mut Engine) -> String {
        let (text, context) = match self.candidates.get(self.selected) {
            Some(c) => {
                if self.purpose == Purpose::Normal && self.config.learn {
                    engine.learn(&self.buffer, c);
                }
                let last = c
                    .segments
                    .last()
                    .filter(|s| matches!(s.source, Source::Dictionary | Source::Prediction));
                (c.text.clone(), last.map(|s| s.text.clone()))
            }
            None => (self.buffer.clone(), None),
        };
        self.clear_composition();
        self.context = context;
        text
    }

    fn direct(&self, c: char) -> Option<String> {
        match c {
            ',' if self.config.burmese_punctuation => Some("၊".into()),
            '.' if self.config.burmese_punctuation => Some("။".into()),
            '0'..='9' if self.config.burmese_digits => {
                char::from_u32(0x1040 + (c as u32 - '0' as u32)).map(String::from)
            }
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn type_str(s: &mut Session, e: &mut Engine, text: &str) {
        for c in text.chars() {
            s.process_key(e, Key::Char(c));
        }
    }

    #[test]
    fn type_and_commit() {
        let mut e = Engine::new();
        let mut s = Session::default();
        type_str(&mut s, &mut e, "mingalarpar");
        assert_eq!(s.preedit(), "မင်္ဂလာပါ");
        let r = s.process_key(&mut e, Key::Enter);
        assert_eq!(r.commit.as_deref(), Some("မင်္ဂလာပါ"));
        assert!(!s.is_composing());
    }

    #[test]
    fn punctuation_commits_then_converts() {
        let mut e = Engine::new();
        let mut s = Session::default();
        type_str(&mut s, &mut e, "kyayzu");
        let r = s.process_key(&mut e, Key::Char(','));
        assert_eq!(r.commit.as_deref(), Some("ကျေးဇူး၊"));
    }

    #[test]
    fn toggle_mode_commits_and_passes_through() {
        let mut e = Engine::new();
        let mut s = Session::default();
        type_str(&mut s, &mut e, "myanmar");
        let r = s.process_key(&mut e, Key::ToggleMode);
        assert_eq!(r.commit.as_deref(), Some("မြန်မာ"));
        assert!(s.is_english());
        assert!(!s.process_key(&mut e, Key::Char('a')).handled);
        s.process_key(&mut e, Key::ToggleMode);
        assert!(s.process_key(&mut e, Key::Char('a')).handled);
    }

    #[test]
    fn would_handle_matches_process_key_when_idle() {
        let mut e = Engine::new();
        for key in [
            Key::Char('k'),
            Key::Char(','),
            Key::Char('?'),
            Key::Char('5'),
            Key::Enter,
            Key::Space,
        ] {
            let s = Session::default();
            let predicted = s.would_handle(key);
            let mut s2 = Session::default();
            assert_eq!(predicted, s2.process_key(&mut e, key).handled, "{key:?}");
        }
    }

    #[test]
    fn passes_through_when_idle() {
        let mut e = Engine::new();
        let mut s = Session::default();
        assert!(!s.process_key(&mut e, Key::Enter).handled);
        assert!(!s.process_key(&mut e, Key::Char('?')).handled);
    }

    #[test]
    fn password_fields_get_every_key_untouched() {
        let mut e = Engine::new();
        let mut s = Session::default();
        type_str(&mut s, &mut e, "ming");
        s.set_purpose(Purpose::Password);
        assert!(
            !s.is_composing(),
            "unfinished word is dropped, not committed"
        );
        for key in [
            Key::Char('a'),
            Key::Char('.'),
            Key::Space,
            Key::Enter,
            Key::Backspace,
            Key::ToggleMode,
        ] {
            assert!(!s.would_handle(key), "{key:?}");
            assert_eq!(s.process_key(&mut e, key), KeyResult::pass(), "{key:?}");
        }
        assert!(
            !s.is_english(),
            "Shift tap does not toggle in a password field"
        );
        assert_eq!(e.user_data(), "", "nothing learned");
        s.set_purpose(Purpose::Normal);
        assert!(s.process_key(&mut e, Key::Char('a')).handled);
    }

    #[test]
    fn private_fields_convert_but_learn_nothing() {
        let mut e = Engine::new();
        let mut s = Session::default();
        s.set_purpose(Purpose::Private);
        type_str(&mut s, &mut e, "thar");
        s.process_key(&mut e, Key::Down);
        let r = s.process_key(&mut e, Key::Enter);
        assert!(r.commit.is_some());
        assert_eq!(e.user_data(), "", "nothing learned");
        s.set_purpose(Purpose::Normal);
        type_str(&mut s, &mut e, "thar");
        s.process_key(&mut e, Key::Enter);
        assert_ne!(e.user_data(), "", "learning resumes in normal fields");
    }

    #[test]
    fn ctrl_delete_forgets_the_highlighted_candidate() {
        let mut e = Engine::new();
        let mut s = Session::default();
        type_str(&mut s, &mut e, "thar");
        let original = s.candidates()[0].text.clone();
        s.process_key(&mut e, Key::Down);
        s.process_key(&mut e, Key::Down);
        let picked = s.preedit().to_string();
        s.process_key(&mut e, Key::Enter);
        type_str(&mut s, &mut e, "thar");
        assert_eq!(s.preedit(), picked, "learned pick comes first");
        let r = s.process_key(&mut e, Key::DeleteCandidate);
        assert!(r.handled && r.commit.is_none());
        assert!(s.is_composing(), "still composing after the delete");
        assert_eq!(s.candidates()[0].text, original, "back to the normal order");
        // Not composing: the key is not ours.
        s.reset();
        assert!(!s.would_handle(Key::DeleteCandidate));
        assert!(!s.process_key(&mut e, Key::DeleteCandidate).handled);
    }

    #[test]
    fn the_word_just_committed_ranks_the_next() {
        let mut e = Engine::new();
        let mut s = Session::default();
        type_str(&mut s, &mut e, "pyi");
        let alone = s.candidates()[0].text.clone();
        s.reset();
        type_str(&mut s, &mut e, "myanmar");
        s.process_key(&mut e, Key::Enter);
        type_str(&mut s, &mut e, "pyi");
        assert_eq!(s.candidates()[0].text, "ပြည်", "after မြန်မာ");
        assert_ne!(alone, "ပြည်", "without context something else wins");
        // A space in between ends the context.
        s.process_key(&mut e, Key::Escape);
        type_str(&mut s, &mut e, "myanmar");
        s.process_key(&mut e, Key::Enter);
        s.process_key(&mut e, Key::Space);
        type_str(&mut s, &mut e, "pyi");
        assert_eq!(s.candidates()[0].text, alone);
    }
}
