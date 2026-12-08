//! Phonological tables for Burmese.
//!
//! A Burmese syllable is modelled as **onset** (+ optional medial *w*) + **rhyme** + **tone**.
//! The same tables drive both directions:
//!
//! * romanized input  → phonetic syllable keys (what the user typed)
//! * Burmese spelling → phonetic syllable keys (indexing the dictionary)
//!
//! Because both sides meet at the phonetic key, a dictionary only needs plain Burmese
//! words. All the romanized spellings people use (`par`, `pa`, `bar`, …) come for free.

use std::collections::HashMap;
use std::sync::OnceLock;

/// Packed phonetic syllable without tone: `onset << 8 | w << 7 | rhyme`.
pub type SylKey = u16;

pub const CHECKED: u8 = 0; // stop-final syllables carry no tone contrast
pub const CREAKY: u8 = 1;
pub const LOW: u8 = 2;
pub const HIGH: u8 = 3;

const CLH: &[u8] = &[CREAKY, LOW, HIGH];
const LHC: &[u8] = &[LOW, HIGH, CREAKY];
const HLC: &[u8] = &[HIGH, LOW, CREAKY];
const STOP: &[u8] = &[CHECKED];

/// Onset classes and their Burmese spellings (most common first).
pub static ONSETS: &[(&str, &[&str])] = &[
    ("", &["အ"]),
    ("k", &["က"]),
    ("kh", &["ခ"]),
    ("g", &["ဂ", "ဃ"]),
    ("ng", &["င"]),
    ("s", &["စ"]),
    ("hs", &["ဆ"]),
    ("z", &["ဇ", "ဈ", "စျ"]),
    ("ny", &["ည", "ဉ", "ငြ", "နျ"]),
    ("t", &["တ", "ဋ", "တြ"]),
    ("ht", &["ထ", "ဌ"]),
    ("d", &["ဒ", "ဍ", "ဓ", "ဎ", "ဒြ"]),
    ("n", &["န", "ဏ"]),
    ("p", &["ပ"]),
    ("hp", &["ဖ"]),
    ("b", &["ဘ", "ဗ"]),
    ("m", &["မ"]),
    ("y", &["ရ", "ယ", "ယျ"]),
    ("l", &["လ", "ဠ"]),
    ("w", &["ဝ"]),
    ("th", &["သ"]),
    ("h", &["ဟ"]),
    ("ky", &["ကျ", "ကြ"]),
    ("ch", &["ချ", "ခြ"]),
    ("gy", &["ဂျ", "ဂြ"]),
    ("py", &["ပြ", "ပျ"]),
    ("hpy", &["ဖြ", "ဖျ"]),
    ("by", &["ဗျ", "ဘျ", "ဗြ", "ဘြ"]),
    ("my", &["မြ", "မျ"]),
    ("ly", &["လျ"]),
    ("sh", &["ရှ", "သျှ", "လျှ", "ယှ"]),
    ("hm", &["မှ"]),
    ("hn", &["နှ", "ဏှ"]),
    ("hl", &["လှ"]),
    ("hny", &["ညှ", "ငြှ"]),
    ("hng", &["ငှ"]),
    ("hw", &["ဝှ"]),
    ("hmy", &["မျှ", "မြှ"]),
];

