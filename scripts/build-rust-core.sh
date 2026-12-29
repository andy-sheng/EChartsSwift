#!/bin/bash
# Builds the static library of the Rust core for this machine, which makes the `ECharts` target and its
# tests appear in Package.swift (they are absent without it, so `swift build` works without Rust).
#
#   scripts/build-rust-core.sh [--debug]
#
# Release by default: the numbers of docs/ARCHITECTURE.md "Size" and a chart that is fast enough to
# profile. --debug builds faster and carries debug info for stepping into the core.
set -euo pipefail
cd "$(dirname "$0")/../rust"

PROFILE=release
FLAG=--release
if [[ "${1:-}" == "--debug" ]]; then
    PROFILE=debug
    FLAG=
fi

cargo build $FLAG -p ffi
echo "built rust/target/$PROFILE/libecharts_ffi.a — swift build / swift test now include the ECharts target"
