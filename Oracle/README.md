# Oracle — the Golden Test harness

This directory is the **oracle** that makes a faithful ZRender/ECharts → Swift port
verifiable. It runs the *real* ECharts/ZRender (in headless SSR mode) and records, for a
set of input options, the exact geometry their `PathProxy` produces. The Swift port is
"correct" precisely when our ported `PathProxy` + shape `buildPath` reproduce these
recordings.

```
Oracle/
  dump-displaylist.js   # the generator: ECharts SSR → fixtures
  dump-geometry.js      # bounding rects and hit tests of zrender shapes → fixtures/geometry.json
  dump-interactions.js  # charts after updates, highlights, mouse moves, resizes → fixtures/interactions.json
  options/*.json        # inputs: minimal ECharts options, one per geometry case
  interactions.json     # inputs of dump-interactions.js: options and actions, step by step
  fixtures/*.json       # outputs: the golden recordings (generated; commit them)
  README.md             # this file
```

The Swift consumers live at `Tests/ZRenderKitTests/GoldenTests.swift`, `GeometryGoldenTests.swift` and
`Tests/EChartsKitTests/InteractionGoldenTests.swift`.

---

## What a fixture captures

For each input option the generator:

1. inits ECharts with `renderer:'svg'`, `ssr:true`, fixed `200x150` canvas,
2. `setOption(option)` (animation forced off → deterministic, final display list),
3. walks `chart.getZr().storage.getDisplayList(true)` — the **sorted paint order**,
4. dumps per element `{ type, shape, style, transform, z, zlevel, z2 }`, and for every
   **Path** element the renderer-independent path math:

| field          | meaning |
|----------------|---------|
| `pathData`     | raw `PathProxy.data` — CMD codes interleaved with coords (`M=1,L=2,C=3,Q=4,A=5,Z=6,R=7`) |
| `pathDataOps`  | just the opcode sequence, e.g. `["M","A","L","A","Z"]` (readability) |
| `pathCommands` | `PathProxy.rebuildPath()` replayed into a recorder — the exact `moveTo/lineTo/bezierCurveTo/arc/...` stream the Swift `PathRebuilder` protocol must emit |
| `rebuiltD`     | a canonical, deterministic string form of `pathCommands` — the byte-for-byte golden string the Swift test asserts |

5. and the **real** SVG `<path d=...>` strings ECharts emitted (`svgPaths`, top-level),
   as an independent cross-check. (Primitives like circle/rect/line render as native SVG
   elements, so they won't appear in `svgPaths` — their geometry is still fully captured
   in `pathCommands`, which is the primary oracle.)

All floats are rounded to `precision` (6) decimal places for stable diffs.

> **`rebuiltD` is not SVG `d`.** Arcs are kept as arcs (token `ARC cx cy r start end acw`),
> not flattened to cubics, so the comparison stays 1:1 with `PathProxy` rather than with a
> renderer's arc approximation. `svgPaths` is the SVG-grammar cross-check.

---

## Running the dumper

```bash
cd Oracle
node dump-displaylist.js            # regenerate every fixture from options/*.json
node dump-displaylist.js sector     # just options/sector.json → fixtures/sector.json
node dump-displaylist.js path/to/opt.json myname   # arbitrary option file
node dump-geometry.js               # fixtures/geometry.json
node dump-interactions.js           # fixtures/interactions.json
```

### Getting ECharts

The script takes the first of these:

1. the `ECHARTS_DIST=/abs/path/to/echarts/dist/echarts.js` env var,
2. `upstream/echarts/dist/echarts.js`, the pinned version (`scripts/sync-upstream.sh` downloads it),
3. `require('echarts')`.

