# Architecture

The chart core is one Rust library for all platforms. A platform only has to measure text, replay a list of drawing
commands, and pass on input and time.

```
 option (JSON + callbacks)                    pointer, wheel, frame, resize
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

## Size

The reason for one core in Rust is what a chart library adds to an Android download. `scripts/measure-android-size.sh`
builds the release `cdylib` of `rust/crates/ffi` for `aarch64-linux-android` and prints the two numbers that matter;
`--bloat` adds the largest symbols and the bytes of each crate.

With grid, legend, title, line, bar and pie ported (December 2025):

| | stripped | zipped |
| --- | ---: | ---: |
| Rust core, release profile (`opt-level = "z"`, LTO, unwinding panics) | 2.17 MB | 1.00 MB |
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