/// Rhyme classes: `(id, checked, [creaky, low, high] spellings)`.
/// Checked (stop-final) rhymes keep their spellings in slot 0.
pub static RHYMES: &[(&str, bool, [&[&str]; 3])] = &[
    ("a", false, [&[""], &["ာ"], &["ား"]]),
    ("i", false, [&["ိ", "ည့်"], &["ီ", "ည်"], &["ီး", "ည်း"]]),
    ("u", false, [&["ု"], &["ူ"], &["ူး"]]),
    ("ay", false, [&["ေ့", "ည့်"], &["ေ", "ည်"], &["ေး", "ည်း"]]),
    ("e", false, [&["ဲ့", "ည့်"], &["ယ်", "ည်"], &["ဲ", "ည်း"]]),
    ("aw", false, [&["ော့"], &["ော်"], &["ော"]]),
    ("o", false, [&["ို့"], &["ို", "ိုလ်"], &["ိုး"]]),
    (
        "an",
        false,
        [&["န့်", "မ့်", "ံ့"], &["န်", "မ်", "ံ"], &["န်း", "မ်း", "ံး"]],
    ),
    ("in", false, [&["င့်", "ဉ့်"], &["င်", "ဉ်", "ာဉ်"], &["င်း", "ဉ်း"]]),
    (
        "ein",
        false,
        [&["ိန့်", "ိမ့်", "ိံ့"], &["ိန်", "ိမ်", "ိံ"], &["ိန်း", "ိမ်း", "ိံး"]],
    ),
    (
        "oun",
        false,
        [&["ုန့်", "ုမ့်", "ုံ့"], &["ုန်", "ုမ်", "ုံ"], &["ုန်း", "ုမ်း", "ုံး"]],
    ),
    ("aing", false, [&["ိုင့်"], &["ိုင်"], &["ိုင်း"]]),
    ("aung", false, [&["ောင့်"], &["ောင်"], &["ောင်း"]]),
    ("at", true, [&["တ်", "ပ်"], &[], &[]]),
    ("et", true, [&["က်"], &[], &[]]),
    ("it", true, [&["စ်"], &[], &[]]),
    ("eik", true, [&["ိတ်", "ိပ်"], &[], &[]]),
    ("oat", true, [&["ုတ်", "ုပ်"], &[], &[]]),
    ("aik", true, [&["ိုက်"], &[], &[]]),
    ("auk", true, [&["ောက်"], &[], &[]]),
];

/// Stop-final consonant classes (any of them closes a syllable the same way).
const T_FINALS: &[&str] = &[
    "တ", "ထ", "ဒ", "ဓ", "ဋ", "ဌ", "ဍ", "ဎ", "ပ", "ဖ", "ဗ", "ဘ", "သ",
];
const K_FINALS: &[&str] = &["က", "ခ", "ဂ", "ဃ"];
const C_FINALS: &[&str] = &["စ", "ဆ", "ဇ", "ဈ"];
const N_FINALS: &[&str] = &["န", "ဏ", "မ"];

/// Spellings read but never written (Pali/loan finals, variant creaky marks):
/// `(rhyme id, tone, spelling after the onset)`. Output uses `RHYMES` only.
/// Final consonants and, per preceding vowel sign, the rhyme they make.
type StopClass = (
    &'static [&'static str],
    &'static [(&'static str, &'static str)],
);

