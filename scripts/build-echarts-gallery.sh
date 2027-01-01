#!/usr/bin/env bash
#
# Build EChartsDemoGalleryMac, the AppKit app with all charts on one page, and for each its source, which can be
# edited, next to the chart — the twin of the iOS app of scripts/build-echarts-gallery-ios.sh.
#
# The staged .app has all files it needs, so it runs on another Mac too.
#
# The charts are drawn by the Rust core, which is built too when it has changed (always optimized; needs Rust).
# The command line tool that renders and compares the examples is another program: Tools/GalleryTool.
#
# Usage:
#   scripts/build-echarts-gallery.sh              fast development build (debug)
#   scripts/build-echarts-gallery.sh --release    optimized, incremental release build
#   scripts/build-echarts-gallery.sh --release-wmo maximum-optimization release build
#   scripts/build-echarts-gallery.sh --zip        also pack the app into <out>/packages/
#   scripts/build-echarts-gallery.sh --run        launch the app after building
#   scripts/build-echarts-gallery.sh --thumbs     draw the pictures of the first page again
#   scripts/build-echarts-gallery.sh --out <dir>  stage into <dir> instead of ./build
#   scripts/build-echarts-gallery.sh -h | --help

set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
PRODUCT="EChartsDemoGalleryMac"

CONFIG="debug"
WMO=0
ZIP=0
RUN=0
THUMBS=0
OUT="$ROOT/build"

while [ "$#" -gt 0 ]; do
  case "$1" in
    --debug)       CONFIG="debug"; WMO=0 ;;
    --release)     CONFIG="release"; WMO=0 ;;
    --release-wmo) CONFIG="release"; WMO=1 ;;
    --zip)     ZIP=1 ;;
    --run)     RUN=1 ;;
    --thumbs)  THUMBS=1 ;;
    --out)     shift; OUT="${1:?--out needs a path}" ;;
    -h|--help) sed -n '2,/^$/p' "$0"; exit 0 ;;
    *) echo "unknown arg: $1" >&2; exit 2 ;;
  esac
  shift
done

case "$OUT" in /*) ;; *) OUT="$ROOT/$OUT" ;; esac

SWIFT_ARGS=(--package-path "$ROOT" -c "$CONFIG" --product "$PRODUCT")
if [ "$CONFIG" = "release" ] && [ "$WMO" = 0 ]; then
  # The default build system of Swift 6.4 always asks for whole-module output in release and fails
  # with "unable to open dependencies file", so this mode keeps the native one.
  SWIFT_ARGS+=(--scratch-path "$ROOT/build/swiftpm-release-optimized" --build-system native
               -Xswiftc -no-whole-module-optimization -Xswiftc -incremental)
fi

say() { printf '\n\033[1;36m==>\033[0m %s\n' "$*"; }

source "$ROOT/scripts/build-prerequisites.sh"

say "1/4  Syncing pinned upstream checkouts"
prepare_upstream

say "2/4  Building the Rust core and $PRODUCT ($CONFIG)"
build_rust_core
swift build "${SWIFT_ARGS[@]}"
BIN="$(swift build "${SWIFT_ARGS[@]}" --show-bin-path | tail -1)/$PRODUCT"
[ -x "$BIN" ] || { echo "ERROR: built binary not found at $BIN" >&2; exit 1; }

say "3/4  Staging the app into ${OUT#$ROOT/}"
APP="$OUT/ChartsNative Gallery.app"
rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources" "$APP/Contents/Frameworks"
cp "$BIN" "$APP/Contents/MacOS/$PRODUCT"
cp "$RUST_CORE/libecharts_ffi.dylib" "$APP/Contents/Frameworks/"
# Local symbols, which are most of the file. Crash reports keep the names of the functions.
if [ "$CONFIG" = "release" ]; then strip -x "$APP/Contents/MacOS/$PRODUCT"; fi
# The path of this checkout, which is only for an app without the files below, names the user of this Mac.
ROOT="$ROOT" LC_ALL=C perl -0777 -pi -e 's/\Q$ENV{ROOT}\E/"-" x length($&)/ge' \
  "$APP/Contents/MacOS/$PRODUCT" "$APP/Contents/Frameworks/libecharts_ffi.dylib"
install_name_tool -add_rpath @executable_path/../Frameworks "$APP/Contents/MacOS/$PRODUCT" 2>/dev/null

cat > "$APP/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleName</key>            <string>ChartsNative Gallery</string>
    <key>CFBundleDisplayName</key>     <string>ChartsNative Gallery</string>
    <key>CFBundleExecutable</key>      <string>$PRODUCT</string>
    <key>CFBundleIdentifier</key>      <string>com.ios-chart.echartskit.$PRODUCT</string>
    <key>CFBundlePackageType</key>     <string>APPL</string>
    <key>CFBundleShortVersionString</key> <string>1.0</string>
    <key>CFBundleVersion</key>         <string>1</string>
    <key>CFBundleDevelopmentRegion</key> <string>zh_CN</string>
    <key>LSMinimumSystemVersion</key>  <string>12.0</string>
    <key>LSApplicationCategoryType</key> <string>public.app-category.developer-tools</string>
    <key>NSPrincipalClass</key>        <string>NSApplication</string>
    <key>NSHighResolutionCapable</key> <true/>
</dict>
</plist>
PLIST

copy_repository "$APP/Contents/Resources/Repository"

say "4/4  Pictures of the first page"
copy_thumbnails "$APP/Contents/Resources/Thumbnails" "$THUMBS"

# Ad-hoc: there is no Developer ID, so another Mac asks before it opens the app for the first time.
codesign --force --sign - "$APP/Contents/Frameworks/libecharts_ffi.dylib"
codesign --force --sign - "$APP"
codesign --verify --strict "$APP"
ignore_staging_dir

say "Done — $APP ($(du -sh "$APP" | cut -f1 | tr -d ' '))"
echo "Launch:  open \"$APP\""

if [ "$ZIP" = 1 ]; then
  ARCHIVE="$OUT/packages/ChartsNative-Gallery-macOS-$(lipo -archs "$BIN" | tr ' ' '-').zip"
  mkdir -p "$OUT/packages"
  rm -f "$ARCHIVE"
  # ditto keeps the signature and the attributes, which zip does not.
  /usr/bin/ditto -c -k --keepParent "$APP" "$ARCHIVE"
  echo "Package: $ARCHIVE ($(du -h "$ARCHIVE" | cut -f1 | tr -d ' '))"
fi

if [ "$RUN" = 1 ]; then open "$APP"; fi
