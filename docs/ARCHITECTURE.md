# Architecture

The chart core is one Rust library for all platforms. A platform only has to measure text, replay a list of drawing
commands, and pass on input and time.

```
 option (values + functions)                 pointer, wheel, frame, resize
            │                                              │
            ▼                                              ▼
 ┌───────────────────────── rust/crates ─────────────────────────┐
 │ echarts    models, layout, visuals, views, actions            │
 │ zrender    scene graph, states, animation, hit testing        │
 │ drawlist   the display list of a frame → drawing commands     │
 │ jsvalue    option values with the semantics of JavaScript     │
 └───────────────────────────────┬───────────────────────────────┘
                 C ABI / JNI     │  a frame is one array of 32-bit words
        ┌────────────────────────┼──────────────────────────┐
        ▼                        ▼                          ▼
   iOS and macOS              Android                 another platform
   Core Graphics              android.graphics.Canvas  a player of the draw list
   Swift API                  Kotlin: a View, and an
                              optional Compose wrapper
```

- **The core does not know a platform.** What it needs is in `zrender::core::platform`: the time, the width of a text, the
  size of an image, a log, opening a link.
- **Drawing goes through the draw list**, not through a callback for each element. So the border between the languages is
  crossed once for a frame, and a new platform needs one small player.
- **Android draws with the system's Canvas.** There is no second graphics library in the package. `EChartsView` is an ordinary
  `View` without AndroidX; Compose is an optional module on top of it. In a window the player only records what the GPU has to
  paint; a bitmap is drawn when somebody asks for the pixels.
- **The port stays comparable with upstream.** Files and names are those of the TypeScript sources. The tests replay cases
  that were recorded from the real ECharts, element by element and frame by frame. See `rust/PORTING.md` and `Oracle/README.md`.
  Where the core does something else on purpose is in `docs/DIFFERENCES.md`.

## The border

`rust/crates/ffi` is the C interface (`include/echarts.h`), a static library for Apple platforms and a `cdylib` with JNI
for Android. The host installs a platform once per thread (text measuring, image sizes, timers, log, links, option
callbacks) and gives each chart a host (a frame as one array of words, start and stop of the animation frames, cursor,
events). A value, like an option, an argument or a result, crosses in a binary form (`ech_value` in the header), because a
custom series calls the host for each item, and because JSON has no `NaN`, no `Infinity` and no functions; a host can also
send JSON text. A function of the app goes over as a number, and the core tells the host when it has no use for it any
more. A function of the core that an argument has, like `api.coord` of a `renderItem`, goes over as a number too, which
works until the call of the host that led there returns. An object that comes again in the same turn, like `api` or
`coordSys`, is sent once. A panic in the core is caught at the border, logged, and does not kill the app.

The price of the border, measured with a custom series of 5000 bars whose `renderItem` calls `value` twice, `coord`, `size`
and `style` (Apple M-series, release builds, the emulator for Android): the core alone needs 19 µs for each item, with a
`renderItem` in Swift it is 37 µs, with one in Kotlin 45 µs. The same messages as JSON would take 17 µs in Swift and 39 µs in
Kotlin for coding alone, without the side of the core. `cargo run --release -p ffi --example speed` has the first number.

The hosts, from bottom to top:

- **Swift**: the `ECharts` package target (with `Sources/CECharts` over the header). On a Mac it is linked weakly against
  the list of functions `Sources/CECharts/libecharts_ffi.tbd` and loads what `scripts/build-rust-core.sh` has built when a
  test starts. So the package builds without Rust, and `EChartsTests` are skipped with a message until the core is there.
  `EChartsChart` is a chart, `EChartsView` the UIKit/AppKit view over it. `Painter` replays the frames with Core Graphics:
  `DrawListReader` reads the words, `CGRenderer` draws, `PaintPath` compiles the paths and paints dense curves in strips, and
  `Fonts` resolves and measures. An app takes the package product `ECharts` for the Swift side, and
  `build/ECharts.xcframework` of `scripts/build-echarts-xcframework.sh` for the functions. The linker flags of the first
  paragraph belong to the tests and executables of this repository only: SwiftPM does not let an app depend on a version of a
  package when a product has unsafe flags.