fn extra_rhymes() -> Vec<(&'static str, u8, String)> {
    let mut v: Vec<(&'static str, u8, String)> = Vec::new();
    let stops: [StopClass; 3] = [
        (
            T_FINALS,
            &[
                ("", "at"),
                ("ာ", "at"),
                ("ိ", "eik"),
                ("ု", "oat"),
                ("ေ", "it"),
                ("ို", "aik"),
            ],
        ),
        (
            K_FINALS,
            &[
                ("", "et"),
                ("ိ", "eik"),
                ("ု", "oat"),
                ("ို", "aik"),
                ("ော", "auk"),
            ],
        ),
        // ရာဇ် (as in သက္ကရာဇ်) is read "yit".
        (C_FINALS, &[("", "it"), ("ိ", "eik"), ("ာ", "it")]),
    ];
    for (finals, vowels) in stops {
        for f in finals {
            for (vowel, rhyme) in vowels {
                v.push((rhyme, CHECKED, format!("{vowel}{f}\u{103A}")));
            }
        }
    }
    for f in N_FINALS {
        for (vowel, rhyme) in [
            ("", "an"),
            ("ာ", "an"),
            ("ိ", "ein"),
            ("ု", "oun"),
            ("ို", "aing"),
        ] {
            v.push((rhyme, CREAKY, format!("{vowel}{f}\u{1037}\u{103A}")));
            v.push((rhyme, LOW, format!("{vowel}{f}\u{103A}")));
            v.push((rhyme, HIGH, format!("{vowel}{f}\u{103A}\u{1038}")));
        }
    }
    for (rhyme, tone, s) in [
        ("a", CREAKY, "ာ့"),
        ("i", CREAKY, "ီ့"),
        ("u", CREAKY, "ူ့"),
        ("u", CREAKY, "ု့"),
        ("aw", CREAKY, "ော့်"),
        ("in", CREAKY, "ိင့်"),
        ("ein", LOW, "ိင်"),
        ("ein", HIGH, "ိင်း"),
        ("e", CREAKY, "ယ့်"),
        ("e", LOW, "ာယ်"),
        ("o", LOW, "ိုယ်"),
        ("o", CREAKY, "ိုယ့်"),
        ("o", LOW, "ိုဟ်"),
        // Common variant spellings: ကျုး (for ကျူး), သုဉ်း (for သုန်း).
        ("u", HIGH, "ုး"),
        ("oun", CREAKY, "ုဉ့်"),
        ("oun", LOW, "ုဉ်"),
        ("oun", HIGH, "ုဉ်း"),
    ] {
        v.push((rhyme, tone, s.to_string()));
    }
    v
}

/// Romanized onsets: `(roman, onset id, penalty)`. Penalised rows are "fuzzy"
/// readings (voicing / aspiration confusions common in casual romanization).
pub static ONSET_ROMAN: &[(&str, &str, f32)] = &[
    ("", "", 0.0),
    ("k", "k", 0.0),
    ("k", "kh", 1.5),
    ("k", "g", 2.0),
    ("kh", "kh", 0.0),
    ("kh", "k", 1.0),
    ("g", "g", 0.0),
    ("gh", "g", 0.0), // ဃ
    ("g", "k", 1.5),
    ("ng", "ng", 0.0),
    ("s", "s", 0.0),
    ("s", "hs", 1.0),
    ("s", "th", 2.5),
    ("hs", "hs", 0.0),
    ("ss", "hs", 0.5),
    ("z", "z", 0.0),
    ("z", "s", 1.5),
    ("ny", "ny", 0.0),
    ("t", "t", 0.0),
    ("t", "ht", 1.0),
    ("t", "d", 2.0),
    ("ht", "ht", 0.0),
    ("th", "th", 0.0),
    ("th", "ht", 1.0),
    ("d", "d", 0.0),
    ("dh", "d", 0.0), // ဓ (Pali spellings)
    ("d", "t", 1.5),
    ("n", "n", 0.0),
    ("p", "p", 0.0),
    ("p", "hp", 1.0),
    ("p", "b", 2.0),
    ("hp", "hp", 0.0),
    ("ph", "hp", 0.0),
    ("f", "hp", 0.5),
    ("b", "b", 0.0),
    ("bh", "b", 0.0), // bhone → ဘုန်း
    ("b", "p", 1.5),
    ("v", "b", 1.0),
    ("m", "m", 0.0),
    ("y", "y", 0.0),
    ("r", "y", 0.3),
    ("l", "l", 0.0),
    ("w", "w", 0.0),
    ("h", "h", 0.0),
    ("ky", "ky", 0.0),
    ("ky", "ch", 1.5),
    ("kr", "ky", 0.3),
    ("c", "ky", 1.0),
    ("c", "ch", 1.0),
    ("ch", "ch", 0.0),
    ("ch", "ky", 1.2),
    ("gy", "gy", 0.0),
    ("j", "gy", 0.0),
    ("j", "z", 1.5),
    ("gr", "gy", 0.3),
    ("py", "py", 0.0),
    ("pr", "py", 0.3),
    ("hpy", "hpy", 0.0),
    ("phy", "hpy", 0.0),
    ("phr", "hpy", 0.3),
    ("by", "by", 0.0),
    ("br", "by", 0.3),
    ("my", "my", 0.0),
    ("mr", "my", 0.3),
    ("ly", "ly", 0.0),
    ("sh", "sh", 0.0),
    ("shy", "sh", 0.5),
    ("hm", "hm", 0.0),
    ("hn", "hn", 0.0),
    ("hl", "hl", 0.0),
    ("hny", "hny", 0.0),
    ("hng", "hng", 0.0),
    ("hw", "hw", 0.0),
    ("hmy", "hmy", 0.0),
    // Common chat spellings that put the h after the consonant: mhar → မှာ.
    ("mh", "hm", 0.0),
    ("nh", "hn", 0.0),
    ("lh", "hl", 0.0),
    ("ngh", "hng", 0.2),
    ("nyh", "hny", 0.2),
    ("wh", "hw", 0.2),
    ("mhy", "hmy", 0.0),
];

/// Romanized rhymes: `(roman, rhyme id, adds medial w, penalty, tone preference when unmarked)`.
pub static RHYME_ROMAN: &[(&str, &str, bool, f32, &[u8])] = &[
    ("a", "a", false, 0.0, CLH),
    ("ar", "a", false, 0.0, LHC),
    ("ah", "a", false, 0.3, LHC),
    ("aa", "a", false, 0.3, LHC),
    ("arr", "a", false, 0.3, HLC),
    // Vowel-less chat spellings: mhr → မှာ, htrr → ထား (need a consonant before them).
    ("r", "a", false, 0.4, LHC),
    ("rr", "a", false, 0.4, HLC),
    ("i", "i", false, 0.0, CLH),
    ("ee", "i", false, 0.0, LHC),
    ("ii", "i", false, 0.5, LHC),
    ("u", "u", false, 0.0, CLH),
    ("oo", "u", false, 0.0, LHC),
    ("uu", "u", false, 0.5, LHC),
    ("ay", "ay", false, 0.0, LHC),
    ("ey", "ay", false, 0.3, LHC),
    ("ei", "ay", false, 0.5, LHC),
    ("e", "e", false, 0.0, LHC),
    ("eh", "e", false, 0.2, LHC),
    ("al", "e", false, 0.2, LHC),
    ("ae", "e", false, 0.3, LHC),
    ("el", "e", false, 0.3, LHC),
    ("ell", "e", false, 0.3, HLC),
    ("aw", "aw", false, 0.0, LHC),
    ("aww", "aw", false, 0.2, HLC),
    ("or", "aw", false, 0.5, LHC),
    ("o", "o", false, 0.0, LHC),
    ("oh", "o", false, 0.2, LHC),
    ("oe", "o", false, 0.3, LHC),
    ("ou", "o", false, 0.5, LHC),
    ("an", "an", false, 0.0, LHC),
    ("arn", "an", false, 0.3, LHC),
    ("am", "an", false, 0.5, LHC),
    ("un", "an", true, 0.2, LHC),
    ("in", "in", false, 0.0, LHC),
    ("inn", "in", false, 0.2, HLC),
    ("ing", "in", false, 0.5, LHC),
    ("ein", "ein", false, 0.0, LHC),
    ("ane", "ein", false, 0.3, LHC),
    ("ain", "ein", false, 0.5, LHC),
    ("ayn", "ein", false, 0.5, LHC),
    ("oun", "oun", false, 0.0, LHC),
    // "on" is ွန် (mon → မွန်) first, ုန် second; "one" is ုန်.
    ("on", "an", true, 0.0, LHC),
    ("on", "oun", false, 3.0, LHC),
    ("one", "oun", false, 0.2, LHC),
    ("onee", "oun", false, 0.2, HLC), // monee → မုန်း
    ("ohn", "oun", false, 0.3, LHC),
    ("own", "oun", false, 0.5, LHC),
    ("ome", "oun", false, 0.5, LHC),
    ("aing", "aing", false, 0.0, LHC),
    ("ine", "aing", false, 0.2, LHC),
    ("ai", "aing", false, 0.5, LHC),
    ("ain", "aing", false, 0.6, LHC),
    ("aung", "aung", false, 0.0, LHC),
    ("ong", "aung", false, 0.5, LHC),
    ("aun", "aung", false, 0.5, LHC),
    ("at", "at", false, 0.0, STOP),
    ("ap", "at", false, 0.5, STOP),
    ("ut", "at", true, 0.2, STOP),
    ("et", "et", false, 0.0, STOP),
    ("ek", "et", false, 0.3, STOP),
    // Chat spelling of -က်: twak → တွက်, lak → လက်, kyak → ကြက်.
    ("ak", "et", false, 0.3, STOP),
    ("it", "it", false, 0.0, STOP),
    ("ik", "it", false, 0.5, STOP),
    ("eik", "eik", false, 0.0, STOP),
    ("ate", "eik", false, 0.3, STOP),
    ("ake", "eik", false, 0.3, STOP),
    ("eit", "eik", false, 0.3, STOP),
    ("oat", "oat", false, 0.0, STOP),
    ("ote", "oat", false, 0.0, STOP),
    ("oke", "oat", false, 0.3, STOP),
    ("ok", "oat", false, 0.5, STOP),
    ("ot", "oat", false, 0.5, STOP),
    ("aik", "aik", false, 0.0, STOP),
    ("ike", "aik", false, 0.2, STOP),
    ("ite", "aik", false, 0.3, STOP),
    ("ait", "aik", false, 0.3, STOP),
    ("auk", "auk", false, 0.0, STOP),
    ("out", "auk", false, 0.3, STOP),
    ("ouk", "auk", false, 0.5, STOP),
];

/// Consonants that take the tall ါ instead of ာ when they carry no medial.
const TALL_AA_BASES: [char; 6] = ['ခ', 'ဂ', 'င', 'ဒ', 'ပ', 'ဝ'];

pub struct OnsetRoman {
    pub roman: Vec<char>,
    pub onset: u8,
    pub penalty: f32,
}

pub struct RhymeRoman {
    pub roman: Vec<char>,
    pub rhyme: u8,
    pub adds_w: bool,
    pub penalty: f32,
    pub tone_pref: &'static [u8],
}

/// Pre-processed lookup tables, built once.
pub struct Tables {
    pub onset_roman: Vec<OnsetRoman>,
    pub rhyme_roman: Vec<RhymeRoman>,
    /// Burmese syllable spelling → possible phonetic readings `(key, tone)`.
    pub reverse: HashMap<String, Vec<(SylKey, u8)>>,
    pub max_spelling_chars: usize,
    pub vowel_onset: u8,
    w_onset: u8,
    hw_onset: u8,
}

pub fn tables() -> &'static Tables {
    static TABLES: OnceLock<Tables> = OnceLock::new();
    TABLES.get_or_init(Tables::build)
}

