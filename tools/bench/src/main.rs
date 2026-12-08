//! Measurements for the project website (`web/site/about.html`).
//!
//! `tools/metrics/run.sh` drives this; every number on the page comes from here or
//! from the browser run in `tools/metrics/browser.mjs`.
//!
//! ```text
//! burmify-bench workload            romanized phrases for the latency runs, one per line
//! burmify-bench startup             one cold start: engine build time, first key, memory (JSON)
//! burmify-bench latency <workload>  per-key processing time by input length (JSON)
//! burmify-bench accuracy            how often the intended word is suggested (JSON)
//! burmify-bench guide <inputs…>     spelling tables and conversions for the
//!                                website's typing guide (JSON; see tools/site)
//! burmify-bench rules               accuracy of the spelling ruleset and of each
//!                                alternative base spelling (see the typing guide)
//! burmify-bench audit               every dictionary word not on the first page
//!                                when typed in the standard romanization (TSV)
//! ```
//!
//! Accuracy is measured by typing each dictionary word in a standard romanization
//! derived from the engine's own spelling tables, so it measures how well the
//! ranking picks between words that sound alike. It doesn't measure how well the
//! engine copes with every personal spelling habit, or with words outside the corpus.

use std::collections::{HashMap, HashSet};
use std::hint::black_box;
use std::time::Instant;

use burmese_ime_core::phonology::{split_key, tables, CHECKED, CREAKY, HIGH, LOW, ONSETS};
use burmese_ime_core::syllable::syllabify;
use burmese_ime_core::{Context, Engine, Key, Session};

const CORPUS: &str = include_str!("../../../core/data/corpus.tsv");
const BIGRAMS: &str = include_str!("../../../core/data/bigrams.tsv");
const TRIGRAMS: &str = include_str!("../../../core/data/trigrams.tsv");
const LIMIT: usize = 9;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(String::as_str) {
        Some("workload") => workload(),
        Some("startup") => startup(),
        Some("latency") => latency(args.get(2).expect("latency <workload file>")),
        Some("accuracy") => accuracy(),
        Some("audit") => audit(),
        Some("guide") => guide(&args[2..]),
        Some("rules") if args.get(2).map(String::as_str) == Some("--final") => rules_final(),
        Some("rules") => rules(),
        _ => {
            eprintln!("usage: burmify-bench workload | startup | latency <file> | accuracy");
            std::process::exit(2);
        }
    }
}

// ---------------------------------------------------------------- data

fn rows(src: &str) -> impl Iterator<Item = Vec<&str>> {
    src.lines()
        .filter(|l| !l.starts_with('#') && !l.trim().is_empty())
        .map(|l| l.split('\t').collect())
}

/// Corpus words with counts, most frequent first.
fn corpus() -> Vec<(String, f64)> {
    let mut v: Vec<(String, f64)> = rows(CORPUS)
        .filter_map(|r| Some((r.first()?.to_string(), r.get(1)?.trim().parse().ok()?)))
        .collect();
    v.sort_by(|a, b| b.1.total_cmp(&a.1));
    v
}

/// Word pairs with counts, most frequent first.
fn bigrams() -> Vec<(String, String, f64)> {
    let mut v: Vec<(String, String, f64)> = rows(BIGRAMS)
        .filter_map(|r| {
            Some((
                r.first()?.to_string(),
                r.get(1)?.to_string(),
                r.get(2)?.trim().parse().ok()?,
            ))
        })
        .collect();
    v.sort_by(|a, b| b.2.total_cmp(&a.2));
    v
}

// ---------------------------------------------------------------- romanization

