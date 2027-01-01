# ChartsNative

<img align="right" src="docs/images/echarts-swift-icon.svg" width="108" height="108" alt="ChartsNative">

English | [简体中文](README.zh-CN.md)

[![Version](https://img.shields.io/badge/version-6.1.0-blue)](https://github.com/andy-sheng/ChartsNative/tags)
[![Swift](https://img.shields.io/badge/Swift-5.9%2B-F05138?logo=swift&logoColor=white)](https://www.swift.org)
[![Kotlin](https://img.shields.io/badge/Kotlin-Views%20%7C%20Compose-7F52FF?logo=kotlin&logoColor=white)](android)
[![Platforms](https://img.shields.io/badge/platforms-iOS%2015%2B%20%7C%20macOS%2012%2B%20%7C%20Android%209%2B-lightgrey)](docs/ARCHITECTURE.md)
[![License](https://img.shields.io/badge/license-MIT-green)](LICENSE)

ChartsNative is a native charting library for iOS, macOS and Android. Reuse your [Apache ECharts](https://echarts.apache.org/en/index.html) options in Swift or Kotlin. ChartsNative supports all ECharts chart types and components and draws with Core Graphics or Android Canvas, without a WebView or JavaScript runtime.

<p align="center">
  <img src="docs/images/gallery-charts.webp" width="100%" alt="16 charts drawn by ChartsNative, among them a stacked area chart, a sunburst, a candlestick chart, a graph, a radar chart, a Sankey diagram, a treemap and maps">
</p>

The charts are computed by one core in Rust, which is a port of ECharts 6.1 and ZRender. All 433 examples of the [gallery](#examples-and-development) give the same elements as in echarts.js. [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) has the design and the sizes, and [docs/DIFFERENCES.md](docs/DIFFERENCES.md) what differs from ECharts on purpose.

> This is an unofficial port and is not affiliated with the Apache Software Foundation. The project is experimental. See [Known limitations](#known-limitations).

## Contents

- [Installation](#installation)
- [Quick start](#quick-start)
- [Writing options](#writing-options)
- [Chart types](#chart-types)
- [Updates and events](#updates-and-events)
- [API](#api)
- [What the views do](#what-the-views-do)
- [Known limitations](#known-limitations)
- [Coming from EChartsKit](#coming-from-echartskit)
- [Examples and development](#examples-and-development)
- [License](#license)

## Installation

There is no binary release yet. Build the core once from a checkout of this repository, which needs [rustup](https://rustup.rs). You need no Rust in your app.

### iOS and macOS

If you already use the Rust-backed version of EChartsSwift, update the repository URL and the SwiftPM `package:` argument as shown below. The product name and `import ECharts` stay the same.

```bash
scripts/build-echarts-xcframework.sh    # build/ECharts.xcframework
```

In Xcode, add this package with its product `ECharts`, and drag `ECharts.xcframework` into the target. It is a static library, so choose "Do Not Embed". In a `Package.swift`:

```swift
dependencies: [
    .package(url: "https://github.com/andy-sheng/ChartsNative.git", branch: "main")
],
targets: [
    .binaryTarget(name: "EChartsCore", path: "ECharts.xcframework"),
    .executableTarget(name: "App", dependencies: [
        .product(name: "ECharts", package: "ChartsNative"), "EChartsCore"
    ])
]
```

The framework has 260 MB, because it holds five architectures with their symbols. About 4 MB of it end up in an app. Build the framework again when you update the package.

### Android

```bash
scripts/build-android-core.sh           # the core for arm64-v8a and x86_64; NDK= is the path of the NDK
cd android
./gradlew :echarts-android:assembleRelease :echarts-compose:assembleRelease
```

The libraries are then in `build/outputs/aar` of [echarts-android](android/echarts-android) and [echarts-compose](android/echarts-compose). Copy them into the app:

```kotlin
dependencies {
    implementation(files("libs/echarts-android-release.aar"))
    implementation(files("libs/echarts-compose-release.aar"))   // only for Compose
}
```

The view needs Android 9 (API 28) and nothing else, not even AndroidX. It adds 2.4 MB to a download, and brings the rules for R8 along.

### Versions

The major and minor version match ECharts. The last number combines the ECharts patch version and the ChartsNative revision: `ECharts patch × 100 + revision`.

| ChartsNative | ECharts | Revision |
|---|---|---|
| 6.1.0 | 6.1.0 | 0 |
| 6.1.1 | 6.1.0 | 1 |
| 6.1.100 | 6.1.1 | 0 |
| 6.1.102 | 6.1.1 | 2 |
| 6.2.0 | 6.2.0 | 0 |

The exact ECharts and ZRender commits are in [upstream.lock](upstream/upstream.lock). The release 6.1.0 still has the former engine in Swift, see [Coming from EChartsKit](#coming-from-echartskit).

## Quick start

### Swift

`EChartsView` is a `UIView` on iOS and an `NSView` on macOS.

```swift
import ECharts

let view = EChartsView(frame: bounds)
view.chart?.setOption([
    "tooltip": ["trigger": "axis"],
    "xAxis": ["type": "category", "data": ["Mon", "Tue", "Wed"]],
    "yAxis": ["type": "value"],
    "series": [["type": "bar", "data": [120, 200, 150]]]
])
view.chart?.on("click") { params in print(params["name"] ?? "") }
```

In SwiftUI:

```swift
import ECharts
import SwiftUI

struct Chart: UIViewRepresentable {   // NSViewRepresentable on macOS
    let option: [String: Any]

    func makeUIView(context: Context) -> EChartsView {
        EChartsView(frame: .zero)
    }

    func updateUIView(_ view: EChartsView, context: Context) {
        view.chart?.setOption(option)
    }

    static func dismantleUIView(_ view: EChartsView, coordinator: ()) {
        view.dispose()
    }
}
```

### Kotlin

`EChartsView` is an ordinary `View`. Lengths are in dp, like points on iOS.

```kotlin
val view = EChartsView(context)
view.chart.setOption(mapOf(
    "tooltip" to mapOf("trigger" to "axis"),
    "xAxis" to mapOf("type" to "category", "data" to listOf("Mon", "Tue", "Wed")),
    "yAxis" to mapOf("type" to "value"),
    "series" to listOf(mapOf("type" to "bar", "data" to listOf(120, 200, 150))),
))
view.chart.on("click") { params -> Log.i("App", "${params["name"]}") }
```

A view that leaves the window only pauses its chart. Call `view.dispose()` when the chart is over.

### Compose

```kotlin
EChart(
    option = option,   // or json = "…"
    modifier = Modifier.fillMaxWidth().height(300.dp),
    theme = if (isSystemInDarkTheme()) "dark" else null,
    configure = { view ->
        view.chart.on("click") { params -> Log.i("App", "${params["name"]}") }
    },
)
```

Another `option` merges into the chart like `setOption`, or replaces it with `notMerge = true`. So `remember` an option that you build in a composable. `configure` runs once, before the first option. The chart is disposed when it leaves the composition.

## Writing options

Names, letter case and nesting are those of the [ECharts option manual](https://echarts.apache.org/en/option.html). Write the values like this:

| JavaScript | Swift | Kotlin |
|---|---|---|
| `{ key: value }` | `["key": value]` | `mapOf("key" to value)` |
| `[a, b]` | `[a, b]` | `listOf(a, b)` |
| number, `true`, `"60%"` | `Int`, `Double`, `Bool`, `String` | `Number`, `Boolean`, `String` |
| `null` | `NSNull()` | `null` |
| `undefined` | Leave the key out, or `EChartsUndefined()` | Leave the key out, or `EChartsUndefined` |
| `new Date(…)` | `Date` | `Date` |
| `function (…) { … }` | `EChartsFunction` | `EChartsFunction` |

The examples from here on are in Swift.

### Data items and styles

A data item can be a value, or an object with a style of its own:

```swift
"data": [18, ["value": 26, "itemStyle": ["color": "#ee6666"]], 21]
```

### Dataset

```swift
view.chart?.setOption([
    "dataset": ["source": [
        ["month", "sales", "cost"],
        ["Jan", 18, 11],
        ["Feb", 26, 16],
        ["Mar", 21, 13]
    ]],
    "legend": [:],
    "xAxis": ["type": "category"],
    "yAxis": ["type": "value"],
    "series": [
        ["type": "bar", "encode": ["x": "month", "y": "sales"]],
        ["type": "line", "encode": ["x": "month", "y": "cost"]]
    ]
])
```

ECharts docs: [Dataset](https://echarts.apache.org/handbook/en/concepts/dataset/), [series.encode](https://echarts.apache.org/en/option.html#series-bar.encode). Example: [official-dataset-simple0](assets/examples/official-dataset-simple0.js).

### Functions

Templates work unchanged, for example `"formatter": "{b}: {c}"`. A formatter, `renderItem`, `symbolSize` and every other function of an option is an `EChartsFunction`, which gets the list of the arguments:

```swift
let formatter: EChartsFunction = { arguments in
    let params = arguments[0] as? [String: Any]
    return "\(params?["name"] ?? ""): \(params?["value"] ?? "") pieces"
}
view.chart?.setOption(["tooltip": ["trigger": "item", "formatter": formatter]])
```

```kotlin
val formatter: EChartsFunction = { (params) ->
    params as Map<*, *>
    "${params["name"]}: ${params["value"]} pieces"
}
view.chart.setOption(mapOf("tooltip" to mapOf("trigger" to "item", "formatter" to formatter)))
```

An argument can have functions itself, like the `api` of `renderItem`. Call them with `call`, before your function returns:

```swift
let renderItem: EChartsFunction = { arguments in
    guard let api = arguments[1] as? [String: Any],
          let point = api.call("coord", [api.call("value", 0), api.call("value", 1)]) as? [Double] else { return nil }
    return [
        "type": "circle",
        "shape": ["cx": point[0], "cy": point[1], "r": 6],
        "style": api.call("style") ?? [:]
    ] as [String: Any]
}
view.chart?.setOption([
    "xAxis": ["type": "value"], "yAxis": ["type": "value"],
    "series": [["type": "custom", "renderItem": renderItem, "data": [[1, 8], [2, 5], [3, 11]]]]
])
```

```kotlin
val renderItem: EChartsFunction = { (_, api) ->
    api as Map<*, *>
    val point = api.call("coord", listOf(api.call("value", 0), api.call("value", 1))) as List<*>
    mapOf(
        "type" to "circle",
        "shape" to mapOf("cx" to point[0], "cy" to point[1], "r" to 6),
        "style" to api.call("style"),
    )
}
```

A tooltip can show HTML, as in ECharts: tables, lists, floats and inline styles. A tooltip with `trigger: axis` passes an array of items to its formatter.

### JSON

`setOption(json:)` in Swift and `setOptionJson` in Kotlin take the text of an option. JSON has no functions; set them with a second `setOption`, which merges into the first.

## Chart types

| Chart | `series.type` | Main options | ECharts docs | Example |
|---|---|---|---|---|
| Line, area | `line` | xAxis, yAxis, areaStyle | [line](https://echarts.apache.org/en/option.html#series-line) | [line-basic](assets/examples/line-basic.js) |
| Bar, column | `bar` | xAxis, yAxis | [bar](https://echarts.apache.org/en/option.html#series-bar) | [bar-basic](assets/examples/bar-basic.js) |
| Pictorial bar | `pictorialBar` | xAxis, yAxis, symbol | [pictorialBar](https://echarts.apache.org/en/option.html#series-pictorialBar) | [pictorialBar-dotted](assets/examples/official-pictorialBar-dotted.js) |
| Scatter | `scatter` | Coordinate system, 2D data | [scatter](https://echarts.apache.org/en/option.html#series-scatter) | [scatter-basic](assets/examples/scatter-basic.js) |
| Ripple scatter | `effectScatter` | Coordinate system, rippleEffect | [effectScatter](https://echarts.apache.org/en/option.html#series-effectScatter) | [effectscatter-basic](assets/examples/effectscatter-basic.js) |
| Pie, doughnut | `pie` | name/value data, radius | [pie](https://echarts.apache.org/en/option.html#series-pie) | [pie-basic](assets/examples/pie-basic.js) |
| Funnel | `funnel` | name/value data | [funnel](https://echarts.apache.org/en/option.html#series-funnel) | [funnel-basic](assets/examples/funnel-basic.js) |
| Gauge | `gauge` | value, min, max | [gauge](https://echarts.apache.org/en/option.html#series-gauge) | [gauge-basic](assets/examples/gauge-basic.js) |
| Candlestick | `candlestick` | Category axis, 4-value data | [candlestick](https://echarts.apache.org/en/option.html#series-candlestick) | [candlestick-basic](assets/examples/candlestick-basic.js) |
| Boxplot | `boxplot` | Category axis, five-number summary | [boxplot](https://echarts.apache.org/en/option.html#series-boxplot) | [boxplot-basic](assets/examples/boxplot-basic.js) |
| Radar | `radar` | radar.indicator, value arrays | [radar](https://echarts.apache.org/en/option.html#series-radar) | [radar-basic](assets/examples/radar-basic.js) |
| Heatmap | `heatmap` | Coordinate system, visualMap | [heatmap](https://echarts.apache.org/en/option.html#series-heatmap) | [heatmap-basic](assets/examples/heatmap-basic.js) |
| Tree | `tree` | Root node and children | [tree](https://echarts.apache.org/en/option.html#series-tree) | [tree-basic](assets/examples/tree-basic.js) |
| Treemap | `treemap` | Nested name/value/children | [treemap](https://echarts.apache.org/en/option.html#series-treemap) | [treemap-basic](assets/examples/treemap-basic.js) |
| Sunburst | `sunburst` | Nested data, radius | [sunburst](https://echarts.apache.org/en/option.html#series-sunburst) | [sunburst-basic](assets/examples/sunburst-basic.js) |
| Graph | `graph` | data, links, layout | [graph](https://echarts.apache.org/en/option.html#series-graph) | [graph-basic](assets/examples/graph-basic.js) |
| Sankey | `sankey` | data, links with value | [sankey](https://echarts.apache.org/en/option.html#series-sankey) | [sankey-basic](assets/examples/sankey-basic.js) |
| Chord | `chord` | data, links | [chord](https://echarts.apache.org/en/option.html#series-chord) | [chord-basic](assets/examples/chord-basic.js) |
| Lines | `lines` | coordinateSystem, coords | [lines](https://echarts.apache.org/en/option.html#series-lines) | [lines-basic](assets/examples/lines-basic.js) |
| Map | `map` | registerMap, map | [map](https://echarts.apache.org/en/option.html#series-map) | [map-basic](assets/examples/map-basic.js) |
| Parallel | `parallel` | parallelAxis, multi-dimensional data | [parallel](https://echarts.apache.org/en/option.html#series-parallel) | [parallel-basic](assets/examples/parallel-basic.js) |
| Theme river | `themeRiver` | singleAxis, time/value/name | [themeRiver](https://echarts.apache.org/en/option.html#series-themeRiver) | [themeriver-basic](assets/examples/themeriver-basic.js) |
| Custom | `custom` | renderItem closure | [custom](https://echarts.apache.org/en/option.html#series-custom) | [custom-basic](assets/examples/custom-basic.js) |

Polar, calendar and geo coordinate systems are used together with a series:

| Coordinate system | ECharts docs | Example |
|---|---|---|
| Polar | [polar](https://echarts.apache.org/en/option.html#polar) | [polar-basic](assets/examples/polar-basic.js) |
| Calendar | [calendar](https://echarts.apache.org/en/option.html#calendar) | [calendar-basic](assets/examples/calendar-basic.js) |
| Geo | [geo](https://echarts.apache.org/en/option.html#geo) | [geo-basic](assets/examples/geo-basic.js) |

### Line and area

```swift
let lineOption: [String: Any] = [
    "xAxis": ["type": "category", "data": ["Jan", "Feb", "Mar"]],
    "yAxis": ["type": "value"],
    "series": [["type": "line", "smooth": true, "areaStyle": [:], "data": [18, 26, 21]]]
]
```

Remove `areaStyle` for a plain line chart. Series with the same `stack` name are stacked. ECharts docs: [Basic Line Chart](https://echarts.apache.org/handbook/en/how-to/chart-types/line/basic-line/), [areaStyle](https://echarts.apache.org/en/option.html#series-line.areaStyle), [connectNulls](https://echarts.apache.org/en/option.html#series-line.connectNulls).

### Scatter

```swift
let scatterOption: [String: Any] = [
    "xAxis": ["type": "value"],
    "yAxis": ["type": "value"],
    "series": [["type": "scatter", "symbolSize": 12, "data": [[1, 8], [2, 5], [3, 11]]]]
]
```

ECharts docs: [Basic Scatter Chart](https://echarts.apache.org/handbook/en/how-to/chart-types/scatter/basic-scatter/).

### Pie and doughnut

```swift
let pieOption: [String: Any] = [
    "tooltip": ["trigger": "item"],
    "legend": [:],
    "series": [[
        "type": "pie", "radius": ["40%", "70%"],
        "data": [
            ["name": "Direct", "value": 45],
            ["name": "Search", "value": 35],
            ["name": "Other", "value": 20]
        ]
    ]]
]
```

Set `radius` to `"70%"` for a solid pie. ECharts docs: [Basic Pie Chart](https://echarts.apache.org/handbook/en/how-to/chart-types/pie/basic-pie/), [radius](https://echarts.apache.org/en/option.html#series-pie.radius).

### Candlestick and zooming

```swift
let candleOption: [String: Any] = [
    "tooltip": ["trigger": "axis"],
    "xAxis": ["type": "category", "data": ["09-01", "09-02", "09-03"]],
    "yAxis": ["type": "value", "scale": true],
    "dataZoom": [["type": "inside"], ["type": "slider"]],
    "series": [["type": "candlestick", "data": [[20, 24, 18, 26], [24, 22, 21, 28], [22, 27, 20, 29]]]]
]
```

Each item is ordered **`[open, close, lowest, highest]`**, which differs from the `[open, high, low, close]` common in market data. ECharts docs: [candlestick.data](https://echarts.apache.org/en/option.html#series-candlestick.data), [dataZoom-inside](https://echarts.apache.org/en/option.html#dataZoom-inside), [dataZoom-slider](https://echarts.apache.org/en/option.html#dataZoom-slider).

### Radar

```swift
let radarOption: [String: Any] = [
    "radar": ["indicator": [
        ["name": "Speed", "max": 100],
        ["name": "Capacity", "max": 100],
        ["name": "Stability", "max": 100]
    ]],
    "series": [["type": "radar", "data": [["name": "Plan A", "value": [75, 60, 90]]]]]
]
```

The order of `value` matches `radar.indicator`. ECharts docs: [radar.indicator](https://echarts.apache.org/en/option.html#radar.indicator), [series-radar](https://echarts.apache.org/en/option.html#series-radar).

### Tree, treemap and sunburst

These three charts take the same nested data:

```swift
let root: [String: Any] = [
    "name": "Total",
    "children": [["name": "A", "value": 12], ["name": "B", "value": 18]]
]
let treeOption: [String: Any] = ["series": [["type": "tree", "data": [root], "orient": "LR"]]]
let treemapOption: [String: Any] = ["series": [["type": "treemap", "data": [root]]]]
let sunburstOption: [String: Any] = ["series": [["type": "sunburst", "data": [root]]]]
```

ECharts docs: [tree.data](https://echarts.apache.org/en/option.html#series-tree.data), [treemap.data](https://echarts.apache.org/en/option.html#series-treemap.data), [sunburst.data](https://echarts.apache.org/en/option.html#series-sunburst.data).

### Map

Register the map before the option that uses it. The `name` of a data item is the name of a region in the GeoJSON.

```swift
EChartsChart.registerMap("regions", json: geoJSON)
view.chart?.setOption([
    "series": [[
        "type": "map", "map": "regions", "roam": true,
        "data": [["name": "Region A", "value": 42]]
    ]]
])
```

ECharts docs: [registerMap](https://echarts.apache.org/en/api.html#echarts.registerMap), [series-map.map](https://echarts.apache.org/en/option.html#series-map.map).

## Updates and events

### Updating data

Give the series a fixed `id` and pass only what changed:

```swift
view.chart?.setOption(["series": [["id": "sales", "data": [22, 30, 25]]]])
```

A new option is merged with the old one, so series you leave out stay in the chart. To switch to an unrelated chart, use `notMerge: true`. ECharts docs: [setOption](https://echarts.apache.org/en/api.html#echartsInstance.setOption), [Asynchronous Data Loading and Dynamic Update](https://echarts.apache.org/handbook/en/how-to/data/dynamic-data/).

### Events and actions

```swift
let id = view.chart?.on("click") { params in
    print(params["seriesName"] ?? "", params["name"] ?? "", params["value"] ?? "")
}
view.chart?.dispatchAction(["type": "highlight", "seriesIndex": 0, "dataIndex": 1])
view.chart?.off("click", id: id)
```

The names of events and actions and their fields are those of ECharts, for example `click`, `legendselectchanged`, `datazoom` and `highlight`. ECharts docs: [Event and Action](https://echarts.apache.org/handbook/en/concepts/event/), [action](https://echarts.apache.org/en/api.html#action).

## API

The names are the ones of ECharts, and the same in Swift and Kotlin. Call everything on the main thread.

| ECharts | Here |
|---|---|
| `setOption(option, opts)` | `setOption(option, notMerge, lazyUpdate, silent, replaceMerge)`. For JSON text, `setOption(json:)` in Swift and `setOptionJson` in Kotlin |
| `on`, `off` | `on` returns a number, and `off("click", id)` removes this one listener. `on` also takes a `query` |
| `getZr().on`, `getZr().off` | `chart.zr.on`, `chart.zr.off` |
| `getOption()` | `chart.option` |
| `getDataURL`, `getConnectedDataURL` | The same, and `getImage`, `getConnectedImage` for a `CGImage` or a `Bitmap` |
| `chart.group`, `echarts.connect` | `chart.group`, `EChartsChart.connect` |
| `registerMap`, `registerTheme`, `registerLocale`, `registerTransform`, `registerCustomSeries` | Functions of `EChartsChart`. `registerMap` also takes the text of a GeoJSON |
| `echarts.format`, `time`, `number`, `color`, `graphic` | `EChartsFormat`, `EChartsTime`, `EChartsNumber`, `EChartsColor`, `EChartsGraphic` |
| `appendData` | `appendData` with a list of items, or with a flat list of numbers for data in an `EChartsTypedArray` |
| `null`, `undefined` | `NSNull()` or `null`, and `EChartsUndefined` |

`dispatchAction`, `resize`, `clear`, `dispose`, `setTheme`, `showLoading`, `hideLoading`, `convertToPixel`, `convertFromPixel`, `convertToLayout`, `containPixel`, `getVisual` and `makeActionFromEvent` are there too.

```swift
EChartsChart.registerTheme("brand", ["color": ["#0057b8", "#ffb000"]])
EChartsChart.registerMap("world", json: worldGeoJSON)
EChartsChart.registerTransform("app:reverse") { params in
    let source = params["upstream"] as? [String: Any]
    let rows = source?.call("cloneRawData") as? [Any] ?? []
    return ["data": Array(rows.reversed())]
}
let view = EChartsView(frame: bounds, theme: "brand", locale: "ZH")
```

```kotlin
EChartsChart.registerTheme("brand", mapOf("color" to listOf("#0057b8", "#ffb000")))
EChartsChart.registerMap("world", worldGeoJSON)
EChartsChart.registerTransform("app:reverse") { params ->
    val source = params["upstream"] as Map<*, *>
    mapOf("data" to (source.call("cloneRawData") as List<*>).reversed())
}
val view = EChartsView(context, theme = "brand", locale = "ZH")
```

The texts of the toolbox, of dates and of `aria` are English unless `locale` says something else; `"ZH"` for Chinese is there without registering it.

A chart does not need a view. `EChartsChart` with a width, a height and a scale draws for `getImage`:

```swift
let chart = EChartsChart(width: 600, height: 400, scale: 2)
chart?.setOption(json: #"{"animation": false, "series": [{"type": "pie", "data": [{"name": "A", "value": 3}, {"name": "B", "value": 5}]}]}"#)
let image = chart?.getImage()
chart?.dispose()
```

```kotlin
val chart = EChartsChart(context, 600.0, 400.0, 2.0)
chart.setOptionJson("""{"animation": false, "series": [{"type": "pie", "data": [{"name": "A", "value": 3}, {"name": "B", "value": 5}]}]}""")
val image = chart.getImage()
chart.dispose()
```

## What the views do

- **Size**: a chart has the size of its view and follows it. A view without a size keeps the option, and lays the chart out when it gets one. Until then there is no picture, no position and no `ariaLabel`.
- **Gestures**: touches, the mouse, the wheel and pinches go to the chart. In a list or a scroll view, a drag scrolls the page unless the chart uses it, for a map that roams, a `dataZoom`, a `brush` or anything else that can be dragged. `UIScrollView` keeps quick drags for itself; set `delaysContentTouches = false` on it if the chart is to have them. A finger also finds a small symbol near it, see `chart.pointerSize`.
- **Images** of `image://`, `backgroundColor`, `graphic` and rich texts are loaded from `data:` URLs, files and the network. `EChartsImages.loader` is the place for your own names, or for the image library of your app. On Android, an app needs the permission `INTERNET` for images from the network. SVG images are not supported; `path://` is.
- **Toolbox**: `saveAsImage` opens the share sheet on iOS and the save panel on macOS, and saves into the pictures on Android. `dataView` opens a sheet or a dialog. Set `chart.onSaveAsImage`, or `chart.onShowDataView` and `chart.onHideDataView`, to do something else.
- **Accessibility**: with `aria: { enabled: true }` in the option, VoiceOver and TalkBack read the description that ECharts makes. A label that the app sets on the view comes first.
- **Messages** of the core go to the Xcode console or to logcat. In Swift, set `EChartsPlatform.log` to have them somewhere else. In Kotlin, override `log` of `EChartsPlatform` and install yours with `EChartsChart.installPlatform` before the first chart.

## Known limitations

- **No binary release** yet, see [Installation](#installation).
- **No parts to leave out**: the library always has all charts. That is 2.4 MB of an Android download.
- **SVG images** are not drawn, but `path://` and SVG maps are. There is no SVG renderer.
- **Extensions of ECharts written in JavaScript**, like `echarts-gl`, `echarts-wordcloud` or `ecStat`, do not run. An app can add series with `registerCustomSeries` or `renderItem`, shapes with `registerShape`, and transforms.
- **Elements of the page**: `appendTo` and `className` of a tooltip, and formatters that return an element.

An option is a dictionary, so the compiler does not catch typos or values of a wrong type. If an option has no effect, compare it with the [examples](assets/examples). The rest is in [docs/DIFFERENCES.md](docs/DIFFERENCES.md).

## Coming from EChartsKit

Up to the release 6.1.0, the package had an engine in Swift with the products `EChartsKit`, `EChartsApple` and `ZRenderKit`. They are gone. The options stay the same, except for their functions.

| Before | Now |
|---|---|
| `import EChartsKit`, `import EChartsApple` | `import ECharts` |
| `echarts.use([CanvasRenderer.self])` | Goes |
| `NativeChartHost` and ``echarts.`init`(host, theme, opts)`` | `EChartsView(frame:theme:locale:)`, whose `chart` is the instance |
| `chart.resize()` after a layout | Goes, the chart follows its view |
| `chart.ec.convertToPixel(finder, value)` and other functions of `chart.ec` | Functions of `chart`: `convertToPixel(finder:value:)` |
| `params.name` of an `ECEventParams` | `params["name"]` of a dictionary |
| `Payload(type: "highlight")` with `other` | `["type": "highlight", "seriesIndex": 0]` |
| Closures with types, like `(CallbackDataParams) -> String` | `EChartsFunction`, see [Functions](#functions) |
| `ECharts.registerMap(name, geoJSON)`, `echarts.registerTheme` | `EChartsChart.registerMap`, `EChartsChart.registerTheme` |
| `ZRenderKit`, `chart.getZr()` | `chart.zr` for events. The elements of ZRender cannot be reached; use `graphic` and `renderItem` |
| `RasterizerPainter` | Goes |

## Examples and development

[assets/examples](assets/examples) has the JavaScript source of 433 examples. Most are the [official ECharts examples](https://echarts.apache.org/examples/en/index.html). The apps for iOS, macOS and Android list them on one page, like the ECharts website. Each example opens with its source, which you can edit: the native chart follows a moment after the last key. The apps can also draw an example with echarts.js, to compare.

<p align="center">
  <img src="docs/images/gallery-mac.webp" width="49%" alt="The macOS app: all examples on one page, with the chart types in the sidebar">
  <img src="docs/images/gallery-mac-example.webp" width="49%" alt="The macOS app: the source of an example next to its chart, in dark mode">
  <br><strong>macOS</strong>
</p>
<p align="center">
  <img src="docs/images/gallery-iphone.webp" width="80%" alt="The iOS app: the page with all examples, and two examples with their source">
  <br><strong>iOS</strong>
</p>
<p align="center">
  <img src="docs/images/gallery-android.webp" width="80%" alt="Android gallery showing pie chart examples, a gradient stacked area chart and an air quality radar chart in dark mode">
  <br><strong>Android</strong>
</p>

```bash
# The pinned sources of ECharts and ZRender, for the tests and comparisons
scripts/sync-upstream.sh

# The core and its tests
(cd rust && cargo test --workspace)
scripts/compare-examples.sh             # all examples, compared with the real ECharts

# The Swift API and its tests, which are skipped without the core
scripts/build-rust-core.sh
swift test
scripts/test-ios.sh                     # the UIKit view, in a simulator

# The example apps; --zip also makes a package for other Macs in build/packages
scripts/build-echarts-gallery.sh --release --zip
scripts/build-echarts-gallery-ios.sh --release

# Android; --run installs the example app on the connected device
scripts/build-echarts-gallery-android.sh --release --run
scripts/build-android-core.sh
(cd android && ./gradlew test :echarts-android:connectedDebugAndroidTest)
```

- [Architecture](docs/ARCHITECTURE.md)
- [Development guide](CLAUDE.md)
- [Porting rules](rust/PORTING.md)
- [Recordings of the real ECharts](Oracle/README.md)

## License

The original code of this project is available under the [MIT License](LICENSE).

The core is ported from [Apache ECharts](https://github.com/apache/echarts) (Apache-2.0, `rust/crates/echarts`) and [ZRender](https://github.com/ecomfe/zrender) (BSD-3-Clause, `rust/crates/zrender`). The ported code remains under those licenses. Keep the notices in [NOTICE](NOTICE) and [licenses](licenses) when you redistribute it.
