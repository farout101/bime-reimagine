#!/usr/bin/env python3
"""Summarise a tools/metrics/run.sh measurement of the phonetic engine and write it
into the website.

    tools/metrics/report.py <raw dir>        (run.sh calls this)
    tools/metrics/report.py --render         (re-render from web/site/metrics.json)

Writes web/site/metrics.json (the summary) and replaces the part of
web/site/about.html between <!-- metrics:start --> and <!-- metrics:end -->.
Charts are static SVG, styled by the site's CSS variables, so they follow the
light/dark theme and work without JavaScript.
"""

import json
import math
import re
import statistics
import sys
from html import escape
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
SUMMARY = ROOT / "web/site/metrics.json"
ABOUT = ROOT / "web/site/about.html"
MAX_LEN = 30  # chart typing-length axis: ≥ 300 key presses per length up to here
BUCKETS = [(1, 5), (6, 10), (11, 20), (21, 30)]


# ------------------------------------------------------------------ summarising

def pct(sorted_vals, p):
    """Nearest-rank percentile of an already sorted list."""
    if not sorted_vals:
        return None
    k = max(0, math.ceil(p / 100 * len(sorted_vals)) - 1)
    return sorted_vals[k]


def dist(values_us):
    v = sorted(values_us)
    return {
        "n": len(v),
        "p50_ms": pct(v, 50) / 1000,
        "p90_ms": pct(v, 90) / 1000,
        "p95_ms": pct(v, 95) / 1000,
        "p99_ms": pct(v, 99) / 1000,
        "max_ms": v[-1] / 1000,
        "mean_ms": statistics.fmean(v) / 1000,
    }


def latency_summary(samples):
    by_len = {}
    for length, us in samples:
        by_len.setdefault(length, []).append(us)
    return {
        "overall": dist([us for _, us in samples]),
        "buckets": [
            {"letters": f"{a}–{b}", **dist([us for n, us in samples if a <= n <= b])}
            for a, b in BUCKETS
        ],
        "by_length": [
            {"letters": n, **dist(by_len[n])} for n in sorted(by_len) if n <= MAX_LEN
        ],
    }


def spread(rows, key):
    v = [r[key] for r in rows]
    return {"median": statistics.median(v), "min": min(v), "max": max(v)}


def summarise(raw):
    raw = Path(raw)
    env = dict(line.split("=", 1) for line in (raw / "env.txt").read_text().splitlines())
    startup = [json.loads(l) for l in (raw / "startup.jsonl").read_text().splitlines() if l]
    native = json.loads((raw / "native.json").read_text())
    workload = [l for l in (raw / "workload.txt").read_text().splitlines() if l]
    accuracy = json.loads((raw / "accuracy.json").read_text())
    accuracy.pop("examples", None)
    return {
        "environment": env,
        "workload": {
            "phrases": len(workload),
            "letters": sum(map(len, workload)),
            "longest": max(map(len, workload)),
            "timed_passes": 3,
        },
        "startup": {
            "runs": len(startup),
            "engine_ms": spread(startup, "engine_ms"),
            "first_key_ms": spread(startup, "first_key_ms"),
            "engine_memory_mb": statistics.median(
                (r["rss_engine_kb"] - r["rss_before_kb"]) / 1024 for r in startup),
            "process_memory_mb": statistics.median(r["peak_rss_kb"] / 1024 for r in startup),
        },
        "latency": latency_summary(native["samples"]),
        "accuracy": accuracy,
    }


# ------------------------------------------------------------------ formatting

def ms(x):
    if x < 1:
        return f"{x:.2f} ms"
    if x < 10:
        return f"{x:.1f} ms"
    return f"{x:,.0f} ms"


def p(x, digits=1):
    return f"{x:.{digits}f}%"


def nice_max(v):
    step = 10 ** math.floor(math.log10(v))
    for m in (1, 1.2, 1.6, 2, 2.4, 3, 4, 5, 6, 8, 10):
        if m * step >= v:
            return m * step
    return 10 * step


def bar_path(x, y, w, h, r=4):
    """Bar anchored at x (square end) with a rounded data end on the right."""
    r = min(r, w, h / 2)
    if w <= 0:
        return ""
    return (f"M{x:.1f},{y:.1f}h{w - r:.1f}a{r},{r} 0 0 1 {r},{r}v{h - 2 * r:.1f}"
            f"a{r},{r} 0 0 1 {-r},{r}h{-(w - r):.1f}z")


