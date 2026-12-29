# iOS-Chart Development Guide

## Project purpose

iOS-Chart is a SwiftPM port of Apache ECharts and ZRender for iOS 15+ and macOS 12+.
Most code under `Sources/EChartsKit` and `Sources/ZRenderKit` intentionally mirrors the
upstream TypeScript structure so changes can be compared and synchronized. Structural
fidelity takes priority over idiomatic Swift refactoring in translated code.

The core is being rewritten in Rust for all platforms, see `docs/ARCHITECTURE.md`. New work on the core goes to
`rust/`; the Swift core stays as a reference until Rust replaces it. The steps of its removal are in the section "State of
the change to Rust" there.

Before changing translated code, read `rust/PORTING.md` (Rust) or `PORTING.md` (Swift). They contain the binding
translation rules for this repository and take precedence over this summary.

## Repository map

- `rust/crates`: the Rust core: `jsvalue`, `zrender`, `echarts`, `drawlist` and `ffi`, the interface to the hosts.
- `Sources/ECharts`: the Swift API of the Rust core, with the view for iOS and macOS. `android/`: the Kotlin API.
- `Sources/ZRenderKit`: faithful port of `upstream/zrender/src`.
- `Sources/EChartsKit`: faithful port of `upstream/echarts/src`.
- `Sources/RenderCore`: the hand-written half of a painter that is the same everywhere: draw list, input, frames.
- `Sources/EChartsApple`: Core Graphics/Core Animation renderer, text, images and the host views of iOS and macOS.
- `RasterizerPainter/`: independent Git repository and Swift package for the Metal painter.
- `assets/examples`: the JavaScript sources of the ECharts examples, which the galleries and `scripts/compare-examples.sh` run.
- `Sources/GalleryCore`: what the galleries share: the examples, and the JavaScript engine that runs them on the Rust core.
- `Sources/EChartsDemoCore`: ECharts demos as Swift options, for the tests and tools of the Swift core.
- `Examples/PainterGallery/Sources/DemoGallery`: macOS ZRender demo gallery.
- `Examples/PainterGallery/Sources/EChartsDemoGallery`: command-line tool that renders and compares the ECharts demos;
  the capture, scene and validate scripts run it.
- `Sources/EChartsDemoGalleryiOS`: iOS Simulator ECharts gallery: all examples on one page, with editable sources, drawn by
  the Rust core.
- `Sources/EChartsDemoGalleryMac`: the same gallery for macOS, in AppKit. Shared logic is in `Sources/GalleryCore`.
- `Tools/GalleryTool`: the same examples without a window: pictures, comparison with echarts.js, times, random edits.
- `Tests/ZRenderKitTests`, `Tests/EChartsKitTests`, `Tests/RenderCoreTests` and `Tests/EChartsAppleTests`: unit, parity, and rendering tests
  of the Swift core. `Tests/EChartsTests`: the tests of the Rust core through its Swift API, and of the painter with it.
- `Oracle`: ECharts/ZRender golden-fixture generator and committed fixtures.
- `upstream`: pinned, read-only ECharts and ZRender reference checkouts.
- `scripts`: synchronization, build, and parity-check helpers.

## Non-negotiable porting rules

- Preserve upstream file names, identifier spelling, declaration order, and meaningful
  comments, including Chinese comments. Do not rename or reorganize translated code just
  to make it more idiomatic.
- Every translated Swift file starts with
  `// Ported from <upstream path> — keep in sync with upstream`.
- Mark omitted, uncertain, stubbed, or deferred behavior with a precise `// TODO:`.
  Never silently discard upstream behavior. Keep implementation notes as ordinary comments;
  remove resolved TODOs and obsolete migration-stage bookkeeping.
- Search before adding shared symbols. Reuse an existing port rather than introducing a
  duplicate helper, namespace, or type.
- Keep renderer-specific Core Graphics, Core Animation, and Metal code outside
  `ZRenderKit` and `EChartsKit`; translated code communicates through renderer seams.
- Follow the type and mutation mappings in `PORTING.md`, especially
  `number` to `Double`, typed arrays to `ContiguousArray`, and value-returning math APIs
  instead of aliased `inout` output buffers.
- Keep changes focused. Do not mix upstream-parity work with unrelated cleanup or
  refactoring.

## Read-only and generated content

- Never edit `upstream/echarts` or `upstream/zrender`. Update `upstream/upstream.lock`, run
  `scripts/sync-upstream.sh`, inspect the upstream diff, and then port the change.
