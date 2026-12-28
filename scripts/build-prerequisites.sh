# Sourced by the scripts/build-*.sh gallery scripts, which set ROOT and OUT: prepares the pinned
# checkouts, says in plain words what is missing, and copies what the staged apps need.

# upstream/echarts and upstream/zrender, which the reference panes show. Required.
prepare_upstream() {
  if ! "$ROOT/scripts/sync-upstream.sh"; then
    echo "ERROR: the pinned upstream checkouts are missing or out of date and could not be fetched (see above)." >&2
    echo "       scripts/sync-upstream.sh needs the network after a clone and after a change of upstream/upstream.lock." >&2
    echo "       scripts/sync-upstream.sh --check shows what is missing." >&2
    exit 1
  fi
}

# RasterizerPainter, the independent repository of the Metal painter, which Examples/PainterGallery depends on.
require_rasterizer_painter() {
  if [ ! -f "$ROOT/RasterizerPainter/Package.swift" ]; then
    echo "ERROR: the RasterizerPainter repository is missing in $ROOT/RasterizerPainter." >&2
    echo "       Examples/PainterGallery needs it, see its README.md." >&2
    echo "       The core package and the ECharts galleries for iOS and macOS build without it." >&2
    exit 1
  fi
}

# The files that the one-page galleries read at run time, for an app that cannot see the source checkout: the demo
# assets and the JavaScript files of upstream, at their paths in the repository (see Upstream.repoRoot).
copy_repository() {
  local to="$1" file
  /usr/bin/ditto "$ROOT/assets" "$to/assets"
  for file in dist/echarts.js test/lib/ecStat.min.js test/lib/ecSimpleTransform.js; do
    mkdir -p "$(dirname "$to/upstream/echarts/$file")"
    cp "$ROOT/upstream/echarts/$file" "$to/upstream/echarts/$file"
  done
}

# The pictures of the first page of the galleries, copied to $1. Draws them with Tools/GalleryThumbnails, a macOS
# tool, if build/gallery-thumbs does not have one for each demo, or if $2 is 1.
copy_thumbnails() {
  local thumbs="$ROOT/build/gallery-thumbs" tool
  local args=(--package-path "$ROOT" --scratch-path "$ROOT/build/swiftpm-tool" -c release --product GalleryThumbnails)
  if [ "${2:-0}" = 1 ] || [ ! -f "$thumbs/.complete" ]; then
    swift build "${args[@]}"
    tool="$(swift build "${args[@]}" --show-bin-path | tail -1)/GalleryThumbnails"
    rm -rf "$thumbs"
    mkdir -p "$thumbs"
    # A few processes, because each holds the data of its demos.
    "$tool" --list | xargs -n 12 -P 6 "$tool" "$thumbs" --width 480
    touch "$thumbs/.complete"
  fi
  /usr/bin/ditto "$thumbs" "$1"
  rm -f "$1/.complete"
  echo "ok      $(ls "$1" | wc -l | tr -d ' ') pictures"
}

# Keeps a staging directory inside the repository out of git.
ignore_staging_dir() {
  local pattern gi="$ROOT/.gitignore"
  case "$OUT" in "$ROOT"/*) pattern="/${OUT#"$ROOT"/}/" ;; *) return 0 ;; esac
  if git -C "$ROOT" check-ignore -q "$OUT/x" 2>/dev/null; then return 0; fi
  if [ -f "$gi" ] && ! grep -qxF "$pattern" "$gi"; then
    printf '\n# Staged gallery .app (local dev/test artifact, built by scripts/build-*.sh)\n%s\n' "$pattern" >> "$gi"
    echo "added '$pattern' to .gitignore"
  fi
}