def legend(items):
    return ('<div class="chart-legend">' + "".join(
        f'<span><i class="sw s{slot}"></i>{escape(label)}</span>' for label, slot in items) + "</div>")


# ------------------------------------------------------------------ charts

def latency_chart(m):
    W, H = 680, 330
    L, R, T, B = 52, 168, 14, 44
    pw, ph = W - L - R, H - T - B
    rows = m["latency"]["by_length"]
    series = [("Median", 1, [(r["letters"], r["p50_ms"]) for r in rows]),
              ("95th percentile", 2, [(r["letters"], r["p95_ms"]) for r in rows])]
    ymax = nice_max(max(v for _, _, pts in series for _, v in pts) * 1.08)
    xs = lambda n: L + (n - 1) / (MAX_LEN - 1) * pw
    ys = lambda v: T + ph - v / ymax * ph
    tick = ymax / 4
    g = [f'<svg class="chart" viewBox="0 0 {W} {H}" role="img" aria-labelledby="lat-title lat-desc">',
         '<title id="lat-title">Time to process one key, by how many letters have been typed</title>',
         '<desc id="lat-desc">Processing time stays low as the unfinished input grows, because each '
         f'key press reuses the previous search: {ms(rows[-1]["p50_ms"])} (median) at {MAX_LEN} letters.</desc>']
    for i in range(5):
        v = i * tick
        y = ys(v)
        g.append(f'<line class="grid" x1="{L}" x2="{L + pw}" y1="{y:.1f}" y2="{y:.1f}"/>')
        g.append(f'<text class="tick" x="{L - 8}" y="{y + 4:.1f}" text-anchor="end">{v:g}</text>')
    for n in (1, 5, 10, 15, 20, 25, 30):
        g.append(f'<text class="tick" x="{xs(n):.1f}" y="{T + ph + 18}" text-anchor="middle">{n}</text>')
    g.append(f'<line class="axis" x1="{L}" x2="{L + pw}" y1="{T + ph}" y2="{T + ph}"/>')
    g.append(f'<text class="axis-label" x="{L + pw / 2}" y="{H - 6}" text-anchor="middle">Letters typed so far</text>')
    g.append(f'<text class="axis-label" transform="translate(13 {T + ph / 2}) rotate(-90)" text-anchor="middle">ms per key</text>')
    ends = []
    for label, slot, pts in series:
        d = " ".join(f"{'M' if i == 0 else 'L'}{xs(n):.1f},{ys(v):.1f}" for i, (n, v) in enumerate(pts))
        g.append(f'<path class="line s{slot}" d="{d}"/>')
        n, v = pts[-1]
        g.append(f'<circle class="dot s{slot}" cx="{xs(n):.1f}" cy="{ys(v):.1f}" r="4"/>')
        ends.append([ys(v), label, slot, v])
    for r in rows:
        tip = (f'{r["letters"]} letters: median {ms(r["p50_ms"])}, 95th percentile {ms(r["p95_ms"])}, '
               f'99th percentile {ms(r["p99_ms"])} ({r["n"]:,} key presses)')
        for v in (r["p50_ms"], r["p95_ms"]):
            g.append(f'<circle class="hit" cx="{xs(r["letters"]):.1f}" cy="{ys(v):.1f}" r="7"><title>{tip}</title></circle>')
    ends.sort()
    for i in range(1, len(ends)):
        ends[i][0] = max(ends[i][0], ends[i - 1][0] + 30)
    for y, label, slot, v in ends:
        x = L + pw + 12
        g.append(f'<line class="sw-line s{slot}" x1="{x}" x2="{x + 12}" y1="{y:.1f}" y2="{y:.1f}"/>')
        g.append(f'<text class="direct" x="{x + 17}" y="{y - 2:.1f}">{escape(label)}</text>')
        g.append(f'<text class="direct-sub" x="{x + 17}" y="{y + 12:.1f}">{ms(v)} at {MAX_LEN} letters</text>')
    g.append("</svg>")
    return legend([(label, slot) for label, slot, _ in series]) + "".join(g)


