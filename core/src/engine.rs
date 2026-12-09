//! Conversion engine: romanized text → ranked Burmese candidates.
//!
//! The input is read as a lattice of possible syllables. Paths through it are
//! scored with dictionary words (cost = −log frequency, minus a learned user bonus),
//! predictive completions, and rule-based spelling for unknown syllables.
//! A beam search keeps the best paths.
//!
//! Learning has two parts:
//! * word counts: every committed word gets cheaper (and a word the engine had
//!   to spell out becomes a dictionary word), so choices carry over to new phrases;
//! * reading memory: the last candidate chosen for an exact input comes first
//!   the next time that input is typed, like a Japanese IME.
//!
//! Conversion is incremental: a word or syllable ending at input position `e`
//! depends only on the letters up to `e` (plus one letter of look-ahead for a
//! tone mark), and predictions only ever end at the end of the input. So the
//! beam at every position before the first changed letter is reused from the
//! previous call (see [`Lattice`]); typing at the end recomputes only the tail.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex, OnceLock};

use crate::bigram::{Bigrams, Trigrams};
use crate::dict::{Dictionary, Tones};
use crate::learn::{
    hours_now, prune, strongest, Usage, FORGOTTEN, MAX_APPS, MAX_APP_WORDS, MAX_PAIRS, MAX_TRIPLES,
    MAX_WORDS,
};
use crate::phonology::{spellings, tables, SylKey, CHECKED, HIGH};
use crate::syllable::{self, is_separator, RSyl};

const WORD_BASE: f32 = 1.0;
const SPELLED_BASE: f32 = 14.0;
const SPELLED_TONE_STEP: f32 = 1.0;
const SPELLED_ALT_STEP: f32 = 1.5;
const RAW_COST: f32 = 25.0;
const PREDICT_BASE: f32 = 2.5;
const PREDICT_PER_SYLLABLE: f32 = 0.7;
const PREDICT_FROM_NOTHING: f32 = 1.5;
/// Extra cost of reading trailing consonants as the start of a new word when
/// they already finish the syllable before ("lak": လက်, not လား + က…).
const CLOSING_PREDICT: f32 = 6.0;
const USER_WEIGHT: f32 = 3.0;
/// Cost ceiling for any word the user has chosen before (before the count bonus),
/// so learned words compete with common dictionary words.
const LEARNED_BASE: f32 = 8.0;
/// Extra cost per step down a spelling's tone preference ("ar": low, high, creaky).
const TONE_PREF_STEP: f32 = 0.75;
/// The same for spellings that mark the tone themselves ("arr", "rr", "inn" → high).
const TONE_PREF_STEP_STRONG: f32 = 6.0;
/// Reading memory size kept on disk (most recent first).
const MAX_READINGS: usize = 5000;
/// Cost removed per nat of word-pair association (see `bigram.rs`).
const BIGRAM_WEIGHT: f32 = 1.0;
/// The same for word triples (conditional association, see `bigram.rs`).
const TRIGRAM_WEIGHT: f32 = 1.0;
/// Cost removed for a word used in the last few days (halving every 3 days).
const RECENCY_WEIGHT: f32 = 1.0;
/// Cost removed per log-count of a word pair / triple the user wrote before.
const CONTEXT_WEIGHT: f32 = 1.5;
/// Frequency of the user's own words (a common word's).
const CUSTOM_FREQ: f64 = 3000.0;
const MAX_WORD_SYLLABLES: usize = 12;
const COMPLETION_SCAN: usize = 400;
const COMPLETIONS_PER_PREFIX: usize = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    /// Whole dictionary word.
    Dictionary,
    /// Dictionary word predicted from a partially typed prefix.
    Prediction,
    /// Unknown syllable spelled out by rule.
    Spelled,
    /// Input character passed through unconverted.
    Raw,
}

#[derive(Clone, Debug)]
pub struct Segment {
    pub text: String,
    /// Range in the (lower-cased) input, in chars.
    pub start: usize,
    pub end: usize,
    pub source: Source,
}

#[derive(Clone, Debug)]
pub struct Candidate {
    pub text: String,
    pub segments: Vec<Segment>,
    pub cost: f32,
}

#[derive(Clone, Debug)]
pub struct Options {
    pub beam_width: usize,
    pub prediction: bool,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            beam_width: 12,
            prediction: true,
        }
    }
}

struct Edge {
    end: usize,
    text: String,
    cost: f32,
    source: Source,
}

#[derive(Clone)]
struct Path {
    cost: f32,
    text: String,
    segments: Vec<Segment>,
    /// Dictionary word that ends the path (or the context word), for pair scores.
    last: Option<u32>,
    /// The dictionary word before `last`, for triple scores.
    prev2: Option<u32>,
}

/// The search state of the previous conversion, reused by the next one.
struct Lattice {
    chars: Vec<char>,
    prev: Option<u32>,
    prev2: Option<u32>,
    app: Option<String>,
    now: u32,
    width: usize,
    prediction: bool,
    syls: Vec<Vec<RSyl>>,
    /// `beams[e]` for every `e < chars.len()`: complete, since nothing that
    /// ends before the end of the input depends on later letters.
    beams: Vec<Vec<Path>>,
}

/// Longest stretch of input one syllable reading can depend on: the longest
/// onset spelling, a medial `w`, the longest rhyme spelling and a tone mark.
fn max_syllable_span() -> usize {
    static SPAN: OnceLock<usize> = OnceLock::new();
    *SPAN.get_or_init(|| {
        let t = tables();
        let onset = t
            .onset_roman
            .iter()
            .map(|o| o.roman.len())
            .max()
            .unwrap_or(0);
        let rhyme = t
            .rhyme_roman
            .iter()
            .map(|r| r.roman.len())
            .max()
            .unwrap_or(0);
        onset + 1 + rhyme + 1
    })
}

struct Reading {
    text: String,
    seq: u64,
}

/// A change to the learned data that hasn't been saved yet (see
/// [`Engine::record_changes`]).
#[derive(Clone, Debug)]
pub enum Change {
    Learn {
        words: Vec<String>,
        app: Option<String>,
        input: String,
        cand: Candidate,
    },
    Forget(String),
}

/// What a conversion knows about its surroundings.
#[derive(Clone, Copy, Debug, Default)]
pub struct Context<'a> {
    /// Words just before the input, oldest first; the last two rank what follows.
    pub words: &'a [String],
    /// Optional app context for legacy engine callers. Desktop sessions use `None`.
    pub app: Option<&'a str>,
}

