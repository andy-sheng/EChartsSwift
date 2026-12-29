#!/bin/bash
# Builds the Rust core for this machine. `swift test` then runs EChartsTests, which are skipped without it. Nothing else
# is needed: the package finds the library in rust/target when a test starts, also after it was built again.
#
#   scripts/build-rust-core.sh [--debug]
#
# Release by default: the numbers of docs/ARCHITECTURE.md "Size" and a chart that is fast enough to
# profile. --debug builds faster and carries debug info for stepping into the core; a release build goes before it.
set -euo pipefail
cd "$(dirname "$0")/../rust"

PROFILE=release
FLAG=--release
if [[ "${1:-}" == "--debug" ]]; then
    PROFILE=debug
    FLAG=
fi

cargo build $FLAG -p ffi

# The functions of the header, for the linker of the package. The test `header` of the crate checks the list.
cd ..
{
    echo '--- !tapi-tbd'
    echo 'tbd-version:     4'
    echo 'targets:         [ x86_64-macos, arm64-macos ]'
    echo "install-name:    '@rpath/libecharts_ffi.dylib'"
    echo 'exports:'
    echo '  - targets:         [ x86_64-macos, arm64-macos ]'
    echo '    symbols:'
    grep -oE '^[a-z][^()]* \*?ech_[a-z_]+\(' rust/crates/ffi/include/echarts.h | grep -oE 'ech_[a-z_]+\(' | tr -d '(' \
        | sort -u | sed 's/^/      - _/'
    echo '...'
} > Sources/CECharts/libecharts_ffi.tbd
echo "built rust/target/$PROFILE/libecharts_ffi.dylib and .a — swift test --filter EChartsTests"
