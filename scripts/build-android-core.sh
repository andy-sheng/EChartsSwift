#!/bin/bash
# Builds the Rust core for Android and puts the libraries where the Gradle project loads them:
# android/echarts-android/src/main/jniLibs/<abi>/libecharts_ffi.so. Run it before building android/.
#
#   scripts/build-android-core.sh [--debug]
#
# ABI=arm64-v8a or ABI=x86_64 builds only that one, for the device at hand.
# Needs rustup with the Android targets (missing ones are added) and the NDK; NDK= overrides its path.
set -euo pipefail
cd "$(dirname "$0")/.."

NDK=${NDK:-$HOME/Library/Android/sdk/ndk/25.1.8937393}
TOOLCHAIN="$NDK/toolchains/llvm/prebuilt/darwin-x86_64"

PROFILE=release
FLAG=--release
if [[ "${1:-}" == "--debug" ]]; then
    PROFILE=debug
    FLAG=
fi

build() { # <rust target> <abi> <clang prefix>
    local target=$1 abi=$2 clang=$3
    rustup target add "$target" >/dev/null
    local variable; variable="CARGO_TARGET_$(echo "$target" | tr 'a-z-' 'A-Z_')"
    # (The messages of a panic have the path of the source, which names the user of this Mac.)
    (cd rust && env "${variable}_LINKER=$TOOLCHAIN/bin/${clang}28-clang" \
        "${variable}_RUSTFLAGS=--remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=/cargo --remap-path-prefix=$PWD=/echarts" \
        cargo build $FLAG --target "$target" -p ffi)
    mkdir -p "android/echarts-android/src/main/jniLibs/$abi"
    cp "rust/target/$target/$PROFILE/libecharts_ffi.so" "android/echarts-android/src/main/jniLibs/$abi/"
}

only() { [[ -z "${ABI:-}" || "${ABI}" == "$1" ]]; }
only arm64-v8a && build aarch64-linux-android arm64-v8a aarch64-linux-android
only x86_64 && build x86_64-linux-android x86_64 x86_64-linux-android

echo "android/echarts-android/src/main/jniLibs is ready"
