#!/usr/bin/env bash
#
# Build the iOS EChartsDemoGallery test app — the same gallery as
# scripts/build-echarts-gallery.sh, but as a UIKit app for the iOS SIMULATOR, or for a phone: all charts on one
# page, and for each its source, which can be edited, next to the chart (shared code in Sources/GalleryCore).
#
#   1. Sync the pinned upstream checkouts (scripts/sync-upstream.sh).
#   2. Ensure upstream echarts's `dist/echarts.js` is present — the detail view's
#      web pane inlines this UMD bundle.
#   3. Build the Rust core for the simulator (always optimized; needs Rust), cross-compile
#      the EChartsDemoGalleryiOS SwiftPM product for the arm64 triple of it, link both,
#      and stage a self-contained .app bundle into ./build/.
#   4. Draw the pictures of the first page with Tools/GalleryTool, a macOS tool,
#      if ./build/gallery-pictures does not have one for each example.
#
# Usage:
#   scripts/build-echarts-gallery-ios.sh              fast development build (debug)
#   scripts/build-echarts-gallery-ios.sh --release    optimized, incremental release build
#   scripts/build-echarts-gallery-ios.sh --release-wmo maximum-optimization release build
#   scripts/build-echarts-gallery-ios.sh --run        install + launch in a booted iPhone simulator
#                                                     (boots the newest available iPhone if none is)
#   scripts/build-echarts-gallery-ios.sh --thumbs     draw the pictures of the first page again
#   scripts/build-echarts-gallery-ios.sh --device <file.mobileprovision>
#                                                     for the phones of this development profile, signed with its
#                                                     certificate, and packed into <out>/packages/ as an .ipa
#   scripts/build-echarts-gallery-ios.sh --out <dir>  stage into <dir> instead of ./build
#   scripts/build-echarts-gallery-ios.sh -h | --help

set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
DIST="$ROOT/upstream/echarts/dist/echarts.js"
TRIPLE="arm64-apple-ios15.0-simulator"
BUNDLE_ID="com.ios-chart.echartskit.EChartsDemoGalleryiOS"
# Keep cross-compiled artifacts and SwiftPM's build database separate from the
# host galleries. Sharing .build makes alternating iOS/macOS builds invalidate
# each other's build descriptions and incremental cache.
SCRATCH_PATH="$ROOT/build/swiftpm-ios"

CONFIG="debug"
WMO=0
RUN=0
THUMBS=0
PROFILE=""
OUT="$ROOT/build"

while [ "$#" -gt 0 ]; do
  case "$1" in
    --debug)       CONFIG="debug"; WMO=0 ;;
    --release)     CONFIG="release"; WMO=0 ;;
    --release-wmo) CONFIG="release"; WMO=1 ;;
    --run)     RUN=1 ;;
    --thumbs)  THUMBS=1 ;;
    --device)  shift; PROFILE="${1:?--device needs a .mobileprovision file}" ;;
    --out)     shift; OUT="${1:?--out needs a path}" ;;
    -h|--help) sed -n '2,/^$/p' "$0"; exit 0 ;;
    *) echo "unknown arg: $1" >&2; exit 2 ;;
  esac
  shift
done