def accuracy_chart(a):
    rows = [(f"Words ranked {b['band']}", b["plain"]["top1"], b["marked"]["top1"]) for b in a["bands"]]
    rows.append(("All words, weighted by use", a["plain"]["top1_weighted"], a["marked"]["top1_weighted"]))
    W, rowh, bh, gap = 680, 52, 15, 4
    L, R, T = 190, 56, 8
    H = T + rowh * len(rows) + 30
    pw = W - L - R
    xs = lambda v: v / 100 * pw
    g = [f'<svg class="chart" viewBox="0 0 {W} {H}" role="img" aria-labelledby="acc-title acc-desc">',
         '<title id="acc-title">How often the intended word is the first suggestion, by how common the word is</title>',
         '<desc id="acc-desc">Typing tone marks raises first-suggestion accuracy in every band. '
         'Rare words are slightly harder than common ones.</desc>']
    for v in (0, 25, 50, 75, 100):
        x = L + xs(v)
        g.append(f'<line class="grid" x1="{x:.1f}" x2="{x:.1f}" y1="{T}" y2="{H - 26}"/>')
        g.append(f'<text class="tick" x="{x:.1f}" y="{H - 10}" text-anchor="middle">{v}%</text>')
    for i, (label, plain, marked) in enumerate(rows):
        y0 = T + i * rowh + (rowh - 2 * bh - gap) / 2
        if i == len(rows) - 1:
            g.append(f'<line class="axis" x1="0" x2="{W}" y1="{T + i * rowh:.1f}" y2="{T + i * rowh:.1f}"/>')
        g.append(f'<text class="cat" x="{L - 10}" y="{y0 + bh + 5:.1f}" text-anchor="end">{escape(label)}</text>')
        for j, (v, slot, name) in enumerate(((plain, 1, "without tone marks"), (marked, 2, "with tone marks"))):
            y = y0 + j * (bh + gap)
            g.append(f'<path class="bar s{slot}" d="{bar_path(L, y, xs(v), bh)}"><title>{escape(label)}, '
                     f'{name}: {p(v)} first suggestion</title></path>')
            g.append(f'<text class="value" x="{L + xs(v) + 6:.1f}" y="{y + bh - 3:.1f}">{p(v)}</text>')
    g.append(f'<line class="axis" x1="{L}" x2="{L}" y1="{T}" y2="{H - 26}"/>')
    g.append("</svg>")
    return legend([("Without tone marks (mingalarpar)", 1), ("With tone marks (. and :)", 2)]) + "".join(g)


# ------------------------------------------------------------------ page section

def table(head, body, caption=None):
    h = "".join(f'<th scope="col">{escape(c)}</th>' for c in head)
    rows = "".join("<tr>" + f'<th scope="row">{escape(r[0])}</th>'
                   + "".join(f"<td>{escape(str(c))}</td>" for c in r[1:]) + "</tr>" for r in body)
    cap = f"<caption>{escape(caption)}</caption>" if caption else ""
    return (f'<div class="table-wrap"><table class="latency-table">{cap}<thead><tr>{h}</tr></thead>'
            f'<tbody>{rows}</tbody></table></div>')


def details(summary, inner):
    return f'<details class="chart-data"><summary>{escape(summary)}</summary>{inner}</details>'


