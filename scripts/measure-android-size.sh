#!/bin/bash
# Builds the Android release library and prints its stripped and zipped size.
# The numbers and what they mean are in docs/ARCHITECTURE.md, section "Size".
#
#   scripts/measure-android-size.sh [--bloat]
#
# --bloat keeps the symbols and prints the largest symbols and the size of each crate.
set -euo pipefail
cd "$(dirname "$0")/.."

NDK=${NDK:-$HOME/Library/Android/sdk/ndk/25.1.8937393}
TOOLCHAIN="$NDK/toolchains/llvm/prebuilt/darwin-x86_64"
TARGET=aarch64-linux-android
export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$TOOLCHAIN/bin/aarch64-linux-android28-clang"

BLOAT=${1:-}
OUT=$(mktemp -d)
trap 'rm -rf "$OUT"' EXIT

(cd rust && CARGO_PROFILE_RELEASE_STRIP=false cargo build --release --target $TARGET -p ffi)

SO=rust/target/$TARGET/release/libecharts_ffi.so
"$TOOLCHAIN/bin/llvm-strip" -o "$OUT/libecharts_ffi.so" "$SO"
(cd "$OUT" && zip -9 -q libecharts_ffi.zip libecharts_ffi.so)

stat -f 'stripped %z bytes  %N' "$OUT/libecharts_ffi.so" | sed "s|$OUT/||"
stat -f 'zipped   %z bytes  %N' "$OUT/libecharts_ffi.zip" | sed "s|$OUT/||"

if [ "$BLOAT" = "--bloat" ]; then
    echo
    echo "== the largest symbols =="
    "$TOOLCHAIN/bin/llvm-nm" --print-size --size-sort --demangle "$SO" 2>/dev/null | tail -25
    echo
    echo "== bytes for each crate =="
    "$TOOLCHAIN/bin/llvm-nm" --print-size --demangle "$SO" 2>/dev/null | perl -ne '
        if (/^[0-9a-f]+ ([0-9a-f]+) [tTrRdDbB] (.*)$/) {
            my ($size, $sym) = (hex($1), $2);
            $sym =~ s/^_?\$LT\$//;
            my $crate = $sym;
            if ($crate =~ /^(?:\w+)\.\./) { $crate =~ s/\.\..*//; } else { $crate =~ s/::.*//; $crate =~ s/[ <(].*//; }
            $sizes{$crate} += $size;
        }
        END { printf "%10d %s\n", $sizes{$_}, $_ for sort { $sizes{$b} <=> $sizes{$a} } keys %sizes }' | head -15
fi
