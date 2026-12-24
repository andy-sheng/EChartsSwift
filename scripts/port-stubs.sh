#!/usr/bin/env bash
#
# Which demos silently depend on behaviour we never implemented?
#
# The port's most expensive bugs were not missing files — they were empty function BODIES inside
# files marked ported. `registerSubTypeDefaulter` was a no-op, so every axis written the way the
# official examples write them (`xAxis: { data: [...] }`, no `type`) quietly became a VALUE axis: a
# plausible chart, so nothing crashed and no test went red. It survived until an official example was
# rendered next to real echarts.
#
# A stub that CRASHES is harmless: it announces itself on day one. A stub that silently degrades can
# live for a year. This script converts the second kind into the first — it renders every demo and
# reports, per unimplemented behaviour, exactly which demos depend on it.
#
# Each demo runs in its OWN process: some still hit a `fatalError`, and an in-process sweep would be
# killed by the first one, losing the whole report to the very kind of gap it exists to find. A crash
# is itself a finding, so it is reported too.
#
# Usage:
#   scripts/port-stubs.sh            report against the debug build (builds it first)
#   scripts/port-stubs.sh --check    non-zero if a demo hits a stub that is not in the baseline below, if
#                                    a demo crashes, or if the baseline lists a stub that no demo hits any
#                                    more — so neither a new silent stub nor a stale baseline goes unnoticed
#
# Environment: JOBS (default 4), BIN (use this gallery executable instead of building one).
#
# To close a gap: implement it, delete its `PortStub.hit(...)` call, and drop its id from BASELINE.

set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"

# Stub ids known to be hit by a demo today, separated by spaces. This may only ever SHRINK.
BASELINE=""

CHECK=0
case "${1:-}" in
  "")        ;;
  --check)   CHECK=1 ;;
  -h|--help) sed -n '2,28p' "$0"; exit 0 ;;
  *)         echo "unknown arg: $1" >&2; exit 2 ;;
esac

if [ -z "${BIN:-}" ]; then
  # Always build: a report about an old executable is worse than none.
  swift build --package-path "$ROOT/Examples/PainterGallery" --product EChartsDemoGallery >&2
  BIN="$(swift build --package-path "$ROOT/Examples/PainterGallery" --show-bin-path)/EChartsDemoGallery"
fi
export BIN

TMP="$(mktemp -d)"; trap 'rm -rf "$TMP"' EXIT
export TMP
mkdir "$TMP/out"

"$BIN" --list | awk -F'\t' '$3 == "native:yes" { print $1 }' > "$TMP/demos.txt"
total=$(wc -l < "$TMP/demos.txt" | tr -d ' ')
[ "$total" -gt 0 ] || { echo "$BIN lists no native demos" >&2; exit 1; }

# The gallery prints: STUB \t id \t count \t consequence
tr '\n' '\0' < "$TMP/demos.txt" | xargs -0 -P "${JOBS:-4}" -I{} sh -c '
  exec 2>/dev/null
  "$BIN" --port-stubs "$1" > "$TMP/out/$1" || touch "$TMP/out/$1.crashed"
' sh {}

: > "$TMP/hits.tsv"; : > "$TMP/crashed.txt"
while read -r name; do
  if [ -e "$TMP/out/$name.crashed" ]; then echo "$name" >> "$TMP/crashed.txt"; continue; fi
  awk -F'\t' -v d="$name" '$1 == "STUB" { print $2 "\t" $4 "\t" d }' "$TMP/out/$name" >> "$TMP/hits.tsv"
done < "$TMP/demos.txt"
cut -f1 "$TMP/hits.tsv" | sort -u > "$TMP/ids.txt"

echo "swept $total native demos"
echo

if [ -s "$TMP/hits.tsv" ]; then
  echo "UNIMPLEMENTED BEHAVIOUR THAT DEMOS ACTUALLY DEPEND ON"
  echo
  while read -r id; do
    n=$(awk -F'\t' -v i="$id" '$1 == i { print $3 }' "$TMP/hits.tsv" | sort -u | wc -l | tr -d ' ')
    why=$(awk -F'\t' -v i="$id" '$1 == i { print $2; exit }' "$TMP/hits.tsv")
    printf '  %-58s %s demo(s)\n      %s\n' "$id" "$n" "$why"
  done < "$TMP/ids.txt"
  echo
else
  echo "no PORT-STUB hit by any demo"
  echo
fi

if [ -s "$TMP/crashed.txt" ]; then
  echo "CRASHED (a loud gap — these are the easy kind):"
  sed 's/^/  /' "$TMP/crashed.txt"
  echo
fi

if [ "$CHECK" = 1 ]; then
  status=0
  tr ' ' '\n' <<< "$BASELINE" | sed '/^$/d' | sort -u > "$TMP/baseline.txt"
  while read -r id; do
    echo "NEW SILENT STUB (not in scripts/port-stubs.sh BASELINE): $id" >&2; status=1
  done < <(comm -23 "$TMP/ids.txt" "$TMP/baseline.txt")
  while read -r id; do
    echo "STALE BASELINE (no demo hits it any more, remove it from scripts/port-stubs.sh): $id" >&2; status=1
  done < <(comm -13 "$TMP/ids.txt" "$TMP/baseline.txt")
  if [ -s "$TMP/crashed.txt" ]; then
    echo "$(wc -l < "$TMP/crashed.txt" | tr -d ' ') demo(s) crashed" >&2; status=1
  fi
  exit $status
fi