The CommonJS UMD bundle (`dist/echarts.js`) runs under plain `node` — no jsdom/browser
needed; the SVG renderer and SSR path are bundled in. (We pin to the ECharts version
recorded in each fixture's `echartsVersion` field; bump deliberately and re-baseline.)

---

## How fixtures map to tests

`Tests/ZRenderKitTests/GoldenTests.swift` has two layers:

- **`testRebuiltDMatchesOracle()`** drives a Swift `PathRebuilder` (`GoldenPathRebuilder`) with the
  fixture's `pathCommands`, for every Path element, and asserts our canonical formatter reproduces
  `rebuiltD` exactly. This pins down the `PathRebuilder` surface **and** the JS↔Swift
  number-formatting contract, independent of the shape math. `testAllFixturesLoad()` checks the
  fixtures decode.

- **`testSwiftBuildPathMatchesOracle()`** builds each shape the Swift way (`Sector.buildPath(...)`),
  replays it through `proxy.rebuildPath(rb, 1)`, and makes the *identical* assertion
  `rb.dString == el.rebuiltD`.

`Tests/ZRenderKitTests/GeometryGoldenTests.swift` compares `getBoundingRect()` and `contain()` of the
shapes with `fixtures/geometry.json`, which `dump-geometry.js` writes from the zrender in `upstream/`.

`Tests/EChartsKitTests/InteractionGoldenTests.swift` plays the steps of `interactions.json` in a live
`EChartsView` and compares every element of the display list, after every step, with the recording of
`dump-interactions.js`: path in pixels, text, paint, z order, states. To add a scenario, append it to
`interactions.json` with short animations, and run the script. A scenario with a function in its option does
not fit into JSON; write a test with the values that echarts.js gives, as in `CustomElementUpdateTests.swift`.

### Number-format parity (load-bearing)

`GoldenPathRebuilder.fmt` in Swift **must** match `fmt()` in `dump-displaylist.js`: round
to 6 decimals, drop trailing zeros / trailing dot, normalise `-0 → 0`. Because every
recorded number is already rounded to 6 dp, `%.6f` + trim reproduces JS `String(n)` for
the magnitudes we deal with (coords ≪ 1e21, never ≪ 1e-6). If you change `precision`,
re-check both formatters.

---

## Adding a new fixture

1. Drop a `options/<name>.json` — either a bare ECharts option, or
   `{ "description": "...", "option": { ... } }`. Prefer one shape per fixture (isolate the
   `buildPath` under test); use the `graphic` component or a minimal custom series so it
   hits `PathProxy`.
2. `node dump-displaylist.js <name>` → `fixtures/<name>.json`. Commit both files.
3. Add `<name>` to `GoldenTests.allFixtures`. `testRebuiltDMatchesOracle` now covers it.
4. Add a case to `testSwiftBuildPathMatchesOracle` so the Swift `buildPath` itself — not just the
   replay — is checked against `rebuiltD`.

### Current fixtures (geometry foundation)

| fixture        | shape        | exercises |
|----------------|--------------|-----------|
| `rect`         | rounded Rect | per-corner radius arcs (`helper/roundRect`) |
| `circle`       | Circle       | single full-turn arc |
| `sector`       | ring Sector  | outer arc + reversed inner arc + joins + close (pie/sunburst core) |
| `arc`          | open Arc     | single non-closed arc |
| `bezier-curve` | cubic Bezier | `bezierCurveTo` branch (both control points) |
| `polygon`      | Polygon      | moveTo + lineTo* + close (`helper/poly`) |
| `combined`     | all of above | display-list ordering via explicit `z2` + per-shape math |

---

## Recordings for the Rust core

`rust/crates` is tested in the same way, against more of upstream. These scripts write into the `tests/fixtures` folders of
the crates. They run the pinned `dist/echarts.js` through `internals.js`, which gives access to every function inside of the
bundle and to a clock that only moves when a script says so. It also applies the changes of the pinned commit that the bundle,
which is the release, does not have yet and that a case has met. `dom.js` has the `DOMParser` for SVG (it runs `python3`).

| script | records |
|--------|---------|
| `dump-zrender.js` | math, paths, text layout, SVG, scenes with states and animation → `crates/zrender` |
| `dump-echarts.js` | utilities, data, models, scales → `crates/echarts` |
| `dump-charts.js`  | whole charts, `charts/*.js`: every element of every frame, and the events → `crates/echarts/tests/fixtures/charts` |
| `maps.js`         | the small maps of the cases with a geo, and where their regions are |
| `dump-defaults.js`| the default options of all components and series → `crates/echarts/src/defaults` |
| `dump-helpers.js` | results of `echarts.format`, `time`, `number`, `graphic` and `color` → `crates/ffi/tests/fixtures/helpers.json` |

`dump-tooltip-html.js` is another kind of recording. The scripts above have no DOM, and there the tooltip is a rich text. This
one runs Google Chrome and records where the HTML tooltip is and every text in it → `crates/echarts/tests/fixtures/tooltipHTML.jsonl`.

`rust/PORTING.md` tells how to add a case and how to compare the examples of the gallery.
