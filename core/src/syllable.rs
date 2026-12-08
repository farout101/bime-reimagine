//! Syllable parsing in both directions:
//! romanized input → candidate phonetic syllables, and Burmese text → phonetic syllables.

use crate::phonology::{make_key, tables, SylKey, CREAKY, HIGH, RHYMES};

/// Extra cost for a vowel-initial syllable glued to the previous one ("kaa" → "ka"+"a").
const VOWEL_INITIAL_PENALTY: f32 = 2.0;

/// One way to read a slice of romanized input as a syllable.
#[derive(Clone, Debug)]
pub struct RSyl {
    /// Index just past the syllable (including any tone mark).
    pub end: usize,
    pub key: SylKey,
    /// Tone explicitly typed with `.` (creaky) or `:` (high); `None` = unspecified.
    pub tone: Option<u8>,
    pub penalty: f32,
    /// Tone guesses, best first, for spelling out an unmarked syllable.
    pub tone_pref: &'static [u8],
}

/// Characters that separate syllables without producing output.
pub fn is_separator(c: char) -> bool {
    matches!(c, ' ' | '\'' | '-' | '_')
}

fn starts_with(input: &[char], at: usize, pat: &[char]) -> bool {
    input.len() >= at + pat.len() && input[at..at + pat.len()] == *pat
}

/// Every complete syllable reading that starts at `i`.
pub fn parse_at(input: &[char], i: usize) -> Vec<RSyl> {
    let t = tables();
    let mut out: Vec<RSyl> = Vec::new();
    for o in &t.onset_roman {
        if !starts_with(input, i, &o.roman) {
            continue;
        }
        let j = i + o.roman.len();
        let mut starts = vec![(j, false)];
        if t.onset_takes_w(o.onset) && input.get(j) == Some(&'w') {
            starts.push((j + 1, true));
        }
        for (k, w) in starts {
            for r in &t.rhyme_roman {
                // "un" is w + an. Typed after a w ("kwun") or after ဝ ("wun")
                // it adds nothing more; after a vowel it gives အွ (onlaing → အွန်လိုင်း).
                let adds_w = r.adds_w && !t.is_w_onset(o.onset);
                if !starts_with(input, k, &r.roman) {
                    continue;
                }
                // "r"/"rr" alone are vowel spellings only after a consonant ("mhr");
                // a bare "r" is never အာ.
                if o.onset == t.vowel_onset && r.roman[0] == 'r' {
                    continue;
                }
                let mut end = k + r.roman.len();
                let mut tone = match input.get(end) {
                    Some('.') => Some(CREAKY),
                    Some(':') => Some(HIGH),
                    _ => None,
                };
                if tone.is_some() {
                    end += 1;
                }
                if RHYMES[r.rhyme as usize].1 {
                    tone = None; // stop finals have no tone contrast; the mark is just swallowed
                }
                let mut penalty = o.penalty + r.penalty;
                if o.onset == t.vowel_onset && i > 0 && !is_separator(input[i - 1]) {
                    penalty += VOWEL_INITIAL_PENALTY;
                }
                let key = make_key(o.onset, w || adds_w, r.rhyme);
                match out
                    .iter_mut()
                    .find(|s| s.end == end && s.key == key && s.tone == tone)
                {
                    Some(prev) if prev.penalty <= penalty => {}
                    Some(prev) => {
                        prev.penalty = penalty;
                        prev.tone_pref = r.tone_pref;
                    }
                    None => out.push(RSyl {
                        end,
                        key,
                        tone,
                        penalty,
                        tone_pref: r.tone_pref,
                    }),
                }
            }
        }
    }
    out
}

/// Readings of an *unfinished* last syllable (`input[i..]` runs to the end of input),
/// as ranges `[lo, hi)` of syllable keys it could grow into, with a penalty.
/// Used for predictive completion while the user is still typing.
pub fn partial_at(input: &[char], i: usize) -> Vec<(SylKey, SylKey, f32)> {
    let t = tables();
    let n = input.len();
    let mut out = Vec::new();
    for o in &t.onset_roman {
        if o.onset == t.vowel_onset || !starts_with(input, i, &o.roman) {
            continue;
        }
        let j = i + o.roman.len();
        let base = (o.onset as u16) << 8;
        if j == n {
            // Only the onset so far: any rhyme.
            out.push((base, base + 0x100, o.penalty + 0.5));
            continue;
        }
        let (k, w) = if t.onset_takes_w(o.onset) && input[j] == 'w' {
            (j + 1, true)
        } else {
            (j, false)
        };
        if k == n {
            out.push((base | 0x80, base + 0x100, o.penalty + 0.5));
            continue;
        }
        // Part of a rhyme typed: every rhyme whose romanization continues it.
        let typed = &input[k..];
        for r in &t.rhyme_roman {
            if r.roman.len() > typed.len() && r.roman.starts_with(typed) {
                let key = make_key(o.onset, w || (r.adds_w && !t.is_w_onset(o.onset)), r.rhyme);
                if !out.iter().any(|(lo, _, _)| *lo == key) {
                    out.push((key, key + 1, o.penalty + r.penalty));
                }
            }
        }
    }
    out
}

