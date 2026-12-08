#!/usr/bin/env python3
"""Fill the generated parts of web/site/typing.html and web/site/engine.html
from the engine itself, so the typing guide can't drift from what it does.

    tools/site/guide.py            (needs target/release/burmify-bench: cargo build --release -p burmese-ime-bench)

Replaces everything between <!-- guide:NAME:start --> and <!-- guide:NAME:end -->:
spelling tables (from the engine's tables), the ruleset and its measured
accuracy (`burmify-bench rules --final`), and every example conversion
(`burmify-bench guide`): the suggestions shown are the engine's real ones.
"""

import json
import re
import subprocess
import sys
from html import escape
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
BENCH = ROOT / "target/release/burmify-bench"
PAGES = [ROOT / "web/site/typing.html", ROOT / "web/site/engine.html"]

# Example groups: name -> inputs ("context words|input" for context).
EXAMPLES = {
    "quick": ["mingalarpar", "kyayzutinpartal", "naykaunglar", "kyaungthar", "atwak", "thwarmal"],
    "rules": ["par", "lar", "lar.", "lar:", "tal", "hmar", "myar:", "thwar:", "tway", "ka'ar"],
    "tones": ["nay", "nay.", "nay:", "kar", "kar.", "kar:", "thar", "thar:"],
    "aspiration": ["tar", "htar", "pyit", "hpyit", "sar", "hsar", "kaw", "khaw"],
    "voicing": ["par", "bar", "tar", "dar", "zay", "say"],
    "kych": ["kya", "kyay", "chay", "chit", "kyit"],
    "medials": ["kyaung", "pyaw", "pyaw:", "mya"],
    "ths": ["thar", "sar", "tar", "thit", "sit"],
    "yr": ["yar", "rar", "ywar", "rwar"],
    "hclusters": ["hmar", "mhar", "hnit", "nhit", "hla", "shi"],
    "endings": ["lat", "lap", "lak", "twak", "lit", "leik", "kan", "kam"],
    "w": ["tway", "htway", "twet", "htwet", "wunkyi", "mun"],
    "split": ["kaar", "ka'ar", "ka-ar"],
    "vowel": ["ar", "amay", "ahmay", "ein", "ay:"],
    "loan": ["vaiyat", "awgoat", "sekkayit", "onlaing"],
    "context": ["pyi", "မြန်မာ|pyi"],
    # engine.html
    "score": ["kar", "kar:", "thar", "lak"],
    "split-engine": ["naykaunglar", "thwarmal"],
    "context-engine": ["pyi", "မြန်မာ|pyi"],
}


def run(*args):
    out = subprocess.run([str(BENCH), *args], capture_output=True, text=True, check=True)
    return json.loads(out.stdout)


def my(text):
    return f'<span lang="my">{escape(text)}</span>'


def examples_table(rows, costs=False, limit=3):
    head = "<th scope=\"col\">Type</th><th scope=\"col\">First suggestion</th><th scope=\"col\">Next in the list</th>"
    if costs:
        head = "<th scope=\"col\">Type</th><th scope=\"col\">Suggestions, with their score (lower is better)</th>"
    body = []
    for r in rows:
        typed = f"<code>{escape(r['input'])}</code>"
        if r["context"]:
            typed += f"<br><small>after {my(' '.join(r['context']))}</small>"
        cands = r["candidates"]
        if costs:
            items = []
            for c in cands[:limit]:
                parts = " + ".join(
                    my(t) + (f" <small>({src})</small>" if src != "dictionary" else "") for t, src in c["segments"]
                )
                items.append(f"{parts} <small class=\"score\">{c['cost']:.1f}</small>")
            body.append(f"<tr><th scope=\"row\">{typed}</th><td>{'<br>'.join(items)}</td></tr>")
        else:
            first = my(cands[0]["text"]) if cands else "–"
            rest = " · ".join(my(c["text"]) for c in cands[1:limit])
            body.append(f"<tr><th scope=\"row\">{typed}</th><td class=\"first\">{first}</td><td>{rest}</td></tr>")
    return (
        f'<div class="table-wrap"><table class="latency-table examples"><thead><tr>{head}</tr></thead>'
        f'<tbody>{"".join(body)}</tbody></table></div>'
    )


def onset_table(onsets):
    rows = []
    for o in onsets:
        main = o["id"]
        others = [r for r, p in o["romans"] if r != main and p == 0]
        loose = [f"{r}" for r, p in o["romans"] if r != main and p > 0]
        burmese = " ".join(my(b) for b in o["burmese"])
        label = f"<code>{escape(main)}</code>" if main else "<em>nothing</em> (start with the vowel)"
        extra = ", ".join(f"<code>{escape(r)}</code>" for r in others) or "–"
        close = ", ".join(f"<code>{escape(r)}</code>" for r in loose) or "–"
        rows.append(f"<tr><td>{burmese}</td><th scope=\"row\">{label}</th><td>{extra}</td><td>{close}</td></tr>")
    return (
        '<div class="table-wrap"><table class="latency-table spelling"><thead><tr>'
        '<th scope="col">Burmese</th><th scope="col">Rule</th><th scope="col">Also accepted</th>'
        '<th scope="col">Also matches (ranked lower)</th></tr></thead>'
        f'<tbody>{"".join(rows)}</tbody></table></div>'
    )