- **Kotlin**: `android/echarts-android` (no AndroidX) with the same roles — `Native.kt` over JNI, `DrawListReader.kt`
  on `android.graphics.Canvas`, `EChartsChart.kt`, `EChartsView.kt` in dp. `scripts/build-android-core.sh` builds the
  `jniLibs`. `android/echarts-compose` wraps the view as `EChart(option = …)`; `android/demo` is a small Compose
  app, and `android/gallery` the one with all examples. Only the gallery has a JavaScript engine, for the sources of the examples.
  The core calls Kotlin by the names of the methods, so the library has rules for R8 (`consumer-rules.pro`).
- The format constants of both players are tested against `rust/crates/drawlist/src/format.rs`.

What the hosts decide, the same way on all platforms:

- **Size.** A view has no size when an app sets the option. The chart keeps everything until the first size comes and is laid
  out once then, with the animation of the beginning.
- **Gestures.** The core gets all touches, and says for each whether the chart uses the gesture (`ech_chart_touch`): when an
  element is dragged, or when a listener has prevented the default, like the ones of `roam`, `dataZoom` and `brush`. Until
  then, a scroll view around the chart may take the gesture. This is `gestureRecognizerShouldBegin` on iOS and
  `requestDisallowInterceptTouchEvent` on Android.
- **Images** are loaded by the host. The core asks for a size, gets none, and is told when the image is there.
- **The toolbox** has no page to put elements into. The core gives the picture or the data to the host, and the host shows the
  share sheet, the panel or the dialog of the platform.
- **What only the app can do** is not reachable through this interface: everything that needs a type of Rust, like a new
  series, a coordinate system or a processor, and the elements of zrender. A custom series and `registerShape` are the way to
  draw something of one's own.

README.md has the use of the hosts with examples.

## Progressive rendering

A series with much data is computed and drawn in parts, one or a few per frame, like upstream (`core/task`,
`core/Scheduler`). A frame of the draw list is complete, so each part would make all following frames longer. Therefore the
elements of such a series are drawn on a *surface*, a picture that the host keeps from frame to frame: a frame has only the
new elements, or the new part of a growing path, and one instruction that draws the surface.

- A surface has the size of the chart, and most series that ECharts marks as incremental are small and never get a second
  part. So the first part is drawn like everything else, and the surface starts with the second one. It is cleared when
  something that is already on it changes, and deleted when the view of the series starts again.
- Each series has its own surface, at the place of its first element. Upstream has one canvas for all incremental series of a
  `zlevel`, and there a late part of the first series covers earlier parts of the second one. Here the picture is the same
  as if all had been drawn at once.
- When the series is complete, the surface stays: moving the pointer over 200 000 points draws one picture and what is
  highlighted.

The rules are in `rust/crates/drawlist/src/painter.rs`; `tests/progressive.rs` there compares the final pictures.

Building the display list still goes through all elements in every frame, as in upstream. With more elements than
`hoverLayerThreshold` (3000), the progress of a frame may therefore take as long as the last painting took, instead of
upstream's 1 ms: a scatter with 200 000 symbols is complete after 1.7 s in about 30 frames, and not after 27 s in 500.

## Size

The reason for one core in Rust is what a chart library adds to an Android download. `scripts/measure-android-size.sh`
builds the release `cdylib` of `rust/crates/ffi` for `aarch64-linux-android` and prints the two numbers that matter;
`--bloat` adds the largest symbols and the bytes of each crate.

With the C interface, JNI and all charts and components of ECharts 6.1 (December 2026):

| | stripped | zipped |
| --- | ---: | ---: |
| **The Rust core**, release profile (`opt-level = "z"`, LTO, unwinding panics) | 5.18 MB | 2.42 MB |
| … if a panic ended the app (`panic = "abort"`) | 4.08 MB | 1.92 MB |
| … if it had only line, bar, pie and scatter, with all components | 4.49 MB | 2.08 MB |
| … these four with grid, title, legend, tooltip and dataset | 3.47 MB | 1.60 MB |
| … these four with dataZoom, visualMap and markers as well | 3.81 MB | 1.76 MB |
| A core in Swift on Android, for comparison: runtime with Foundation | | 23.4 MB |
| … and the core itself on top | | ≈ 4 MB |