fn onset_index(id: &str) -> u8 {
    ONSETS
        .iter()
        .position(|(o, _)| *o == id)
        .unwrap_or_else(|| panic!("unknown onset {id:?}")) as u8
}

fn rhyme_index(id: &str) -> u8 {
    RHYMES
        .iter()
        .position(|(r, _, _)| *r == id)
        .unwrap_or_else(|| panic!("unknown rhyme {id:?}")) as u8
}

pub fn make_key(onset: u8, w: bool, rhyme: u8) -> SylKey {
    (onset as u16) << 8 | (w as u16) << 7 | rhyme as u16
}

pub fn split_key(key: SylKey) -> (usize, bool, usize) {
    ((key >> 8) as usize, key & 0x80 != 0, (key & 0x7f) as usize)
}

/// Onset spelling with medial ွ inserted (it precedes ှ in Unicode storage order).
pub fn spell_onset(onset: &str, w: bool) -> String {
    if !w {
        return onset.to_string();
    }
    match onset.strip_suffix('\u{103E}') {
        Some(stem) => format!("{stem}\u{103D}\u{103E}"),
        None => format!("{onset}\u{103D}"),
    }
}

/// Join onset and rhyme spellings, applying the tall-aa rule.
pub fn join(onset: &str, rhyme: &str) -> String {
    let mut chars = onset.chars();
    let tall =
        matches!((chars.next(), chars.next()), (Some(c), None) if TALL_AA_BASES.contains(&c));
    if tall && rhyme.contains('ာ') {
        format!("{onset}{}", rhyme.replacen('ာ', "ါ", 1))
    } else {
        format!("{onset}{rhyme}")
    }
}

