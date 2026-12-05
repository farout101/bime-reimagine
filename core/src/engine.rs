//! Conversion engine: romanized text → ranked Burmese candidates.
//!
//! The input is read as a lattice of possible syllables. Paths through it are
//! scored with dictionary words (cost = −log frequency, minus a learned user bonus),
//! predictive completions, and rule-based spelling for unknown syllables.
//! A beam search keeps the best paths.

use std::collections::HashMap;

use crate::dict::Dictionary;
use crate::phonology::{spellings, SylKey, CHECKED};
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
}

pub struct Engine {
    dict: Dictionary,
    user: HashMap<String, u32>,
    pub options: Options,
}

impl Default for Engine {
    fn default() -> Self {
        Self::new()
    }
}

impl Engine {
    /// Engine with the built-in dictionary.
    pub fn new() -> Self {
        Self::with_dictionary(Dictionary::builtin())
    }

    pub fn with_dictionary(dict: Dictionary) -> Self {
        Engine {
            dict,
            user: HashMap::new(),
            options: Options::default(),
        }
    }

    pub fn dictionary(&self) -> &Dictionary {
        &self.dict
    }

    pub fn dictionary_mut(&mut self) -> &mut Dictionary {
        &mut self.dict
    }

    /// Load learned data (`word<TAB>count` lines).
    pub fn load_user_data(&mut self, src: &str) {
        for line in src.lines() {
            let mut cols = line.split('\t');
            let (Some(word), Some(count)) = (cols.next(), cols.next()) else {
                continue;
            };
            let Ok(count) = count.trim().parse::<u32>() else {
                continue;
            };
            if self.dict.lookup(word).is_some() || self.dict.add_word(word, 1.0) {
                *self.user.entry(word.to_string()).or_default() += count;
            }
        }
    }

    /// Serialise learned data for [`Engine::load_user_data`].
    pub fn user_data(&self) -> String {
        let mut rows: Vec<_> = self.user.iter().collect();
        rows.sort_by(|a, b| b.1.cmp(a.1).then(a.0.cmp(b.0)));
        rows.into_iter()
            .map(|(w, c)| format!("{w}\t{c}\n"))
            .collect()
    }

    /// Record that the user chose `cand`, so it ranks higher next time.
    /// Multi-word choices are also remembered as a phrase.
    pub fn learn(&mut self, cand: &Candidate) {
        let segs: Vec<&Segment> = cand
            .segments
            .iter()
            .filter(|s| !s.text.is_empty())
            .collect();
        if segs.is_empty() || segs.iter().any(|s| s.source == Source::Raw) {
            return;
        }
        for s in &segs {
            if s.source == Source::Spelled {
                self.dict.add_word(&s.text, 1.0);
            }
            *self.user.entry(s.text.clone()).or_default() += 1;
        }
        if segs.len() > 1 && self.dict.add_word(&cand.text, 1.0) {
            *self.user.entry(cand.text.clone()).or_default() += 1;
        }
    }

    /// Convert romanized `input` into up to `limit` Burmese candidates, best first.
    pub fn convert(&self, input: &str, limit: usize) -> Vec<Candidate> {
        let chars: Vec<char> = input.chars().flat_map(char::to_lowercase).collect();
        let n = chars.len();
        if n == 0 || limit == 0 {
            return Vec::new();
        }
        let width = self.options.beam_width.max(limit);
        let syls: Vec<Vec<RSyl>> = (0..n).map(|i| syllable::parse_at(&chars, i)).collect();

        let mut beams: Vec<Vec<Path>> = vec![Vec::new(); n + 1];
        beams[0].push(Path {
            cost: 0.0,
            text: String::new(),
            segments: Vec::new(),
        });
        for pos in 0..n {
            if beams[pos].is_empty() {
                continue;
            }
            let edges = self.edges_from(&chars, &syls, pos);
            let current = std::mem::take(&mut beams[pos]);
            for path in &current {
                for e in &edges {
                    let mut next = path.clone();
                    next.cost += e.cost;
                    if !e.text.is_empty() {
                        next.text.push_str(&e.text);
                        next.segments.push(Segment {
                            text: e.text.clone(),
                            start: pos,
                            end: e.end,
                            source: e.source,
                        });
                    }
                    push_beam(&mut beams[e.end], next, width);
                }
            }
        }

        beams[n]
            .drain(..)
            .take(limit)
            .map(|p| Candidate {
                text: p.text,
                segments: p.segments,
                cost: p.cost,
            })
            .collect()
    }