pub struct Engine {
    dict: Dictionary,
    bigrams: Arc<Bigrams>,
    trigrams: Arc<Trigrams>,
    /// How often and when the user chose each word (see `learn.rs`).
    user: HashMap<String, Usage>,
    /// Word pairs and triples the user wrote (by word id).
    pairs: HashMap<(u32, u32), Usage>,
    triples: HashMap<(u32, u32, u32), Usage>,
    /// Word use per app (only with per-app learning).
    apps: HashMap<String, HashMap<String, Usage>>,
    /// Normalised input (prefixed with `app` + U+001F for per-app memory) →
    /// the candidate last chosen for it.
    readings: HashMap<String, Reading>,
    /// Words that exist only because the user taught them (not in the base dictionary).
    learned: HashSet<String>,
    /// The user's own words (custom.tsv), and how adding them changed the
    /// dictionary (word, previous frequency), so a new list can undo it.
    custom: HashSet<String>,
    custom_undo: Vec<(String, Option<f64>)>,
    /// Learning and forgetting since the last save, when recorded.
    changes: Option<Vec<Change>>,
    seq: u64,
    /// The learning clock: hours since 1970.
    now: u32,
    pub options: Options,
    /// Previous conversion's search state (`None` after anything that changes costs).
    lattice: Mutex<Option<Lattice>>,
}

impl Default for Engine {
    fn default() -> Self {
        Self::new()
    }
}

/// `count` and optional `hour` columns of a learned-data line.
fn parse_usage(count: &str, hour: Option<&str>, now: u32) -> Option<Usage> {
    let count: f32 = count
        .trim()
        .parse()
        .ok()
        .filter(|c: &f32| *c > 0.0 && c.is_finite())?;
    let hour = hour.and_then(|h| h.trim().parse().ok()).unwrap_or(now);
    Some(Usage { count, hour })
}

fn usage_columns(u: &Usage) -> String {
    format!("{}\t{}", (u.count * 1000.0).round() / 1000.0, u.hour)
}

impl Engine {
    /// Engine with the built-in dictionary.
    pub fn new() -> Self {
        let dict = Dictionary::builtin();
        Engine {
            bigrams: Bigrams::builtin(&dict),
            trigrams: Trigrams::builtin(&dict),
            ..Self::with_dictionary(dict)
        }
    }

    /// Engine over `dict`, without word-pair statistics.
    pub fn with_dictionary(dict: Dictionary) -> Self {
        Engine {
            dict,
            bigrams: Arc::default(),
            trigrams: Arc::default(),
            user: HashMap::new(),
            pairs: HashMap::new(),
            triples: HashMap::new(),
            apps: HashMap::new(),
            readings: HashMap::new(),
            learned: HashSet::new(),
            custom: HashSet::new(),
            custom_undo: Vec::new(),
            changes: None,
            seq: 0,
            now: hours_now().unwrap_or(0),
            options: Options::default(),
            lattice: Mutex::new(None),
        }
    }

    pub fn dictionary(&self) -> &Dictionary {
        &self.dict
    }

    pub fn dictionary_mut(&mut self) -> &mut Dictionary {
        self.invalidate();
        &mut self.dict
    }

    /// Word costs changed: the cached search state no longer applies.
    fn invalidate(&mut self) {
        *self.lattice.get_mut().unwrap_or_else(|e| e.into_inner()) = None;
    }

    /// Set the learning clock (hours since 1970). Frontends without a system
    /// clock (the web editor) call this; elsewhere [`Engine::tick`] reads it.
    pub fn set_hour(&mut self, hour: u32) {
        if hour != self.now {
            self.now = hour;
            self.invalidate();
        }
    }

    /// Read the system clock, if there is one.
    pub fn tick(&mut self) {
        if let Some(h) = hours_now() {
            self.set_hour(h);
        }
    }

    /// Word ids for `words`, teaching unknown (but valid Burmese) words.
    fn word_ids<const N: usize>(&mut self, words: [&str; N]) -> Option<[u32; N]> {
        let mut ids = [0; N];
        for (id, w) in ids.iter_mut().zip(words) {
            *id = match self.dict.lookup(w) {
                Some(i) => i,
                None if is_learnable(w) && self.add_learned_word(w) => self.dict.lookup(w)?,
                None => return None,
            };
        }
        Some(ids)
    }

    /// Load (or merge in) learned data. One entry per line:
    ///
    /// * `word<TAB>count[<TAB>hour]`: word use (older files have no hour);
    /// * `~a<TAB>b<TAB>count<TAB>hour`: the user wrote word `b` after `a`;
    /// * `~~a<TAB>b<TAB>c<TAB>count<TAB>hour`: … `c` after `a b`;
    /// * `@app<TAB>word<TAB>count<TAB>hour`: word use in one app;
    /// * `>input<TAB>word`: reading memory, oldest first;
    /// * `#…`: comments.
    ///
    /// Entries already known are combined (counts faded to now, then added).
    /// Unknown lines are skipped, so older versions can read newer files.
    pub fn load_user_data(&mut self, src: &str) {
        self.invalidate();
        let now = self.now;
        for line in src.lines() {
            let line = line.trim_end_matches('\r');
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            if let Some(rest) = line.strip_prefix('>') {
                if let Some((key, text)) = rest.split_once('\t') {
                    if is_learnable(text) {
                        self.remember_key(key.to_string(), text);
                    }
                }
                continue;
            }
            let cols: Vec<&str> = line.split('\t').collect();
            if let Some(a) = cols[0].strip_prefix("~~") {
                if let [_, b, c, n, h] = cols[..] {
                    if let (Some(u), Some(ids)) =
                        (parse_usage(n, Some(h), now), self.word_ids([a, b, c]))
                    {
                        self.triples
                            .entry((ids[0], ids[1], ids[2]))
                            .or_insert(Usage::new(now))
                            .add(u, now);
                    }
                }
                continue;
            }
            if let Some(a) = cols[0].strip_prefix('~') {
                if let [_, b, n, h] = cols[..] {
                    if let (Some(u), Some(ids)) =
                        (parse_usage(n, Some(h), now), self.word_ids([a, b]))
                    {
                        self.pairs
                            .entry((ids[0], ids[1]))
                            .or_insert(Usage::new(now))
                            .add(u, now);
                    }
                }
                continue;
            }
            if let Some(app) = cols[0].strip_prefix('@') {
                if let [_, word, n, h] = cols[..] {
                    if let (Some(u), Some(_)) =
                        (parse_usage(n, Some(h), now), self.word_ids([word]))
                    {
                        self.apps
                            .entry(app.to_string())
                            .or_default()
                            .entry(word.to_string())
                            .or_insert(Usage::new(now))
                            .add(u, now);
                    }
                }
                continue;
            }
            let (word, n, h) = match cols[..] {
                [w, n] => (w, n, None),
                [w, n, h, ..] => (w, n, Some(h)),
                _ => continue,
            };
            if let (Some(u), Some(_)) = (parse_usage(n, h, now), self.word_ids([word])) {
                self.user
                    .entry(word.to_string())
                    .or_insert(Usage::new(now))
                    .add(u, now);
            }
        }
    }

