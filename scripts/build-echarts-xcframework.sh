#!/bin/bash
# Builds build/ECharts.xcframework: the Rust core as a static library for iOS, the iOS Simulator and
# macOS, with the C header and a module map, for apps that take the core as a binary instead of
# building Rust themselves.
#
#   scripts/build-echarts-xcframework.sh
#
# Needs rustup with the Apple targets; missing ones are added.
set -euo pipefail
cd "$(dirname "$0")/.."

TARGETS=(aarch64-apple-ios aarch64-apple-ios-sim x86_64-apple-ios aarch64-apple-darwin x86_64-apple-darwin)
for target in "${TARGETS[@]}"; do
    rustup target add "$target" >/dev/null
done

for target in "${TARGETS[@]}"; do
    (cd rust && cargo build --release -p ffi --target "$target")
done

OUT=build/xcframework
rm -rf "$OUT" build/ECharts.xcframework
mkdir -p "$OUT/headers" "$OUT/ios-simulator" "$OUT/macos"

cp rust/crates/ffi/include/echarts.h "$OUT/headers/"
cat > "$OUT/headers/module.modulemap" <<'EOF'
module CECharts {
    header "echarts.h"
    export *
}
EOF

lipo -create \
    rust/target/aarch64-apple-ios-sim/release/libecharts_ffi.a \
    rust/target/x86_64-apple-ios/release/libecharts_ffi.a \
    -output "$OUT/ios-simulator/libecharts_ffi.a"
lipo -create \
    rust/target/aarch64-apple-darwin/release/libecharts_ffi.a \
    rust/target/x86_64-apple-darwin/release/libecharts_ffi.a \
    -output "$OUT/macos/libecharts_ffi.a"

xcodebuild -create-xcframework \
    -library rust/target/aarch64-apple-ios/release/libecharts_ffi.a -headers "$OUT/headers" \
    -library "$OUT/ios-simulator/libecharts_ffi.a" -headers "$OUT/headers" \
    -library "$OUT/macos/libecharts_ffi.a" -headers "$OUT/headers" \
    -output build/ECharts.xcframework

echo "build/ECharts.xcframework"
