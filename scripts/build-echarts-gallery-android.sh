#!/usr/bin/env bash
#
# Build the Android gallery app (android/gallery) — the same gallery as scripts/build-echarts-gallery-ios.sh, with
# Compose: all charts on one page, and for each its source, which can be edited, next to the chart.
#
#   1. Sync the pinned upstream checkouts (scripts/sync-upstream.sh): the reference page shows their echarts.js.
#   2. Fetch QuickJS-ng, which runs the sources of the examples, into ./build/quickjs.
#   3. Draw the pictures of the first page with Tools/GalleryTool, a macOS tool,
#      if ./build/gallery-pictures does not have one for each example.
#   4. Build the Rust core for Android (always optimized; needs Rust and the NDK), and the app with Gradle.
#
# Usage:
#   scripts/build-echarts-gallery-android.sh              fast development build (debug)
#   scripts/build-echarts-gallery-android.sh --release    optimized, and packed into <out>/packages/ as an .apk, which is
#                                                         signed with the debug key of this Mac: to try it, not for a store
#   scripts/build-echarts-gallery-android.sh --run        install + launch on the connected device
#                                                         (ANDROID_SERIAL chooses one of several)
#   scripts/build-echarts-gallery-android.sh --thumbs     draw the pictures of the first page again
#   scripts/build-echarts-gallery-android.sh --out <dir>  put the package into <dir> instead of ./build
#   scripts/build-echarts-gallery-android.sh -h | --help
#
# ABI=arm64-v8a or ABI=x86_64 builds only that one, for the device at hand.

set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
APPLICATION_ID="io.github.andy_sheng.echarts.gallery"
QUICKJS_VERSION="v0.19.0"
QUICKJS_SHA256="755a7a2f1c432402e31d7b7e903be09ce30d73a3be6ed4c9f219e1c0621946c7"

CONFIG="debug"
RUN=0
THUMBS=0
OUT="$ROOT/build"

while [ "$#" -gt 0 ]; do
  case "$1" in
    --debug)   CONFIG="debug" ;;
    --release) CONFIG="release" ;;
    --run)     RUN=1 ;;
    --thumbs)  THUMBS=1 ;;
    --out)     shift; OUT="${1:?--out needs a path}" ;;
    -h|--help) sed -n '2,/^$/p' "$0"; exit 0 ;;
    *) echo "unknown arg: $1" >&2; exit 2 ;;
  esac
  shift
done

case "$OUT" in /*) ;; *) OUT="$ROOT/$OUT" ;; esac

say() { printf '\n\033[1;36m==>\033[0m %s\n' "$*"; }

source "$ROOT/scripts/build-prerequisites.sh"

say "1/4  Syncing pinned upstream checkouts"
prepare_upstream

say "2/4  QuickJS-ng $QUICKJS_VERSION"
QUICKJS="$ROOT/build/quickjs"
if [ "$(cat "$QUICKJS/.version" 2>/dev/null)" != "$QUICKJS_VERSION" ]; then
  FETCHED="$(mktemp -d)"
  trap 'rm -rf "$FETCHED"' EXIT
  curl -fsSL -o "$FETCHED/quickjs.zip" \
    "https://github.com/quickjs-ng/quickjs/releases/download/$QUICKJS_VERSION/quickjs-amalgam.zip"
  echo "$QUICKJS_SHA256  $FETCHED/quickjs.zip" | shasum -a 256 -c - >/dev/null \
    || { echo "ERROR: the download is not the file that this script expects" >&2; exit 1; }
  mkdir -p "$QUICKJS"
  unzip -q -o -j "$FETCHED/quickjs.zip" quickjs-amalgam.c quickjs.h -d "$QUICKJS"
  echo "$QUICKJS_VERSION" > "$QUICKJS/.version"
fi
echo "ok      ${QUICKJS#"$ROOT"/}"

say "3/4  Pictures of the first page"
draw_thumbnails "$THUMBS"

say "4/4  Building the app ($CONFIG)"
"$ROOT/scripts/build-android-core.sh"
VARIANT="$(tr '[:lower:]' '[:upper:]' <<< "${CONFIG:0:1}")${CONFIG:1}"
GRADLE_ARGS=(-p "$ROOT/android" ":gallery:assemble$VARIANT")
if [ -n "${ABI:-}" ]; then GRADLE_ARGS+=("-Pandroid.injected.build.abi=$ABI" "-Pandroid.injected.testOnly=false"); fi
"$ROOT/android/gradlew" "${GRADLE_ARGS[@]}"
# With a chosen ABI, Gradle leaves the package among the intermediates, as it does for Android Studio.
APK="$ROOT/android/gallery/build/outputs/apk/$CONFIG/gallery-$CONFIG.apk"
if [ -n "${ABI:-}" ]; then APK="$ROOT/android/gallery/build/intermediates/apk/$CONFIG/gallery-$CONFIG.apk"; fi
[ -f "$APK" ] || { echo "ERROR: there is no package at $APK" >&2; exit 1; }

if [ "$CONFIG" = "release" ]; then
  mkdir -p "$OUT/packages"
  cp "$APK" "$OUT/packages/ChartsNative-Gallery-Android.apk"
  APK="$OUT/packages/ChartsNative-Gallery-Android.apk"
fi
say "Done — $APK ($(du -h "$APK" | cut -f1 | tr -d ' '))"

ADB="$(command -v adb || echo "${ANDROID_HOME:-$HOME/Library/Android/sdk}/platform-tools/adb")"
echo "Install: adb install -r \"$APK\""
echo "Launch:  adb shell am start -n $APPLICATION_ID/.MainActivity"

if [ "$RUN" = 1 ]; then
  say "Installing + launching"
  "$ADB" install -r "$APK"
  "$ADB" shell am start -n "$APPLICATION_ID/.MainActivity"
fi
