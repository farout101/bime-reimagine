#!/usr/bin/env bash
# Assemble the landing page and the existing WebAssembly editor for GitHub Pages.
set -euo pipefail
cd "$(dirname "$0")/.."

web/build.sh
mkdir -p dist/site
install -m644 web/site/theme.css web/site/theme.js web/site/site.css web/site/site.js web/site/downloads.js web/site/logo.png web/site/metrics.json dist/site/
install -m644 web/index.html dist/site/editor.html
python3 - <<'PY'
import re
from hashlib import sha256
from pathlib import Path

source = Path('web/site')
output = Path('dist/site')
footer = (source / 'footer.html').read_text(encoding='utf-8').rstrip().replace('__FOOTER_LOGO__', 'logo.png')
scripts = ('site.js', 'downloads.js')
versions = {asset: sha256((source / asset).read_bytes()).hexdigest()[:12] for asset in (*scripts, 'site.css')}
for name in ('index.html', 'about.html', 'install.html', 'learning.html', 'typing.html', 'engine.html'):
    page = (source / name).read_text(encoding='utf-8')
    page = page.replace('<!-- Shared site footer -->', footer)
    # One navigation bar for every page (same links, same order, same width).
    links = [('./#try', 'Try it'), ('install.html', 'Install'), ('typing.html', 'Typing guide'),
             ('learning.html', 'How it learns'), ('./#faq', 'FAQ'), ('about.html', 'About'),
             ('https://github.com/farout101/bime-reimagine', 'GitHub')]
    nav = '<nav aria-label="Main navigation">\n' + '\n'.join(
        f'        <a href="{href}"' + (' aria-current="page"' if href == name else '') + f'>{label}</a>'
        for href, label in links) + '\n      </nav>'
    page = re.sub(r'<nav aria-label="Main navigation">.*?</nav>', lambda _m: nav, page, count=1, flags=re.S)
    for asset, version in versions.items():
        attribute = 'src' if asset in scripts else 'href'
        page = page.replace(f'{attribute}="{asset}"', f'{attribute}="{asset}?v={version}"')
    (output / name).write_text(page, encoding='utf-8')
PY
