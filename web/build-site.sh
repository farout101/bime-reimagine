#!/usr/bin/env bash
# Assemble the landing page and the existing WebAssembly editor for GitHub Pages.
set -euo pipefail
cd "$(dirname "$0")/.."

web/build.sh
mkdir -p dist/site
install -m644 web/site/theme.css web/site/theme.js web/site/site.css web/site/site.js web/site/logo.png web/site/metrics.json dist/site/
install -m644 web/index.html dist/site/editor.html
python3 - <<'PY'
from hashlib import sha256
from pathlib import Path

source = Path('web/site')
output = Path('dist/site')
footer = (source / 'footer.html').read_text(encoding='utf-8').rstrip().replace('__FOOTER_LOGO__', 'logo.png')
script_version = sha256((source / 'site.js').read_bytes()).hexdigest()[:12]
for name in ('index.html', 'about.html'):
    page = (source / name).read_text(encoding='utf-8')
    page = page.replace('<!-- Shared site footer -->', footer)
    page = page.replace('src="site.js"', f'src="site.js?v={script_version}"')
    (output / name).write_text(page, encoding='utf-8')
PY