    /// Serialise learned data for [`Engine::load_user_data`]: only what hasn't
    /// faded away, and at most `MAX_*` entries of each kind.
    pub fn user_data(&self) -> String {
        let now = self.now;
        let text = |id: u32| self.dict.word(id).text.as_str();
        let mut out = String::new();
        for (w, u) in strongest(&self.user, MAX_WORDS, now) {
            out.push_str(&format!("{w}\t{}\n", usage_columns(&u)));
        }
        for ((a, b), u) in strongest(&self.pairs, MAX_PAIRS, now) {
            out.push_str(&format!(
                "~{}\t{}\t{}\n",
                text(a),
                text(b),
                usage_columns(&u)
            ));
        }
        for ((a, b, c), u) in strongest(&self.triples, MAX_TRIPLES, now) {
            out.push_str(&format!(
                "~~{}\t{}\t{}\t{}\n",
                text(a),
                text(b),
                text(c),
                usage_columns(&u)
            ));
        }
        let mut apps: Vec<(&String, f32)> = self
            .apps
            .iter()
            .map(|(app, m)| (app, m.values().map(|u| u.decayed(now)).sum()))
            .collect();
        apps.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(b.0)));
        for (app, _) in apps.into_iter().take(MAX_APPS) {
            for (w, u) in strongest(&self.apps[app], MAX_APP_WORDS, now) {
                out.push_str(&format!("@{app}\t{w}\t{}\n", usage_columns(&u)));
            }
        }
        let mut readings: Vec<_> = self.readings.iter().collect();
        readings.sort_by_key(|(_, r)| std::cmp::Reverse(r.seq));
        readings.truncate(MAX_READINGS);
        for (key, r) in readings.into_iter().rev() {
            out.push_str(&format!(">{key}\t{}\n", r.text));
        }
        if out.is_empty() {
            return out; // nothing learned
        }
        "# Burmify learned data (format 2). It stays on this computer.\n".to_string() + &out
    }

    fn remember_key(&mut self, key: String, text: &str) {
        if key.is_empty() {
            return;
        }
        self.seq += 1;
        self.readings.insert(
            key,
            Reading {
                text: text.to_string(),
                seq: self.seq,
            },
        );
    }

    fn remember(&mut self, ctx: &Context, input: &str, text: &str) {
        let key = reading_key(input);
        if key.is_empty() {
            return;
        }
        if let Some(app) = ctx.app {
            self.remember_key(format!("{app}\u{1f}{key}"), text);
        }
        self.remember_key(key, text);
    }

    /// Record that the user chose `cand` for `input`: it comes first the next
    /// time `input` is typed, and its words rank higher everywhere.
    /// Multi-word choices are also remembered as a phrase.
    pub fn learn(&mut self, input: &str, cand: &Candidate) {
        self.learn_with(&Context::default(), input, cand);
    }

    /// [`Engine::learn`], also learning the candidate's words after
    /// `ctx.words` (contextual learning) and, with `ctx.app`, for that app.
    pub fn learn_with(&mut self, ctx: &Context, input: &str, cand: &Candidate) {
        self.invalidate();
        self.tick();
        if let Some(log) = self.changes.as_mut() {
            log.push(Change::Learn {
                words: ctx.words.to_vec(),
                app: ctx.app.map(str::to_string),
                input: input.to_string(),
                cand: cand.clone(),
            });
        }
        let segs: Vec<&Segment> = cand
            .segments
            .iter()
            .filter(|s| !s.text.is_empty())
            .collect();
        if segs.is_empty() || segs.iter().any(|s| s.source == Source::Raw) {
            return;
        }
        let now = self.now;
        // The words before, then the candidate's words, for pairs and triples.
        let before: Vec<Option<u32>> = ctx
            .words
            .iter()
            .rev()
            .take(2)
            .rev()
            .map(|w| self.dict.lookup(w))
            .collect();
        let mut chain = before.clone();
        for s in &segs {
            if s.source == Source::Spelled && self.dict.lookup(&s.text).is_none() {
                self.add_learned_word(&s.text);
            }
            self.user
                .entry(s.text.clone())
                .or_insert(Usage::new(now))
                .bump(now);
            if let Some(app) = ctx.app {
                if self.apps.len() < MAX_APPS || self.apps.contains_key(app) {
                    self.apps
                        .entry(app.to_string())
                        .or_default()
                        .entry(s.text.clone())
                        .or_insert(Usage::new(now))
                        .bump(now);
                }
            }
            chain.push(self.dict.lookup(&s.text));
        }
        // Every pair and triple that includes a new word.
        let k = before.len();
        for i in k.max(1)..chain.len() {
            if let (Some(a), Some(b)) = (chain[i - 1], chain[i]) {
                self.pairs
                    .entry((a, b))
                    .or_insert(Usage::new(now))
                    .bump(now);
            }
            if i >= 2 {
                if let (Some(a), Some(b), Some(c)) = (chain[i - 2], chain[i - 1], chain[i]) {
                    self.triples
                        .entry((a, b, c))
                        .or_insert(Usage::new(now))
                        .bump(now);
                }
            }
        }
        if segs.len() > 1
            && (self.dict.lookup(&cand.text).is_some() || self.add_learned_word(&cand.text))
        {
            self.user
                .entry(cand.text.clone())
                .or_insert(Usage::new(now))
                .bump(now);
        }
        self.remember(ctx, input, &cand.text);
        prune(&mut self.user, MAX_WORDS, now);
        prune(&mut self.pairs, MAX_PAIRS, now);
        prune(&mut self.triples, MAX_TRIPLES, now);
        for m in self.apps.values_mut() {
            prune(m, MAX_APP_WORDS, now);
        }
    }

    /// Undo learning of `text` (the user deleted it from the candidate list):
    /// a word the user taught is removed entirely, a dictionary word drops
    /// back to its normal rank, and no input remembers it as its choice.
    pub fn forget(&mut self, text: &str) {
        self.invalidate();
        if let Some(log) = self.changes.as_mut() {
            log.push(Change::Forget(text.to_string()));
        }
        self.user.remove(text);
        for m in self.apps.values_mut() {
            m.remove(text);
        }
        if let Some(id) = self.dict.lookup(text) {
            self.pairs.retain(|k, _| k.0 != id && k.1 != id);
            self.triples
                .retain(|k, _| k.0 != id && k.1 != id && k.2 != id);
        }
        if self.learned.remove(text) {
            self.dict.remove(text);
        }
        self.readings.retain(|_, r| r.text != text);
    }

    /// Forget everything learned: word use, context, per-app use, reading
    /// memory and taught words. The user's own words stay.
    pub fn reset_learning(&mut self) {
        self.invalidate();
        self.user.clear();
        self.pairs.clear();
        self.triples.clear();
        self.apps.clear();
        self.readings.clear();
        self.seq = 0;
        if let Some(log) = self.changes.as_mut() {
            log.clear();
        }
        for w in std::mem::take(&mut self.learned) {
            if !self.custom.contains(&w) {
                self.dict.remove(&w);
            }
        }
    }

    /// Keep a log of what is learned and forgotten from now on, so that
    /// another process's save of the same file can be merged with this
    /// engine's unsaved changes (see [`crate::UserFiles`]). Off by default.
    pub fn record_changes(&mut self, on: bool) {
        match (on, &self.changes) {
            (true, None) => self.changes = Some(Vec::new()),
            (false, _) => self.changes = None,
            _ => {}
        }
    }

    /// The changes since the last call (or since recording started).
    pub fn take_changes(&mut self) -> Vec<Change> {
        self.changes
            .as_mut()
            .map(std::mem::take)
            .unwrap_or_default()
    }

    pub(crate) fn restore_changes(&mut self, changes: Vec<Change>) {
        self.changes = Some(changes);
    }

    /// Apply changes taken from this or another engine on top of the current
    /// learned data (recorded again if recording is on).
    pub fn replay(&mut self, changes: Vec<Change>) {
        for change in changes {
            match change {
                Change::Learn {
                    words,
                    app,
                    input,
                    cand,
                } => {
                    let ctx = Context {
                        words: &words,
                        app: app.as_deref(),
                    };
                    self.learn_with(&ctx, &input, &cand);
                }
                Change::Forget(text) => self.forget(&text),
            }
        }
    }

    /// Replace the user's own words with the ones listed in `src` (a
    /// `custom.tsv`: one word per line, `#` comments). They rank like common
    /// words and never fade. Returns how many were taken.
    pub fn set_custom_words(&mut self, src: &str) -> usize {
        self.invalidate();
        for (w, prev) in std::mem::take(&mut self.custom_undo).into_iter().rev() {
            match prev {
                Some(f) => {
                    self.dict.set_freq(&w, f);
                }
                None if !self.learned.contains(&w) => {
                    self.dict.remove(&w);
                }
                None => {}
            }
        }
        self.custom.clear();
        for w in crate::userfiles::custom_words(src) {
            let w = crate::syllable::normalize_burmese(&w);
            if !is_learnable(&w) || self.custom.contains(&w) {
                continue;
            }
            let prev = self.dict.lookup(&w).map(|id| self.dict.word(id).freq);
            let ok = match prev {
                Some(f) => {
                    if f < CUSTOM_FREQ {
                        self.dict.set_freq(&w, CUSTOM_FREQ);
                    }
                    true
                }
                None => self.dict.add_word(&w, CUSTOM_FREQ),
            };
            if ok {
                self.custom_undo.push((w.clone(), prev));
                self.custom.insert(w);
            }
        }
        self.custom.len()
    }

    /// The user's own words currently in use.
    pub fn custom_words(&self) -> impl Iterator<Item = &str> {
        self.custom.iter().map(String::as_str)
    }

    fn add_learned_word(&mut self, text: &str) -> bool {
        let added = self.dict.add_word(text, 1.0);
        if added {
            self.learned.insert(text.to_string());
        }
        added
    }

    /// Convert romanized `input` into up to `limit` Burmese candidates, best first.
    pub fn convert(&self, input: &str, limit: usize) -> Vec<Candidate> {
        self.convert_with(&Context::default(), input, limit)
    }

    /// Like [`Engine::convert`], with `prev` (the word just before the
    /// input, e.g. the last one committed) used to rank what usually follows it.
    pub fn convert_after(&self, prev: Option<&str>, input: &str, limit: usize) -> Vec<Candidate> {
        let words: Vec<String> = prev.map(str::to_string).into_iter().collect();
        let ctx = Context {
            words: &words,
            app: None,
        };
        self.convert_with(&ctx, input, limit)
    }

    /// Like [`Engine::convert`], ranked for the words before the input (the
    /// last two) and, with per-app learning, the app.
    pub fn convert_with(&self, ctx: &Context, input: &str, limit: usize) -> Vec<Candidate> {
        let chars: Vec<char> = input.chars().flat_map(char::to_lowercase).collect();
        let n = chars.len();
        if n == 0 || limit == 0 {
            return Vec::new();
        }
        let width = self.options.beam_width.max(limit);
        let mut tail = ctx.words.iter().rev().map(|w| self.dict.lookup(w));
        let prev_id = tail.next().flatten();
        let prev2_id = prev_id.and(tail.next().flatten());
        let app = ctx.app;

        // Reuse the previous search up to the first changed letter.
        let mut cache = self.lattice.try_lock().ok();
        let reused = cache.as_mut().and_then(|c| c.take()).filter(|l| {
            l.prev == prev_id
                && l.prev2 == prev2_id
                && l.app.as_deref() == app
                && l.now == self.now
                && l.width == width
                && l.prediction == self.options.prediction
        });
        let (mut syls, mut beams, keep) = match reused {
            Some(l) => {
                let same = l
                    .chars
                    .iter()
                    .zip(&chars)
                    .take_while(|(a, b)| a == b)
                    .count();
                let keep = same.min(l.chars.len()).min(n);
                let span = max_syllable_span();
                let mut syls = l.syls;
                syls.truncate(keep.saturating_sub(span));
                let mut beams = l.beams;
                beams.truncate(keep.max(1));
                (syls, beams, keep)
            }
            None => (Vec::new(), Vec::new(), 0),
        };
        for i in syls.len()..n {
            syls.push(syllable::parse_at(&chars, i));
        }
        if beams.is_empty() {
            beams.push(vec![Path {
                cost: 0.0,
                text: String::new(),
                segments: Vec::new(),
                last: prev_id,
                prev2: prev2_id,
            }]);
        }
        beams.resize_with(n + 1, Vec::new);

        for pos in 0..n {
            if beams[pos].is_empty() {
                continue;
            }
            let edges = self.edges_from(&chars, &syls, pos, keep);
            if edges.is_empty() {
                continue;
            }
            let (head, tail) = beams.split_at_mut(pos + 1);
            for path in &head[pos] {
                for e in &edges {
                    let mut next = path.clone();
                    next.cost += e.cost;
                    if !e.text.is_empty() {
                        let w = match e.source {
                            Source::Dictionary | Source::Prediction => self.dict.lookup(&e.text),
                            Source::Spelled | Source::Raw => None,
                        };
                        if let Some(w) = w {
                            if let Some(b) = path.last {
                                next.cost -= self.context_bonus(path.prev2, b, w);
                            }
                            next.cost -= self.app_bonus(app, w);
                        }
                        next.prev2 = w.and(path.last);
                        next.last = w;
                        next.text.push_str(&e.text);
                        next.segments.push(Segment {
                            text: e.text.clone(),
                            start: pos,
                            end: e.end,
                            source: e.source,
                        });
                    }
                    push_beam(&mut tail[e.end - pos - 1], next, width);
                }
            }
        }

        let finals = std::mem::take(&mut beams[n]);
        if let Some(slot) = cache.as_mut() {
            beams.truncate(n);
            **slot = Some(Lattice {
                chars: chars.clone(),
                prev: prev_id,
                prev2: prev2_id,
                app: app.map(str::to_string),
                now: self.now,
                width,
                prediction: self.options.prediction,
                syls,
                beams,
            });
        }
        drop(cache);

        // Letters passed through unconverted ("hလူ့") are only a last resort: drop
        // such readings whenever the whole input also converts to Burmese.
        let latin = |p: &Path| {
            p.segments
                .iter()
                .any(|s| s.source == Source::Raw && s.text.chars().any(char::is_alphabetic))
        };
        let mut paths = finals;
        if paths.iter().any(|p| !latin(p)) {
            paths.retain(|p| !latin(p));
        }
        let mut out: Vec<Candidate> = paths
            .into_iter()
            .take(limit)
            .map(|p| Candidate {
                text: p.text,
                segments: p.segments,
                cost: p.cost,
            })
            .collect();

        // Reading memory: what the user picked last time for this exact input
        // (in this app, with per-app learning) goes first.
        let key = reading_key(input);
        let memory = app
            .and_then(|a| self.readings.get(&format!("{a}\u{1f}{key}")))
            .or_else(|| self.readings.get(&key));
        if let Some(r) = memory {
            let best = out.first().map_or(0.0, |c| c.cost);
            let cand = match out.iter().position(|c| c.text == r.text) {
                Some(i) => out.remove(i),
                None => Candidate {
                    text: r.text.clone(),
                    segments: vec![Segment {
                        text: r.text.clone(),
                        start: 0,
                        end: n,
                        source: Source::Dictionary,
                    }],
                    cost: best,
                },
            };
            out.insert(0, Candidate { cost: best, ..cand });
            out.truncate(limit);
        }
        out
    }

    /// Bonus for a word the user has used: more uses (faded with time) and
    /// recent use both count.
    fn usage_bonus(&self, u: &Usage) -> f32 {
        USER_WEIGHT * (1.0 + u.decayed(self.now)).ln() + RECENCY_WEIGHT * u.recency(self.now)
    }

    /// Cost removed when word `w` follows `b` (after `a`): corpus word pairs and
    /// triples, plus the pairs and triples this user wrote.
    fn context_bonus(&self, a: Option<u32>, b: u32, w: u32) -> f32 {
        let mut bonus = BIGRAM_WEIGHT * self.bigrams.score(b, w);
        if let Some(u) = self.pairs.get(&(b, w)) {
            bonus += CONTEXT_WEIGHT * (1.0 + u.decayed(self.now)).ln();
        }
        if let Some(a) = a {
            bonus += TRIGRAM_WEIGHT * self.trigrams.score(a, b, w);
            if let Some(u) = self.triples.get(&(a, b, w)) {
                bonus += CONTEXT_WEIGHT * (1.0 + u.decayed(self.now)).ln();
            }
        }
        bonus
    }

    /// Cost removed for a word the user uses in this app (per-app learning).
    fn app_bonus(&self, app: Option<&str>, w: u32) -> f32 {
        app.and_then(|a| self.apps.get(a))
            .and_then(|m| m.get(&self.dict.word(w).text))
            .map_or(0.0, |u| self.usage_bonus(u))
    }

    fn word_cost(&self, id: u32) -> f32 {
        let w = self.dict.word(id);
        let base = -((w.freq / self.dict.total_freq()).ln() as f32) + WORD_BASE;
        match self.user.get(&w.text) {
            Some(u) if u.decayed(self.now) >= FORGOTTEN => {
                base.min(LEARNED_BASE) - self.usage_bonus(u)
            }
            _ => base,
        }
    }

    /// Edges leaving `pos` that end at `min_end` or later (earlier ones are
    /// already in the reused beams).
    fn edges_from(
        &self,
        chars: &[char],
        syls: &[Vec<RSyl>],
        pos: usize,
        min_end: usize,
    ) -> Vec<Edge> {
        let c = chars[pos];
        if is_separator(c) {
            if pos + 1 < min_end {
                return Vec::new();
            }
            return vec![Edge {
                end: pos + 1,
                text: String::new(),
                cost: 0.0,
                source: Source::Raw,
            }];
        }
        let mut out = Vec::new();
        let mut walk = Walk::default();
        self.dictionary_edges(chars, syls, pos, pos, min_end, &mut walk, 0.0, &mut out);

        for s in syls[pos].iter().filter(|s| s.end >= min_end) {
            let tone_choices: Vec<u8> = match s.tone {
                Some(t) => vec![t],
                None => s.tone_pref.to_vec(),
            };
            for (ti, &tone) in tone_choices.iter().take(2).enumerate() {
                for (si, text) in spellings(s.key, tone).into_iter().take(2).enumerate() {
                    let cost = SPELLED_BASE
                        + s.penalty
                        + ti as f32 * SPELLED_TONE_STEP
                        + si as f32 * SPELLED_ALT_STEP;
                    out.push(Edge {
                        end: s.end,
                        text,
                        cost,
                        source: Source::Spelled,
                    });
                }
                if tone == CHECKED {
                    break;
                }
            }
        }

        if pos + 1 >= min_end {
            out.push(Edge {
                end: pos + 1,
                text: c.to_string(),
                cost: RAW_COST,
                source: Source::Raw,
            });
        }
        out
    }

    /// Walk the syllable lattice from `pos`, emitting an edge for every dictionary
    /// word whose key matches the syllables read so far.
    #[allow(clippy::too_many_arguments)]
    fn dictionary_edges(
        &self,
        chars: &[char],
        syls: &[Vec<RSyl>],
        start: usize,
        pos: usize,
        min_end: usize,
        walk: &mut Walk,
        penalty: f32,
        out: &mut Vec<Edge>,
    ) {
        let n = chars.len();
        if pos >= n || walk.key.len() >= MAX_WORD_SYLLABLES {
            return;
        }
        if pos != start && is_separator(chars[pos]) {
            // Let a word span typed spaces: "kyay zu" → ကျေးဇူး.
            return self.dictionary_edges(chars, syls, start, pos + 1, min_end, walk, penalty, out);
        }
        for s in &syls[pos] {
            walk.push(s);
            if self.dict.has_prefix(&walk.key) {
                let p = penalty + s.penalty;
                if let Some(entries) = self.dict.get(&walk.key).filter(|_| s.end >= min_end) {
                    for e in entries {
                        if let Some(tc) = walk.tone_cost(e.tones) {
                            out.push(Edge {
                                end: s.end,
                                text: self.dict.word(e.word).text.clone(),
                                cost: self.word_cost(e.word) + p + tc,
                                source: Source::Dictionary,
                            });
                        }
                    }
                }
                if self.options.prediction && s.end == n {
                    self.completions(walk, None, p, n, out);
                }
                self.dictionary_edges(chars, syls, start, s.end, min_end, walk, p, out);
            }
            walk.pop();
        }
        if self.options.prediction {
            let closing = closes_syllable(chars, syls, pos);
            for (lo, hi, pp) in syllable::partial_at(chars, pos) {
                let mut extra = if walk.key.is_empty() {
                    PREDICT_FROM_NOTHING
                } else {
                    0.0
                };
                if closing {
                    extra += CLOSING_PREDICT;
                }
                self.completions(walk, Some((lo, hi)), penalty + pp + extra, n, out);
            }
        }
    }

    fn completions(
        &self,
        walk: &Walk,
        next: Option<(SylKey, SylKey)>,
        penalty: f32,
        end: usize,
        out: &mut Vec<Edge>,
    ) {
        let mut found: Vec<(f32, u32)> = Vec::new();
        for (k, entries) in self.dict.completions(&walk.key, next, COMPLETION_SCAN) {
            let extra = (k.len() - walk.key.len()) as f32;
            for e in entries {
                let Some(tc) = walk.tone_cost(e.tones) else {
                    continue;
                };
                let cost = self.word_cost(e.word)
                    + PREDICT_BASE
                    + PREDICT_PER_SYLLABLE * extra
                    + penalty
                    + tc;
                found.push((cost, e.word));
            }
        }
        found.sort_by(|a, b| a.0.total_cmp(&b.0));
        found.dedup_by_key(|(_, w)| *w);
        for (cost, word) in found.into_iter().take(COMPLETIONS_PER_PREFIX) {
            out.push(Edge {
                end,
                text: self.dict.word(word).text.clone(),
                cost,
                source: Source::Prediction,
            });
        }
    }
}

