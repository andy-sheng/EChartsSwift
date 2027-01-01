# ChartsNative Development Guide

## Project purpose

Apache ECharts and ZRender for native apps on iOS 15+, macOS 12+ and Android 9+. The core is a port to Rust that is the same on
all platforms. A platform has a small player of its drawing commands and an API in its own language. `docs/ARCHITECTURE.md` has
the design.

Most code under `rust/crates/echarts` and `rust/crates/zrender` intentionally mirrors the upstream TypeScript structure so changes
can be compared and synchronized. Structural fidelity takes priority over idiomatic refactoring in translated code.

Before changing translated code, read `rust/PORTING.md`. It contains the binding translation rules for this repository and takes
precedence over this summary.

## Repository map

- `rust/crates`: the core: `jsvalue`, `zrender`, `echarts`, `drawlist` and `ffi`, the interface to the hosts.
- `Sources/ECharts`: the Swift API of the core, with the view for iOS and macOS. `Painter/` there replays the draw list with
  Core Graphics.
- `android/`: the Kotlin API with the player for `android.graphics` (`echarts-android`), the Compose wrapper, a small demo app
  and `gallery`, the same gallery as on iOS. It runs the examples with QuickJS, which the build script fetches.
- `assets/examples`: the JavaScript sources of the ECharts examples, which the galleries and `scripts/compare-examples.sh` run.
- `assets/gallery`: what the galleries of all platforms share: the categories, the prelude of the examples and the page for
  echarts.js.
- `Sources/GalleryCore`: what the galleries in Swift share: the examples, and the JavaScript engine that runs them on the core.
  `android/gallery` has the same in Kotlin, file by file. Change both together.
- `Sources/EChartsDemoGalleryiOS`: iOS Simulator gallery: all examples on one page, with editable sources.
- `Sources/EChartsDemoGalleryMac`: the same gallery for macOS, in AppKit.
- `Tools/GalleryTool`: the same examples without a window: pictures, comparison with echarts.js, times, random edits.
- `Tests/EChartsTests`: the tests of the Swift API, the views and the painter. The tests of the core are in `rust/crates/*/tests`.
- `Oracle`: the scripts that record what the real ECharts and ZRender do.
- `upstream`: pinned, read-only ECharts and ZRender reference checkouts.
- `scripts`: synchronization, build, and parity-check helpers.

## Non-negotiable porting rules

- Preserve upstream file names, identifier spelling, declaration order, and meaningful
  comments, including Chinese comments. Do not rename or reorganize translated code just
  to make it more idiomatic.
- Every translated file starts with
  `// Ported from <upstream path> — keep in sync with upstream`.
- Mark omitted, uncertain, stubbed, or deferred behavior with a precise `// TODO:`.
  Never silently discard upstream behavior. Keep implementation notes as ordinary comments;
  remove resolved TODOs and obsolete migration-stage bookkeeping.
- Behavior that differs from upstream on purpose is listed in `docs/DIFFERENCES.md`.
- Search before adding shared symbols. Reuse an existing port rather than introducing a
  duplicate helper, namespace, or type.
- Keep code for a platform outside `zrender` and `echarts`; they reach a platform through
  `zrender::core::platform` and the draw list.
- The players in Swift and Kotlin do the same. Change `DrawListReader.swift` and `DrawListReader.kt`
  together, and both with `rust/crates/drawlist/src/format.rs`.
- Keep changes focused. Do not mix upstream-parity work with unrelated cleanup or
  refactoring.

## Read-only and generated content

- Never edit `upstream/echarts` or `upstream/zrender`. Update `upstream/upstream.lock`, run
  `scripts/sync-upstream.sh`, inspect the upstream diff, and then port the change.
- Treat `.build`, `.swiftpm`, `build`, and `out` as local/generated artifacts.
- The recordings in `Oracle/fixtures` and in `rust/crates/*/tests/fixtures` are generated artifacts but are
  intentionally committed. Regenerate them through the scripts of `Oracle`; do not fabricate them.