/// A standard romanization of `word` built from the engine's tables: the plain
/// spelling of each onset, `w` for the medial, and the lowest-penalty rhyme
/// spelling. With `marks`, creaky and high tones get `.` and `:`; without, each
/// syllable uses the rhyme spelling whose default tone is the right one (`ar`
/// for low, `arr` for high…) when there is one, otherwise the plain spelling.
fn romanize(word: &str, marks: bool) -> Option<String> {
    let t = tables();
    let mut out = String::new();
    for syl in syllabify(word)? {
        let (key, tone) = *syl.first()?;
        let (onset, w, rhyme) = split_key(key);
        let id = ONSETS[onset].0;
        let o = t
            .onset_roman
            .iter()
            .filter(|o| o.onset as usize == onset)
            .min_by(|a, b| {
                let a_id = a.roman.iter().collect::<String>() != id;
                let b_id = b.roman.iter().collect::<String>() != id;
                (a_id, a.penalty).partial_cmp(&(b_id, b.penalty)).unwrap()
            })?;
        out.extend(&o.roman);
        let medial = w && t.onset_takes_w(onset as u8);
        if medial {
            out.push('w');
        }
        let options: Vec<_> = t
            .rhyme_roman
            .iter()
            .filter(|r| r.rhyme as usize == rhyme && r.adds_w == (w && !medial))
            .collect();
        let cheapest = |only_tone: Option<u8>| {
            options
                .iter()
                .filter(|r| only_tone.is_none_or(|tn| r.tone_pref.first() == Some(&tn)))
                .min_by(|a, b| a.penalty.total_cmp(&b.penalty))
        };
        let (r, mark) = match tone {
            CHECKED => (cheapest(None)?, None),
            LOW => (cheapest(Some(LOW)).or_else(|| cheapest(None))?, None),
            _ if marks => (
                cheapest(None)?,
                Some(if tone == CREAKY { '.' } else { ':' }),
            ),
            _ => (cheapest(Some(tone)).or_else(|| cheapest(None))?, None),
        };
        out.extend(&r.roman);
        if let Some(m) = mark {
            out.push(m);
        }
    }
    (!out.is_empty()).then_some(out)
}

// ---------------------------------------------------------------- workload

/// Phrases typed in the latency runs: frequent single words, frequent word pairs,
/// and longer phrases chained from frequent pairs (up to about 48 letters).
fn workload() {
    let words = corpus();
    let pairs = bigrams();
    let mut out: Vec<String> = Vec::new();
    let mut seen = HashSet::new();
    let mut push = |s: Option<String>, out: &mut Vec<String>| {
        if let Some(s) = s {
            if seen.insert(s.clone()) {
                out.push(s);
            }
        }
    };
    for (w, _) in words.iter().take(150) {
        push(romanize(w, false), &mut out);
    }
    for (a, b, _) in pairs.iter().take(250) {
        push(romanize(&format!("{a}{b}"), false), &mut out);
    }
    let mut next: HashMap<&str, Vec<&str>> = HashMap::new();
    for (a, b, _) in &pairs {
        next.entry(a.as_str()).or_default().push(b.as_str());
    }
    let mut starts: Vec<&str> = Vec::new();
    for (a, _, _) in &pairs {
        if !starts.contains(&a.as_str()) {
            starts.push(a);
        }
        if starts.len() == 100 {
            break;
        }
    }
    for start in starts {
        let mut phrase = vec![start];
        while let Some(n) = next
            .get(phrase.last().unwrap())
            .and_then(|v| v.iter().find(|w| !phrase.contains(w)))
        {
            let candidate = format!("{}{n}", phrase.concat());
            match romanize(&candidate, false) {
                Some(r) if r.len() <= 48 => phrase.push(n),
                _ => break,
            }
            if romanize(&phrase.concat(), false).is_some_and(|r| r.len() >= 30) {
                break;
            }
        }
        if phrase.len() >= 3 {
            push(romanize(&phrase.concat(), false), &mut out);
        }
    }
    for line in out {
        println!("{line}");
    }
}

// ---------------------------------------------------------------- startup & memory

fn status_kb(field: &str) -> u64 {
    std::fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|s| {
            s.lines()
                .find(|l| l.starts_with(field))
                .and_then(|l| l.split_whitespace().nth(1)?.parse().ok())
        })
        .unwrap_or(0)
}

