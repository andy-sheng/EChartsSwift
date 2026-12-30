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

# The Rust core: for this Mac, or for the target $1 of rustc. Cargo only builds what has changed. Sets RUST_CORE to the
# directory with the library.
build_rust_core() {
  if ! command -v cargo >/dev/null; then
    echo "ERROR: cargo is missing. The galleries draw with the Rust core: install Rust, see https://rustup.rs." >&2
    exit 1
  fi
  if [ -z "${1:-}" ]; then
    "$ROOT/scripts/build-rust-core.sh"
    RUST_CORE="$ROOT/rust/target/release"
    return
  fi
  if ! rustup target list --installed | grep -qx "$1"; then rustup target add "$1"; fi
  (cd "$ROOT/rust" && cargo build --release -p ffi --target "$1")
  RUST_CORE="$ROOT/rust/target/$1/release"
}

# The files that the one-page galleries read at run time, for an app that cannot see the source checkout: the demo
# assets and echarts.js, at their paths in the repository (see GalleryFiles).
copy_repository() {
  local to="$1" file=upstream/echarts/dist/echarts.js
  /usr/bin/ditto "$ROOT/assets" "$to/assets"
  mkdir -p "$(dirname "$to/$file")"
  cp "$ROOT/$file" "$to/$file"
}

# The pictures of the first page of the galleries, in build/gallery-pictures. Draws them with Tools/GalleryTool, a macOS
# tool, if there is not one for each example, or if $1 is 1.
draw_thumbnails() {
  local thumbs="$ROOT/build/gallery-pictures" tool
  local args=(--package-path "$ROOT" --scratch-path "$ROOT/build/swiftpm-tool" -c release --product GalleryTool)
  if [ "${1:-0}" = 1 ] || [ ! -f "$thumbs/.complete" ]; then
    build_rust_core
    swift build "${args[@]}"
    tool="$(swift build "${args[@]}" --show-bin-path | tail -1)/GalleryTool"
    rm -rf "$thumbs"
    mkdir -p "$thumbs"
    # A few processes, because each holds the data of its examples.
    "$tool" --list | xargs -n 12 -P 6 "$tool" --render "$thumbs" --width 480
    touch "$thumbs/.complete"
  fi
  echo "ok      $(ls "$thumbs" | wc -l | tr -d ' ') pictures"
}

# The same, copied to $1. $2 is the argument of draw_thumbnails.
copy_thumbnails() {
  draw_thumbnails "${2:-0}"
  /usr/bin/ditto "$ROOT/build/gallery-pictures" "$1"
  rm -f "$1/.complete"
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
