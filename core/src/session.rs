//! Platform-independent IME state machine.
//!
//! Each platform frontend (IBus, Windows TSF, web, CLI) just forwards
//! key presses to [`Session::process_key`] and draws [`Session::preedit`] and
//! [`Session::candidates`]. Every input behaviour lives here, so it is the same
//! on every platform.

use crate::engine::{Candidate, Context, Engine, Segment, Source};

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
    /// ← / →: edit the conversion word by word (focus the previous / next word).
    Left,
    Right,
    /// Shift+← / Shift+→: make the focused word one letter of input shorter / longer.
    ShiftLeft,
    ShiftRight,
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
    /// The words just committed (at most two, oldest first), used to rank the
    /// next one. Dropped when anything else is typed in between or the session
    /// is reset.
    context: Vec<String>,
    /// The app this session types into (to reset context when it changes).
    app: Option<String>,
    /// Word-by-word editing (after ← / →): the input split into parts, each
    /// with its chosen conversion. Empty in normal mode. While set,
    /// `candidates` are the alternatives for `parts[focus]`.
    parts: Vec<Part>,
    focus: usize,
    /// The parts' texts joined (the preedit while editing word by word).
    composed: String,
}

/// One word of the input while editing word by word.
#[derive(Clone, Debug)]
struct Part {
    /// Byte range in the (ASCII) input buffer.
    start: usize,
    end: usize,
    choice: Candidate,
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

    /// Tell the session which app it types into (to reset context when it changes).
    pub fn set_app(&mut self, app: Option<&str>) {
        let app = app.map(str::trim).filter(|a| !a.is_empty());
        if app != self.app.as_deref() {
            self.app = app.map(str::to_string);
            self.context.clear();
        }
    }