fn startup() {
    let rss_before = status_kb("VmRSS:");
    let t = Instant::now();
    let mut engine = Engine::new();
    let engine_ms = t.elapsed().as_secs_f64() * 1e3;
    let rss_engine = status_kb("VmRSS:");
    let mut session = Session::default();
    let t = Instant::now();
    session.process_key(&mut engine, Key::Char('m'));
    black_box(session.page());
    let first_key_ms = t.elapsed().as_secs_f64() * 1e3;
    for c in "ingalarpar".chars() {
        session.process_key(&mut engine, Key::Char(c));
    }
    println!(
        "{{\"engine_ms\":{engine_ms:.3},\"first_key_ms\":{first_key_ms:.3},\
         \"rss_before_kb\":{rss_before},\"rss_engine_kb\":{rss_engine},\
         \"rss_after_typing_kb\":{},\"peak_rss_kb\":{}}}",
        status_kb("VmRSS:"),
        status_kb("VmHWM:")
    );
}

// ---------------------------------------------------------------- latency

/// Type every phrase letter by letter (Escape between phrases, so nothing is
/// learned and every pass sees the same engine state). One untimed warm-up pass,
/// then three timed passes. Each sample is the time of `process_key` plus reading
/// the preedit and the visible candidates, as a frontend does.
fn latency(path: &str) {
    let phrases: Vec<String> = std::fs::read_to_string(path)
        .expect("workload file")
        .lines()
        .map(str::to_owned)
        .filter(|l| !l.is_empty())
        .collect();
    let mut engine = Engine::new();
    let mut session = Session::default();
    let mut samples: Vec<(usize, f64)> = Vec::new();
    for pass in 0..4 {
        for phrase in &phrases {
            for (i, c) in phrase.chars().enumerate() {
                let t = Instant::now();
                session.process_key(&mut engine, Key::Char(c));
                black_box(session.preedit().len());
                black_box(session.page().iter().map(|c| c.text.len()).sum::<usize>());
                let us = t.elapsed().as_secs_f64() * 1e6;
                if pass > 0 {
                    samples.push((i + 1, us));
                }
            }
            session.process_key(&mut engine, Key::Escape);
        }
    }
    let body: Vec<String> = samples
        .iter()
        .map(|(len, us)| format!("[{len},{us:.2}]"))
        .collect();
    println!(
        "{{\"phrases\":{},\"samples\":[{}]}}",
        phrases.len(),
        body.join(",")
    );
}

// ---------------------------------------------------------------- accuracy

#[derive(Default, Clone)]
struct Tally {
    words: usize,
    weight: f64,
    /// `[top1, top3, top9]` counts and frequency-weighted sums.
    hits: [usize; 3],
    hits_w: [f64; 3],
}

impl Tally {
    fn add(&mut self, rank: Option<usize>, weight: f64) {
        self.words += 1;
        self.weight += weight;
        for (i, cut) in [1, 3, 9].iter().enumerate() {
            if rank.is_some_and(|r| r < *cut) {
                self.hits[i] += 1;
                self.hits_w[i] += weight;
            }
        }
    }
    fn merge(&mut self, o: &Tally) {
        self.words += o.words;
        self.weight += o.weight;
        for i in 0..3 {
            self.hits[i] += o.hits[i];
            self.hits_w[i] += o.hits_w[i];
        }
    }
    fn json(&self) -> String {
        let pct = |n: usize| 100.0 * n as f64 / self.words.max(1) as f64;
        let pct_w = |x: f64| 100.0 * x / self.weight.max(1.0);
        format!(
            "{{\"n\":{},\"top1\":{:.2},\"top3\":{:.2},\"top9\":{:.2},\
             \"top1_weighted\":{:.2},\"top3_weighted\":{:.2},\"top9_weighted\":{:.2}}}",
            self.words,
            pct(self.hits[0]),
            pct(self.hits[1]),
            pct(self.hits[2]),
            pct_w(self.hits_w[0]),
            pct_w(self.hits_w[1]),
            pct_w(self.hits_w[2])
        )
    }
}