fn tone_slot(tone: u8) -> usize {
    match tone {
        CREAKY | CHECKED => 0,
        HIGH => 2,
        _ => 1,
    }
}

/// Burmese spellings for a phonetic syllable, most likely first.
pub fn spellings(key: SylKey, tone: u8) -> Vec<String> {
    let (o, w, r) = split_key(key);
    let onsets = ONSETS[o].1;
    let (_, checked, forms) = &RHYMES[r];
    let slot = if *checked { 0 } else { tone_slot(tone) };
    let forms = forms[slot];
    let first_onset = spell_onset(onsets[0], w);
    let mut out: Vec<String> = forms.iter().map(|f| join(&first_onset, f)).collect();
    for alt in &onsets[1..] {
        out.push(join(&spell_onset(alt, w), forms[0]));
    }
    out
}

impl Tables {
    fn build() -> Tables {
        let onset_roman = ONSET_ROMAN
            .iter()
            .map(|(r, o, p)| OnsetRoman {
                roman: r.chars().collect(),
                onset: onset_index(o),
                penalty: *p,
            })
            .collect();
        let rhyme_roman = RHYME_ROMAN
            .iter()
            .map(|(r, id, w, p, pref)| RhymeRoman {
                roman: r.chars().collect(),
                rhyme: rhyme_index(id),
                adds_w: *w,
                penalty: *p,
                tone_pref: pref,
            })
            .collect();

        let vowel_onset = onset_index("");
        let w_onset = onset_index("w");
        let hw_onset = onset_index("hw");
        let extra = extra_rhymes();
        let mut reverse: HashMap<String, Vec<(SylKey, u8)>> = HashMap::new();
        let mut insert = |s: String, key: SylKey, tone: u8| {
            // Real text mixes the round and tall aa (ဓါတ်, ဖေါ်): read both.
            let mut forms = vec![s.replace('ါ', "ာ"), s.replace('ာ', "ါ")];
            forms.dedup();
            for f in forms {
                let v = reverse.entry(f).or_default();
                if !v.contains(&(key, tone)) {
                    v.push((key, tone));
                }
            }
        };

        for (oi, (_, onset_spellings)) in ONSETS.iter().enumerate() {
            let oi = oi as u8;
            for w in [false, true] {
                // A vowel-initial syllable can take medial ွ: အွန်လိုင်း (online).
                if w && (oi == w_onset || oi == hw_onset) {
                    continue;
                }
                for os in onset_spellings.iter() {
                    let onset = spell_onset(os, w);
                    for (ri, tone, f) in &extra {
                        let key = make_key(oi, w, rhyme_index(ri));
                        insert(format!("{onset}{f}"), key, *tone);
                        insert(join(&onset, f), key, *tone);
                    }
                    for (ri, (_, checked, forms)) in RHYMES.iter().enumerate() {
                        let key = make_key(oi, w, ri as u8);
                        let tones: &[u8] = if *checked { STOP } else { CLH };
                        for &tone in tones {
                            for f in forms[tone_slot(tone)] {
                                // Accept both the plain and the tall-aa spelling when parsing.
                                insert(format!("{onset}{f}"), key, tone);
                                insert(join(&onset, f), key, tone);
                            }
                        }
                    }
                }
            }
        }

        // Independent vowel letters.
        let v = vowel_onset;
        for (s, rhyme, tone) in [
            ("ဥ", "u", CREAKY),
            ("ဦ", "u", LOW),
            ("ဦး", "u", HIGH),
            ("ဣ", "i", CREAKY),
            ("ဤ", "i", LOW),
            ("၏", "i", CREAKY),
            ("ဧ", "ay", LOW),
            ("ဩ", "aw", HIGH),
            ("သြ", "aw", HIGH), // the common variant of ဩ: သြဂုတ်, အံ့သြ
            ("ဥုံ", "oun", LOW),
            ("ဪ", "aw", LOW),
            ("ဥက်", "oat", CHECKED),
            ("ဥစ်", "oat", CHECKED),
            ("ဧည့်", "ay", CREAKY),
            ("ဧည်", "ay", LOW),
            ("ဥတ်", "oat", CHECKED),
            ("ဥဒ်", "oat", CHECKED),
            ("ဥပ်", "oat", CHECKED),
        ] {
            insert(s.to_string(), make_key(v, false, rhyme_index(rhyme)), tone);
        }

        let max_spelling_chars = reverse.keys().map(|k| k.chars().count()).max().unwrap_or(1);
        Tables {
            onset_roman,
            rhyme_roman,
            reverse,
            max_spelling_chars,
            vowel_onset,
            w_onset,
            hw_onset,
        }
    }

    /// Whether a medial ွ may follow this onset.
    /// ဝ and ဝှ: the onset is already the w sound.
    pub fn is_w_onset(&self, onset: u8) -> bool {
        onset == self.w_onset || onset == self.hw_onset
    }

    pub fn onset_takes_w(&self, onset: u8) -> bool {
        onset != self.vowel_onset && onset != self.w_onset && onset != self.hw_onset
    }
}
