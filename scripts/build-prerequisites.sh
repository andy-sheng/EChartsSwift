# Sourced by the scripts/build-*.sh gallery scripts, which set ROOT and OUT: prepares the pinned
# checkouts and says in plain words what is missing.

# upstream/echarts and upstream/zrender, which the reference panes show. Required.
prepare_upstream() {
  if ! "$ROOT/scripts/sync-upstream.sh"; then
    echo "ERROR: the pinned upstream checkouts are missing or out of date and could not be fetched (see above)." >&2
    echo "       scripts/sync-upstream.sh needs the network after a clone and after a change of upstream/upstream.lock." >&2
    echo "       scripts/sync-upstream.sh --check shows what is missing." >&2
    exit 1
  fi
}

# RasterizerPainter, the independent repository of the Metal painter, which the macOS galleries depend on.
require_rasterizer_painter() {
  if [ ! -f "$ROOT/RasterizerPainter/Package.swift" ]; then
    echo "ERROR: the RasterizerPainter repository is missing in $ROOT/RasterizerPainter." >&2
    echo "       The macOS galleries need it, see Examples/PainterGallery/README.md." >&2
    echo "       The core package and the iOS gallery build without it." >&2
    exit 1
  fi
}

# Keeps a staging directory inside the repository out of git.
ignore_staging_dir() {
  local pattern gi="$ROOT/.gitignore"
  case "$OUT" in "$ROOT"/*) pattern="/${OUT#"$ROOT"/}/" ;; *) return 0 ;; esac
  if [ -f "$gi" ] && ! grep -qxF "$pattern" "$gi"; then
    printf '\n# Staged gallery .app (local dev/test artifact, built by scripts/build-*.sh)\n%s\n' "$pattern" >> "$gi"
    echo "added '$pattern' to .gitignore"
  fi
}