/// The first phonetic reading of each syllable: `(key, tone)`.
fn sound(word: &str) -> Option<Vec<(u16, u8)>> {
    syllabify(word)?
        .iter()
        .map(|s| s.first().copied())
        .collect()
}

fn rank(cands: &[burmese_ime_core::Candidate], want: &str) -> Option<usize> {
    cands.iter().position(|c| c.text == want)
}

/// Run `f` over `items` on all cores; each worker returns one tally per bucket.
fn parallel<T: Sync>(
    items: &[T],
    buckets: usize,
    f: impl Fn(&T, &mut [Tally]) + Sync,
) -> Vec<Tally> {
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
    let chunk = items.len().div_ceil(threads).max(1);
    let parts: Vec<Vec<Tally>> = std::thread::scope(|s| {
        let handles: Vec<_> = items
            .chunks(chunk)
            .map(|part| {
                let f = &f;
                s.spawn(move || {
                    let mut t = vec![Tally::default(); buckets];
                    for item in part {
                        f(item, &mut t);
                    }
                    t
                })
            })
            .collect();
        handles.into_iter().map(|h| h.join().unwrap()).collect()
    });
    let mut total = vec![Tally::default(); buckets];
    for p in parts {
        for (a, b) in total.iter_mut().zip(&p) {
            a.merge(b);
        }
    }
    total
}

/// `(frequency rank, word, count, romanized without marks, with marks)`.
type Romanized<'a> = (usize, &'a String, f64, Option<String>, Option<String>);

const BANDS: [(usize, usize, &str); 4] = [
    (0, 1_000, "1–1,000"),
    (1_000, 5_000, "1,001–5,000"),
    (5_000, 20_000, "5,001–20,000"),
    (20_000, usize::MAX, "20,001+"),
];

