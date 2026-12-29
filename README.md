# EChartsSwift

<img align="right" src="docs/images/echarts-swift-icon.svg" width="108" height="108" alt="EChartsSwift">

English | [简体中文](README.zh-CN.md)

[![Version](https://img.shields.io/badge/version-6.1.0-blue)](https://github.com/andy-sheng/EChartsSwift/tags)
[![Swift](https://img.shields.io/badge/Swift-5.9%2B-F05138?logo=swift&logoColor=white)](https://www.swift.org)
[![Platforms](https://img.shields.io/badge/platforms-iOS%2015%2B%20%7C%20macOS%2012%2B-lightgrey)](Package.swift)
[![SwiftPM](https://img.shields.io/badge/SwiftPM-compatible-brightgreen)](#installation)
[![License](https://img.shields.io/badge/license-MIT-green)](LICENSE)

EChartsSwift is a native Swift implementation of [Apache ECharts](https://echarts.apache.org/en/index.html) for iOS and macOS. It keeps the ECharts option structure and API names, includes 23 series types, and draws with Core Graphics and Core Animation. It does not need a WebView or JavaScript.

<p align="center">
  <img src="docs/images/gallery-charts.webp" width="100%" alt="16 charts drawn by EChartsSwift, among them a stacked area chart, a sunburst, a candlestick chart, a graph, a radar chart, a Sankey diagram, a treemap and maps">
</p>

All of these charts are official ECharts examples, drawn by the Swift engine.

> This is an unofficial port and is not affiliated with the Apache Software Foundation. The project is experimental. See [Known limitations](#known-limitations) for features that are not supported yet.

## Contents

- [Installation](#installation)
- [Quick start](#quick-start)
- [API reference](#api-reference)
- [Writing options](#writing-options)
- [Chart types](#chart-types)
- [Updates and events](#updates-and-events)
- [Size and lifecycle](#size-and-lifecycle)
- [Known limitations](#known-limitations)
- [Examples and development](#examples-and-development)
- [The Rust core](#the-rust-core)
- [License](#license)

## Installation

EChartsSwift requires **iOS 15+ / macOS 12+** and **Swift 5.9+**.

In Xcode, choose **File → Add Package Dependencies** and enter the repository URL:

```text
https://github.com/andy-sheng/EChartsSwift.git
```

Then add the `EChartsKit` and `EChartsApple` products. Add `ZRenderKit` if you use ZRender types directly.

To declare the dependency in `Package.swift`:

```swift
// Package.dependencies
.package(url: "https://github.com/andy-sheng/EChartsSwift.git", from: "6.1.0")

// target.dependencies
.product(name: "EChartsKit", package: "EChartsSwift"),
.product(name: "EChartsApple", package: "EChartsSwift"),
.product(name: "ZRenderKit", package: "EChartsSwift")
```

The major and minor version match ECharts. The last number combines the ECharts patch version and the EChartsSwift revision: `ECharts patch × 100 + revision`.

| EChartsSwift | ECharts | Revision |
|---|---|---|
| 6.1.0 | 6.1.0 | 0 |
| 6.1.1 | 6.1.0 | 1 |
| 6.1.100 | 6.1.1 | 0 |
| 6.1.102 | 6.1.1 | 2 |
| 6.2.0 | 6.2.0 | 0 |

For example, EChartsSwift 6.1.1 is the first revision based on ECharts 6.1.0. The exact ECharts and ZRender commits are in [upstream.lock](upstream/upstream.lock).

| Module | Contents |
|---|---|
| `EChartsKit` | The `echarts` entry point, options, charts, components, events and actions |
| `EChartsApple` | The native `CanvasRenderer`, the `NativeChartHost` container, Core Graphics / Core Animation drawing, touch and mouse input. Also exports `RenderCore` |
| `RenderCore` | The part of a renderer that does not depend on a platform: draw list, input, frames |
| `ZRenderKit` | Shapes, animation, event dispatch, and low-level types such as `ZRenderResizeOpt` |

For Metal rendering, use the separate [RasterizerPainter](https://github.com/andy-sheng/RasterizerPainter) repository. The Rasterizer engine it depends on has its own license, and commercial use requires contacting the author of that engine.

## Quick start

Every chart is created the same way: register the renderer, create a container, initialize an instance, and set an option. `series.type` selects the kind of chart.

ECharts docs: [Get Started](https://echarts.apache.org/handbook/en/get-started/), [echarts.init](https://echarts.apache.org/en/api.html#echarts.init), [Using ECharts as an NPM Package](https://echarts.apache.org/handbook/en/basics/import/).

### JavaScript

```javascript
const chart = echarts.init(document.getElementById('chart'));
chart.setOption({
  xAxis: { type: 'category', data: ['Jan', 'Feb', 'Mar'] },
  yAxis: { type: 'value' },
  series: [{ id: 'sales', type: 'bar', data: [18, 26, 21] }]
});
```

### Swift

```swift
import Foundation
import EChartsKit
import EChartsApple

let barOption: [String: Any] = [
    "xAxis": [
        "type": "category",
        "data": ["Jan", "Feb", "Mar"]
    ] as [String: Any],
    "yAxis": ["type": "value"],
    "series": [[
        "id": "sales",
        "type": "bar",
        "data": [18.0, 26.0, 21.0]
    ] as [String: Any]]
]

@MainActor
func makeNativeChart(
    option: [String: Any],
    theme: Any? = nil
) throws -> (host: NativeChartHost, chart: EChartsView) {
    echarts.use([CanvasRenderer.self])

    let host = NativeChartHost(
        frame: CGRect(x: 0, y: 0, width: 640, height: 360)
    )
    var opts = EChartsInitOpts()
    opts.renderer = "canvas"

    let chart = try echarts.`init`(host, theme, opts)
    chart.setOption(option)
    return (host, chart)
}
```

- `NativeChartHost` is a `UIView` on iOS and an `NSView` on macOS. Add it to your view hierarchy.
- `EChartsView` is the chart instance. It manages state and interaction and is not a view. Your app must keep a reference to it.
- `init` is a Swift keyword, so the call needs backticks: ``echarts.`init`(...)``.
- Call all chart methods on the main thread.

### UIKit

```swift
import UIKit

@MainActor
final class ChartViewController: UIViewController {
    private var chart: EChartsView?

    override func loadView() {
        do {
            let created = try makeNativeChart(option: barOption)
            view = created.host
            chart = created.chart
        } catch {
            view = UIView()
            assertionFailure("Chart initialization failed: \(error)")
        }
    }

    override func viewDidLayoutSubviews() {
        super.viewDidLayoutSubviews()
        chart?.resize()
    }

    // Call this when the page is removed for good or the chart must be rebuilt.
    func disposeChart() {
        chart?.dispose()
        chart = nil
    }
}
```

### AppKit

```swift
import AppKit

@MainActor
final class ChartViewController: NSViewController {
    private var chart: EChartsView?

    override func loadView() {
        do {
            let created = try makeNativeChart(option: barOption)
            view = created.host
            chart = created.chart
        } catch {
            view = NSView()
            assertionFailure("Chart initialization failed: \(error)")
        }
    }

    override func viewDidLayout() {
        super.viewDidLayout()
        chart?.resize()
    }

    func disposeChart() {
        chart?.dispose()
        chart = nil
    }
}
```

### SwiftUI

Wrap `NativeChartHost` in a `UIViewRepresentable` or `NSViewRepresentable`. Keep the `EChartsView` in the Coordinator and call `dispose()` when the view is dismantled.

## API reference

In the tables below, `chart` is the `EChartsView` returned by ``echarts.`init`(...)``, and `chart.ec` is the underlying `ECharts` engine.

### Global methods

| ECharts | Swift | Notes |
|---|---|---|
| [echarts.use](https://echarts.apache.org/en/api.html#echarts.use) | `echarts.use([CanvasRenderer.self])` | Charts and components are built in. Only the renderer needs registering |
| [echarts.init](https://echarts.apache.org/en/api.html#echarts.init) | ``try echarts.`init`(host, theme, opts)`` | The container is a `NativeChartHost`. Initializing the same container again returns the existing instance |
| [echarts.getInstanceByDom](https://echarts.apache.org/en/api.html#echarts.getInstanceByDom) | `echarts.getInstanceByDom(host)` | Returns `nil` if there is no instance or it was disposed |
| [echarts.registerTheme](https://echarts.apache.org/en/api.html#echarts.registerTheme) | `echarts.registerTheme(name, theme)` | The theme is a `[String: Any]` |
| [echarts.registerMap](https://echarts.apache.org/en/api.html#echarts.registerMap) | `ECharts.registerMap(name, geoJSON)` | On the `ECharts` type. Call it before setting a map option |
| [echarts.getMap](https://echarts.apache.org/en/api.html#echarts.getMap) | `ECharts.getMap(name)` | Returns `GeoMapForUser?` |
| [echarts.dispose](https://echarts.apache.org/en/api.html#echarts.dispose) | `echarts.dispose(chart)` or `chart.dispose()` | Takes the chart instance |

### Instance methods

| ECharts | Swift | Notes |
|---|---|---|
| [setOption](https://echarts.apache.org/en/api.html#echartsInstance.setOption) | `chart.setOption(option)` | Merges with the existing option |
| `setOption(option, true)` | `chart.setOption(option, notMerge: true)` | Replaces the whole option |
| [getOption](https://echarts.apache.org/en/api.html#echartsInstance.getOption) | `chart.getOption()` | Returns the merged option. Components may be normalized to arrays |
| [getWidth / getHeight](https://echarts.apache.org/en/api.html#echartsInstance.getWidth) | `chart.getWidth()` / `chart.getHeight()` | In points |
| [resize](https://echarts.apache.org/en/api.html#echartsInstance.resize) | `chart.resize()` or `chart.resize(opts)` | `opts` is a `ZRenderResizeOpt`. Without a size, the container's bounds are used |
| [on](https://echarts.apache.org/en/api.html#echartsInstance.on) | `chart.on("click") { params in … }` | `params` is an `ECEventParams`. A query can also be passed |
| [off](https://echarts.apache.org/en/api.html#echartsInstance.off) | `chart.off("click")` / `chart.off()` | Removes the listeners of one event or of all events |
| [dispatchAction](https://echarts.apache.org/en/api.html#echartsInstance.dispatchAction) | `chart.dispatchAction(payload)` | Takes a `Payload`. Additional fields go in `payload.other` |
| [convertToPixel / convertFromPixel](https://echarts.apache.org/en/api.html#echartsInstance.convertToPixel) | `chart.ec.convertToPixel(finder, value)` / `chart.ec.convertFromPixel(finder, point)` | Returns `Any?`. The type depends on the coordinate system |
| [containPixel](https://echarts.apache.org/en/api.html#echartsInstance.containPixel) | `chart.ec.containPixel(finder, point)` | |
| [getVisual](https://echarts.apache.org/en/api.html#echartsInstance.getVisual) | `chart.ec.getVisual(finder, "color")` | Returns `Any?` |
| [getZr](https://echarts.apache.org/en/api.html#echartsInstance.getZr) | `chart.getZr()` | Returns the ZRender instance |
| [clear](https://echarts.apache.org/en/api.html#echartsInstance.clear) | `chart.setOption(["series": [Any]()], notMerge: true)` | |
| [appendData](https://echarts.apache.org/en/api.html#echartsInstance.appendData) | `chart.ec.appendData(seriesIndex: 0, data: rows)`, then `chart.syncAfterAction()` | Each call updates the chart synchronously |
| [dispose / isDisposed](https://echarts.apache.org/en/api.html#echartsInstance.dispose) | `chart.dispose()` / `chart.isDisposed()` | Initialize a new instance after disposing |

Call `setOption`, `dispatchAction` and `resize` on `chart` so that the view refreshes with the engine. Do not call the methods of the same name on `chart.ec`.

### Init parameters

| ECharts | Swift |
|---|---|
| `dom` | `NativeChartHost` |
| `theme` | A registered theme name, a `[String: Any]`, or `nil` |
| `opts.renderer` | `"canvas"`, the native Core Graphics renderer |
| `opts.width / height` | `Double?`. Defaults to the container size |
| `opts.devicePixelRatio` | `Double?`. Defaults to the screen scale |
| `opts.locale` | `"ZH"`, `"EN"` or a language dictionary |

## Writing options

### Type mapping

Field names, letter case and nesting match the [ECharts option manual](https://echarts.apache.org/en/option.html). Convert the values as follows:

| JavaScript | Swift |
|---|---|
| `{ key: value }` | `["key": value] as [String: Any]` |
| `{}` | `[:] as [String: Any]` |
| `[]` | `[Any]()` or `[[String: Any]]()` |
| `[{…}, {…}]` | `[[String: Any]]` |
| `number` | `Int`, `Double`, `CGFloat` or `NSNumber`. Raw data in formatters and event callbacks keeps the type you passed in |
| `true / false` | `Bool` |
| `"60%"`, `"center"` | `String` |
| `undefined` or an omitted property | Leave the key out |
| `null` | `NSNull()` |
| `function (…) { … }` | A Swift closure with an explicit type |

Annotate nested objects with `[String: Any]` and mixed-type tables with `[[Any]]`. This avoids wrong type inference and slow compilation.

### Data items and styles

A data item can be a number or an object with its own style:

```swift
let styledData: [Any] = [
    18.0,
    ["value": 26.0, "itemStyle": ["color": "#ee6666"]] as [String: Any],
    21.0
]
```

Colors are ECharts color strings, such as `"#ee6666"`.

### Dataset

```swift
let source: [[Any]] = [
    ["month", "sales", "cost"],
    ["Jan", 18.0, 11.0],
    ["Feb", 26.0, 16.0],
    ["Mar", 21.0, 13.0]
]
let datasetOption: [String: Any] = [
    "dataset": ["source": source],
    "legend": [:] as [String: Any],
    "xAxis": ["type": "category"],
    "yAxis": ["type": "value"],
    "series": [
        ["name": "Sales", "type": "bar", "encode": ["x": "month", "y": "sales"]] as [String: Any],
        ["name": "Cost", "type": "line", "encode": ["x": "month", "y": "cost"]] as [String: Any]
    ]
]
```

ECharts docs: [Dataset](https://echarts.apache.org/handbook/en/concepts/dataset/), [dataset.source](https://echarts.apache.org/en/option.html#dataset.source), [series.encode](https://echarts.apache.org/en/option.html#series-bar.encode). Example: [official-dataset-simple0](Sources/EChartsDemoCore/Demos/official-dataset-simple0.swift).

### Formatters

String templates work unchanged, for example `"formatter": "{b}: {c}"`. Write functions as Swift closures:

```swift
// params.value keeps the type you passed in and is nil for missing data.
// NSNumber accepts any numeric type and prints 32.0 as 32.
func valueText(_ value: Any) -> String {
    (value as? NSNumber)?.stringValue ?? "-"
}
let labelFormatter: (CallbackDataParams) -> String = { params in
    "\(params.name): \(valueText(params.value))"
}
let formattedPieOption: [String: Any] = [
    "series": [[
        "type": "pie",
        "label": ["show": true, "formatter": labelFormatter] as [String: Any],
        "data": [
            ["name": "A", "value": 32.0] as [String: Any],
            ["name": "B", "value": 68.0] as [String: Any]
        ]
    ] as [String: Any]]
]
```

A tooltip with `trigger: item` takes the same single-parameter closure. With `trigger: axis`, the closure receives an array of data items:

```swift
let axisTooltipFormatter: TooltipFormatterCallback<[TooltipCallbackDataParams]> = { items, _, _ in
    items.map { "\($0.name): \(valueText($0.value))" }.joined(separator: "\n")
}
let axisTooltipOption: [String: Any] = [
    "tooltip": [
        "trigger": "axis",
        "formatter": axisTooltipFormatter
    ] as [String: Any]
]
```

Tooltips are drawn as rich text. They support [rich text labels](https://echarts.apache.org/handbook/en/how-to/label/rich-text/) but not HTML. The closure types are defined in [types.swift](Sources/EChartsKit/util/types.swift). ECharts docs: [tooltip.formatter](https://echarts.apache.org/en/option.html#tooltip.formatter).

### Loading from JSON

```swift
@MainActor
func applyJSON(_ data: Data, to chart: EChartsView) throws {
    let object = try JSONSerialization.jsonObject(with: data)
    guard let option = object as? [String: Any] else {
        throw CocoaError(.propertyListReadCorrupt)
    }
    chart.setOption(option)
}
```

JSON cannot contain functions. To use closures such as formatters, add them to the dictionary after parsing and then call `setOption`.

## Chart types

| Chart | `series.type` | Main options | ECharts docs | Example |
|---|---|---|---|---|
| Line, area | `line` | xAxis, yAxis, areaStyle | [line](https://echarts.apache.org/en/option.html#series-line) | [line-basic](Sources/EChartsDemoCore/Demos/line-basic.swift) |
| Bar, column | `bar` | xAxis, yAxis | [bar](https://echarts.apache.org/en/option.html#series-bar) | [bar-basic](Sources/EChartsDemoCore/Demos/bar-basic.swift) |
| Pictorial bar | `pictorialBar` | xAxis, yAxis, symbol | [pictorialBar](https://echarts.apache.org/en/option.html#series-pictorialBar) | [pictorialBar-dotted](Sources/EChartsDemoCore/Demos/official-pictorialBar-dotted.swift) |
| Scatter | `scatter` | Coordinate system, 2D data | [scatter](https://echarts.apache.org/en/option.html#series-scatter) | [scatter-basic](Sources/EChartsDemoCore/Demos/scatter-basic.swift) |
| Ripple scatter | `effectScatter` | Coordinate system, rippleEffect | [effectScatter](https://echarts.apache.org/en/option.html#series-effectScatter) | [effectscatter-basic](Sources/EChartsDemoCore/Demos/effectscatter-basic.swift) |
| Pie, doughnut | `pie` | name/value data, radius | [pie](https://echarts.apache.org/en/option.html#series-pie) | [pie-basic](Sources/EChartsDemoCore/Demos/pie-basic.swift) |
| Funnel | `funnel` | name/value data | [funnel](https://echarts.apache.org/en/option.html#series-funnel) | [funnel-basic](Sources/EChartsDemoCore/Demos/funnel-basic.swift) |
| Gauge | `gauge` | value, min, max | [gauge](https://echarts.apache.org/en/option.html#series-gauge) | [gauge-basic](Sources/EChartsDemoCore/Demos/gauge-basic.swift) |
| Candlestick | `candlestick` | Category axis, 4-value data | [candlestick](https://echarts.apache.org/en/option.html#series-candlestick) | [candlestick-basic](Sources/EChartsDemoCore/Demos/candlestick-basic.swift) |
| Boxplot | `boxplot` | Category axis, five-number summary | [boxplot](https://echarts.apache.org/en/option.html#series-boxplot) | [boxplot-basic](Sources/EChartsDemoCore/Demos/boxplot-basic.swift) |
| Radar | `radar` | radar.indicator, value arrays | [radar](https://echarts.apache.org/en/option.html#series-radar) | [radar-basic](Sources/EChartsDemoCore/Demos/radar-basic.swift) |
| Heatmap | `heatmap` | Coordinate system, visualMap | [heatmap](https://echarts.apache.org/en/option.html#series-heatmap) | [heatmap-basic](Sources/EChartsDemoCore/Demos/heatmap-basic.swift) |
| Tree | `tree` | Root node and children | [tree](https://echarts.apache.org/en/option.html#series-tree) | [tree-basic](Sources/EChartsDemoCore/Demos/tree-basic.swift) |
| Treemap | `treemap` | Nested name/value/children | [treemap](https://echarts.apache.org/en/option.html#series-treemap) | [treemap-basic](Sources/EChartsDemoCore/Demos/treemap-basic.swift) |
| Sunburst | `sunburst` | Nested data, radius | [sunburst](https://echarts.apache.org/en/option.html#series-sunburst) | [sunburst-basic](Sources/EChartsDemoCore/Demos/sunburst-basic.swift) |
| Graph | `graph` | data, links, layout | [graph](https://echarts.apache.org/en/option.html#series-graph) | [graph-basic](Sources/EChartsDemoCore/Demos/graph-basic.swift) |
| Sankey | `sankey` | data, links with value | [sankey](https://echarts.apache.org/en/option.html#series-sankey) | [sankey-basic](Sources/EChartsDemoCore/Demos/sankey-basic.swift) |
| Chord | `chord` | data, links | [chord](https://echarts.apache.org/en/option.html#series-chord) | [chord-basic](Sources/EChartsDemoCore/Demos/chord-basic.swift) |
| Lines | `lines` | coordinateSystem, coords | [lines](https://echarts.apache.org/en/option.html#series-lines) | [lines-basic](Sources/EChartsDemoCore/Demos/lines-basic.swift) |
| Map | `map` | registerMap, map | [map](https://echarts.apache.org/en/option.html#series-map) | [map-basic](Sources/EChartsDemoCore/Demos/map-basic.swift) |
| Parallel | `parallel` | parallelAxis, multi-dimensional data | [parallel](https://echarts.apache.org/en/option.html#series-parallel) | [parallel-basic](Sources/EChartsDemoCore/Demos/parallel-basic.swift) |
| Theme river | `themeRiver` | singleAxis, time/value/name | [themeRiver](https://echarts.apache.org/en/option.html#series-themeRiver) | [themeriver-basic](Sources/EChartsDemoCore/Demos/themeriver-basic.swift) |
| Custom | `custom` | renderItem closure | [custom](https://echarts.apache.org/en/option.html#series-custom) | [custom-basic](Sources/EChartsDemoCore/Demos/custom-basic.swift) |

Polar, calendar and geo coordinate systems are used together with a series:

| Coordinate system | ECharts docs | Example |
|---|---|---|
| Polar | [polar](https://echarts.apache.org/en/option.html#polar) | [polar-basic](Sources/EChartsDemoCore/Demos/polar-basic.swift) |
| Calendar | [calendar](https://echarts.apache.org/en/option.html#calendar) | [calendar-basic](Sources/EChartsDemoCore/Demos/calendar-basic.swift) |
| Geo | [geo](https://echarts.apache.org/en/option.html#geo) | [geo-basic](Sources/EChartsDemoCore/Demos/geo-basic.swift) |

You can pass any option below to `makeNativeChart(option:)` or `chart.setOption(_:)`.

### Line and area

```swift
let lineOption: [String: Any] = [
    "xAxis": ["type": "category", "data": ["Jan", "Feb", "Mar"]] as [String: Any],
    "yAxis": ["type": "value"],
    "series": [[
        "id": "trend", "type": "line", "smooth": true,
        "data": [18.0, 26.0, 21.0],
        "areaStyle": [:] as [String: Any]
    ] as [String: Any]]
]
```

Remove `areaStyle` for a plain line chart. Series with the same `stack` name are stacked. ECharts docs: [Basic Line Chart](https://echarts.apache.org/handbook/en/how-to/chart-types/line/basic-line/), [areaStyle](https://echarts.apache.org/en/option.html#series-line.areaStyle), [connectNulls](https://echarts.apache.org/en/option.html#series-line.connectNulls).

### Scatter

```swift
let scatterOption: [String: Any] = [
    "xAxis": ["type": "value"],
    "yAxis": ["type": "value"],
    "series": [[
        "type": "scatter", "symbolSize": 12.0,
        "data": [[1.0, 8.0], [2.0, 5.0], [3.0, 11.0]]
    ] as [String: Any]]
]
```

ECharts docs: [Basic Scatter Chart](https://echarts.apache.org/handbook/en/how-to/chart-types/scatter/basic-scatter/).

### Pie and doughnut

```swift
let pieOption: [String: Any] = [
    "tooltip": ["trigger": "item"],
    "legend": [:] as [String: Any],
    "series": [[
        "type": "pie", "radius": ["40%", "70%"],
        "data": [
            ["name": "Direct", "value": 45.0] as [String: Any],
            ["name": "Search", "value": 35.0] as [String: Any],
            ["name": "Other", "value": 20.0] as [String: Any]
        ]
    ] as [String: Any]]
]
```

Set `radius` to `"70%"` for a solid pie. ECharts docs: [Basic Pie Chart](https://echarts.apache.org/handbook/en/how-to/chart-types/pie/basic-pie/), [radius](https://echarts.apache.org/en/option.html#series-pie.radius).

### Candlestick and zooming

```swift
let candleOption: [String: Any] = [
    "tooltip": ["trigger": "axis"],
    "xAxis": ["type": "category", "data": ["09-01", "09-02", "09-03"]] as [String: Any],
    "yAxis": ["type": "value", "scale": true] as [String: Any],
    "dataZoom": [
        ["type": "inside", "start": 0.0, "end": 100.0] as [String: Any],
        ["type": "slider", "start": 0.0, "end": 100.0] as [String: Any]
    ],
    "series": [[
        "type": "candlestick",
        "data": [[20.0, 24.0, 18.0, 26.0],
                 [24.0, 22.0, 21.0, 28.0],
                 [22.0, 27.0, 20.0, 29.0]]
    ] as [String: Any]]
]
```

Each item is ordered **`[open, close, lowest, highest]`**, which differs from the `[open, high, low, close]` order common in market data. ECharts docs: [candlestick.data](https://echarts.apache.org/en/option.html#series-candlestick.data), [dataZoom-inside](https://echarts.apache.org/en/option.html#dataZoom-inside), [dataZoom-slider](https://echarts.apache.org/en/option.html#dataZoom-slider).

### Radar

```swift
let radarOption: [String: Any] = [
    "radar": ["indicator": [
        ["name": "Speed", "max": 100.0] as [String: Any],
        ["name": "Capacity", "max": 100.0] as [String: Any],
        ["name": "Stability", "max": 100.0] as [String: Any]
    ]],
    "series": [["type": "radar", "data": [
        ["name": "Plan A", "value": [75.0, 60.0, 90.0]] as [String: Any]
    ]] as [String: Any]]
]
```

The order of `value` matches `radar.indicator`. ECharts docs: [radar.indicator](https://echarts.apache.org/en/option.html#radar.indicator), [series-radar](https://echarts.apache.org/en/option.html#series-radar).

### Tree, treemap and sunburst

These three charts take the same nested data:

```swift
let rootNode: [String: Any] = [
    "name": "Total", "value": 30.0,
    "children": [
        ["name": "A", "value": 12.0] as [String: Any],
        ["name": "B", "value": 18.0] as [String: Any]
    ]
]
let treeOption: [String: Any] = [
    "series": [["type": "tree", "data": [rootNode], "orient": "LR"] as [String: Any]]
]
let treemapOption: [String: Any] = [
    "series": [["type": "treemap", "data": [rootNode]] as [String: Any]]
]
let sunburstOption: [String: Any] = [
    "series": [["type": "sunburst", "data": [rootNode]] as [String: Any]]
]
```

ECharts docs: [tree.data](https://echarts.apache.org/en/option.html#series-tree.data), [treemap.data](https://echarts.apache.org/en/option.html#series-treemap.data), [sunburst.data](https://echarts.apache.org/en/option.html#series-sunburst.data).

### Map

Register the map from GeoJSON before setting the option. The `name` of each data item matches a region name in the GeoJSON.

```swift
@MainActor
func applyMap(geoJSONData: Data, to chart: EChartsView) throws {
    let geoJSON = try JSONSerialization.jsonObject(with: geoJSONData)
    ECharts.registerMap("regions", geoJSON)
    chart.setOption([
        "series": [[
            "type": "map", "map": "regions", "roam": true,
            "data": [["name": "Region A", "value": 42.0] as [String: Any]]
        ] as [String: Any]]
    ], notMerge: true)
}
```

ECharts docs: [registerMap](https://echarts.apache.org/en/api.html#echarts.registerMap), [series-map.map](https://echarts.apache.org/en/option.html#series-map.map).

### Custom series

```swift
let renderItem: CustomSeriesRenderItem = { _, api in
    guard let x = api.value(0.0, nil) as? Double,
          let y = api.value(1.0, nil) as? Double else { return nil }
    let point = api.coord([x, y], nil)
    guard point.count >= 2 else { return nil }
    return [
        "type": "circle",
        "shape": ["cx": point[0], "cy": point[1], "r": 6.0],
        "style": ["fill": "#5470c6"]
    ] as [String: Any]
}
let customOption: [String: Any] = [
    "xAxis": ["type": "value"],
    "yAxis": ["type": "value"],
    "series": [[
        "type": "custom", "renderItem": renderItem,
        "data": [[1.0, 8.0], [2.0, 5.0], [3.0, 11.0]]
    ] as [String: Any]]
]
```

ECharts docs: [custom.renderItem](https://echarts.apache.org/en/option.html#series-custom.renderItem), [renderItem.api](https://echarts.apache.org/en/option.html#series-custom.renderItem.api).

## Updates and events

### Updating data

Give the series a fixed `id` and pass only what changed:

```swift
@MainActor
func updateSales(_ chart: EChartsView) {
    chart.setOption([
        "series": [["id": "sales", "data": [22.0, 30.0, 25.0]] as [String: Any]]
    ])
}
```

A new option is merged with the old one by default, so series you leave out stay in the chart. To switch to an unrelated chart, use `chart.setOption(pieOption, notMerge: true)`.

ECharts docs: [setOption](https://echarts.apache.org/en/api.html#echartsInstance.setOption), [Asynchronous Data Loading and Dynamic Update](https://echarts.apache.org/handbook/en/how-to/data/dynamic-data/).

### Events and actions

```swift
@MainActor
func configureInteractions(_ chart: EChartsView) {
    chart.on("click") { params in
        print(params.seriesName ?? "", params.name ?? "", params.value as Any)
    }

    var highlight = Payload(type: "highlight")
    highlight.other = ["seriesIndex": 0.0, "dataIndex": 1.0]
    chart.dispatchAction(highlight)

    // To remove the listener: chart.off("click")
}
```

Event and action names are the same as in ECharts, for example `click`, `legendselectchanged`, `datazoom` and `highlight`. Fields such as `seriesIndex`, `dataIndex`, `start` and `end` go in `Payload.other`.

ECharts docs: [Event and Action](https://echarts.apache.org/handbook/en/concepts/event/), [dispatchAction](https://echarts.apache.org/en/api.html#echartsInstance.dispatchAction), [highlight](https://echarts.apache.org/en/api.html#action.highlight).

## Size and lifecycle

Call `chart.resize()` after the container changes size. You can also set the size yourself:

```swift
import ZRenderKit

@MainActor
func resizeChart(_ chart: EChartsView, width: Double, height: Double) {
    var size = ZRenderResizeOpt()
    size.width = width
    size.height = height
    chart.resize(size)
}
```

- Width and height are in points. Do not multiply them by the screen scale.
- A size you set is kept. Later calls to `resize()` without arguments use it instead of following the container, as in ECharts.
- `resize` does nothing if the size is unchanged or if the width or height is not positive.
- Call `chart.dispose()` when a page is removed for good. It releases the layers, the frame clock and the chart's resources. You do not need to dispose a page that is only hidden for a while.

ECharts docs: [Chart Container and Size](https://echarts.apache.org/handbook/en/concepts/chart-size/), [resize](https://echarts.apache.org/en/api.html#echartsInstance.resize), [dispose](https://echarts.apache.org/en/api.html#echartsInstance.dispose).

## Known limitations

These features are not supported yet:

- **API**: `connect` / `disconnect`, `showLoading` / `hideLoading`, the `replaceMerge`, `lazyUpdate` and `transition` parameters of `setOption`, and removing a single listener with `off`.
- **Rendering**: progressive rendering, dirty-rectangle drawing (`useDirtyRect`), the SVG renderer and server-side rendering, and tooltips based on HTML / CSS.
- **Components**: expanding and collapsing axis breaks, brushing on parallel axes, and `link` on titles, treemap nodes and sunburst nodes.
- **Legacy syntax**: `itemStyle.normal`, except in pie and gauge series.
- **Image export**: `getDataURL`. The toolbox's `saveAsImage` works only after the app sets `chart.ec.getRenderedImage`.

An option is a dynamic dictionary, so the compiler does not catch typos, unsupported fields or closures of the wrong type. If an option has no effect, compare it with the [examples](Sources/EChartsDemoCore/Demos) and the `TODO` comments in the source.

## Examples and development

[assets/examples](assets/examples) has the JavaScript source of 433 examples. Most are the [official ECharts examples](https://echarts.apache.org/examples/en/index.html). The example apps draw them with [the Rust core](#the-rust-core), and can also draw each one with echarts.js, to compare. [Sources/EChartsDemoCore/Demos](Sources/EChartsDemoCore/Demos) has more than 300 of them as Swift options for `EChartsKit`.

The iOS app and the macOS app list all examples on one page, like the ECharts website. Each example opens with its JavaScript source, which you can edit: the native chart follows a moment after the last key. The scripts also build the Rust core, so they need [Rust](https://rustup.rs).

<p align="center">
  <img src="docs/images/gallery-mac.webp" width="49%" alt="The macOS app: all examples on one page, with the chart types in the sidebar">
  <img src="docs/images/gallery-mac-example.webp" width="49%" alt="The macOS app: the source of an example next to its chart, in dark mode">
</p>
<p align="center">
  <img src="docs/images/gallery-iphone.webp" width="80%" alt="The iOS app: the page with all examples, and two examples with their source">
</p>

```bash
# Download the pinned ECharts / ZRender sources used by the tests and comparisons
scripts/sync-upstream.sh

# Build and test
swift build
swift test

# Example app for the iOS Simulator
scripts/build-echarts-gallery-ios.sh --release

# Example app for macOS; --zip also makes a package for other Macs in build/packages
scripts/build-echarts-gallery.sh --release --zip

# ZRender gallery for macOS, which needs RasterizerPainter
git clone https://github.com/andy-sheng/RasterizerPainter.git
scripts/sync-rasterizer.sh
scripts/build-demo-gallery.sh
```

These steps are only for developing this project. You do not need them to use the package in an app.

- [Example apps](Examples/PainterGallery/README.md)
- [Development guide](CLAUDE.md)
- [Porting rules](PORTING.md)
- [Oracle tests](Oracle/README.md)

## The Rust core

The chart core is being rewritten in Rust, once for iOS, macOS and Android: the same options, the same pictures and the same functions, with one small player of drawing commands for each platform. All chart types and components of ECharts 6.1 are there, and the example apps already run on it. The Swift engine above stays the reference until the Rust core replaces it. [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) has the design and the sizes, and [docs/DIFFERENCES.md](docs/DIFFERENCES.md) what differs from ECharts on purpose.

### Adding it to an app

There is no binary release yet. Build the core once from a checkout of this repository, which needs [rustup](https://rustup.rs).

**iOS and macOS**

```bash
scripts/build-echarts-xcframework.sh    # build/ECharts.xcframework
```

In Xcode, add this package with its product `ECharts`, and drag `ECharts.xcframework` into the target. It is a static library, so choose "Do Not Embed". In a `Package.swift`:

```swift
dependencies: [
    .package(url: "https://github.com/andy-sheng/EChartsSwift.git", branch: "main")
],
targets: [
    .binaryTarget(name: "EChartsCore", path: "ECharts.xcframework"),
    .executableTarget(name: "App", dependencies: [
        .product(name: "ECharts", package: "EChartsSwift"), "EChartsCore"
    ])
]
```

The framework has 260 MB, because it holds five architectures with their symbols. About 4 MB of it end up in an app. Until the Swift engine is removed, the package also brings that one along, which is another 8 MB. Build the framework again when you update the package.

**Android**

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

### Functions in an option

A formatter, `renderItem`, `symbolSize` and every other function of an option is an `EChartsFunction`, which gets the list of the arguments:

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

### The API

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

### What the views do

- **Size**: a chart has the size of its view and follows it. A view without a size keeps the option, and lays the chart out when it gets one. Until then there is no picture, no position and no `ariaLabel`.
- **Gestures**: touches, the mouse, the wheel and pinches go to the chart. In a list or a scroll view, a drag scrolls the page unless the chart uses it, for a map that roams, a `dataZoom`, a `brush` or anything else that can be dragged. `UIScrollView` keeps quick drags for itself; set `delaysContentTouches = false` on it if the chart is to have them. A finger also finds a small symbol near it, see `chart.pointerSize`.
- **Images** of `image://`, `backgroundColor`, `graphic` and rich texts are loaded from `data:` URLs, files and the network. `EChartsImages.loader` is the place for your own names, or for the image library of your app. On Android, an app needs the permission `INTERNET` for images from the network. SVG images are not supported; `path://` is.
- **Toolbox**: `saveAsImage` opens the share sheet on iOS and the save panel on macOS, and saves into the pictures on Android. `dataView` opens a sheet or a dialog. Set `chart.onSaveAsImage`, or `chart.onShowDataView` and `chart.onHideDataView`, to do something else.
- **Accessibility**: with `aria: { enabled: true }` in the option, VoiceOver and TalkBack read the description that ECharts makes. A label that the app sets on the view comes first.
- **Messages** of the core go to the Xcode console or to logcat. In Swift, set `EChartsPlatform.log` to have them somewhere else. In Kotlin, override `log` of `EChartsPlatform` and install yours with `EChartsChart.installPlatform` before the first chart.

### Developing it

```bash
scripts/build-rust-core.sh              # the core for this machine
swift test --filter EChartsTests        # is skipped without it
(cd rust && cargo test --workspace)

scripts/build-android-core.sh
(cd android && ./gradlew :demo:installDebug :echarts-android:connectedDebugAndroidTest)
```

## License

The original code of this project is available under the [MIT License](LICENSE).

`EChartsKit` is ported from [Apache ECharts](https://github.com/apache/echarts) (Apache-2.0) and `ZRenderKit` from [ZRender](https://github.com/ecomfe/zrender) (BSD-3-Clause). The ported code remains under those licenses. Keep the notices in [NOTICE](NOTICE) and [licenses](licenses) when you redistribute it.
