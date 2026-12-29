# Differences from ECharts

The Rust core does what the pinned ECharts does, see `rust/PORTING.md`. This is what it does differently on purpose, because an
app is not a web page, or because upstream throws, never ends or paints nonsense. Everything else that differs is a bug, or a
`TODO` in the source. A path without a crate is in `rust/crates/echarts/src`, and a test in `rust/crates/echarts/tests`.

## The tooltip

`renderMode: 'auto'` is `'html'`, as in a browser (`component/tooltip/TooltipHTMLContent.rs`, `zrender/src/core/env.rs`). There is
no DOM, so the core places the HTML itself and paints it in the chart (`component/tooltip/htmlLayout.rs`). It knows the HTML and
the CSS that tooltips use: texts, blocks, floats, inline blocks, lists, tables, rows of `display: flex`, links and images.
`tests/tooltipHTML.rs` compares it with Chrome.

- The tooltip stays inside the chart, unless `confine` is `false`. On a page it may leave the chart, because it is above it;
  here it would be cut off at the edge. If it has to move for that, it has no arrow (`component/tooltip/TooltipView.rs`).
- A content without any tag is a plain text and keeps its line breaks and spaces. A browser makes one line of it.
- Only the names of HTML elements are tags. `<unknown>` and `<5` are shown; a browser would swallow them.
- `{name|text}` has the style `tooltip.textStyle.rich.name` if there is one. Upstream has this only for `richText`.
- A number that a formatter returns is shown. Upstream shows no tooltip then.
- `className`, `appendTo` and the elements that a formatter returns or a `position` function gets do not exist.
- The place changes with every move of the pointer, and not at most every 50 ms.
- An image of the chart has no tooltip, as in a browser, although it is painted in the chart (`core/echarts.rs`).
- An explicit `renderMode: 'richText'` is upstream's, except for two things:
  - The `tooltip` option of a calendar and of a matrix counts, like that of a grid (`component/tooltip/TooltipView.rs`).
  - A `valueFormatter` without a result shows nothing (`component/tooltip/tooltipMarkup.rs`). Upstream writes "undefined".

## Images

- An element whose size comes from an image, like a symbol or a rich text, is laid out again with its chart when the host has
  loaded the image (`zrender/src/graphic/helper/image.rs`). In ECharts an app has to call `resize`.
- The blur of a heatmap that is not on a grid is a real Gaussian one, to which browsers only come close
  (`chart/heatmap/HeatmapLayer.rs`). The recorder blurs in the same way, so that the rest is compared.

## Maps

- The fill of an SVG map can be a `<pattern>` (`zrender/src/tool/parseSVG.rs`), which upstream leaves out. A skew in its
  `patternTransform`, `preserveAspectRatio` and `overflow` are not supported. `zrender/tests/svg.rs` tests it.
- `highlight` with a name that is not in the data does nothing (`util/model.rs`, `queryDataIndex`). Upstream highlights one
  of the regions without data.
- A `project` function gets the two numbers of a point. Upstream gives it the area of the region as a third one when it
  projects the center (`coord/geo/Region.rs`).

## Many data

- Each progressive series has its own bitmap from its second part on (`drawlist/src/painter.rs`). Upstream has one for all of
  a `zlevel`, where a late part of the first series covers earlier parts of the second.
- With more elements than `hoverLayerThreshold` (3000), a frame may spend as much time on new data as the last painting took,
  and not only 1 ms (`core/echarts.rs`, `_onframe`). Otherwise 20 000 points would take half a minute.
- Later parts look only at their own elements for the selection, the labels and the hover layer (`core/lifecycle.rs`).
- Any segment of a line of a `large` lines series reacts to the pointer (`chart/helper/LargeLineDraw.rs`). Upstream measures
  from the first point to each other one.

## Options that make no sense

Upstream throws for them, and the page goes on. In an app this would be the end, so here only that part of the chart is left out,
mostly with a line in the log. The code says so at each place. `fixtures/charts/incomplete.jsonl` (what upstream draws or that it
throws), `leftOut.rs`, `brokenMaps.rs` and `malformed_options.rs` in `drawlist/tests` test it.

- A component or a series of an unknown type, like that of an extension, keeps its place in the list (`model/Global.rs`).
  Upstream closes the gap, and the events, tooltips and next options of all series behind it are those of a neighbour.
- Two components with the same `id` (`util/model.rs`).
- A coordinate system without one of its axes, or a series without its coordinate system: `coord/polar/polarCreator.rs`,
  `coord/parallel/Parallel.rs`, `model/referHelper.rs`, `chart/line/LineView.rs`, `chart/bar/BarView.rs`,
  `chart/parallel/ParallelView.rs`, `chart/custom/CustomView.rs`, `chart/themeRiver/themeRiverLayout.rs`,
  `component/axis/ParallelAxisView.rs`.
