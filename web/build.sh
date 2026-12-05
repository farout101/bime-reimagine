#!/usr/bin/env bash
# Build the engine to WebAssembly and embed it into a single, self-contained web/index.html.
set -euo pipefail
cd "$(dirname "$0")/.."
cargo build --release -p burmese-ime-wasm --target wasm32-unknown-unknown
WASM=target/wasm32-unknown-unknown/release/burmese_ime_wasm.wasm
python3 - "$WASM" web/index.template.html web/index.html <<'PY'
import base64, sys
wasm, tpl, out = sys.argv[1:]
b64 = base64.b64encode(open(wasm, 'rb').read()).decode()
html = open(tpl, encoding='utf-8').read().replace('__WASM_BASE64__', b64)
open(out, 'w', encoding='utf-8').write(html)
print(f"wrote {out} ({len(html)//1024} KB)")
PY
