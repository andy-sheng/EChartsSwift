# Oracle: recordings of the real ECharts

The scripts in this directory run the *real* ECharts and ZRender without a browser and record what they do. The tests in
`rust/crates` run the same input and compare. So the port is right when it gives what upstream gives, and not when it gives
what somebody has expected.

They run the pinned version, `upstream/echarts/dist/echarts.js`, which `scripts/sync-upstream.sh` downloads.

Recordings are generated, but they are committed. Do not write them by hand.

## What is recorded

Most scripts write into the `tests/fixtures` folders of the crates. They run the pinned `dist/echarts.js` through `internals.js`,
which gives access to every function inside of the bundle and to a clock that only moves when a script says so. It also applies
the changes of the pinned commit that the bundle, which is the release, does not have yet and that a case has met. `dom.js` has
the `DOMParser` for SVG (it runs `python3`).

| script | records |
|--------|---------|
| `dump-zrender.js` | math, paths, text layout, SVG, scenes with states and animation → `crates/zrender` |
| `dump-echarts.js` | utilities, data, models, scales → `crates/echarts` |
| `dump-charts.js`  | whole charts, `charts/*.js`: every element of every frame, and the events → `crates/echarts/tests/fixtures/charts` |
| `maps.js`         | the small maps of the cases with a geo, and where their regions are |
| `dump-defaults.js`| the default options of all components and series → `crates/echarts/src/defaults` |
| `dump-helpers.js` | results of `echarts.format`, `time`, `number`, `graphic` and `color` → `crates/ffi/tests/fixtures/helpers.json` |
| `dump-displaylist.js` | the paths of the shapes of ZRender, for each option in `options/` → `fixtures/` here |
| `dump-geometry.js` | bounding rects and hit tests of these shapes, with `upstream/zrender/dist/zrender.js` → `fixtures/geometry.json` here |

`dump-tooltip-html.js` is another kind of recording. The scripts above have no DOM, and there the tooltip is a rich text. This
one runs Google Chrome and records where the HTML tooltip is and every text in it → `crates/echarts/tests/fixtures/tooltipHTML.jsonl`.

`rust/PORTING.md` tells how to add a case and how to compare the examples of the gallery.

## The paths of the shapes

`rust/crates/zrender/tests/golden.rs` reads the recordings in `fixtures/`. For each option, `dump-displaylist.js` walks the sorted
display list of a chart of 200x150 without animation. For every path in it, it writes:

| field          | meaning |
|----------------|---------|
| `shape`, `style`, `transform`, `z`, `zlevel`, `z2` | the element |
| `pathData`     | `PathProxy.data`: the codes of the commands and their coordinates (`M=1,L=2,C=3,Q=4,A=5,Z=6,R=7`) |
| `pathDataOps`  | only the commands, like `["M","A","L","A","Z"]`, to read |
| `pathCommands` | what `PathProxy.rebuildPath()` calls: `moveTo`, `lineTo`, `bezierCurveTo`, `arc`, … |
| `rebuiltD`     | the same as one string, which the test compares |

`svgPaths` has the paths of the SVG that ECharts makes of it, as a second look at the same thing. Numbers have 6 decimals.
`rebuiltD` is not the `d` of SVG: an arc stays an arc (`ARC cx cy r start end acw`) and does not become curves.

To add a shape, write `options/<name>.json`, an option or `{ "description": "…", "option": { … } }`, best with the component
`graphic` and one shape. Run `node dump-displaylist.js <name>`, commit both files, and add the name to the lists in `golden.rs`.