def render(m):
    env, a, s, lat, w = m["environment"], m["accuracy"], m["startup"], m["latency"], m["workload"]
    pr = a["pairs"]
    tiles = [
        (ms(lat["overall"]["p50_ms"]), "median time per key",
         f"95% of keys within {ms(lat['overall']['p95_ms'])}"),
        (p(a["plain"]["top1_weighted"], 0), "of typed words are the first suggestion",
         f"{p(a['plain']['top3_weighted'], 0)} within the first three"),
        (f"{s['engine_ms']['median'] / 1000:.2f} s", "to load the dictionary at startup",
         f"{a['dictionary_words']:,} entries"),
        (f"{s['engine_memory_mb']:.0f} MB", "of memory for the engine", "dictionary, word pairs and triples"),
    ]
    tile_html = '<div class="metric-tiles">' + "".join(
        f'<div><strong>{escape(v)}</strong><span>{escape(l)}</span><small>{escape(sub)}</small></div>'
        for v, l, sub in tiles) + "</div>"

    lat_rows = [(f"{bk['letters']} letters", ms(bk["p50_ms"]), ms(bk["p95_ms"]), ms(bk["p99_ms"]),
                 ms(bk["max_ms"]), f"{bk['n']:,}") for bk in lat["buckets"]]
    o = lat["overall"]
    lat_rows.append(("All key presses", ms(o["p50_ms"]), ms(o["p95_ms"]), ms(o["p99_ms"]), ms(o["max_ms"]),
                     f"{o['n']:,}"))

    rng = lambda d: f"{ms(d['median'])} ({ms(d['min'])}–{ms(d['max'])})"
    startup_rows = [
        ("Load the dictionary and build the index", rng(s["engine_ms"])),
        ("First key press after loading", rng(s["first_key_ms"])),
        ("Memory used by the engine", f"{s['engine_memory_mb']:.1f} MB"),
        ("Whole test process, peak", f"{s['process_memory_mb']:.1f} MB"),
    ]

    acc_rows = []
    for b in a["bands"]:
        acc_rows.append((f"Words ranked {b['band']} ({b['plain']['n']:,})",
                         p(b["plain"]["top1"]), p(b["plain"]["top3"]), p(b["plain"]["top9"]),
                         p(b["marked"]["top1"]), p(b["marked"]["top3"])))
    for label, key in (("All words, each counted once", ""), ("All words, weighted by use", "_weighted")):
        acc_rows.append((label, p(a["plain"]["top1" + key]), p(a["plain"]["top3" + key]),
                         p(a["plain"]["top9" + key]), p(a["marked"]["top1" + key]),
                         p(a["marked"]["top3" + key])))
    ctx_rows = [
        ("Second word, typed on its own", p(pr["next_word_alone"]["top1_weighted"]),
         p(pr["next_word_alone"]["top3_weighted"])),
        ("Second word, after the first was entered", p(pr["next_word_after"]["top1_weighted"]),
         p(pr["next_word_after"]["top3_weighted"])),
        ("Both words typed as one phrase", p(pr["phrase"]["top1_weighted"]), p(pr["phrase"]["top3_weighted"])),
    ]
    tri = a.get("triples") or {}
    for key, label in (("table", "common"), ("heldout", "rarer")):
        t = tri.get(key)
        if not t:
            continue
        ctx_rows += [
            (f"Third word of {t['n']:,} {label} triples, after only the word before",
             p(t["after_one"]["top1_weighted"]), p(t["after_one"]["top3_weighted"])),
            (f"… after the two words before", p(t["after_two"]["top1_weighted"]),
             p(t["after_two"]["top3_weighted"])),
            (f"… all three typed as one phrase", p(t["phrase"]["top1_weighted"]),
             p(t["phrase"]["top3_weighted"])),
        ]
    mw = a["misses_weighted"]

    return f"""<section id="performance" aria-labelledby="performance-title">
        <h2 id="performance-title">How fast and how accurate is the engine?</h2>
        <p>These numbers measure the phonetic engine itself: the Rust code that turns Latin letters into Burmese suggestions, shared by the Linux, Windows and macOS keyboards and the browser editor. A benchmark in the repository types {w['phrases']} phrases into it and checks its suggestions for every word in the dictionary. Measured on {escape(env['date'])} at commit <code>{escape(env['commit'])}</code>. <a href="#method">How they were measured</a>.</p>
        {tile_html}

        <h3>Speed per key press</h3>
        <p>Each key press updates the search for the best ways to split the unfinished input into syllables and words. The search is <strong>incremental</strong>: everything before the letter you just typed (or deleted) is reused from the previous key press, so a long phrase costs little more per key than a short word. A typical word is 2–8 letters. The engine takes a median of <strong>{ms(lat['buckets'][0]['p50_ms'])}</strong> per key for the first five letters and <strong>{ms(lat['buckets'][3]['p50_ms'])}</strong> for 21–30 letters. The slowest key press in {o['n']:,} took {ms(o['max_ms'])}. All of these are far below one screen frame (16.7 ms at 60 Hz), about the shortest delay a person can notice. Choosing a suggestion every few words keeps the input short.</p>
        <figure class="chart-figure">
          {latency_chart(m)}
          <figcaption>Engine processing time per key press. Hover over a point for its 99th percentile. The workload ({w['letters']:,} letters) was typed three times after a warm-up pass.</figcaption>
        </figure>
        {details("Show the numbers as a table", table(["Input length", "Median", "95th percentile", "99th percentile", "Slowest", "Key presses"], lat_rows))}

        <h3>Startup and memory</h3>
        <p>When the keyboard starts, the engine loads its {a['dictionary_words']:,} dictionary entries, {pr['n']:,} word pairs and {(a.get('triples') or {}).get('table', {}).get('n', 0):,} word triples, and indexes the words by sound. The table reports the first key press after this startup work.</p>
        {table(["Step", "Result"], startup_rows, f"Median of {s['runs']} fresh processes (fastest–slowest in brackets)")}

        <h3>Does it suggest the right word?</h3>
        <p>The benchmark typed each of the {a['typable']:,} words in the dictionary on its own, using the standard romanization from the <a href="https://github.com/farout101/bime-reimagine/blob/master/docs/USER_GUIDE.md#4-how-to-type-every-sound">typing guide</a>, and recorded where the word appeared among the suggestions. Weighted by how often each word appears in the myWord corpus, the word you meant is <strong>the first suggestion {p(a['plain']['top1_weighted'])} of the time</strong>, within the first three {p(a['plain']['top3_weighted'])} of the time, and on the first page of nine {p(a['plain']['top9_weighted'], 2)} of the time.</p>
        <p>Most misses are tone mix-ups. In {p(mw['tone_only'], 0)} of them (weighted by use), the first suggestion has the same syllables in a different tone, like <span lang="my">နေ</span> and <span lang="my">နေ့</span>. In another {p(mw['same_sound'], 0)}, it sounds identical but is spelled differently. Typing tone marks (<code>.</code> and <code>:</code>) settles most of these and raises the first-suggestion rate to {p(a['marked']['top1_weighted'])}.</p>
        <figure class="chart-figure">
          {accuracy_chart(a)}
          <figcaption>Share of words that came out as the first suggestion. Words are grouped by how common they are in the corpus (rank 1 is the most common word).</figcaption>
        </figure>
        {details("Show the numbers as a table", table(["Words", "First", "Top 3", "Top 9", "First, with tone marks", "Top 3, with tone marks"], acc_rows))}

        <h3>Using the words before</h3>
        <p>The engine also ranks a word by the one or two words before it: {pr['n']:,} word pairs from myWord, and word triples derived from myWord’s phrase pairs (myWord has no triple list of its own, but each pair of adjacent phrases holds three-word sequences). Common triples are in the engine’s table; the rarer ones below are real sequences too infrequent for it, which shows the table doesn’t get in the way of ordinary text. Weighted by use:</p>
        {table(["Case", "First suggestion", "Top 3"], ctx_rows)}

        <p><strong>What these numbers leave out.</strong> The words come from the same corpus that ranks the suggestions, and each was typed in one standard spelling. Personal spellings, names and words outside the corpus will do worse. On the other hand, the keyboard learns: after you pick a word once, it comes first for that spelling, which these numbers don't include.</p>

        <h3 id="method">How these were measured</h3>
        <ul class="method-list">
          <li><strong>Machine:</strong> {escape(env['cpu'])} ({env['threads']} threads, {env['memory_gb']} GB RAM), {escape(env['os'])}, Linux {escape(env['kernel'])}. The engine was built with {escape(env['rustc'].split(' (')[0])} in release mode, as in the published keyboards.</li>
          <li><strong>Typing workload:</strong> the 150 most common words, the 250 most common word pairs, and longer phrases chained from common pairs, up to {w['longest']} letters ({w['phrases']} phrases, {w['letters']:,} letters). Each phrase is typed one letter at a time and then cancelled with Esc, so nothing is learned between runs. One untimed warm-up pass is followed by three timed passes.</li>
          <li><strong>A key press</strong> is timed from the key reaching the engine until the new suggestions have been read back. The operating system's input path and drawing on screen are not included.</li>
          <li><strong>Accuracy</strong> uses a standard romanization generated from the engine's own spelling tables (for example <code>par</code>, <code>hmar</code>, <code>myarr</code>), with and without tone marks. A word counts as found when it is exactly one of the first 1, 3 or 9 suggestions.</li>
          <li><strong>Memory</strong> is the growth in resident memory while the engine loads.</li>
          <li><strong>Reproduce:</strong> run <code>tools/metrics/run.sh</code>. It regenerates this section and <a href="metrics.json">metrics.json</a>, the full summary behind it. Numbers will differ on other machines.</li>
        </ul>
      </section>"""


def main():
    if sys.argv[1:] == ["--render"]:
        m = json.loads(SUMMARY.read_text())
    elif len(sys.argv) == 2:
        m = summarise(sys.argv[1])
        SUMMARY.write_text(json.dumps(m, indent=1, ensure_ascii=False) + "\n")
    else:
        sys.exit(__doc__)
    page = ABOUT.read_text(encoding="utf-8")
    new, n = re.subn(r"(<!-- metrics:start -->).*?(\s*<!-- metrics:end -->)",
                     lambda mt: mt.group(1) + "\n      " + render(m) + mt.group(2), page, flags=re.S)
    if n != 1:
        sys.exit("about.html: metrics markers not found")
    ABOUT.write_text(new, encoding="utf-8")
    print(f"updated {ABOUT.relative_to(ROOT)} and {SUMMARY.relative_to(ROOT)}", file=sys.stderr)


if __name__ == "__main__":
    main()