fn accuracy() {
    let engine = Engine::new();
    let words = corpus();
    let in_dict: Vec<(usize, &String, f64)> = words
        .iter()
        .enumerate()
        .filter(|(_, (w, _))| engine.dictionary().lookup(w).is_some())
        .map(|(i, (w, c))| (i, w, *c))
        .collect();

    // Single words, typed alone: bucket = band × {no marks, marks}; plus untypable count.
    let romanized: Vec<Romanized> = in_dict
        .iter()
        .map(|(i, w, c)| (*i, *w, *c, romanize(w, false), romanize(w, true)))
        .collect();
    let typable: Vec<_> = romanized
        .iter()
        .filter(|r| r.3.is_some() && r.4.is_some())
        .collect();
    // Buckets: band × {no marks, marks}, then three for the kind of miss (no marks):
    // the first suggestion sounds identical, differs only in tone, or reads differently.
    let misses = BANDS.len() * 2;
    let tallies = parallel(&typable, misses + 3, |(i, w, c, plain, marked), t| {
        let band = BANDS.iter().position(|(a, b, _)| i >= a && i < b).unwrap();
        let cands = engine.convert(plain.as_ref().unwrap(), LIMIT);
        let p = rank(&cands, w);
        let m = rank(&engine.convert(marked.as_ref().unwrap(), LIMIT), w);
        t[band * 2].add(p, *c);
        t[band * 2 + 1].add(m, *c);
        if p != Some(0) {
            let kind = match (sound(w), cands.first().and_then(|c| sound(&c.text))) {
                (Some(a), Some(b)) if a == b => 0,
                (Some(a), Some(b))
                    if a.len() == b.len() && a.iter().zip(&b).all(|(x, y)| x.0 == y.0) =>
                {
                    1
                }
                _ => 2,
            };
            t[misses + kind].add(Some(0), *c);
        }
    });
    let mut all = [Tally::default(), Tally::default()];
    let mut bands = Vec::new();
    for (b, (_, _, label)) in BANDS.iter().enumerate() {
        all[0].merge(&tallies[b * 2]);
        all[1].merge(&tallies[b * 2 + 1]);
        bands.push(format!(
            "{{\"band\":\"{label}\",\"plain\":{},\"marked\":{}}}",
            tallies[b * 2].json(),
            tallies[b * 2 + 1].json()
        ));
    }

    // Word pairs: the two words typed as one phrase, and the second word with and
    // without knowing the first (the next-word ranking).
    let pairs: Vec<(String, String, f64, String, String)> = bigrams()
        .into_iter()
        .filter_map(|(a, b, c)| {
            let both = romanize(&format!("{a}{b}"), false)?;
            let second = romanize(&b, false)?;
            Some((a, b, c, both, second))
        })
        .collect();
    let pt = parallel(&pairs, 3, |(a, b, c, both, second), t| {
        let phrase = format!("{a}{b}");
        t[0].add(rank(&engine.convert(both, LIMIT), &phrase), *c);
        t[1].add(rank(&engine.convert(second, LIMIT), b), *c);
        t[2].add(rank(&engine.convert_after(Some(a), second, LIMIT), b), *c);
    });

    // Word triples: the third word after one and after two words, and all three
    // typed as one phrase. "table": triples in the trigram table (frequent);
    // "heldout": BIME_HELDOUT_TRIPLES, real sequences too rare for the table,
    // to check the table doesn't hurt ordinary text.
    let triples = |src: &str| -> Vec<(String, String, String, f64, String, String)> {
        rows(src)
            .filter_map(|r| {
                let (a, b, c) = (r.first()?, r.get(1)?, r.get(2)?);
                let n: f64 = r.get(3)?.trim().parse().ok()?;
                let third = romanize(c, false)?;
                let all = romanize(&format!("{a}{b}{c}"), false)?;
                Some((a.to_string(), b.to_string(), c.to_string(), n, third, all))
            })
            .collect()
    };
    let triple_json = |list: &[(String, String, String, f64, String, String)]| {
        let t = parallel(list, 3, |(a, b, c, n, third, all), t| {
            let one = [b.clone()];
            let two = [a.clone(), b.clone()];
            let ctx1 = Context {
                words: &one,
                app: None,
            };
            let ctx2 = Context {
                words: &two,
                app: None,
            };
            t[0].add(rank(&engine.convert_with(&ctx1, third, LIMIT), c), *n);
            t[1].add(rank(&engine.convert_with(&ctx2, third, LIMIT), c), *n);
            t[2].add(rank(&engine.convert(all, LIMIT), &format!("{a}{b}{c}")), *n);
        });
        format!(
            "{{\"n\":{},\"after_one\":{},\"after_two\":{},\"phrase\":{}}}",
            list.len(),
            t[0].json(),
            t[1].json(),
            t[2].json()
        )
    };
    let table = triple_json(&triples(TRIGRAMS));
    let heldout = std::env::var("BIME_HELDOUT_TRIPLES")
        .ok()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .map(|src| triple_json(&triples(&src)))
        .unwrap_or_else(|| "null".into());

    let examples: Vec<String> = typable
        .iter()
        .take(12)
        .map(|(_, w, _, p, m)| {
            format!(
                "{{\"word\":\"{w}\",\"plain\":\"{}\",\"marked\":\"{}\"}}",
                p.as_ref().unwrap(),
                m.as_ref().unwrap()
            )
        })
        .collect();
    let miss_total: f64 = (0..3).map(|k| tallies[misses + k].weight).sum();
    let miss_share = |k: usize| 100.0 * tallies[misses + k].weight / miss_total.max(1.0);
    println!(
        "{{\"misses_weighted\":{{\"same_sound\":{:.1},\"tone_only\":{:.1},\"different\":{:.1}}},\
         \"corpus_words\":{},\"dictionary_words\":{},\"in_dictionary\":{},\"typable\":{},\
         \"plain\":{},\"marked\":{},\"bands\":[{}],\
         \"pairs\":{{\"n\":{},\"phrase\":{},\"next_word_alone\":{},\"next_word_after\":{}}},\
         \"triples\":{{\"table\":{},\"heldout\":{}}},\
         \"examples\":[{}]}}",
        miss_share(0),
        miss_share(1),
        miss_share(2),
        words.len(),
        engine.dictionary().len(),
        in_dict.len(),
        typable.len(),
        all[0].json(),
        all[1].json(),
        bands.join(","),
        pairs.len(),
        pt[0].json(),
        pt[1].json(),
        pt[2].json(),
        table,
        heldout,
        examples.join(",")
    );
}

