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

## State of the change to Rust

The Swift core (`Sources/ZRenderKit`, `Sources/EChartsKit`, `Sources/RenderCore`) is complete and is what the apps in this
repository use today. It is replaced, and removed, when the Rust core can do the same. `rust/crates/echarts/src/all.rs` lists
the charts and components that Rust has already.
