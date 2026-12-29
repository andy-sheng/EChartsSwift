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
  `View` without AndroidX; Compose is an optional module on top of it.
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
  `EChartsChart` is a chart, `EChartsView` the UIKit/AppKit view over it; frames are replayed by the existing
  `DrawListReader` with Core Graphics. `scripts/build-echarts-xcframework.sh` makes `build/ECharts.xcframework`
  for app projects.
- **Kotlin**: `android/echarts-android` (no AndroidX) with the same roles — `Native.kt` over JNI, `DrawListReader.kt`
  on `android.graphics.Canvas`, `EChartsChart.kt`, `EChartsView.kt` in dp. `scripts/build-android-core.sh` builds the
  `jniLibs`. `android/echarts-compose` wraps the view as `EChart(option = …)`; `android/demo` is a Compose demo app.
- The format constants of both players are tested against `rust/crates/drawlist/src/format.rs`, and
  `Tests/EChartsTests` compares pictures of the gallery examples between the Swift core and the Rust core.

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

With the C interface and JNI, the components grid, legend, title, tooltip, axis pointer and dataset, and the series
line, bar, pie, scatter, effect scatter, gauge, funnel, boxplot and candlestick (December 2026):

| | stripped | zipped |
| --- | ---: | ---: |
| Rust core, release profile (`opt-level = "z"`, LTO, unwinding panics) | 2.81 MB | 1.27 MB |
| … the first measurement: line, bar and pie only, before the C interface | 2.17 MB | 1.00 MB |
| … with `panic = "abort"` and `opt-level = "s"`, for comparison | 2.03 MB | 0.88 MB |
| The Swift core on Android, for comparison: runtime with Foundation | | 23.4 MB |
| … and the core itself on top | | ≈ 4 MB |

What the library spends it on: `.text` is about two thirds (the `echarts` crate is the largest part, then `core`,
`zrender` and `alloc`); unwinding costs about 300 KB of `.eh_frame` and landing pads, and is kept so that a panic can be
caught at the C border instead of killing the app; `libstd`'s backtrace symbolizer (`gimli`, `addr2line`, `miniz_oxide`,
`rustc_demangle`) costs about 90 KB and could only go with a nightly `-Zbuild-std`, which is not worth the unstable
toolchain today. The option defaults and the locales are JSON strings in `.rodata` and compress well. Android libraries
are linked with 16 KB pages (`rust/.cargo/config.toml`), which Google Play requires.

## State of the change to Rust

The Swift core (`Sources/ZRenderKit`, `Sources/EChartsKit`, `Sources/RenderCore`) is complete and is what the apps in this
repository use today. It is replaced, and removed, when the Rust core can do the same. `rust/crates/echarts/src/all.rs` lists
the charts and components that Rust has already.
