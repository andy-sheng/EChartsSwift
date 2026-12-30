#!/bin/bash
# Runs the tests of the Rust core's Swift API in an iOS simulator: those of the UIKit view need one, and `swift test` runs
# on macOS. Without a booted simulator the script makes one of its own, and deletes it at the end.
#
#   scripts/test-ios.sh [<TestCase>[/<method>]]    default: EChartsViewUIKitTests
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
ONLY="${1:-EChartsViewUIKitTests}"

source "$ROOT/scripts/build-prerequisites.sh"
build_rust_core aarch64-apple-ios-sim

SDK="$(xcrun --sdk iphonesimulator --show-sdk-path)"
PLATFORM="$(xcrun --sdk iphonesimulator --show-sdk-platform-path)/Developer"
# A copy, because SwiftPM does not link again when only the library has changed.
LIBRARY="$ROOT/build/rust-core-ios/libecharts_ffi-$(shasum "$RUST_CORE/libecharts_ffi.a" | cut -c1-16).a"
mkdir -p "$(dirname "$LIBRARY")"
[ -f "$LIBRARY" ] || cp "$RUST_CORE/libecharts_ffi.a" "$LIBRARY"
ARGS=(
    --package-path "$ROOT" --scratch-path "$ROOT/build/swiftpm-ios-tests" --build-tests
    --triple arm64-apple-ios15.0-simulator --sdk "$SDK"
    -Xswiftc -F"$PLATFORM/Library/Frameworks" -Xswiftc -I"$PLATFORM/usr/lib"
    -Xlinker -F"$PLATFORM/Library/Frameworks" -Xlinker -L"$PLATFORM/usr/lib"
    -Xlinker -force_load -Xlinker "$LIBRARY"
)
swift build "${ARGS[@]}"
BUNDLE="$(find "$(swift build "${ARGS[@]}" --show-bin-path | tail -1)" -maxdepth 1 -name '*.xctest' | head -1)"
[ -n "$BUNDLE" ] || { echo "ERROR: no test bundle was built" >&2; exit 1; }

DEVICE="$(xcrun simctl list devices booted | grep -E 'iPhone|iPad' | grep -oE '[0-9A-F-]{36}' | head -1 || true)"
if [ -z "$DEVICE" ]; then
    DEVICE="$(xcrun simctl create 'ECharts tests' com.apple.CoreSimulator.SimDeviceType.iPhone-16)"
    trap 'xcrun simctl shutdown "$DEVICE" 2>/dev/null || true; xcrun simctl delete "$DEVICE"' EXIT
    xcrun simctl boot "$DEVICE"
    xcrun simctl bootstatus "$DEVICE" > /dev/null
fi
SIMCTL_CHILD_DYLD_FRAMEWORK_PATH="$PLATFORM/Library/Frameworks" SIMCTL_CHILD_DYLD_LIBRARY_PATH="$PLATFORM/usr/lib" \
    xcrun simctl spawn "$DEVICE" "$PLATFORM/Library/Xcode/Agents/xctest" \
    -XCTest "EChartsTests.$ONLY" "$BUNDLE"