    /// What conversions and learning see around the input.
    fn ctx<'a>(&'a self, words: &'a [String]) -> Context<'a> {
        Context { words, app: None }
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

    /// Text to show inline at the cursor: the highlighted candidate (live
    /// conversion), or while editing word by word, every word's choice.
    pub fn preedit(&self) -> &str {
        if !self.parts.is_empty() {
            return &self.composed;
        }
        self.candidates
            .get(self.selected)
            .map_or(self.buffer.as_str(), |c| c.text.as_str())
    }

    /// While editing word by word: the focused word's range in
    /// [`Session::preedit`], in chars (`start..end`), for highlighting.
    pub fn focus_range(&self) -> Option<(usize, usize)> {
        if self.parts.is_empty() {
            return None;
        }
        let len = |p: &Part| p.choice.text.chars().count();
        let start: usize = self.parts[..self.focus].iter().map(len).sum();
        Some((start, start + len(&self.parts[self.focus])))
    }

    /// The romanized input of the focused word (or all of it in normal mode).
    pub fn focus_input(&self) -> &str {
        match self.parts.get(self.focus) {
            Some(p) => &self.buffer[p.start..p.end],
            None => &self.buffer,
        }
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
        self.context.clear();
    }

    fn clear_composition(&mut self) {
        self.buffer.clear();
        self.candidates.clear();
        self.selected = 0;
        self.parts.clear();
        self.focus = 0;
        self.composed.clear();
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
                self.context.clear();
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

        if !self.parts.is_empty() {
            return self.segment_key(engine, key);
        }
        match key {
            Key::Left | Key::Right | Key::ShiftLeft | Key::ShiftRight => {
                // Shift+arrows start by resizing the first word.
                if self.start_segments(engine, key != Key::Left)
                    && matches!(key, Key::ShiftLeft | Key::ShiftRight)
                {
                    return self.segment_key(engine, key);
                }
                KeyResult::handled()
            }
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
                self.context.clear();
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
    /// While editing word by word it chooses that word instead.
    pub fn select(&mut self, engine: &mut Engine, index: usize) -> KeyResult {
        if index >= self.candidates.len() {
            return KeyResult::pass();
        }
        self.selected = index;
        if !self.parts.is_empty() {
            self.choose_and_advance(engine);
            return KeyResult::handled();
        }
        KeyResult::commit(self.commit_selected(engine))
    }

    // --- word-by-word editing ---------------------------------------------

    /// Split the highlighted conversion into its words and focus the first
    /// (`first`) or last one. False if there is nothing to split.
    fn start_segments(&mut self, engine: &Engine, first: bool) -> bool {
        let Some(c) = self.candidates.get(self.selected) else {
            return false;
        };
        let segs = &c.segments;
        if segs.is_empty() {
            return false;
        }
        let n = self.buffer.len();
        self.parts = segs
            .iter()
            .enumerate()
            .map(|(i, s)| {
                // Parts tile the input: separators belong to the word before.
                let start = if i == 0 { 0 } else { s.start };
                let end = segs.get(i + 1).map_or(n, |next| next.start);
                Part {
                    start,
                    end,
                    choice: Candidate {
                        text: s.text.clone(),
                        segments: vec![Segment {
                            start: s.start - start,
                            end: s.end - start,
                            ..s.clone()
                        }],
                        cost: 0.0,
                    },
                }
            })
            .collect();
        self.focus = if first { 0 } else { self.parts.len() - 1 };
        self.load_focus(engine);
        true
    }

    /// The words before part `i` (at most two, for ranking part `i`).
    fn words_before(&self, i: usize) -> Vec<String> {
        let mut words = self.context.clone();
        for p in &self.parts[..i] {
            follow(&mut words, &p.choice.segments);
        }
        words
    }

    /// Fill `candidates` with alternatives for the focused part, its current
    /// choice first.
    fn load_focus(&mut self, engine: &Engine) {
        let part = &self.parts[self.focus];
        let input = &self.buffer[part.start..part.end];
        let before = self.words_before(self.focus);
        let mut list = engine.convert_with(&self.ctx(&before), input, self.config.max_candidates);
        let current = part.choice.clone();
        match list.iter().position(|c| c.text == current.text) {
            Some(i) => {
                let c = list.remove(i);
                list.insert(0, c);
            }
            None => list.insert(0, current),
        }
        self.candidates = list;
        self.selected = 0;
        self.compose();
    }

    /// Best conversion of part `i` as it stands.
    fn reconvert(&mut self, engine: &Engine, i: usize) {
        let before = self.words_before(i);
        let p = &self.parts[i];
        let input = &self.buffer[p.start..p.end];
        let best = engine
            .convert_with(&self.ctx(&before), input, 1)
            .into_iter()
            .next();
        self.parts[i].choice = best.unwrap_or_else(|| Candidate {
            text: input.to_string(),
            segments: vec![Segment {
                text: input.to_string(),
                start: 0,
                end: input.len(),
                source: Source::Raw,
            }],
            cost: 0.0,
        });
    }

    fn compose(&mut self) {
        self.composed = self.parts.iter().map(|p| p.choice.text.as_str()).collect();
    }

    /// The highlighted alternative becomes the focused word's choice.
    fn sync_choice(&mut self) {
        if let Some(c) = self.candidates.get(self.selected) {
            self.parts[self.focus].choice = c.clone();
            self.compose();
        }
    }

    fn choose_and_advance(&mut self, engine: &Engine) {
        self.sync_choice();
        if self.focus + 1 < self.parts.len() {
            self.focus += 1;
            self.load_focus(engine);
        }
    }

    /// Move the boundary after the focused word by `delta` letters of input.
    fn resize_focus(&mut self, engine: &Engine, grow: bool) {
        let f = self.focus;
        let (start, end) = (self.parts[f].start, self.parts[f].end);
        if grow {
            let Some(next) = self.parts.get_mut(f + 1) else {
                return;
            };
            next.start += 1;
            self.parts[f].end += 1;
            if self.parts[f + 1].start >= self.parts[f + 1].end {
                self.parts.remove(f + 1);
            } else {
                self.reconvert(engine, f + 1);
            }
        } else {
            if end - start <= 1 {
                return;
            }
            self.parts[f].end -= 1;
            match self.parts.get_mut(f + 1) {
                Some(next) => next.start -= 1,
                None => self.parts.push(Part {
                    start: end - 1,
                    end,
                    choice: Candidate {
                        text: String::new(),
                        segments: Vec::new(),
                        cost: 0.0,
                    },
                }),
            }
            self.reconvert(engine, f + 1);
        }
        self.reconvert(engine, f);
        self.load_focus(engine);
    }

    fn segment_key(&mut self, engine: &mut Engine, key: Key) -> KeyResult {
        match key {
            Key::Left => {
                if self.focus > 0 {
                    self.focus -= 1;
                    self.load_focus(engine);
                }
                KeyResult::handled()
            }
            Key::Right => {
                if self.focus + 1 < self.parts.len() {
                    self.focus += 1;
                    self.load_focus(engine);
                }
                KeyResult::handled()
            }
            Key::ShiftLeft | Key::ShiftRight => {
                self.resize_focus(engine, key == Key::ShiftRight);
                KeyResult::handled()
            }
            Key::Space if self.config.space_commits => {
                KeyResult::commit(self.commit_selected(engine))
            }
            Key::Space | Key::Tab | Key::Down | Key::Up | Key::PageDown | Key::PageUp => {
                let page = self.config.page_size as isize;
                self.move_selection(match key {
                    Key::Up => -1,
                    Key::PageDown => page,
                    Key::PageUp => -page,
                    _ => 1,
                });
                self.sync_choice();
                KeyResult::handled()
            }
            Key::Char(c @ '1'..='9') => {
                let idx = self.page_start() + (c as usize - '1' as usize);
                if (c as usize - '1' as usize) < self.config.page_size
                    && idx < self.candidates.len()
                {
                    self.selected = idx;
                    self.choose_and_advance(engine);
                }
                KeyResult::handled()
            }
            Key::Enter => KeyResult::commit(self.commit_selected(engine)),
            Key::Escape => {
                // Back to converting the input as a whole.
                self.parts.clear();
                self.composed.clear();
                self.refresh(engine);
                KeyResult::handled()
            }
            Key::DeleteCandidate => {
                if let Some(c) = self.candidates.get(self.selected) {
                    let text = c.text.clone();
                    engine.forget(&text);
                    let keep = self.selected;
                    self.reconvert(engine, self.focus);
                    self.load_focus(engine);
                    self.selected = keep.min(self.candidates.len().saturating_sub(1));
                    self.sync_choice();
                }
                KeyResult::handled()
            }
            // Typing or deleting input leaves word-by-word editing.
            Key::Char(_) | Key::Backspace | Key::ToggleMode => {
                self.parts.clear();
                self.composed.clear();
                self.process_key(engine, key)
            }
        }
    }

    fn refresh(&mut self, engine: &Engine) {
        self.candidates = engine.convert_with(
            &self.ctx(&self.context),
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
        if !self.parts.is_empty() {
            return self.commit_parts(engine);
        }
        let mut context = self.context.clone();
        let text = match self.candidates.get(self.selected) {
            Some(c) => {
                if self.purpose == Purpose::Normal && self.config.learn {
                    engine.learn_with(&self.ctx(&self.context), &self.buffer, c);
                }
                follow(&mut context, &c.segments);
                c.text.clone()
            }
            None => {
                context.clear();
                self.buffer.clone()
            }
        };
        self.clear_composition();
        self.context = context;
        text
    }

    /// Commit every word's choice; learn each word and the whole phrase.
    fn commit_parts(&mut self, engine: &mut Engine) -> String {
        self.sync_choice();
        let text = self.composed.clone();
        if self.purpose == Purpose::Normal && self.config.learn {
            let mut segments = Vec::new();
            for (i, p) in self.parts.iter().enumerate() {
                let before = self.words_before(i);
                engine.learn_with(&self.ctx(&before), &self.buffer[p.start..p.end], &p.choice);
                segments.extend(p.choice.segments.iter().map(|s| Segment {
                    start: s.start + p.start,
                    end: s.end + p.start,
                    ..s.clone()
                }));
            }
            let whole = Candidate {
                text: text.clone(),
                segments,
                cost: 0.0,
            };
            engine.learn(&self.buffer, &whole);
        }
        let context = self.words_before(self.parts.len());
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

/// Extend `words` (the context) with the dictionary words of `segments`; a
/// spelled-out or unconverted piece breaks the chain. Keeps the last two.
fn follow(words: &mut Vec<String>, segments: &[Segment]) {
    for s in segments.iter().filter(|s| !s.text.is_empty()) {
        if matches!(s.source, Source::Dictionary | Source::Prediction) {
            words.push(s.text.clone());
        } else {
            words.clear();
        }
    }
    let extra = words.len().saturating_sub(2);
    words.drain(..extra);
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
    fn legacy_app_setting_uses_the_latest_choice_across_apps() {
        let mut engine = Engine::new();
        let config = crate::Settings::parse("app_learning = true").config();
        let mut session = Session::new(config);
        session.set_app(Some("chat"));
        type_str(&mut session, &mut engine, "thar");
        let first = session.select(&mut engine, 2).commit.unwrap();

        session.set_app(Some("editor"));
        type_str(&mut session, &mut engine, "thar");
        assert_eq!(session.preedit(), first);
        let latest = session.select(&mut engine, 1).commit.unwrap();

        session.set_app(Some("chat"));
        type_str(&mut session, &mut engine, "thar");
        assert_eq!(session.preedit(), latest);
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

    #[test]
    fn word_by_word_editing() {
        let mut e = Engine::new();
        let mut s = Session::default();
        type_str(&mut s, &mut e, "thwarmalnaw");
        let whole = s.preedit().to_string();
        assert_eq!(whole, "သွားမယ်နော်");
        assert_eq!(s.focus_range(), None);

        // → focuses the first word; the list now offers alternatives for it.
        s.process_key(&mut e, Key::Right);
        assert_eq!(s.focus_input(), "thwar");
        assert_eq!(s.focus_range(), Some((0, "သွား".chars().count())));
        assert_eq!(s.preedit(), whole, "nothing changes by moving the focus");
        s.process_key(&mut e, Key::Right);
        assert_eq!(s.focus_input(), "mal");
        // Choose another reading of the middle word only.
        s.process_key(&mut e, Key::Down);
        let changed = s.preedit().to_string();
        assert!(
            changed.starts_with("သွား") && changed.ends_with("နော်"),
            "{changed}"
        );
        assert_ne!(changed, whole);

        // Esc goes back to the whole-input list.
        s.process_key(&mut e, Key::Escape);
        assert_eq!(s.focus_range(), None);
        assert_eq!(s.preedit(), whole);

        // Pick per word, then commit: that is what gets typed and learned.
        s.process_key(&mut e, Key::Left); // focus the last word
        assert_eq!(s.focus_input(), "naw");
        s.process_key(&mut e, Key::Left);
        s.process_key(&mut e, Key::Down);
        let picked = s.preedit().to_string();
        let r = s.process_key(&mut e, Key::Enter);
        assert_eq!(r.commit.as_deref(), Some(picked.as_str()));
        assert!(!s.is_composing());
        type_str(&mut s, &mut e, "thwarmalnaw");
        assert_eq!(s.preedit(), picked, "the edited phrase is remembered");
    }

    #[test]
    fn resizing_words() {
        let mut e = Engine::new();
        let mut s = Session::default();
        type_str(&mut s, &mut e, "sarthwarmal");
        s.process_key(&mut e, Key::Right);
        assert_eq!(s.focus_input(), "sar");
        s.process_key(&mut e, Key::ShiftRight);
        assert_eq!(s.focus_input(), "sart");
        s.process_key(&mut e, Key::ShiftLeft);
        s.process_key(&mut e, Key::ShiftLeft);
        assert_eq!(s.focus_input(), "sa");
        // The neighbour got the letters back; all input is still covered.
        s.process_key(&mut e, Key::Right);
        assert_eq!(s.focus_input(), "rthwar");
        // A single word can be split from its end.
        let mut s = Session::default();
        type_str(&mut s, &mut e, "naykaunglar");
        s.process_key(&mut e, Key::Right);
        assert_eq!(s.focus_input(), "naykaunglar");
        for _ in 0.."kaunglar".len() {
            s.process_key(&mut e, Key::ShiftLeft);
        }
        assert_eq!(s.focus_input(), "nay");
        s.process_key(&mut e, Key::Right);
        assert_eq!(s.focus_input(), "kaunglar");
        assert!(s.preedit().starts_with(['န']));
        // Typing leaves word mode and extends the input.
        s.process_key(&mut e, Key::Char('s'));
        assert_eq!(s.focus_range(), None);
        assert_eq!(s.raw_input(), "naykaunglars");
    }
}