/// True if `s` looks like standard Unicode Burmese rather than Zawgyi.
/// Zawgyi stores some signs in visual order (ေ / ြ before the consonant) and
/// uses code points outside the Burmese-language range for stacked/variant glyphs.
pub fn is_unicode_burmese(s: &str) -> bool {
    let chars: Vec<char> = s.chars().collect();
    let pre_base = |c: char| matches!(c, '\u{1031}' | '\u{103C}' | '\u{103B}');
    let is_letter = |c: char| ('\u{1000}'..='\u{102A}').contains(&c) || c == '\u{103F}';
    if chars
        .iter()
        .any(|&c| ('\u{1050}'..='\u{109F}').contains(&c))
    {
        return false;
    }
    // A pre-base sign must follow a consonant (or a medial / another sign), never start a syllable.
    let is_sign = |c: char| ('\u{102B}'..='\u{103E}').contains(&c);
    chars.iter().enumerate().all(|(i, &c)| {
        !pre_base(c) || (i > 0 && (is_letter(chars[i - 1]) || is_sign(chars[i - 1])))
    })
}

/// Canonicalise Burmese text so stacked consonants read as final + onset.
pub fn normalize_burmese(s: &str) -> String {
    let chars: Vec<char> = s
        .replace("\u{1004}\u{103A}\u{1039}", "\u{1004}\u{103A}") // kinzi
        .replace("\u{103A}\u{1037}", "\u{1037}\u{103A}") // dot-below before asat
        .replace("\u{1025}\u{102E}", "\u{1026}") // ဥ + ီ = ဦ
        .replace('ဿ', "သ်သ")
        .chars()
        .map(|c| if c == '\u{1039}' { '\u{103A}' } else { c }) // virama stacking
        .filter(|c| !c.is_whitespace() && *c != '\u{200B}' && *c != '\u{200C}')
        .collect();
    let is_consonant = |c: char| ('\u{1000}'..='\u{1021}').contains(&c);
    // A vowel sign or medial straight after a final (ကျွန်ုပ်, ယောက်ျား) belongs
    // to a new syllable that reuses the final consonant as its onset.
    let attaches =
        |c: char| ('\u{102B}'..='\u{1032}').contains(&c) || ('\u{103B}'..='\u{103E}').contains(&c);
    let mut out = String::with_capacity(s.len() + 4);
    for (i, &c) in chars.iter().enumerate() {
        out.push(c);
        if c == '\u{103A}'
            && i > 0
            && is_consonant(chars[i - 1])
            && chars.get(i + 1).is_some_and(|&n| attaches(n))
        {
            out.push(chars[i - 1]);
        }
    }
    out
}

/// Split a Burmese word into syllables and give each one's possible phonetic readings.
/// Returns `None` if some part of the word can't be read.
pub fn syllabify(word: &str) -> Option<Vec<Vec<(SylKey, u8)>>> {
    let t = tables();
    let chars: Vec<char> = normalize_burmese(word).chars().collect();
    let n = chars.len();
    if n == 0 {
        return None;
    }
    // Segmentation with the fewest silent finals, then the fewest syllables:
    // best[i] = ((silent, syllables), previous boundary, was it a silent final).
    type Step = ((usize, usize), usize, bool);
    let mut best: Vec<Option<Step>> = vec![None; n + 1];
    best[0] = Some(((0, 0), 0, false));
    let better = |cur: &Option<Step>, score: (usize, usize)| cur.is_none_or(|(s, _, _)| score < s);
    for i in 0..n {
        let Some(((silent, count), _, _)) = best[i] else {
            continue;
        };
        for len in 1..=t.max_spelling_chars.min(n - i) {
            let s: String = chars[i..i + len].iter().collect();
            let score = (silent, count + 1);
            if t.reverse.contains_key(&s) && better(&best[i + len], score) {
                best[i + len] = Some((score, i, false));
            }
        }
        // A silent extra final after a complete syllable, as in loanwords and
        // Pali spellings: ဆဲလ် (cell), ဗိုင်းရပ်စ်, ပလ္လင်, မက်ဆေ့ချ်. It is
        // not pronounced, so it adds no syllable; used only when needed.
        if i > 0 {
            if let Some(len) = silent_final(&chars[i..]) {
                let score = (silent + 1, count);
                if better(&best[i + len], score) {
                    best[i + len] = Some((score, i, true));
                }
            }
        }
    }
    best[n]?;
    let mut spans = Vec::new();
    let mut end = n;
    while end > 0 {
        let (_, start, silent) = best[end]?;
        if !silent {
            spans.push((start, end));
        }
        end = start;
    }
    if spans.is_empty() {
        return None;
    }
    spans.reverse();
    Some(
        spans
            .into_iter()
            .map(|(a, b)| t.reverse[&chars[a..b].iter().collect::<String>()].clone())
            .collect(),
    )
}

