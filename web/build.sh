#!/usr/bin/env bash
# Build the engine to WebAssembly and embed it into a single, self-contained web/index.html.
set -euo pipefail
cd "$(dirname "$0")/.."
cargo build --release -p burmese-ime-wasm --target wasm32-unknown-unknown
WASM=target/wasm32-unknown-unknown/release/burmese_ime_wasm.wasm
python3 - "$WASM" web/index.template.html web/site/theme.css web/site/theme.js web/site/logo.png web/site/footer.html LICENSE THIRD_PARTY_NOTICES.txt web/index.html <<'PY'
import base64, sys
from html import escape
wasm, tpl, theme, theme_script, logo, footer, license_file, notices_file, out = sys.argv[1:]
b64 = base64.b64encode(open(wasm, 'rb').read()).decode()
html = open(tpl, encoding='utf-8').read()
html = html.replace('/*__SITE_THEME__*/', open(theme, encoding='utf-8').read())
html = html.replace('/*__THEME_SCRIPT__*/', open(theme_script, encoding='utf-8').read())
logo_data = 'data:image/png;base64,' + base64.b64encode(open(logo, 'rb').read()).decode()
html = html.replace('__LOGO_DATA_URL__', logo_data)
footer_html = open(footer, encoding='utf-8').read().rstrip()
html = html.replace('<!-- Shared site footer -->', footer_html.replace('__FOOTER_LOGO__', logo_data))
html = html.replace('__PROJECT_LICENSE__', escape(open(license_file, encoding='utf-8').read()))
html = html.replace('__THIRD_PARTY_NOTICES__', escape(open(notices_file, encoding='utf-8').read()))
html = html.replace('__WASM_BASE64__', b64)
open(out, 'w', encoding='utf-8').write(html)
print(f"wrote {out} ({len(html)//1024} KB)")
PY
