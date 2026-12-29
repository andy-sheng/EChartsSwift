#!/usr/bin/env bash
#
# Runs all examples of the gallery (assets/examples) in the real ECharts and in the Rust core, and compares every element
# of every recorded frame. It takes about a minute for each sweep. See rust/PORTING.md.
#
#   scripts/compare-examples.sh [--sweep pointer|dark|intervals] [--out <dir>] [regular expression of the names]
#
# Without a sweep: the first frame, one in the middle of the animation and the last one. `pointer` also hovers, clicks,
# scrolls, drags and resizes. `dark` has the dark theme, decals and the Chinese locale. `intervals` calls what an example
# has given to `setInterval` three times.
# What differs is in <dir>/compared*.txt, by default in build/compare-examples. The recordings are deleted if all is the same.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
OUT="$ROOT/build/compare-examples" SWEEP="" NAMES="."
while [ "$#" -gt 0 ]; do
  case "$1" in
    --sweep) SWEEP="$2"; shift ;;
    --out) OUT="$2"; shift ;;
    -h|--help) sed -n '3,13s/^# \{0,1\}//p' "$0"; exit 0 ;;
    *) NAMES="$1" ;;
  esac
  shift
done
mkdir -p "$OUT"
OUT="$(cd "$OUT" && pwd)"
rm -f "$OUT"/names*.txt "$OUT"/recorded*.jsonl "$OUT"/recorded*.txt "$OUT"/compared*.txt

# The debug build, which `cargo test` needs as well
TEST="$(cd "$ROOT/rust" && cargo test -p echarts --test charts --no-run 2>&1 | tee /dev/stderr | sed -n 's/.*(\(.*\)).*/\1/p' | tail -1)"

# Parts of the same size, by the size of the sources and of the data that they name
PARTS=8
node - "$ROOT" "$OUT" "$PARTS" "$NAMES" <<'JS'
const fs = require('fs');
const [root, out, parts, filter] = process.argv.slice(2);
const size = file => fs.statSync(`${root}/assets/${file}`).size;
const weight = name => 5e4 + size(`examples/${name}.js`) + 3 * Array.from(
    fs.readFileSync(`${root}/assets/examples/${name}.js`, 'utf8').matchAll(/{{(?:string:|base64:|)(data[\w./-]+)}}/g),
    ([, file]) => size(file)).reduce((a, b) => a + b, 0);
const names = JSON.parse(fs.readFileSync(`${root}/assets/examples/index.json`)).map(({name}) => name)
    .filter(name => new RegExp(filter).test(name)).map(name => [name, weight(name)]).sort((a, b) => b[1] - a[1]);
const groups = Array.from({length: +parts}, () => ({sum: 0, names: []}));
for (const [name, weight] of names) {
    const group = groups.reduce((a, b) => (b.sum < a.sum ? b : a));
    group.sum += weight;
    group.names.push(name);
}
groups.filter(({names}) => names.length)
    .forEach(({names}, i) => fs.writeFileSync(`${out}/names${i}.txt`, `^(${names.join('|')})$`));
JS

cd "$ROOT/rust/crates/echarts"
export SWEEP
if [ "$SWEEP" = intervals ]; then export INTERVALS=3; fi
for names in "$OUT"/names*.txt; do
  part="${names##*/names}"
  part="${part%.txt}"
  (
    DEMOS="$(cat "$names")" OUT="$OUT/recorded$part.jsonl" \
      node --max-old-space-size=8000 "$ROOT/Oracle/dump-charts.js" > "$OUT/recorded$part.txt" 2>&1 || true
    TZ=America/New_York CASES="$OUT/recorded$part.jsonl" SHOW=1000 "$ROOT/rust/$TEST" > "$OUT/compared$part.txt" 2>&1 || true
  ) &
done
wait

grep -hv ' cases, ' "$OUT"/recorded*.txt || true
recorded="$(cat "$OUT"/recorded*.jsonl | wc -l | tr -d ' ')"
different="$(awk '/^[0-9]+ of [0-9]+ cases differ/ {n += $1} END {print n + 0}' "$OUT"/compared*.txt)"
grep -hoE '^[a-zA-Z0-9-]+: (after step|panic|callback|the number).{0,160}' "$OUT"/compared*.txt || true
echo "$((recorded - different)) of $recorded examples are identical${SWEEP:+ (sweep $SWEEP)}; details in ${OUT#"$ROOT"/}/compared*.txt"
if [ "$different" = 0 ]; then rm -f "$OUT"/recorded*.jsonl; else exit 1; fi