/// One line per corpus word that typing its standard romanization (with and
/// without tone marks) doesn't put on the first page of suggestions:
/// `rank_plain  rank_marked  count  word  plain  marked  first_suggestion  in_dictionary`.
fn audit() {
    let engine = Engine::new();
    let rows = corpus();
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
    let chunk = rows.len().div_ceil(threads);
    let lines: Vec<String> = std::thread::scope(|s| {
        let handles: Vec<_> = rows
            .chunks(chunk)
            .map(|part| {
                let engine = &engine;
                s.spawn(move || {
                    let mut out = Vec::new();
                    for (w, c) in part {
                        let in_dict = engine.dictionary().lookup(w).is_some();
                        let (Some(p), Some(m)) = (romanize(w, false), romanize(w, true)) else {
                            out.push(format!("unromanizable\t-\t{c}\t{w}\t-\t-\t-\t{in_dict}"));
                            continue;
                        };
                        let cp = engine.convert(&p, LIMIT);
                        let rp = rank(&cp, w);
                        let rm = rank(&engine.convert(&m, LIMIT), w);
                        if rp.is_none() || rm.is_none() {
                            let show =
                                |r: Option<usize>| r.map_or("-".into(), |r| (r + 1).to_string());
                            let first = cp.first().map_or(String::new(), |c| c.text.clone());
                            out.push(format!(
                                "{}\t{}\t{c}\t{w}\t{p}\t{m}\t{first}\t{in_dict}",
                                show(rp),
                                show(rm)
                            ));
                        }
                    }
                    out
                })
            })
            .collect();
        handles
            .into_iter()
            .flat_map(|h| h.join().unwrap())
            .collect()
    });
    for l in lines {
        println!("{l}");
    }
}