- Do not hand-edit `RasterizerPainter/third_party/Rasterizer`. Update its lock or patch and reconstruct it
  with `scripts/sync-rasterizer.sh`.
- Treat `.build`, `.swiftpm`, `build`, and `out` as local/generated artifacts.
- Golden fixtures in `Oracle/fixtures` are generated artifacts but are intentionally
  committed. Regenerate them through `Oracle/dump-displaylist.js`; do not fabricate them.

## Setup

The core has no Rasterizer dependency. Prepare upstream references for oracle tests;
only the separate macOS gallery package needs the optional painter repository:

```bash
scripts/sync-upstream.sh
scripts/sync-rasterizer.sh # optional; requires the independent RasterizerPainter checkout
```

To verify existing checkouts without changing them:

```bash
scripts/sync-upstream.sh --check
scripts/sync-rasterizer.sh --check
```

## Build and test

Run commands from the repository root.

```bash
swift build
swift test
```

During development, run the narrowest relevant test first, then the complete suite before
finishing. SwiftPM test filters use XCTest case or method names:

```bash
swift test --filter <TestCaseOrMethod>
```

A filter that matches nothing also ends with exit code 0, so read how many tests were executed. `EChartsTests`, the tests of
the Rust core through its Swift API, are skipped with a message until `scripts/build-rust-core.sh` has built the core; run
that script again after a change in `rust/`. `scripts/test-ios.sh` runs those of the UIKit view in a simulator.

The tests of the core itself, and the comparison of all examples with the real ECharts, element by element:

```bash
(cd rust && cargo test --workspace && cargo clippy --workspace --all-targets)
scripts/compare-examples.sh [--sweep pointer|dark|intervals] [<regular expression of the names>]
```

Useful demo commands:

```bash
swift run --package-path Examples/PainterGallery DemoGallery --list
swift run --package-path Examples/PainterGallery EChartsDemoGallery --list
scripts/build-demo-gallery.sh
scripts/build-echarts-gallery.sh      # the galleries: they also build the Rust core, always optimized
scripts/build-echarts-gallery-ios.sh
swift run GalleryTool --list          # what else it does is at the top of Tools/GalleryTool/main.swift
```

The demo build scripts default to Debug so incremental development builds only recompile
affected files. Pass `--release` for an optimized (`-O`) build that retains file-level incremental
compilation, or `--release-wmo` when maximum whole-module optimization is specifically needed.
Incremental and WMO Release builds use separate caches so switching modes does not trigger an
avoidable rebuild. The iOS gallery also uses an isolated `build/swiftpm-ios` scratch directory so
cross-compilation does not invalidate the macOS galleries' build cache.

## Versions and releases

A release is a Git tag without a `v` prefix. SwiftPM ignores tags that are not three-part versions
(`6.1.0.1`) and does not offer `6.1.0-1` or `6.1.0+1` as an update to `6.1.0`, so our own revision is
encoded in the last number:

    <ECharts major>.<ECharts minor>.<ECharts patch * 100 + our revision>

- Our own fixes and features on the same ECharts version: add 1 (`6.1.0` -> `6.1.1`).
- After porting a new ECharts version: start at revision 0 (ECharts 6.1.1 -> `6.1.100`, 6.2.0 -> `6.2.0`).
- Put the ECharts version in the tag message, and update the version badge in both READMEs. The
  `from:` version there needs a change only when the ECharts version changes.
- `version` in `Sources/ZRenderKit/ZRender.swift` is the upstream ZRender version, not ours.

## Recommended change workflow

1. Locate the Swift symbol and its exact TypeScript source named by the file header.
2. Read both files and search the repository for existing related symbols and tests.
3. Add or update a focused regression/parity test when behavior changes.
4. Port the smallest faithful upstream unit, preserving names and control-flow order.
5. Run the focused test, `swift test`, and any relevant golden or scene comparison.
6. Review the diff for accidental generated files, broad formatting changes, duplicated
   symbols, missing provenance headers, and unmarked gaps.

For rendering or parity changes, prefer the existing oracle and comparison tools over
visual guesswork. See `Oracle/README.md` and the scripts named `scene-*` for the available
workflows.

## Review checklist

- The change matches the pinned upstream behavior or clearly documents an intentional
  native-only deviation.
- Ported files retain provenance headers and structural fidelity.
- New gaps are marked with `TODO`; resolved gaps remove obsolete markers.
- No read-only checkout or generated build artifact is included.
- Focused verification and the full relevant test suite pass.
