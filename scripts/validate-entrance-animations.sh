#!/bin/zsh
# Capture the entrance animation of demos, native and echarts.js, and write a report with contact sheets.
# Resumable: demos that already have all frames are skipped.
#
# Usage: scripts/validate-entrance-animations.sh [output-dir] [demo-list.txt]
#   output-dir      default: build/entrance-animation-validation
#   demo-list.txt   one demo name per line; default: all native demos
# Environment: DEMO_CAPTURE_BINARY (skip the release build), ENTRANCE_OFFSETS, ENTRANCE_FORCE_WEB=1
set -euo pipefail

repo_root="$(cd "$(dirname "$0")/.." && pwd)"
output_root="${1:-$repo_root/build/entrance-animation-validation}"
demo_list="${2:-}"
offsets="${ENTRANCE_OFFSETS:-0,250,500,800,1200,1800,2600,4000}"
binary="${DEMO_CAPTURE_BINARY:-}"
force_web="${ENTRANCE_FORCE_WEB:-0}"
printf -v last_tag '%04d' "${offsets##*,}"

if [[ -z "$binary" ]]; then
  swift build --package-path "$repo_root/Examples/PainterGallery" -c release --product EChartsDemoGallery
  binary="$(swift build --package-path "$repo_root/Examples/PainterGallery" -c release --show-bin-path | tail -1)/EChartsDemoGallery"
fi
mkdir -p "$output_root"
if [[ -z "$demo_list" ]]; then
  demo_list="$output_root/demos.txt"
  "$binary" --list | awk -F '\t' '$3 == "native:yes" { print $1 }' > "$demo_list"
fi
if [[ ! -s "$demo_list" ]]; then
  print -u2 "missing or empty demo list: $demo_list"
  exit 2
fi

mkdir -p "$output_root/frames" "$output_root/logs"
total="$(wc -l < "$demo_list" | tr -d ' ')"
index=0

while IFS= read -r demo; do
  [[ -z "$demo" ]] && continue
  index=$((index + 1))
  demo_dir="$output_root/frames/$demo"
  mkdir -p "$demo_dir"
  print "[$index/$total] $demo"

  if [[ ! -f "$demo_dir/$demo.t$last_tag.native.png" && ! -f "$output_root/logs/$demo.native.failed" ]]; then
    if ! "$binary" --entrance-native "$demo" "$demo_dir" "$offsets" \
      > "$output_root/logs/$demo.native.log" 2>&1; then
      print "native capture failed" > "$output_root/logs/$demo.native.failed"
    fi
  fi
  if [[ "$force_web" == "1" || ( ! -f "$demo_dir/$demo.t$last_tag.web.png" && ! -f "$output_root/logs/$demo.web.failed" ) ]]; then
    if ! "$binary" --entrance-web "$demo" "$demo_dir" "$offsets" \
      > "$output_root/logs/$demo.web.log" 2>&1; then
      print "web capture failed" > "$output_root/logs/$demo.web.failed"
    fi
  fi
done < "$demo_list"

python3 "$repo_root/scripts/entrance-visual-report.py" "$output_root/frames" \
  --tsv "$output_root/report.tsv" \
  --contacts "$output_root/contacts"

print "visual report: $output_root/report.tsv"
print "contact sheets: $output_root/contacts"
print "capture failures: $(find "$output_root/logs" -name '*.failed' | wc -l | tr -d ' ')"