What the library spends it on:

- `.text` is 2.98 MB. By symbols, the crate `echarts` is about half of it, then come `core`, `alloc` and `zrender`. In `echarts`
  the shared parts are the largest: models, data, layout and text helpers, the tooltip with its HTML.
- The tables for unwinding (`.eh_frame`, `.eh_frame_hdr`, `.gcc_except_table`) are 1.72 MB, and with the code that cleans up they
  are the largest item that could go. They stay, so that a panic is caught at the C border instead of ending the app.
- The option defaults and the locales are JSON strings in `.rodata` and compress well. `libstd`'s backtrace symbolizer (`gimli`,
  `addr2line`, `miniz_oxide`, `rustc_demangle`) costs about 90 KB and could only go with a nightly `-Zbuild-std`, which is not
  worth the unstable toolchain today.
- `rust/.cargo/config.toml` has the flags of the linker. Relocations are packed (`android+relr`), which makes 340 KB of them 4 KB
  and the download 35 KB smaller; the linker of Android reads this since API 28, the `minSdk` of the library. Segments are
  aligned to 16 KB pages, which Google Play requires.

What an app could save if it could leave parts out, which it cannot today: a third at most, as the table says. A part alone
gives little, because the charts share most of their code. These are the largest, zipped: tooltip 85 KB, visualMap 50 KB, treemap 40 KB, toolbox 36 KB, graph 32 KB,
line 31 KB, dataZoom 29 KB, sankey 27 KB, tree 24 KB, custom 22 KB, legend 21 KB, lines 21 KB; all others are below 20 KB
each. `rust/crates/echarts/src/all.rs` is the list of parts, so features of Cargo could choose from it. But there would have to be
one library for each choice, and an app would have to build its own.

An iOS app links the parts of the static library that it needs, about 4.2 MB with all charts.

## Tests

| What | Where |
| --- | --- |
| Math, paths, hit tests, text, colors, SVG, animation, states, morphing | `rust/crates/zrender/tests`, recorded from ZRender |
| Numbers, time, scales, merging of options, data | `rust/crates/echarts/tests/{util, scale, model, data}.rs`, recorded from ECharts |
| Charts, components, actions, events and animations | the cases of `Oracle/charts`: each element of each frame |
| The 433 examples of the gallery with their interactions | `scripts/compare-examples.sh` with its sweeps |
| Missing, malformed and unknown data | `Oracle/charts/incomplete.js`, `endlessLayouts.rs`, `leftOut.rs`, `rust/crates/drawlist/tests/malformed_options.rs`, `GalleryTool --fuzz` |
| Draw lists | `rust/crates/drawlist/tests/{frames, progressive}.rs` |
| The C interface, input, ownership and disposal | `rust/crates/ffi/tests/{api, host, leaks}.rs` |
| The Swift API, the painter, the fonts and the views | `Tests/EChartsTests`, with `scripts/test-ios.sh` for UIKit |
| The Kotlin API, the painter and the view | `test` (on the JVM) and `androidTest` (on a device) of `android/echarts-android` |
| The 433 examples on Android, for errors and as pictures | `AllExamplesTest` of `android/gallery` |

All 433 examples give the same elements as ECharts, also in the dark theme and after hovering, clicking, scrolling, dragging and
resizing. With the timers of the examples (`--sweep intervals`) two differ while they morph, `official-scatter-symbol-morph` and
`official-scatter-aggregate-bar`: a circle looks the same in each rotation, and the last digit of a sum decides which one the
morph takes.

`Tools/GalleryTool` draws the examples as pictures: `--compare` with echarts.js in WebKit, `--difference` between two folders, for
example before and after a change of a painter. What differs from WebKit is random data, the phase of an endless animation, and
the fonts and edges.

## What is open

- **A release for apps.** An app has to build `build/ECharts.xcframework` with `scripts/build-echarts-xcframework.sh`, or the AAR
  with Gradle. A release needs a `binaryTarget` with the framework, and the AAR in a Maven repository.
- The releases up to 6.1.0 have the engine in Swift that was here before. README.md tells how an app changes to `ECharts`.