- A series with an x axis and a y axis of two grids (`coord/cartesian/Grid.rs`).
- A `dataZoom` of an axis whose grid has no other axis (`component/dataZoom/DataZoomModel.rs`).
- A heatmap on axes that are not categories, or without a `visualMap` (`chart/heatmap/HeatmapView.rs`).
- A sankey diagram whose links form a cycle (`chart/sankey/sankeyLayout.rs`).
- A node of a graph, a sankey or a chord diagram whose name or id is taken (`chart/helper/createGraphFromNodeEdge.rs`).
- A `lines` series with a flat list that ends within a line (`chart/lines/LinesSeries.rs`).
- A calendar with an invalid range or `firstDay` (`coord/calendar/Calendar.rs`, `component/calendar/CalendarView.rs`).
- A map that is not registered, an SVG that is none, a geometry without coordinates and a projection without a result
  (`coord/geo/Geo.rs`, `GeoSVGResource.rs`, `parseGeoJson.rs`, `geoCreator.rs`).
- Items of a mark line, and a `brush` action, `treeExpandAndCollapse`, `timelineChange` or `highlight` for something that
  does not exist (`component/marker/MarkLineView.rs`, `component/helper/BrushTargetManager.rs`,
  `component/helper/BrushController.rs`, `chart/tree/treeAction.rs`, `component/timeline/timelineAction.rs`,
  `model/Series.rs`).
- Elements of `graphic` and of `renderItem` with an unknown `type` or parent, a clip path that is no path, a compound path
  without paths (`component/graphic/GraphicView.rs`, `chart/custom/CustomView.rs`, `animation/customGraphicTransition.rs`).
- An error in a data transform is logged, and the dataset has no data (`data/helper/transform.rs`). The same for datasets
  that read from themselves or from each other (`data/helper/sourceManager.rs`).
- A chord, a gauge or a universal transition without the old elements it expects (`chart/chord/ChordView.rs`,
  `chart/gauge/GaugeView.rs`, `animation/universalTransition.rs`).

Upstream never ends with these, or paints NaN:

- Numbers without a limit: `splitNumber` of a gauge (at most 1000 parts and 10 000 ticks, `chart/gauge/GaugeView.rs`),
  symbols of a pictorial bar (10 000, `chart/bar/PictorialBarView.rs`), `length` of a matrix (10 000,
  `coord/matrix/MatrixDim.rs`), `layoutIterations` (1000, `chart/sankey/sankeyLayout.rs`), `autoCurveness` (100 000,
  `chart/helper/multipleGraphEdgeHelper.rs`), `startAngle` of a polar (a million degrees, `coord/polar/Polar.rs`).
- A `friction` that is not finite is 0.6 (`chart/graph/forceHelper.rs`); `squareRatio` or a gap of a treemap
  (`chart/treemap/treemapLayout.rs`); `zigzagMaxSpan` of an axis break (`component/axis/axisBreakHelperImpl.rs`); the dashes
  of a decal (`util/number.rs`).
- An axis break whose start or end is no number, or that starts at -Infinity or at 0 on a log axis, is left out
  (`scale/breakImpl.rs`). Upstream paints nothing of such an axis.
- Labels of an axis break without a text stay where they are (`component/axis/axisBreakHelperImpl.rs`). Upstream moves them,
  and with them the grid, to NaN.
- A curve that has no area or is not a number when shapes are divided for a universal transition
  (`zrender/src/tool/dividePath.rs`, `convertPath.rs`), a trochoid without an end (`zrender/src/graphic/shape/Trochoid.rs`)
  and a number behind the `z` of a path (`zrender/src/tool/path.rs`).
- A color that is none is black while it is animated, and a number in a string is a number
  (`zrender/src/animation/Animator.rs`).

## What upstream leaves behind

- When a `lines` series with a trail goes, its layer is cleared again in each frame (`chart/lines/LinesView.rs`). In upstream
  all that is painted there later leaves traces.
- A pictorial bar without any symbol is removed with its datum (`chart/bar/PictorialBarView.rs`). Upstream keeps it, unseen.
- All children of a `graphic` group that is removed are forgotten. Upstream keeps every second one
  (`component/graphic/GraphicView.rs`).
- The option of the app is never changed. So `getOption` does not show what upstream writes into it: the defaults and `dirty`
  of a decal (`util/decal.rs`), the ordinal before the numbers of a boxplot or a candlestick
  (`chart/helper/whiskerBoxCommon.rs`), the converted ECharts 4 style of a `graphic` element
  (`component/graphic/GraphicView.rs`).

## What a host gives and gets

- A chart that has an option but no size waits for the size and then starts with its animation (`ffi/src/chart.rs`).
- A `RegExp` is `{source, flags}` (`util/conditionalExpression.rs`).
- A handler of a `graphic` element gets the event and a copy of the element, which it changes with `setOption`. A result that
  is true stops the bubbling (`component/graphic/GraphicView.rs`).
- A transform gets its sources as `{sourceFormat, startIndex, data, dimensions}` and not as objects with methods
  (`data/helper/transform.rs`, `ffi/src/chart.rs`). `ecStat` and `ecSimpleTransform` are packages of their own, as for
  ECharts, and not in the core.
- `contentToOption` of the data view gets what the user has left in the text, and not an element
  (`component/toolbox/feature/DataView.rs`).
- The locale is the one that the host passes, and not the language of a browser (`core/locale.rs`).