case "$OUT" in /*) ;; *) OUT="$ROOT/$OUT" ;; esac

APP="$OUT/EChartsDemoGalleryiOS.app"
RUST_TARGET="aarch64-apple-ios-sim"
SDK="iphonesimulator"
PLATFORM="iPhoneSimulator"
if [ -n "$PROFILE" ]; then
  [ -f "$PROFILE" ] || { echo "ERROR: there is no profile at $PROFILE" >&2; exit 1; }
  if [ "$RUN" = 1 ]; then echo "ERROR: --run is for the simulator" >&2; exit 2; fi
  APP="$OUT/device/EChartsDemoGalleryiOS.app"
  TRIPLE="arm64-apple-ios15.0"
  RUST_TARGET="aarch64-apple-ios"
  SDK="iphoneos"
  PLATFORM="iPhoneOS"
fi

SWIFT_ARGS=(--scratch-path "$SCRATCH_PATH")
BUILD_MODE="$CONFIG"
if [ "$CONFIG" = "release" ]; then
  if [ "$WMO" = 1 ]; then
    BUILD_MODE="release, WMO"
    SWIFT_ARGS=(--scratch-path "$ROOT/build/swiftpm-ios-wmo")
  else
    BUILD_MODE="release, incremental -O"
    # The default build system of Swift 6.4 always asks for whole-module output in release and fails
    # with "unable to open dependencies file", so this mode keeps the native one.
    SWIFT_ARGS+=( --build-system native -Xswiftc -no-whole-module-optimization -Xswiftc -incremental )
  fi
fi

say() { printf '\n\033[1;36m==>\033[0m %s\n' "$*"; }

source "$ROOT/scripts/build-prerequisites.sh"

# ---------------------------------------------------------------------------
# 1. Sync upstream (clone/fetch each repo to the locked SHA + echarts dist).
# ---------------------------------------------------------------------------
say "1/4  Syncing pinned upstream checkouts"
prepare_upstream

# ---------------------------------------------------------------------------
# 2. Ensure upstream echarts's dist (the web-pane dependency) is present.
# ---------------------------------------------------------------------------
say "2/4  Ensuring upstream echarts dist (web pane inlines dist/echarts.js)"
if [ ! -f "$DIST" ]; then
  echo "ERROR: $DIST missing." >&2
  echo "       Re-run scripts/sync-upstream.sh to fetch the pinned echarts dist." >&2
  exit 1
fi
echo "ok      dist present ($(cd "$ROOT" && du -h "$DIST" | cut -f1)) — $DIST"

# ---------------------------------------------------------------------------
# 3. Cross-compile for the simulator and stage a launchable iOS .app.
# ---------------------------------------------------------------------------
say "3/4  Building EChartsDemoGalleryiOS ($BUILD_MODE, $TRIPLE) and staging .app into ${OUT#$ROOT/}"
build_rust_core "$RUST_TARGET"
# SwiftPM does not know the library, and would not link again when only that has changed. So its name has a checksum.
LIBRARIES="$ROOT/build/rust-core-ios/$RUST_TARGET"
LIBRARY="$LIBRARIES/libecharts_ffi-$(shasum "$RUST_CORE/libecharts_ffi.a" | cut -c1-16).a"
if [ ! -f "$LIBRARY" ]; then
  rm -rf "$LIBRARIES"
  mkdir -p "$LIBRARIES"
  cp "$RUST_CORE/libecharts_ffi.a" "$LIBRARY"
fi
SWIFT_ARGS+=(-Xlinker "$LIBRARY")
SDK_PATH="$(xcrun --sdk "$SDK" --show-sdk-path)"
swift build --package-path "$ROOT" -c "$CONFIG" --product EChartsDemoGalleryiOS \
  "${SWIFT_ARGS[@]}" --triple "$TRIPLE" --sdk "$SDK_PATH"
BIN_DIR="$(swift build --package-path "$ROOT" -c "$CONFIG" --product EChartsDemoGalleryiOS \
  "${SWIFT_ARGS[@]}" --triple "$TRIPLE" --sdk "$SDK_PATH" --show-bin-path | tail -1)"
BIN="$BIN_DIR/EChartsDemoGalleryiOS"
[ -x "$BIN" ] || { echo "ERROR: built binary not found at $BIN" >&2; exit 1; }

rm -rf "$APP"
mkdir -p "$APP"
cp "$BIN" "$APP/EChartsDemoGalleryiOS"

# iOS bundles are flat (no Contents/MacOS). UILaunchScreen (empty dict) opts into the modern
# launch screen so the app gets the device's full logical resolution instead of letterboxing.
cat > "$APP/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleName</key>            <string>EChartsDemoGalleryiOS</string>
    <key>CFBundleDisplayName</key>     <string>ChartsNative Gallery</string>
    <key>CFBundleExecutable</key>      <string>EChartsDemoGalleryiOS</string>
    <key>CFBundleIdentifier</key>      <string>com.ios-chart.echartskit.EChartsDemoGalleryiOS</string>
    <key>CFBundlePackageType</key>     <string>APPL</string>
    <key>CFBundleShortVersionString</key> <string>1.0</string>
    <key>CFBundleVersion</key>         <string>1</string>
    <key>MinimumOSVersion</key>        <string>15.0</string>
    <key>CFBundleSupportedPlatforms</key> <array><string>$PLATFORM</string></array>
    <key>UIDeviceFamily</key>          <array><integer>1</integer><integer>2</integer></array>
    <key>UILaunchScreen</key>          <dict/>
    <key>UIApplicationSceneManifest</key>
    <dict>
        <key>UIApplicationSupportsMultipleScenes</key><false/>
        <key>UISceneConfigurations</key><dict/>
    </dict>
    <key>UIApplicationSupportsIndirectInputEvents</key> <true/>
    <key>UISupportedInterfaceOrientations</key>
    <array>
        <string>UIInterfaceOrientationPortrait</string>
        <string>UIInterfaceOrientationPortraitUpsideDown</string>
        <string>UIInterfaceOrientationLandscapeLeft</string>
        <string>UIInterfaceOrientationLandscapeRight</string>
    </array>
</dict>
</plist>
PLIST

copy_repository "$APP/Repository"

# ---------------------------------------------------------------------------
# 4. The pictures of the first page.
# ---------------------------------------------------------------------------
say "4/4  Pictures of the first page"
copy_thumbnails "$APP/Thumbnails" "$THUMBS"

if [ -n "$PROFILE" ]; then
  if [ "$CONFIG" = "release" ]; then strip -x "$APP/EChartsDemoGalleryiOS"; fi
  # The path of this checkout, which is only for an app without the files above, names the user of this Mac.
  ROOT="$ROOT" LC_ALL=C perl -0777 -pi -e 's/\Q$ENV{ROOT}\E/"-" x length($&)/ge' "$APP/EChartsDemoGalleryiOS"
  cp "$PROFILE" "$APP/embedded.mobileprovision"

  # The entitlements of the profile, for this app, and the certificate of it that is in the keychain.
  SIGNING="$(mktemp -d)"
  trap 'rm -rf "$SIGNING"' EXIT
  security cms -D -i "$PROFILE" > "$SIGNING/profile.plist"
  plutil -extract Entitlements xml1 -o "$SIGNING/entitlements.plist" "$SIGNING/profile.plist"
  TEAM="$(plutil -extract TeamIdentifier.0 raw "$SIGNING/profile.plist")"
  plutil -replace application-identifier -string "$TEAM.$BUNDLE_ID" "$SIGNING/entitlements.plist"
  plutil -remove keychain-access-groups "$SIGNING/entitlements.plist" 2>/dev/null || true
  IDENTITIES="$(security find-identity -v -p codesigning | grep -v REVOKED || true)"
  IDENTITY=""
  for ((i = 0; i < $(plutil -extract DeveloperCertificates raw "$SIGNING/profile.plist"); i++)); do
    hash="$(plutil -extract "DeveloperCertificates.$i" raw "$SIGNING/profile.plist" | base64 -D | shasum | cut -c1-40 | tr a-f A-F)"
    if grep -q "$hash" <<< "$IDENTITIES"; then IDENTITY="$hash"; break; fi
  done
  [ -n "$IDENTITY" ] || { echo "ERROR: no certificate of the profile is in the keychain" >&2; exit 1; }
  codesign --force --sign "$IDENTITY" --entitlements "$SIGNING/entitlements.plist" "$APP"
  codesign --verify --strict "$APP"

  IPA="$OUT/packages/ChartsNative-Gallery-iOS.ipa"
  mkdir -p "$OUT/packages" "$SIGNING/Payload"
  rm -f "$IPA"
  /usr/bin/ditto "$APP" "$SIGNING/Payload/$(basename "$APP")"
  /usr/bin/ditto -c -k --keepParent --norsrc "$SIGNING/Payload" "$IPA"
  say "Done — $APP"
  echo "Package: $IPA ($(du -h "$IPA" | cut -f1 | tr -d ' '))"
  echo "Install: xcrun devicectl device install app --device <name> \"$APP\""
  exit 0
fi

# Ad-hoc sign — arm64 simulator binaries must carry a code signature to launch.
codesign --force --sign - "$APP" >/dev/null 2>&1 || true

say "Done — $APP"
echo "Install: xcrun simctl install booted \"$APP\""
echo "Launch:  xcrun simctl launch booted $BUNDLE_ID"

if [ "$RUN" = 1 ]; then
  # Reuse a booted device, else boot the newest available iPhone.
  DEVICE="$(xcrun simctl list devices booted | grep -Eo '[0-9A-F-]{36}' | head -1 || true)"
  if [ -z "$DEVICE" ]; then
    DEVICE="$(xcrun simctl list devices available | grep -E '^\s+iPhone' | grep -Eo '[0-9A-F-]{36}' | tail -1)"
    [ -n "$DEVICE" ] || { echo "ERROR: no available iPhone simulator found" >&2; exit 1; }
    say "Booting simulator $DEVICE"
    xcrun simctl boot "$DEVICE"
    xcrun simctl bootstatus "$DEVICE" -b
  fi
  open -a Simulator
  say "Installing + launching on $DEVICE"
  xcrun simctl install "$DEVICE" "$APP"
  xcrun simctl launch "$DEVICE" "$BUNDLE_ID"
fi
