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

use crate::bigram::Bigrams;
use crate::dict::{Dictionary, Tones};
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
}

/// The search state of the previous conversion, reused by the next one.
struct Lattice {
    chars: Vec<char>,
    prev: Option<u32>,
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

pub struct Engine {
    dict: Dictionary,
    bigrams: Arc<Bigrams>,
    user: HashMap<String, u32>,
    /// Normalised input → last candidate chosen for it.
    readings: HashMap<String, Reading>,
    /// Words that exist only because the user taught them (not in the base dictionary).
    learned: HashSet<String>,
    seq: u64,
    pub options: Options,
    /// Previous conversion's search state (`None` after anything that changes costs).
    lattice: Mutex<Option<Lattice>>,
}

impl Default for Engine {
    fn default() -> Self {
        Self::new()
    }
}

impl Engine {
    /// Engine with the built-in dictionary.
    pub fn new() -> Self {
        let dict = Dictionary::builtin();
        Engine {
            bigrams: Bigrams::builtin(&dict),
            ..Self::with_dictionary(dict)
        }
    }

    /// Engine over `dict`, without word-pair statistics.
    pub fn with_dictionary(dict: Dictionary) -> Self {
        Engine {
            dict,
            bigrams: Arc::default(),
            user: HashMap::new(),
            readings: HashMap::new(),
            learned: HashSet::new(),
            seq: 0,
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

    /// Load learned data: `word<TAB>count` lines, plus `>input<TAB>word` lines
    /// for the reading memory (oldest first). Unknown lines are skipped, so
    /// older versions can still read files written by newer ones.
    pub fn load_user_data(&mut self, src: &str) {
        self.invalidate();
        for line in src.lines() {
            if let Some(rest) = line.strip_prefix('>') {
                if let Some((input, text)) = rest.split_once('\t') {
                    let text = text.trim_end_matches('\r');
                    if is_learnable(text) {
                        self.remember(input, text);
                    }
                }
                continue;
            }
            let mut cols = line.split('\t');
            let (Some(word), Some(count)) = (cols.next(), cols.next()) else {
                continue;
            };
            let Ok(count) = count.trim().parse::<u32>() else {
                continue;
            };
            if self.dict.lookup(word).is_some() || self.add_learned_word(word) {
                *self.user.entry(word.to_string()).or_default() += count;
            }
        }
    }

    /// Serialise learned data for [`Engine::load_user_data`].
    pub fn user_data(&self) -> String {
        let mut rows: Vec<_> = self.user.iter().collect();
        rows.sort_by(|a, b| b.1.cmp(a.1).then(a.0.cmp(b.0)));
        let mut out: String = rows
            .into_iter()
            .map(|(w, c)| format!("{w}\t{c}\n"))
            .collect();
        let mut readings: Vec<_> = self.readings.iter().collect();
        readings.sort_by_key(|(_, r)| std::cmp::Reverse(r.seq));
        readings.truncate(MAX_READINGS);
        for (input, r) in readings.into_iter().rev() {
            out.push_str(&format!(">{input}\t{}\n", r.text));
        }
        out
    }

    fn remember(&mut self, input: &str, text: &str) {
        let key = reading_key(input);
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

    /// Record that the user chose `cand` for `input`: it comes first the next
    /// time `input` is typed, and its words rank higher everywhere.
    /// Multi-word choices are also remembered as a phrase.
    pub fn learn(&mut self, input: &str, cand: &Candidate) {
        self.invalidate();
        let segs: Vec<&Segment> = cand
            .segments
            .iter()
            .filter(|s| !s.text.is_empty())
            .collect();
        if segs.is_empty() || segs.iter().any(|s| s.source == Source::Raw) {
            return;
        }
        for s in &segs {
            if s.source == Source::Spelled && self.dict.lookup(&s.text).is_none() {
                self.add_learned_word(&s.text);
            }
            *self.user.entry(s.text.clone()).or_default() += 1;
        }
        if segs.len() > 1
            && (self.dict.lookup(&cand.text).is_some() || self.add_learned_word(&cand.text))
        {
            *self.user.entry(cand.text.clone()).or_default() += 1;
        }
        self.remember(input, &cand.text);
    }

    /// Undo learning of `text` (the user deleted it from the candidate list):
    /// a word the user taught is removed entirely, a dictionary word drops
    /// back to its normal rank, and no input remembers it as its choice.
    pub fn forget(&mut self, text: &str) {
        self.invalidate();
        self.user.remove(text);
        if self.learned.remove(text) {
            self.dict.remove(text);
        }
        self.readings.retain(|_, r| r.text != text);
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
        self.convert_after(None, input, limit)
    }

    /// Like [`Engine::convert`], with `prev` (the word just before the
    /// input, e.g. the last one committed) used to rank what usually follows it.
    pub fn convert_after(&self, prev: Option<&str>, input: &str, limit: usize) -> Vec<Candidate> {
        let chars: Vec<char> = input.chars().flat_map(char::to_lowercase).collect();
        let n = chars.len();
        if n == 0 || limit == 0 {
            return Vec::new();
        }
        let width = self.options.beam_width.max(limit);
        let prev_id = prev.and_then(|w| self.dict.lookup(w));

        // Reuse the previous search up to the first changed letter.
        let mut cache = self.lattice.try_lock().ok();
        let reused = cache.as_mut().and_then(|c| c.take()).filter(|l| {
            l.prev == prev_id && l.width == width && l.prediction == self.options.prediction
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
                        next.last = match e.source {
                            Source::Dictionary | Source::Prediction => self.dict.lookup(&e.text),
                            Source::Spelled | Source::Raw => None,
                        };
                        if let (Some(a), Some(b)) = (path.last, next.last) {
                            next.cost -= BIGRAM_WEIGHT * self.bigrams.score(a, b);
                        }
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

        // Reading memory: what the user picked last time for this exact input goes first.
        if let Some(r) = self.readings.get(&reading_key(input)) {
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

    fn user_bonus(&self, text: &str) -> f32 {
        self.user
            .get(text)
            .map_or(0.0, |&c| USER_WEIGHT * (1.0 + c as f32).ln())
    }

    fn word_cost(&self, id: u32) -> f32 {
        let w = self.dict.word(id);
        let base = -((w.freq / self.dict.total_freq()).ln() as f32) + WORD_BASE;
        if self.user.get(&w.text).is_some_and(|&c| c > 0) {
            base.min(LEARNED_BASE) - self.user_bonus(&w.text)
        } else {
            base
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
            for (lo, hi, pp) in syllable::partial_at(chars, pos) {
                let extra = if walk.key.is_empty() {
                    PREDICT_FROM_NOTHING
                } else {
                    0.0
                };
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

    #[test]
    fn old_user_files_still_load() {
        let mut e = Engine::new();
        e.load_user_data("ထမင်း\t4\nnot a number\n>\tbroken\n");
        assert!(e.user_data().starts_with("ထမင်း\t4\n"));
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