fn json_str(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// The engine's own spelling tables and real conversions, for the website.
/// Each input may carry context words before a `|`: "မြန်မာ|pyi".
fn guide(inputs: &[String]) {
    use burmese_ime_core::phonology::{join, ONSET_ROMAN, RHYMES, RHYME_ROMAN};
    let engine = Engine::new();
    let onsets: Vec<String> = ONSETS
        .iter()
        .map(|(id, spellings)| {
            let romans: Vec<String> = ONSET_ROMAN
                .iter()
                .filter(|(_, o, _)| o == id)
                .map(|(r, _, p)| format!("[{},{}]", json_str(r), p))
                .collect();
            format!(
                "{{\"id\":{},\"burmese\":[{}],\"romans\":[{}]}}",
                json_str(id),
                spellings
                    .iter()
                    .map(|s| json_str(s))
                    .collect::<Vec<_>>()
                    .join(","),
                romans.join(",")
            )
        })
        .collect();
    let rhymes: Vec<String> = RHYMES
        .iter()
        .map(|(id, checked, forms)| {
            let romans: Vec<String> = RHYME_ROMAN
                .iter()
                .filter(|(_, r, _, _, _)| r == id)
                .map(|(r, _, w, p, prefs)| {
                    format!(
                        "[{},{},{},{}]",
                        json_str(r),
                        w,
                        p,
                        prefs.first().copied().unwrap_or(0)
                    )
                })
                .collect();
            // Example spellings with က: creaky, low, high (or the stopped form).
            let ex: Vec<String> = forms
                .iter()
                .map(|f| f.first().map_or("null".into(), |f| json_str(&join("က", f))))
                .collect();
            format!(
                "{{\"id\":{},\"checked\":{},\"forms\":[{}],\"romans\":[{}]}}",
                json_str(id),
                checked,
                ex.join(","),
                romans.join(",")
            )
        })
        .collect();
    let conversions: Vec<String> = inputs
        .iter()
        .map(|arg| {
            let (ctx, input) = match arg.split_once('|') {
                Some((c, i)) => (c.split(' ').map(str::to_string).collect::<Vec<_>>(), i),
                None => (Vec::new(), arg.as_str()),
            };
            let cands = engine.convert_with(
                &Context {
                    words: &ctx,
                    app: None,
                },
                input,
                5,
            );
            let list: Vec<String> = cands
                .iter()
                .map(|c| {
                    let segs: Vec<String> = c
                        .segments
                        .iter()
                        .filter(|s| !s.text.is_empty())
                        .map(|s| {
                            format!(
                                "[{},{}]",
                                json_str(&s.text),
                                json_str(match s.source {
                                    burmese_ime_core::Source::Dictionary => "dictionary",
                                    burmese_ime_core::Source::Prediction => "prediction",
                                    burmese_ime_core::Source::Spelled => "spelled",
                                    burmese_ime_core::Source::Raw => "raw",
                                })
                            )
                        })
                        .collect();
                    format!(
                        "{{\"text\":{},\"cost\":{:.2},\"segments\":[{}]}}",
                        json_str(&c.text),
                        c.cost,
                        segs.join(",")
                    )
                })
                .collect();
            format!(
                "{{\"input\":{},\"context\":[{}],\"candidates\":[{}]}}",
                json_str(input),
                ctx.iter()
                    .map(|w| json_str(w))
                    .collect::<Vec<_>>()
                    .join(","),
                list.join(",")
            )
        })
        .collect();
    println!(
        "{{\"onsets\":[{}],\"rhymes\":[{}],\"conversions\":[{}],\"dictionary_words\":{},\"corpus_words\":{}}}",
        onsets.join(","),
        rhymes.join(","),
        conversions.join(","),
        engine.dictionary().len(),
        corpus().len()
    );
}

/// The spelling ruleset (website typing guide): each consonant by its main
/// spelling, `w` for the medial, one base spelling per vowel or ending, and
/// the tone always marked: nothing for low, `.` for creaky, `:` for high.
/// With `apostrophe`, a vowel-initial syllable inside a word gets a `'`
/// (part of the ruleset; `burmify-bench rules` measures the alternatives).
pub const RULE_BASES: [(&str, &str); 20] = [
    ("a", "ar"),
    ("i", "ee"),
    ("u", "oo"),
    ("ay", "ay"),
    ("e", "al"),
    ("aw", "aw"),
    ("o", "o"),
    ("an", "an"),
    ("in", "in"),
    ("ein", "ein"),
    ("oun", "oun"),
    ("aing", "aing"),
    ("aung", "aung"),
    ("at", "at"),
    ("et", "et"),
    ("it", "it"),
    ("eik", "eik"),
    ("oat", "oat"),
    ("aik", "aik"),
    ("auk", "auk"),
];

fn romanize_rules(word: &str, bases: &HashMap<&str, &str>, apostrophe: bool) -> Option<String> {
    use burmese_ime_core::phonology::RHYMES;
    let t = tables();
    let mut out = String::new();
    for (i, syl) in syllabify(word)?.into_iter().enumerate() {
        let (key, tone) = *syl.first()?;
        let (onset, w, rhyme) = split_key(key);
        let id = ONSETS[onset].0;
        if apostrophe && i > 0 && id.is_empty() {
            out.push('\'');
        }
        out.push_str(id);
        let rid = RHYMES[rhyme].0;
        if w && t.onset_takes_w(onset as u8) {
            out.push('w');
            out.push_str(bases.get(rid)?);
        } else if w {
            // A vowel-initial syllable with medial w: the "w + an" spelling.
            let r = t
                .rhyme_roman
                .iter()
                .find(|r| r.rhyme as usize == rhyme && r.adds_w)?;
            out.extend(&r.roman);
        } else {
            out.push_str(bases.get(rid)?);
        }
        match tone {
            CREAKY => out.push('.'),
            HIGH => out.push(':'),
            _ => {}
        }
    }
    (!out.is_empty()).then_some(out)
}

/// First-suggestion and first-page accuracy (weighted by use) for a ruleset.
fn rules_accuracy(
    engine: &Engine,
    words: &[(String, f64)],
    bases: &HashMap<&str, &str>,
    apostrophe: bool,
) -> (f64, f64, f64, usize) {
    let typed: Vec<(String, f64, String)> = words
        .iter()
        .filter(|(w, _)| engine.dictionary().lookup(w).is_some())
        .filter_map(|(w, c)| Some((w.clone(), *c, romanize_rules(w, bases, apostrophe)?)))
        .collect();
    let t = parallel(&typed, 1, |(w, c, input), t| {
        t[0].add(rank(&engine.convert(input, LIMIT), w), *c);
    });
    let pct = |x: f64| 100.0 * x / t[0].weight.max(1.0);
    (
        pct(t[0].hits_w[0]),
        pct(t[0].hits_w[1]),
        pct(t[0].hits_w[2]),
        typed.len(),
    )
}

fn rules() {
    use burmese_ime_core::phonology::RHYMES;
    let engine = Engine::new();
    let words = corpus();
    let base: HashMap<&str, &str> = RULE_BASES.iter().copied().collect();
    let report = |label: &str, bases: &HashMap<&str, &str>, apostrophe: bool| {
        let (a1, a3, a9, n) = rules_accuracy(&engine, &words, bases, apostrophe);
        println!("{label:<28} first {a1:6.2}%  top3 {a3:6.2}%  first page {a9:6.2}%  ({n} words)");
    };
    report("ruleset without apostrophe", &base, false);
    report("ruleset", &base, true);
    // Every other spelling of each vowel / ending, one at a time.
    for (rid, _, _) in RHYMES.iter() {
        for alt in RHYME_ROMAN_ALTS(rid) {
            if Some(&alt.as_str()) == base.get(rid) {
                continue;
            }
            let mut b = base.clone();
            let alt: &'static str = Box::leak(alt.into_boxed_str());
            b.insert(rid, alt);
            report(&format!("{rid}: {alt}"), &b, true);
        }
    }
}

/// Spellings of rhyme `rid` that don't add a w and have no tone of their own.
#[allow(non_snake_case)]
fn RHYME_ROMAN_ALTS(rid: &str) -> Vec<String> {
    use burmese_ime_core::phonology::{HIGH as H, RHYME_ROMAN};
    RHYME_ROMAN
        .iter()
        .filter(|(_, r, w, _, prefs)| *r == rid && !w && prefs.first() != Some(&H))
        .map(|(roman, ..)| roman.to_string())
        .collect()
}

/// The ruleset's accuracy and its spellings, as JSON for the website.
fn rules_final() {
    let engine = Engine::new();
    let words = corpus();
    let base: HashMap<&str, &str> = RULE_BASES.iter().copied().collect();
    let (a1, a3, a9, n) = rules_accuracy(&engine, &words, &base, true);
    let bases: Vec<String> = RULE_BASES
        .iter()
        .map(|(r, b)| format!("[{},{}]", json_str(r), json_str(b)))
        .collect();
    let examples: Vec<String> = words
        .iter()
        .take(40)
        .filter_map(|(w, _)| {
            Some(format!(
                "[{},{}]",
                json_str(w),
                json_str(&romanize_rules(w, &base, true)?)
            ))
        })
        .collect();
    println!(
        "{{\"first\":{a1:.2},\"top3\":{a3:.2},\"first_page\":{a9:.2},\"words\":{n},\"bases\":[{}],\"examples\":[{}]}}",
        bases.join(","),
        examples.join(",")
    );
}