def rhyme_table(rhymes, bases, checked):
    rows = []
    for r in rhymes:
        if r["checked"] != checked or r["id"] not in bases:
            continue
        base = bases[r["id"]]
        exact = [s for s, w, p, pref in r["romans"] if s != base and not w and p <= 0.3 and pref != 3]
        tone_words = [s for s, w, p, pref in r["romans"] if pref == 3 and not w]
        with_w = [s for s, w, p, pref in r["romans"] if w]
        other = ", ".join(f"<code>{escape(s)}</code>" for s in exact) or "–"
        if tone_words:
            other += "; high tone: " + ", ".join(f"<code>{escape(s)}</code>" for s in tone_words)
        if with_w:
            other += "; with w: " + ", ".join(f"<code>{escape(s)}</code>" for s in with_w)
        if checked:
            form = next((f for f in r["forms"] if f), None)
            rows.append(
                f"<tr><th scope=\"row\"><code>{escape(base)}</code></th><td>{my(form) if form else '–'}</td><td>{other}</td></tr>"
            )
        else:
            creaky, low, high = r["forms"]
            cell = lambda form, mark: f"{my(form)} <code>k{escape(base)}{mark}</code>" if form else "–"
            rows.append(
                f"<tr><th scope=\"row\"><code>{escape(base)}</code></th><td>{cell(low, '')}</td>"
                f"<td>{cell(creaky, '.')}</td><td>{cell(high, ':')}</td><td>{other}</td></tr>"
            )
    if checked:
        head = '<th scope="col">Rule</th><th scope="col">Burmese (with က)</th><th scope="col">Also accepted</th>'
    else:
        head = ('<th scope="col">Rule</th><th scope="col">Low (no mark)</th><th scope="col">Creaky <code>.</code></th>'
                '<th scope="col">High <code>:</code></th><th scope="col">Also accepted</th>')
    return (f'<div class="table-wrap"><table class="latency-table spelling"><thead><tr>{head}</tr></thead>'
            f'<tbody>{"".join(rows)}</tbody></table></div>')


def main():
    if not BENCH.exists():
        sys.exit("build the bench first: cargo build --release -p burmese-ime-bench")
    inputs = sorted({i for group in EXAMPLES.values() for i in group})
    data = run("guide", *inputs)
    rules = run("rules", "--final")
    conv = {("|".join([" ".join(c["context"]), c["input"]]) if c["context"] else c["input"]): c
            for c in data["conversions"]}
    bases = dict(rules["bases"])

    blocks = {name: examples_table([conv[i] for i in group]) for name, group in EXAMPLES.items()}
    for name in ("score", "split-engine", "context-engine"):
        blocks[name] = examples_table([conv[i] for i in EXAMPLES[name]], costs=True, limit=4)
    blocks["consonants"] = onset_table(data["onsets"])
    blocks["vowels"] = rhyme_table(data["rhymes"], bases, False)
    blocks["stops"] = rhyme_table(data["rhymes"], bases, True)
    blocks["rules-accuracy"] = (
        f'<div class="metric-tiles"><div><strong>{rules["first"]:.1f}%</strong><span>first suggestion</span>'
        f'<small>following the rules, weighted by how common words are</small></div>'
        f'<div><strong>{rules["top3"]:.1f}%</strong><span>within the first three</span><small>the rest: same sound and tone, different spelling</small></div>'
        f'<div><strong>{rules["first_page"]:.2f}%</strong><span>on the first page</span><small>of {rules["words"]:,} dictionary words</small></div></div>'
    )
    blocks["rules-common"] = (
        '<div class="table-wrap"><table class="latency-table examples"><thead><tr><th scope="col">Word</th>'
        '<th scope="col">By the rules</th><th scope="col">Word</th><th scope="col">By the rules</th></tr></thead><tbody>'
        + "".join(
            "<tr>" + "".join(f"<td>{my(w)}</td><td><code>{escape(r)}</code></td>" for w, r in rules["examples"][i:i + 2]) + "</tr>"
            for i in range(0, min(len(rules["examples"]), 24), 2)
        )
        + "</tbody></table></div>"
    )
    blocks["stats"] = (f"{data['dictionary_words']:,} dictionary entries from {data['corpus_words']:,} "
                       f"words in the myWord corpus")

    for page in PAGES:
        html = page.read_text(encoding="utf-8")
        for name, block in blocks.items():
            html, n = re.subn(
                rf"(<!-- guide:{re.escape(name)}:start -->).*?(<!-- guide:{re.escape(name)}:end -->)",
                lambda m: m.group(1) + block + m.group(2), html, flags=re.S)
        page.write_text(html, encoding="utf-8")
        print(f"updated {page.relative_to(ROOT)}", file=sys.stderr)


if __name__ == "__main__":
    main()