/// Length of a killed consonant at the start of `chars` (a consonant, any
/// medials, then ် with an optional dot below and visarga), or `None`.
fn silent_final(chars: &[char]) -> Option<usize> {
    let is_consonant = |c: char| ('\u{1000}'..='\u{1021}').contains(&c);
    let is_medial = |c: char| ('\u{103B}'..='\u{103E}').contains(&c);
    if !chars.first().is_some_and(|&c| is_consonant(c)) {
        return None;
    }
    let mut i = 1;
    while chars.get(i).is_some_and(|&c| is_medial(c)) {
        i += 1;
    }
    // ် with a dot below before or after it, then perhaps a visarga (ပိုစ့်, ပအိုဝ်း).
    if chars.get(i) == Some(&'\u{1037}') {
        i += 1;
    }
    if chars.get(i) != Some(&'\u{103A}') {
        return None;
    }
    i += 1;
    if chars.get(i) == Some(&'\u{1037}') {
        i += 1;
    }
    if chars.get(i) == Some(&'\u{1038}') {
        i += 1;
    }
    Some(i)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn silent_finals_only_when_needed() {
        let keys = |w: &str| syllabify(w).map(|v| v.len());
        // Loanwords and Pali spellings: the extra final is silent.
        assert_eq!(keys("ဆဲလ်"), Some(1));
        assert_eq!(keys("ဗိုင်းရပ်စ်"), Some(2));
        assert_eq!(keys("ပို့စ်"), Some(1));
        assert_eq!(keys("ပလ္လင်"), Some(2));
        assert_eq!(keys("အွန်လိုင်း"), Some(2));
        // A real final is never treated as silent: ဂုဏ် is one syllable "goun".
        let goun = syllabify("ဂုဏ်").unwrap();
        let oun = syllabify("ဂုန်").unwrap();
        assert_eq!(goun, oun);
        // Junk is still rejected.
        assert_eq!(keys("ခ်ခ်"), None);
    }

    #[test]
    fn detects_zawgyi() {
        assert!(is_unicode_burmese("ကျေးဇူးတင်ပါတယ်"));
        assert!(is_unicode_burmese("မင်္ဂလာပါ"));
        assert!(!is_unicode_burmese("ေက်းဇူး")); // Zawgyi: ေ first, ျ as U+103A-style glyph order
        assert!(!is_unicode_burmese("ျမန္မာ")); // Zawgyi "Myanmar"
        assert!(!is_unicode_burmese("မ\u{1060}")); // Zawgyi stacked glyph code point
    }

    #[test]
    fn syllabifies_kinzi_and_stacks() {
        assert_eq!(syllabify("မင်္ဂလာပါ").unwrap().len(), 4);
        assert_eq!(syllabify("မန္တလေး").unwrap().len(), 3);
        assert_eq!(syllabify("ကျွန်တော်").unwrap().len(), 2);
    }

    #[test]
    fn syllabifies_pali_finals_and_variants() {
        for (word, n) in [
            ("ကိစ္စ", 2),
            ("ဗုဒ္ဓ", 2),
            ("ဒုက္ခ", 2),
            ("ခေတ်", 1),
            ("ဓာတ်ပုံ", 2),
            ("ဉာဏ်", 1),
            ("ဘဏ်", 1),
            ("သူ့", 1),
            ("ငါ့", 1),
            ("ကိုယ်", 1),
            ("ကိုယ့်", 1),
            ("မယ့်", 1),
            ("ငြိမ်းချမ်း", 2),
            ("ကျွန်ုပ်", 2),
            ("ယောက်ျား", 2),
            ("ပြဿနာ", 3),
            ("အန္တရာယ်", 3),
            ("ဥက္ကဋ္ဌ", 3),
            ("လှူဒါန်း", 2),
            ("ဂြိုဟ်", 1),
        ] {
            assert_eq!(syllabify(word).map(|s| s.len()), Some(n), "{word}");
        }
    }

    #[test]
    fn romaji_and_burmese_meet_at_same_key() {
        let input: Vec<char> = "kyay".chars().collect();
        let from_roman: Vec<SylKey> = parse_at(&input, 0)
            .into_iter()
            .filter(|s| s.end == 4)
            .map(|s| s.key)
            .collect();
        let from_burmese = &syllabify("ကျေး").unwrap()[0];
        assert!(from_burmese.iter().any(|(k, _)| from_roman.contains(k)));
    }
}