/// The syllables read so far while walking the dictionary.
#[derive(Default)]
struct Walk {
    key: Vec<SylKey>,
    /// Tone typed with `.` / `:`, if any.
    tones: Vec<Option<u8>>,
    /// Tone preference of each syllable's spelling.
    prefs: Vec<&'static [u8]>,
}

impl Walk {
    fn push(&mut self, s: &RSyl) {
        self.key.push(s.key);
        self.tones.push(s.tone);
        self.prefs.push(s.tone_pref);
    }

    fn pop(&mut self) {
        self.key.pop();
        self.tones.pop();
        self.prefs.pop();
    }

    /// Extra cost of reading the typed syllables as a word with tones `word`,
    /// or `None` if a typed tone mark rules it out. Unmarked syllables cost a
    /// little more the further the word's tone is down the spelling's
    /// preference, and a lot more when the spelling itself marks the tone
    /// ("htarr" is ထား, hardly ever ထ).
    fn tone_cost(&self, word: Tones) -> Option<f32> {
        let mut cost = 0.0;
        for (i, (typed, prefs)) in self.tones.iter().zip(&self.prefs).enumerate() {
            let w = word.get(i);
            match typed {
                Some(t) if *t != w && w != CHECKED => return None,
                Some(_) => {}
                None => {
                    if let Some(rank) = prefs.iter().position(|&p| p == w) {
                        let step = if prefs.first() == Some(&HIGH) {
                            TONE_PREF_STEP_STRONG
                        } else {
                            TONE_PREF_STEP
                        };
                        cost += rank as f32 * step;
                    }
                }
            }
        }
        Some(cost)
    }
}