## Setup

[rustup](https://rustup.rs) builds the core, and Node.js runs the scripts of `Oracle`. Prepare the upstream references,
which the recordings and the galleries need:

```bash
scripts/sync-upstream.sh
scripts/sync-upstream.sh --check    # verifies existing checkouts without changing them
```

## Build and test

Run commands from the repository root. The tests of the core, and the comparison of all examples with the real ECharts,
element by element:

```bash
(cd rust && cargo test --workspace && cargo clippy --workspace --all-targets)
scripts/compare-examples.sh [--sweep pointer|dark|intervals] [<regular expression of the names>]
```

The Swift API:

```bash
scripts/build-rust-core.sh    # again after each change in rust/
swift test [--filter <TestCaseOrMethod>]
scripts/test-ios.sh           # the tests of the UIKit view, in a simulator
```

`swift build` works without Rust. The tests are skipped with a message until the core is built. A filter that matches
nothing also ends with exit code 0, so read how many tests were executed.

Android:

```bash
scripts/build-android-core.sh
(cd android && ./gradlew test :echarts-android:connectedDebugAndroidTest :gallery:connectedDebugAndroidTest)    # test needs no device
```

During development, run the narrowest relevant test first, then the complete suite before finishing.

The galleries and the tool, which also build the core, always optimized:

```bash
scripts/build-echarts-gallery.sh        # --zip makes a package for other Macs
scripts/build-echarts-gallery-ios.sh
scripts/build-echarts-gallery-android.sh    # --run installs it on the connected device
swift run GalleryTool --list            # what else it does is at the top of Tools/GalleryTool/main.swift
```

These scripts default to Debug so incremental development builds only recompile
affected files. For Apple platforms, pass `--release` for an optimized (`-O`) build that retains file-level incremental
compilation, or `--release-wmo` when maximum whole-module optimization is specifically needed.
Incremental and WMO Release builds use separate caches so switching modes does not trigger an
avoidable rebuild. The iOS gallery also uses an isolated `build/swiftpm-ios` scratch directory so
cross-compilation does not invalidate the build cache of the macOS gallery.

## Versions and releases

A release is a Git tag without a `v` prefix. SwiftPM ignores tags that are not three-part versions
(`6.1.0.1`) and does not offer `6.1.0-1` or `6.1.0+1` as an update to `6.1.0`, so our own revision is
encoded in the last number:

    <ECharts major>.<ECharts minor>.<ECharts patch * 100 + our revision>

- Our own fixes and features on the same ECharts version: add 1 (`6.1.0` -> `6.1.1`).
- After porting a new ECharts version: start at revision 0 (ECharts 6.1.1 -> `6.1.100`, 6.2.0 -> `6.2.0`).
- Put the ECharts version in the tag message, and update the version badge in both READMEs. The
  `from:` version there needs a change only when the ECharts version changes.
- `EChartsChart.version` is the version of ECharts, not ours.

## Recommended change workflow

1. Locate the Rust symbol and its exact TypeScript source named by the file header.
2. Read both files and search the repository for existing related symbols and tests.
3. Add or update a focused regression/parity test when behavior changes, if possible a recording of the real ECharts.
4. Port the smallest faithful upstream unit, preserving names and control-flow order.
5. Run the focused test, `cargo test --workspace`, `scripts/compare-examples.sh`, and the tests of the hosts if it reaches them.
6. Review the diff for accidental generated files, broad formatting changes, duplicated
   symbols, missing provenance headers, and unmarked gaps.

For rendering or parity changes, prefer the recordings and comparison tools over visual guesswork. For a change of a
player, draw all examples before and after with `GalleryTool --render`, and compare them with `--difference`.

## Review checklist

- The change matches the pinned upstream behavior or clearly documents an intentional
  native-only deviation.
- Ported files retain provenance headers and structural fidelity.
- New gaps are marked with `TODO`; resolved gaps remove obsolete markers.
- No read-only checkout or generated build artifact is included.
- Focused verification and the full relevant test suite pass.
