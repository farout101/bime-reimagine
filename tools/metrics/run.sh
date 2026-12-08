#!/usr/bin/env bash
# Measure the phonetic engine and update the numbers and charts on web/site/about.html.
#
#   tools/metrics/run.sh
#
# Needs: Rust and python3. Takes about 1 minute. Run it on an otherwise idle
# machine, on AC power.
set -euo pipefail
cd "$(dirname "$0")/../.."
RAW="$(mktemp -d)"
trap 'rm -rf "$RAW"' EXIT

echo "building…" >&2
cargo build -q --release -p burmese-ime-bench
BENCH=target/release/burmify-bench

$BENCH workload > "$RAW/workload.txt"
echo "startup (30 fresh processes)…" >&2
for _ in $(seq 30); do $BENCH startup; done > "$RAW/startup.jsonl"
echo "per-key latency…" >&2
$BENCH latency "$RAW/workload.txt" > "$RAW/native.json"
echo "accuracy…" >&2
BIME_HELDOUT_TRIPLES=tools/metrics/heldout-triples.tsv $BENCH accuracy > "$RAW/accuracy.json"

{
    echo "cpu=$(grep -m1 'model name' /proc/cpuinfo | cut -d: -f2- | sed 's/^ *//')"
    echo "threads=$(nproc)"
    echo "memory_gb=$(awk '/MemTotal/ {printf "%.0f", $2/1048576}' /proc/meminfo)"
    echo "os=$(. /etc/os-release && echo "$PRETTY_NAME")"
    echo "kernel=$(uname -r)"
    echo "rustc=$(rustc --version)"
    echo "commit=$(git rev-parse --short HEAD)"
    echo "date=$(date -u +%Y-%m-%d)"
} > "$RAW/env.txt"

python3 tools/metrics/report.py "$RAW"
