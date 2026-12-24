#!/bin/zsh
# Generate and capture every native-supported demo in one official gallery category
# (`line`, `bar`, `pie`, `scatter`, `map`, `tree`, ...). See VISUAL_INTERACTION_TESTING.md.
#
# DEMO_CAPTURE_BINARY: use this EChartsDemoGallery executable instead of building one.

set -euo pipefail

[[ $# -ge 1 ]] || {
  print -u2 "usage: $0 <category> [scenario-dir] [output-dir]"
  exit 2
}

category="$1"
repo_root="$(cd "$(dirname "$0")/.." && pwd)"
binary="${DEMO_CAPTURE_BINARY:-}"
scenario_root="${2:-$repo_root/build/$category-interaction-scenarios}"
output_root="${3:-$repo_root/build/$category-interaction-visuals}"

if [[ -z "$binary" ]]; then
  swift build --package-path "$repo_root/Examples/PainterGallery" --product EChartsDemoGallery
  binary="$(swift build --package-path "$repo_root/Examples/PainterGallery" --show-bin-path | tail -1)/EChartsDemoGallery"
fi
[[ -x "$binary" ]] || {
  print -u2 "EChartsDemoGallery binary is not executable: $binary"
  exit 2
}

mkdir -p "$scenario_root" "$output_root"
"$binary" --interaction-generate-category "$category" "$scenario_root"

passed=()
failed=()
scenarios=("$scenario_root"/"$category"-all-*.json(N))
total=${#scenarios}
(( total > 0 )) || { print -u2 "no scenario was generated for $category"; exit 1; }
index=0
for scenario in "${scenarios[@]}"; do
  index=$((index + 1))
  case_id="${scenario:t:r}"
  print "[$index/$total] $case_id"
  if DEMO_CAPTURE_BINARY="$binary" \
      "$repo_root/scripts/capture-interaction-visuals.sh" "$scenario" "$output_root"; then
    passed+=("$case_id")
  else
    failed+=("$case_id")
    print -u2 "FAILED $case_id"
  fi
done

print "$category interaction captures: ${#passed} passed, ${#failed} failed, $total total"
if (( ${#failed} > 0 )); then
  print -u2 "failed cases: ${(j:, :)failed}"
  exit 1
fi