    fn user_bonus(&self, text: &str) -> f32 {
        self.user
            .get(text)
            .map_or(0.0, |&c| USER_WEIGHT * (1.0 + c as f32).ln())
    }

    fn word_cost(&self, id: u32) -> f32 {
        let w = self.dict.word(id);
        -((w.freq / self.dict.total_freq()).ln() as f32) + WORD_BASE - self.user_bonus(&w.text)
    }

    fn edges_from(&self, chars: &[char], syls: &[Vec<RSyl>], pos: usize) -> Vec<Edge> {
        let c = chars[pos];
        if is_separator(c) {
            return vec![Edge {
                end: pos + 1,
                text: String::new(),
                cost: 0.0,
                source: Source::Raw,
            }];
        }
        let mut out = Vec::new();
        let mut key = Vec::new();
        let mut tones = Vec::new();
        self.dictionary_edges(chars, syls, pos, pos, &mut key, &mut tones, 0.0, &mut out);

        for s in &syls[pos] {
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

        out.push(Edge {
            end: pos + 1,
            text: c.to_string(),
            cost: RAW_COST,
            source: Source::Raw,
        });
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
        key: &mut Vec<SylKey>,
        tones: &mut Vec<Option<u8>>,
        penalty: f32,
        out: &mut Vec<Edge>,
    ) {
        let n = chars.len();
        if pos >= n || key.len() >= MAX_WORD_SYLLABLES {
            return;
        }
        if pos != start && is_separator(chars[pos]) {
            // Let a word span typed spaces: "kyay zu" → ကျေးဇူး.
            return self.dictionary_edges(chars, syls, start, pos + 1, key, tones, penalty, out);
        }
        for s in &syls[pos] {
            key.push(s.key);
            tones.push(s.tone);
            if self.dict.has_prefix(key) {
                let p = penalty + s.penalty;
                if let Some(entries) = self.dict.get(key) {
                    for e in entries.iter().filter(|e| tones_match(tones, &e.tones)) {
                        out.push(Edge {
                            end: s.end,
                            text: self.dict.word(e.word).text.clone(),
                            cost: self.word_cost(e.word) + p,
                            source: Source::Dictionary,
                        });
                    }
                }
                if self.options.prediction && s.end == n {
                    self.completions(key, tones, None, p, n, out);
                }
                self.dictionary_edges(chars, syls, start, s.end, key, tones, p, out);
            }
            key.pop();
            tones.pop();
        }
        if self.options.prediction {
            for (lo, hi, pp) in syllable::partial_at(chars, pos) {
                let extra = if key.is_empty() {
                    PREDICT_FROM_NOTHING
                } else {
                    0.0
                };
                self.completions(key, tones, Some((lo, hi)), penalty + pp + extra, n, out);
            }
        }
    }

    fn completions(
        &self,
        key: &[SylKey],
        tones: &[Option<u8>],
        next: Option<(SylKey, SylKey)>,
        penalty: f32,
        end: usize,
        out: &mut Vec<Edge>,
    ) {
        let mut found: Vec<(f32, u32)> = Vec::new();
        for (k, entries) in self.dict.completions(key, next, COMPLETION_SCAN) {
            let extra = (k.len() - key.len()) as f32;
            for e in entries.iter().filter(|e| tones_match(tones, &e.tones)) {
                let cost =
                    self.word_cost(e.word) + PREDICT_BASE + PREDICT_PER_SYLLABLE * extra + penalty;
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

/// Typed tones must agree with the word's tones where the user specified them.
fn tones_match(typed: &[Option<u8>], word: &[u8]) -> bool {
    typed
        .iter()
        .zip(word)
        .all(|(t, w)| t.is_none_or(|t| t == *w || *w == CHECKED))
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
            e.learn(&second);
        }
        assert_eq!(top(&e, "thar"), second.text);
        let mut fresh = Engine::new();
        fresh.load_user_data(&e.user_data());
        assert_eq!(top(&fresh, "thar"), second.text);
    }
}
