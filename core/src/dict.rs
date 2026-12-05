//! Dictionary indexed by phonetic syllable keys.

use std::collections::{BTreeMap, HashMap};
use std::ops::Bound;

use crate::phonology::SylKey;
use crate::syllable::{is_unicode_burmese, syllabify};

/// The built-in word list (`word<TAB>frequency`).
pub const BUILTIN_TSV: &str = include_str!("../data/base.tsv");

/// Cap on reading combinations for words with ambiguous spellings (e.g. ည်).
const MAX_KEYS_PER_WORD: usize = 32;

#[derive(Clone, Debug)]
pub struct Word {
    pub text: String,
    pub freq: f64,
}

#[derive(Clone, Debug)]
pub struct Entry {
    pub word: u32,
    /// Tone of each syllable (0 for stop finals).
    pub tones: Vec<u8>,
}

#[derive(Debug, Default)]
pub struct LoadStats {
    pub added: usize,
    /// Words whose spelling couldn't be split into known syllables.
    pub unparsed: Vec<String>,
}

#[derive(Default)]
pub struct Dictionary {
    words: Vec<Word>,
    by_text: HashMap<String, u32>,
    index: BTreeMap<Vec<SylKey>, Vec<Entry>>,
    total: f64,
}

impl Dictionary {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn builtin() -> Self {
        let mut d = Self::new();
        d.load_tsv(BUILTIN_TSV);
        d
    }

    /// Load `word<TAB>frequency` lines. Blank lines and `#` comments are ignored;
    /// a missing frequency counts as 1.
    pub fn load_tsv(&mut self, src: &str) -> LoadStats {
        let mut stats = LoadStats::default();
        for line in src.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let mut cols = line.split('\t');
            let word = cols.next().unwrap_or("").trim();
            let freq = cols
                .next()
                .and_then(|f| f.trim().parse().ok())
                .unwrap_or(1.0);
            if self.add_word(word, freq) {
                stats.added += 1;
            } else {
                stats.unparsed.push(word.to_string());
            }
        }
        stats
    }

    /// Add a word (or raise its frequency if present). Returns false if it can't be parsed.
    pub fn add_word(&mut self, text: &str, freq: f64) -> bool {
        if let Some(&id) = self.by_text.get(text) {
            self.words[id as usize].freq += freq;
            self.total += freq;
            return true;
        }
        if !is_unicode_burmese(text) {
            return false; // never let Zawgyi-encoded words into the output
        }
        let Some(syllables) = syllabify(text) else {
            return false;
        };
        let id = self.words.len() as u32;
        for (keys, tones) in expand(&syllables) {
            self.index
                .entry(keys)
                .or_default()
                .push(Entry { word: id, tones });
        }
        self.words.push(Word {
            text: text.to_string(),
            freq,
        });
        self.by_text.insert(text.to_string(), id);
        self.total += freq;
        true
    }

    /// Remove a word: it is no longer found by any reading. Returns false if absent.
    pub fn remove(&mut self, text: &str) -> bool {
        let Some(id) = self.by_text.remove(text) else {
            return false;
        };
        let word = &mut self.words[id as usize];
        self.total -= word.freq;
        word.freq = 0.0;
        self.index.retain(|_, entries| {
            entries.retain(|e| e.word != id);
            !entries.is_empty()
        });
        true
    }

    pub fn len(&self) -> usize {
        self.words.len()
    }

    pub fn is_empty(&self) -> bool {
        self.words.is_empty()
    }

    pub fn word(&self, id: u32) -> &Word {
        &self.words[id as usize]
    }

    pub fn lookup(&self, text: &str) -> Option<u32> {
        self.by_text.get(text).copied()
    }

    pub fn total_freq(&self) -> f64 {
        self.total.max(1.0)
    }

    pub fn get(&self, key: &[SylKey]) -> Option<&[Entry]> {
        self.index.get(key).map(Vec::as_slice)
    }

    /// Whether any indexed key starts with `prefix`.
    pub fn has_prefix(&self, prefix: &[SylKey]) -> bool {
        self.index
            .range::<[SylKey], _>((Bound::Included(prefix), Bound::Unbounded))
            .next()
            .is_some_and(|(k, _)| k.starts_with(prefix))
    }

    /// Keys strictly longer than `prefix` that extend it. With `next = Some((lo, hi))`
    /// the following syllable must lie in `[lo, hi)`. At most `limit` keys are visited.
    pub fn completions(
        &self,
        prefix: &[SylKey],
        next: Option<(SylKey, SylKey)>,
        limit: usize,
    ) -> Vec<(&[SylKey], &[Entry])> {
        let mut lower = prefix.to_vec();
        if let Some((lo, _)) = next {
            lower.push(lo);
        }
        self.index
            .range::<[SylKey], _>((Bound::Included(lower.as_slice()), Bound::Unbounded))
            .take_while(|(k, _)| {
                k.starts_with(prefix)
                    && match next {
                        Some((_, hi)) => k.len() > prefix.len() && k[prefix.len()] < hi,
                        None => true,
                    }
            })
            .filter(|(k, _)| k.len() > prefix.len())
            .take(limit)
            .map(|(k, v)| (k.as_slice(), v.as_slice()))
            .collect()
    }
}

/// Cartesian product of per-syllable readings.
fn expand(syllables: &[Vec<(SylKey, u8)>]) -> Vec<(Vec<SylKey>, Vec<u8>)> {
    let mut acc: Vec<(Vec<SylKey>, Vec<u8>)> = vec![(Vec::new(), Vec::new())];
    for options in syllables {
        let mut next = Vec::new();
        for (keys, tones) in &acc {
            for &(k, t) in options {
                if next.len() >= MAX_KEYS_PER_WORD {
                    break;
                }
                let mut keys = keys.clone();
                let mut tones = tones.clone();
                keys.push(k);
                tones.push(t);
                next.push((keys, tones));
            }
        }
        acc = next;
    }
    acc
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builtin_dictionary_parses() {
        let mut d = Dictionary::new();
        let stats = d.load_tsv(BUILTIN_TSV);
        assert!(
            stats.unparsed.is_empty(),
            "unparsed words: {:?}",
            stats.unparsed
        );
        assert!(d.len() > 200);
    }
}