/// Reading-memory key: lower-cased input without separators.
fn reading_key(input: &str) -> String {
    input
        .chars()
        .flat_map(char::to_lowercase)
        .filter(|&c| !is_separator(c) && c != '\t' && c != '\n')
        .collect()
}

/// Whether the input from `pos` to the end is only consonant letters that,
/// together with letters before them, already make a complete syllable
/// ending at the end of the input ("la|k" is the syllable "lak").
fn closes_syllable(chars: &[char], syls: &[Vec<RSyl>], pos: usize) -> bool {
    let n = chars.len();
    let consonants = chars[pos..]
        .iter()
        .all(|c| c.is_ascii_alphabetic() && !"aeiou".contains(*c));
    consonants
        && (pos.saturating_sub(max_syllable_span())..pos)
            .any(|q| syls[q].iter().any(|s| s.end == n))
}

fn is_learnable(text: &str) -> bool {
    !text.is_empty() && crate::syllable::is_unicode_burmese(text)
}

fn push_beam(beam: &mut Vec<Path>, path: Path, width: usize) {
    if let Some(existing) = beam.iter_mut().find(|p| p.text == path.text) {
        if path.cost < existing.cost {
            *existing = path;
        }
    } else {
        beam.push(path);
    }
    beam.sort_by(|a, b| a.cost.total_cmp(&b.cost));
    beam.truncate(width);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn top(engine: &Engine, input: &str) -> String {
        engine
            .convert(input, 5)
            .first()
            .map(|c| c.text.clone())
            .unwrap_or_default()
    }

    #[test]
    fn converts_common_phrases() {
        let e = Engine::new();
        assert_eq!(top(&e, "mingalarpar"), "မင်္ဂလာပါ");
        assert_eq!(top(&e, "kyayzutinpartal"), "ကျေးဇူးတင်ပါတယ်");
        assert_eq!(top(&e, "kyay zu tin par tal"), "ကျေးဇူးတင်ပါတယ်");
        assert_eq!(top(&e, "naykaunglar"), "နေကောင်းလား");
        assert_eq!(top(&e, "myanmar"), "မြန်မာ");
        assert_eq!(top(&e, "kyuntaw"), "ကျွန်တော်");
        assert_eq!(top(&e, "hotekae"), "ဟုတ်ကဲ့");
    }

    #[test]
    fn spells_unknown_syllables() {
        let e = Engine::with_dictionary(Dictionary::new());
        assert_eq!(top(&e, "kar"), "ကာ");
        assert_eq!(top(&e, "kar:"), "ကား");
        assert_eq!(top(&e, "par"), "ပါ"); // tall aa
    }

    #[test]
    fn output_is_always_unicode() {
        let e = Engine::new();
        for input in [
            "mingalarpar",
            "kyayzutinpartal",
            "shwaymyanmar",
            "pyaw",
            "kyunp",
            "hmway",
            "nay.",
            "kar:",
        ] {
            for c in e.convert(input, 27) {
                let burmese: String = c
                    .segments
                    .iter()
                    .filter(|s| s.source != Source::Raw)
                    .map(|s| s.text.as_str())
                    .collect();
                assert!(
                    crate::syllable::is_unicode_burmese(&burmese),
                    "{input} → {burmese:?}"
                );
            }
        }
    }

    #[test]
    fn predicts_while_typing() {
        let e = Engine::new();
        let cands: Vec<String> = e
            .convert("mingalarp", 9)
            .into_iter()
            .map(|c| c.text)
            .collect();
        assert!(cands.contains(&"မင်္ဂလာပါ".to_string()), "{cands:?}");
    }

    #[test]
    fn learning_promotes_choice() {
        let mut e = Engine::new();
        let cands = e.convert("thar", 9);
        let second = cands[1].clone();
        for _ in 0..3 {
            e.learn("thar", &second);
        }
        assert_eq!(top(&e, "thar"), second.text);
        let mut fresh = Engine::new();
        fresh.load_user_data(&e.user_data());
        assert_eq!(top(&fresh, "thar"), second.text);
    }

    /// The examples table in the user guide must stay true.
    #[test]
    fn user_guide_examples() {
        let guide = include_str!("../../docs/USER_GUIDE.md");
        let start = guide
            .find("<!-- examples:start -->")
            .expect("examples:start");
        let end = guide.find("<!-- examples:end -->").expect("examples:end");
        let e = Engine::new();
        let mut checked = 0;
        for row in guide[start..end].lines() {
            let cols: Vec<&str> = row.split('|').map(str::trim).collect();
            let [_, input, want, ..] = cols.as_slice() else {
                continue;
            };
            let Some(input) = input.strip_prefix('`').and_then(|i| i.strip_suffix('`')) else {
                continue;
            };
            assert_eq!(top(&e, input), *want, "guide example `{input}`");
            checked += 1;
        }
        assert!(checked >= 20, "only {checked} examples found");
    }

    /// Incremental conversion gives exactly what a fresh search gives.
    #[test]
    fn incremental_matches_fresh() {
        let mut inc = Engine::new();
        let fresh = |e: &Engine, prev: Option<&str>, input: &str| {
            *e.lattice.lock().unwrap() = None;
            e.convert_after(prev, input, 9)
        };
        let same = |a: &[Candidate], b: &[Candidate], what: &str| {
            let ta: Vec<_> = a.iter().map(|c| (&c.text, c.cost.to_bits())).collect();
            let tb: Vec<_> = b.iter().map(|c| (&c.text, c.cost.to_bits())).collect();
            assert_eq!(ta, tb, "{what}");
        };
        let reference = Engine::new();
        for phrase in [
            "mingalarpar",
            "kyayzutinpartal",
            "naykaunglar.",
            "thwar malnaw",
            "hlu.ka:",
            "xq",
        ] {
            let chars: Vec<char> = phrase.chars().collect();
            // Type it, delete it again, retype with an edit in the middle.
            let mut steps: Vec<String> = (1..=chars.len())
                .map(|k| chars[..k].iter().collect())
                .collect();
            steps.extend(
                (1..chars.len())
                    .rev()
                    .map(|k| chars[..k].iter().collect::<String>()),
            );
            let mut edited = chars.clone();
            edited.insert(chars.len() / 2, 'a');
            steps.push(edited.iter().collect());
            steps.push(phrase.to_string());
            for prev in [None, Some("မြန်မာ")] {
                for step in &steps {
                    let a = inc.convert_after(prev, step, 9);
                    same(
                        &a,
                        &fresh(&reference, prev, step),
                        &format!("{prev:?} {step}"),
                    );
                }
            }
        }
        // Learning in between invalidates what was cached.
        inc.convert("thar", 9);
        let third = inc.convert("thar", 9)[2].clone();
        inc.learn("thar", &third);
        assert_eq!(top(&inc, "thar"), third.text);
        let mut fresh_learned = Engine::new();
        fresh_learned.learn("thar", &third);
        same(
            &inc.convert("tharr", 9),
            &fresh(&fresh_learned, None, "tharr"),
            "after learning",
        );
    }

    #[test]
    fn latin_letters_only_when_nothing_converts() {
        let e = Engine::new();
        for input in ["hlu.", "hmar", "kyaw"] {
            for c in e.convert(input, 9) {
                assert!(
                    !c.text.chars().any(|ch| ch.is_ascii_alphabetic()),
                    "{input}: {}",
                    c.text
                );
            }
        }
        // Input with no Burmese reading still gets a (Latin) candidate.
        assert!(!e.convert("xq", 9).is_empty());
    }

    #[test]
    fn chat_spellings() {
        let e = Engine::new();
        for (input, want) in [
            ("mhar", "မှာ"),
            ("hmar", "မှာ"),
            ("mhr", "မှာ"),
            ("htarr", "ထား"),
            ("htrr", "ထား"),
            ("htar:", "ထား"),
            ("atwak", "အတွက်"),
            // Loanwords and Pali spellings with silent finals, typed as said.
            ("vaiyat", "ဗိုင်းရပ်စ်"),
            ("sekkayit", "သက္ကရာဇ်"),
            ("awgoat", "ဩဂုတ်"),
            // "un" (w + an) after ဝ, after a typed w, and after a vowel.
            ("wunkyi", "ဝန်ကြီး"),
            ("hswun", "ဆွမ်း"),
            ("onlaing", "အွန်လိုင်း"),
            ("lak", "လက်"),
            ("nak", "နက်"),
            ("pyak", "ပျက်"),
            ("bhone", "ဘုန်း"),
            ("mon", "မွန်"),
            ("monee", "မုန်း"),
            ("eik", "အိပ်"),
            ("thone", "သုံး"), // "one" must keep meaning high-tone words too
        ] {
            assert_eq!(top(&e, input), want, "{input}");
        }
        // The plain-tone spelling is offered for "mone" (and remembered once picked).
        assert!(e.convert("mone", 9).iter().any(|c| c.text == "မုန်"));
    }

    #[test]
    fn one_choice_is_remembered_for_its_input() {
        let mut e = Engine::new();
        let cands = e.convert("thar", 9);
        let third = cands[2].clone();
        e.learn("thar", &third);
        assert_eq!(top(&e, "thar"), third.text);
        assert_eq!(top(&e, "THAR"), third.text);
        // Survives a save / load.
        let mut fresh = Engine::new();
        fresh.load_user_data(&e.user_data());
        assert_eq!(top(&fresh, "thar"), third.text);
        // A later choice replaces it.
        let first = cands[0].clone();
        e.learn("thar", &first);
        assert_eq!(top(&e, "thar"), first.text);
    }

    #[test]
    fn learned_new_word_is_used_in_phrases() {
        let mut e = Engine::new();
        // A syllable spelled out by rule becomes a word after one use…
        let spelled = e
            .convert("zoat", 27)
            .into_iter()
            .find(|c| c.segments.iter().all(|s| s.source == Source::Spelled))
            .expect("spelled candidate");
        e.learn("zoat", &spelled);
        // …and is then preferred inside longer input it was never typed in.
        let phrase = top(&e, "zoatpartal");
        assert!(phrase.starts_with(&spelled.text), "{phrase}");
    }

    fn cost_of(e: &Engine, prev: Option<&str>, input: &str, text: &str) -> f32 {
        e.convert_after(prev, input, 27)
            .into_iter()
            .find(|c| c.text == text)
            .unwrap_or_else(|| panic!("{text} not offered for {input}"))
            .cost
    }

    fn word_candidate(words: &[&str]) -> Candidate {
        Candidate {
            text: words.concat(),
            segments: words
                .iter()
                .map(|w| Segment {
                    text: w.to_string(),
                    start: 0,
                    end: 0,
                    source: Source::Dictionary,
                })
                .collect(),
            cost: 0.0,
        }
    }

    #[test]
    fn learns_words_in_context() {
        let fresh = Engine::new();
        let mut e = Engine::new();
        let x = fresh.convert("thar", 9)[2].text.clone();
        // The user wrote X after ကလေး (as one phrase, so no reading memory for "thar").
        e.learn("kalaythar", &word_candidate(&["ကလေး", &x]));
        let gain = |prev| cost_of(&fresh, prev, "thar", &x) - cost_of(&e, prev, "thar", &x);
        assert!(
            gain(Some("ကလေး")) > gain(None) + 0.9,
            "context gain {} vs plain {}",
            gain(Some("ကလေး")),
            gain(None)
        );
        // Triples: X after "ကလေး ရဲ့" is learned from the two words before.
        let words = ["ကလေး".to_string(), "ရဲ့".to_string()];
        let ctx = Context {
            words: &words,
            app: None,
        };
        e.learn_with(&ctx, "thar", &word_candidate(&[&x]));
        let (a, b, c) = (
            e.dict.lookup("ကလေး").unwrap(),
            e.dict.lookup("ရဲ့").unwrap(),
            e.dict.lookup(&x).unwrap(),
        );
        assert!(e.triples.contains_key(&(a, b, c)));
    }

    #[test]
    fn learning_fades_and_recent_words_rank_higher() {
        let fresh = Engine::new();
        let mut e = Engine::new();
        e.set_hour(500_000);
        let x = fresh.convert("thar", 9)[2].text.clone();
        let cand = word_candidate(&[&x]);
        for _ in 0..4 {
            e.learn_with(&Context::default(), "tharthar", &cand);
        }
        e.set_hour(500_000); // learning read the real clock: pin it again
        let now = cost_of(&e, None, "thar", &x);
        e.set_hour(500_000 + 24 * 7);
        let week = cost_of(&e, None, "thar", &x);
        e.set_hour(500_000 + 24 * 365);
        let year = cost_of(&e, None, "thar", &x);
        e.set_hour(500_000 + 24 * 365 * 3);
        let gone = cost_of(&e, None, "thar", &x);
        assert!(
            now < week && week < year && year < gone,
            "{now} {week} {year} {gone}"
        );
        assert!(
            (gone - cost_of(&fresh, None, "thar", &x)).abs() < 1e-3,
            "fully faded after 3 years"
        );
        assert!(e.user_data().is_empty() || !e.user_data().contains(&format!("\n{x}\t")));
    }

    #[test]
    fn custom_words_rank_like_common_words_and_survive_reset() {
        let mut e = Engine::new();
        let spelled = e
            .convert("zoat", 27)
            .into_iter()
            .find(|c| c.segments.iter().all(|s| s.source == Source::Spelled))
            .expect("spelled candidate")
            .text;
        assert!(e.dict.lookup(&spelled).is_none());
        assert_eq!(
            e.set_custom_words(&format!("# mine\n{spelled}\n\nnot-burmese\n")),
            1
        );
        assert_eq!(top(&e, "zoat"), spelled);
        e.reset_learning();
        assert_eq!(top(&e, "zoat"), spelled, "custom words survive a reset");
        e.set_custom_words("");
        assert!(
            e.dict.lookup(&spelled).is_none(),
            "removed from the list: gone"
        );
        // A dictionary word on the list gets common-word rank, and back after.
        let rare = e.convert("thar", 9)[4].text.clone();
        let before = e.dict.word(e.dict.lookup(&rare).unwrap()).freq;
        e.set_custom_words(&rare);
        e.set_custom_words("");
        assert_eq!(e.dict.word(e.dict.lookup(&rare).unwrap()).freq, before);
    }

    #[test]
    fn per_app_memory_keeps_each_apps_choice() {
        let mut e = Engine::new();
        let cands = e.convert("thar", 9);
        let (x, y) = (cands[2].clone(), cands[3].clone());
        let chat = Context {
            words: &[],
            app: Some("chat"),
        };
        let code = Context {
            words: &[],
            app: Some("code"),
        };
        e.learn_with(&chat, "thar", &x);
        e.learn_with(&code, "thar", &y);
        assert_eq!(e.convert_with(&chat, "thar", 9)[0].text, x.text);
        assert_eq!(e.convert_with(&code, "thar", 9)[0].text, y.text);
        assert_eq!(top(&e, "thar"), y.text, "without an app: the latest choice");
    }

    #[test]
    fn learned_data_survives_save_and_load() {
        let mut e = Engine::new();
        let x = e.convert("thar", 9)[2].clone();
        let app = Context {
            words: &[],
            app: Some("chat"),
        };
        e.learn_with(&app, "thar", &x);
        e.learn("kalaythar", &word_candidate(&["ကလေး", &x.text]));
        let words = ["ကလေး".to_string(), "ရဲ့".to_string()];
        e.learn_with(
            &Context {
                words: &words,
                app: None,
            },
            "thar",
            &x,
        );
        let saved = e.user_data();
        for prefix in ["~~", "~", "@chat\t", ">"] {
            assert!(
                saved.lines().any(|l| l.starts_with(prefix)),
                "{prefix} in\n{saved}"
            );
        }
        let mut f = Engine::new();
        f.set_hour(e.now);
        f.load_user_data(&saved);
        let lines = |s: &str| {
            let mut v: Vec<String> = s.lines().map(str::to_string).collect();
            v.sort();
            v
        };
        assert_eq!(lines(&f.user_data()), lines(&saved));
        // Loading the same data again (an import) adds it up.
        f.load_user_data(&saved);
        assert!(f.user[&x.text].count > e.user[&x.text].count * 1.9);
    }

    #[test]
    fn old_user_files_still_load() {
        let mut e = Engine::new();
        e.load_user_data("ထမင်း\t4\nnot a number\n>\tbroken\n");
        let now = e.now;
        assert!(e.user_data().contains(&format!("\nထမင်း\t4\t{now}\n")));
    }

    #[test]
    fn forgetting_a_learned_word_removes_it() {
        let mut e = Engine::new();
        let spelled = e
            .convert("zoat", 27)
            .into_iter()
            .find(|c| c.segments.iter().all(|s| s.source == Source::Spelled))
            .expect("spelled candidate");
        e.learn("zoat", &spelled);
        assert!(e.dictionary().lookup(&spelled.text).is_some());
        e.forget(&spelled.text);
        assert!(e.dictionary().lookup(&spelled.text).is_none());
        assert_eq!(e.user_data(), "");
        // It can still be spelled out, just not as a learned word.
        assert!(e
            .convert("zoat", 27)
            .iter()
            .any(|c| c.text == spelled.text && c.segments[0].source == Source::Spelled));
    }

    #[test]
    fn forgetting_a_dictionary_word_restores_its_rank() {
        let mut e = Engine::new();
        let before: Vec<String> = e.convert("thar", 9).into_iter().map(|c| c.text).collect();
        let third = e.convert("thar", 9)[2].clone();
        e.learn("thar", &third);
        assert_eq!(top(&e, "thar"), third.text);
        e.forget(&third.text);
        let after: Vec<String> = e.convert("thar", 9).into_iter().map(|c| c.text).collect();
        assert_eq!(after, before);
        assert!(
            e.dictionary().lookup(&third.text).is_some(),
            "base words stay"
        );
        assert_eq!(e.user_data(), "");
    }
}
