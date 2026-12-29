# EChartsSwift

<img align="right" src="docs/images/echarts-swift-icon.svg" width="108" height="108" alt="EChartsSwift">

[English](README.md) | 简体中文

[![Version](https://img.shields.io/badge/version-6.1.0-blue)](https://github.com/andy-sheng/EChartsSwift/tags)
[![Swift](https://img.shields.io/badge/Swift-5.9%2B-F05138?logo=swift&logoColor=white)](https://www.swift.org)
[![Platforms](https://img.shields.io/badge/platforms-iOS%2015%2B%20%7C%20macOS%2012%2B-lightgrey)](Package.swift)
[![SwiftPM](https://img.shields.io/badge/SwiftPM-compatible-brightgreen)](#安装)
[![License](https://img.shields.io/badge/license-MIT-green)](LICENSE)

EChartsSwift 是 [Apache ECharts](https://echarts.apache.org/zh/index.html) 的原生 Swift 实现，支持 iOS 和 macOS。它沿用 ECharts 的 option 结构和 API 命名，内置 23 种系列，使用 Core Graphics 和 Core Animation 绘制，不依赖 WebView 或 JavaScript。

<p align="center">
  <img src="docs/images/gallery-charts.webp" width="100%" alt="EChartsSwift 绘制的 16 个图表，包括堆叠面积图、旭日图、K 线图、关系图、雷达图、桑基图、矩形树图和地图等">
</p>

以上图表都是 ECharts 官方示例，由 Swift 引擎绘制。

> 本项目是非官方移植，与 Apache 软件基金会没有隶属关系。项目处于实验阶段，尚未支持的功能见[已知限制](#已知限制)。

## 目录

- [安装](#安装)
- [快速开始](#快速开始)
- [API 对照](#api-对照)
- [Option 写法](#option-写法)
- [图表类型](#图表类型)
- [数据更新与事件](#数据更新与事件)
- [尺寸与生命周期](#尺寸与生命周期)
- [已知限制](#已知限制)
- [示例与开发](#示例与开发)
- [Rust 内核](#rust-内核)
- [许可证](#许可证)

## 安装

需要 **iOS 15+ / macOS 12+** 和 **Swift 5.9+**。

在 Xcode 中选择 **File → Add Package Dependencies**，输入仓库地址：

```text
https://github.com/andy-sheng/EChartsSwift.git
```

然后添加 `EChartsKit` 和 `EChartsApple` 两个 product。需要直接使用 ZRender 类型时，再添加 `ZRenderKit`。

在 `Package.swift` 中这样声明：

```swift
// Package.dependencies
.package(url: "https://github.com/andy-sheng/EChartsSwift.git", from: "6.1.0")

// target.dependencies
.product(name: "EChartsKit", package: "EChartsSwift"),
.product(name: "EChartsApple", package: "EChartsSwift"),
.product(name: "ZRenderKit", package: "EChartsSwift")
```

版本号的前两位与 ECharts 相同，最后一位由 ECharts 的补丁号和 EChartsSwift 的修订号组成：`ECharts 补丁号 × 100 + 修订号`。

| EChartsSwift | ECharts | 修订号 |
|---|---|---|
| 6.1.0 | 6.1.0 | 0 |
| 6.1.1 | 6.1.0 | 1 |
| 6.1.100 | 6.1.1 | 0 |
| 6.1.102 | 6.1.1 | 2 |
| 6.2.0 | 6.2.0 | 0 |

例如，EChartsSwift 6.1.1 是基于 ECharts 6.1.0 的第 1 个修订版。ECharts 和 ZRender 的具体提交见 [upstream.lock](upstream/upstream.lock)。

| 模块 | 内容 |
|---|---|
| `EChartsKit` | `echarts` 入口、option、图表、组件、事件与行为 |
| `EChartsApple` | 原生渲染器 `CanvasRenderer`、图表容器 `NativeChartHost`、Core Graphics / Core Animation 绘制、触摸与鼠标输入，并导出 `RenderCore` |
| `RenderCore` | 渲染器中与平台无关的部分：绘制列表、输入、帧调度 |
| `ZRenderKit` | 图形、动画、事件分发，以及 `ZRenderResizeOpt` 等底层类型 |

需要 Metal 渲染时，可以使用独立仓库 [RasterizerPainter](https://github.com/andy-sheng/RasterizerPainter)。它依赖的 Rasterizer 引擎有单独的许可证，商业使用需要联系该引擎的作者。

## 快速开始

所有图表的创建步骤相同：注册渲染器、创建容器、初始化实例、设置 option。图表种类由 `series.type` 决定。

官方参考：[快速上手](https://echarts.apache.org/handbook/zh/get-started/)、[echarts.init](https://echarts.apache.org/zh/api.html#echarts.init)、[模块引入](https://echarts.apache.org/handbook/zh/basics/import/)。

### JavaScript

```javascript
const chart = echarts.init(document.getElementById('chart'));
chart.setOption({
  xAxis: { type: 'category', data: ['一月', '二月', '三月'] },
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
        "data": ["一月", "二月", "三月"]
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

- `NativeChartHost` 在 iOS 上是 `UIView`，在 macOS 上是 `NSView`，需要加入视图层级。
- `EChartsView` 是图表实例，负责状态和交互，本身不是视图。应用需要持有它。
- `init` 是 Swift 关键字，调用时要加反引号：``echarts.`init`(...)``。
- 所有图表操作都应在主线程执行。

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

    // 页面永久移除或需要重建图表时调用。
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

用 `UIViewRepresentable` 或 `NSViewRepresentable` 包装 `NativeChartHost`，由 Coordinator 持有 `EChartsView`，并在拆除视图时调用 `dispose()`。

## API 对照

下表中的 `chart` 是 ``echarts.`init`(...)`` 返回的 `EChartsView`，`chart.ec` 是底层的 `ECharts` 引擎。

### 全局方法

| ECharts | Swift | 说明 |
|---|---|---|
| [echarts.use](https://echarts.apache.org/zh/api.html#echarts.use) | `echarts.use([CanvasRenderer.self])` | 图表和组件已经内置，只需注册渲染器 |
| [echarts.init](https://echarts.apache.org/zh/api.html#echarts.init) | ``try echarts.`init`(host, theme, opts)`` | 容器为 `NativeChartHost`。同一个容器重复初始化时返回已有实例 |
| [echarts.getInstanceByDom](https://echarts.apache.org/zh/api.html#echarts.getInstanceByDom) | `echarts.getInstanceByDom(host)` | 没有实例或实例已销毁时返回 `nil` |
| [echarts.registerTheme](https://echarts.apache.org/zh/api.html#echarts.registerTheme) | `echarts.registerTheme(name, theme)` | 主题类型为 `[String: Any]` |
| [echarts.registerMap](https://echarts.apache.org/zh/api.html#echarts.registerMap) | `ECharts.registerMap(name, geoJSON)` | 位于 `ECharts` 类型，在设置地图 option 之前调用 |
| [echarts.getMap](https://echarts.apache.org/zh/api.html#echarts.getMap) | `ECharts.getMap(name)` | 返回 `GeoMapForUser?` |
| [echarts.dispose](https://echarts.apache.org/zh/api.html#echarts.dispose) | `echarts.dispose(chart)` 或 `chart.dispose()` | 参数是图表实例 |

### 实例方法

| ECharts | Swift | 说明 |
|---|---|---|
| [setOption](https://echarts.apache.org/zh/api.html#echartsInstance.setOption) | `chart.setOption(option)` | 与已有配置合并 |
| `setOption(option, true)` | `chart.setOption(option, notMerge: true)` | 替换全部配置 |
| [getOption](https://echarts.apache.org/zh/api.html#echartsInstance.getOption) | `chart.getOption()` | 返回合并后的配置，组件可能已规范化为数组 |
| [getWidth / getHeight](https://echarts.apache.org/zh/api.html#echartsInstance.getWidth) | `chart.getWidth()` / `chart.getHeight()` | 单位为 pt |
| [resize](https://echarts.apache.org/zh/api.html#echartsInstance.resize) | `chart.resize()` 或 `chart.resize(opts)` | `opts` 为 `ZRenderResizeOpt`，未指定尺寸时使用容器的 bounds |
| [on](https://echarts.apache.org/zh/api.html#echartsInstance.on) | `chart.on("click") { params in … }` | 参数为 `ECEventParams`，也支持传入 query |
| [off](https://echarts.apache.org/zh/api.html#echartsInstance.off) | `chart.off("click")` / `chart.off()` | 移除某个事件或全部事件的监听 |
| [dispatchAction](https://echarts.apache.org/zh/api.html#echartsInstance.dispatchAction) | `chart.dispatchAction(payload)` | 参数为 `Payload`，附加字段放在 `payload.other` |
| [convertToPixel / convertFromPixel](https://echarts.apache.org/zh/api.html#echartsInstance.convertToPixel) | `chart.ec.convertToPixel(finder, value)` / `chart.ec.convertFromPixel(finder, point)` | 返回 `Any?`，类型取决于坐标系 |
| [containPixel](https://echarts.apache.org/zh/api.html#echartsInstance.containPixel) | `chart.ec.containPixel(finder, point)` | |
| [getVisual](https://echarts.apache.org/zh/api.html#echartsInstance.getVisual) | `chart.ec.getVisual(finder, "color")` | 返回 `Any?` |
| [getZr](https://echarts.apache.org/zh/api.html#echartsInstance.getZr) | `chart.getZr()` | 返回 ZRender 实例 |
| [clear](https://echarts.apache.org/zh/api.html#echartsInstance.clear) | `chart.setOption(["series": [Any]()], notMerge: true)` | |
| [appendData](https://echarts.apache.org/zh/api.html#echartsInstance.appendData) | `chart.ec.appendData(seriesIndex: 0, data: rows)`，然后 `chart.syncAfterAction()` | 每次追加都会同步更新图表 |
| [dispose / isDisposed](https://echarts.apache.org/zh/api.html#echartsInstance.dispose) | `chart.dispose()` / `chart.isDisposed()` | 销毁后需要重新初始化 |

`setOption`、`dispatchAction` 和 `resize` 请通过 `chart` 调用，以保证视图同步刷新。不要直接调用 `chart.ec` 上的同名方法。

### 初始化参数

| ECharts | Swift |
|---|---|
| `dom` | `NativeChartHost` |
| `theme` | 已注册的主题名、`[String: Any]` 或 `nil` |
| `opts.renderer` | `"canvas"`，即原生 Core Graphics 渲染器 |
| `opts.width / height` | `Double?`，省略时使用容器尺寸 |
| `opts.devicePixelRatio` | `Double?`，省略时使用屏幕比例 |
| `opts.locale` | `"ZH"`、`"EN"` 或语言字典 |

## Option 写法

### 类型对应

字段名称、大小写和层级与 [ECharts 配置项手册](https://echarts.apache.org/zh/option.html)一致，数据按下表转换：

| JavaScript | Swift |
|---|---|
| `{ key: value }` | `["key": value] as [String: Any]` |
| `{}` | `[:] as [String: Any]` |
| `[]` | `[Any]()` 或 `[[String: Any]]()` |
| `[{…}, {…}]` | `[[String: Any]]` |
| `number` | `Int`、`Double`、`CGFloat` 或 `NSNumber`。formatter 和事件回调中的原始数据保留传入时的类型 |
| `true / false` | `Bool` |
| `"60%"`、`"center"` | `String` |
| `undefined` 或省略的属性 | 不写入字典 |
| `null` | `NSNull()` |
| `function (…) { … }` | 类型明确的 Swift 闭包 |

嵌套对象建议显式标注 `[String: Any]`，混合类型的表格标注 `[[Any]]`，这样可以避免类型推导错误和编译变慢。

### 数据项与样式

数据项可以是数值，也可以是带样式的对象：

```swift
let styledData: [Any] = [
    18.0,
    ["value": 26.0, "itemStyle": ["color": "#ee6666"]] as [String: Any],
    21.0
]
```

颜色使用 ECharts 支持的颜色字符串，例如 `"#ee6666"`。

### 数据集

```swift
let source: [[Any]] = [
    ["month", "sales", "cost"],
    ["一月", 18.0, 11.0],
    ["二月", 26.0, 16.0],
    ["三月", 21.0, 13.0]
]
let datasetOption: [String: Any] = [
    "dataset": ["source": source],
    "legend": [:] as [String: Any],
    "xAxis": ["type": "category"],
    "yAxis": ["type": "value"],
    "series": [
        ["name": "销量", "type": "bar", "encode": ["x": "month", "y": "sales"]] as [String: Any],
        ["name": "成本", "type": "line", "encode": ["x": "month", "y": "cost"]] as [String: Any]
    ]
]
```

官方参考：[数据集](https://echarts.apache.org/handbook/zh/concepts/dataset/)、[dataset.source](https://echarts.apache.org/zh/option.html#dataset.source)、[series.encode](https://echarts.apache.org/zh/option.html#series-bar.encode)。示例：[official-dataset-simple0](Sources/EChartsDemoCore/Demos/official-dataset-simple0.swift)。

### Formatter

字符串模板的写法不变，例如 `"formatter": "{b}: {c}"`。函数写成 Swift 闭包：

```swift
// params.value 保留传入时的类型，缺失数据为 nil。NSNumber 接受任意数值类型，并把 32.0 输出为 32。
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

`trigger` 为 `item` 的 tooltip 使用同样的单参数闭包。`trigger` 为 `axis` 时，闭包接收一组数据项：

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

tooltip 以富文本方式绘制，支持[富文本标签](https://echarts.apache.org/handbook/zh/how-to/label/rich-text/)，不支持 HTML。闭包类型定义见 [types.swift](Sources/EChartsKit/util/types.swift)，官方参考：[tooltip.formatter](https://echarts.apache.org/zh/option.html#tooltip.formatter)。

### 从 JSON 读取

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

JSON 不能包含函数。需要 formatter 等闭包时，在解析后写入字典，再调用 `setOption`。

## 图表类型

| 图表 | `series.type` | 主要配置 | 官方文档 | 示例 |
|---|---|---|---|---|
| 折线图、面积图 | `line` | xAxis、yAxis、areaStyle | [line](https://echarts.apache.org/zh/option.html#series-line) | [line-basic](Sources/EChartsDemoCore/Demos/line-basic.swift) |
| 柱状图、条形图 | `bar` | xAxis、yAxis | [bar](https://echarts.apache.org/zh/option.html#series-bar) | [bar-basic](Sources/EChartsDemoCore/Demos/bar-basic.swift) |
| 象形柱图 | `pictorialBar` | xAxis、yAxis、symbol | [pictorialBar](https://echarts.apache.org/zh/option.html#series-pictorialBar) | [pictorialBar-dotted](Sources/EChartsDemoCore/Demos/official-pictorialBar-dotted.swift) |
| 散点图 | `scatter` | 坐标系、二维 data | [scatter](https://echarts.apache.org/zh/option.html#series-scatter) | [scatter-basic](Sources/EChartsDemoCore/Demos/scatter-basic.swift) |
| 涟漪散点图 | `effectScatter` | 坐标系、rippleEffect | [effectScatter](https://echarts.apache.org/zh/option.html#series-effectScatter) | [effectscatter-basic](Sources/EChartsDemoCore/Demos/effectscatter-basic.swift) |
| 饼图、环图 | `pie` | name/value 数据、radius | [pie](https://echarts.apache.org/zh/option.html#series-pie) | [pie-basic](Sources/EChartsDemoCore/Demos/pie-basic.swift) |
| 漏斗图 | `funnel` | name/value 数据 | [funnel](https://echarts.apache.org/zh/option.html#series-funnel) | [funnel-basic](Sources/EChartsDemoCore/Demos/funnel-basic.swift) |
| 仪表盘 | `gauge` | value、min、max | [gauge](https://echarts.apache.org/zh/option.html#series-gauge) | [gauge-basic](Sources/EChartsDemoCore/Demos/gauge-basic.swift) |
| K 线图 | `candlestick` | 分类轴、四元组 data | [candlestick](https://echarts.apache.org/zh/option.html#series-candlestick) | [candlestick-basic](Sources/EChartsDemoCore/Demos/candlestick-basic.swift) |
| 箱线图 | `boxplot` | 分类轴、五数概括 data | [boxplot](https://echarts.apache.org/zh/option.html#series-boxplot) | [boxplot-basic](Sources/EChartsDemoCore/Demos/boxplot-basic.swift) |
| 雷达图 | `radar` | radar.indicator、value 数组 | [radar](https://echarts.apache.org/zh/option.html#series-radar) | [radar-basic](Sources/EChartsDemoCore/Demos/radar-basic.swift) |
| 热力图 | `heatmap` | 坐标系、visualMap | [heatmap](https://echarts.apache.org/zh/option.html#series-heatmap) | [heatmap-basic](Sources/EChartsDemoCore/Demos/heatmap-basic.swift) |
| 树图 | `tree` | 根节点与 children | [tree](https://echarts.apache.org/zh/option.html#series-tree) | [tree-basic](Sources/EChartsDemoCore/Demos/tree-basic.swift) |
| 矩形树图 | `treemap` | 层级 name/value/children | [treemap](https://echarts.apache.org/zh/option.html#series-treemap) | [treemap-basic](Sources/EChartsDemoCore/Demos/treemap-basic.swift) |
| 旭日图 | `sunburst` | 层级数据、radius | [sunburst](https://echarts.apache.org/zh/option.html#series-sunburst) | [sunburst-basic](Sources/EChartsDemoCore/Demos/sunburst-basic.swift) |
| 关系图 | `graph` | data、links、layout | [graph](https://echarts.apache.org/zh/option.html#series-graph) | [graph-basic](Sources/EChartsDemoCore/Demos/graph-basic.swift) |
| 桑基图 | `sankey` | data、带 value 的 links | [sankey](https://echarts.apache.org/zh/option.html#series-sankey) | [sankey-basic](Sources/EChartsDemoCore/Demos/sankey-basic.swift) |
| 和弦图 | `chord` | data、links | [chord](https://echarts.apache.org/zh/option.html#series-chord) | [chord-basic](Sources/EChartsDemoCore/Demos/chord-basic.swift) |
| 路径图 | `lines` | coordinateSystem、coords | [lines](https://echarts.apache.org/zh/option.html#series-lines) | [lines-basic](Sources/EChartsDemoCore/Demos/lines-basic.swift) |
| 地图 | `map` | registerMap、map | [map](https://echarts.apache.org/zh/option.html#series-map) | [map-basic](Sources/EChartsDemoCore/Demos/map-basic.swift) |
| 平行坐标 | `parallel` | parallelAxis、多维 data | [parallel](https://echarts.apache.org/zh/option.html#series-parallel) | [parallel-basic](Sources/EChartsDemoCore/Demos/parallel-basic.swift) |
| 主题河流 | `themeRiver` | singleAxis、时间/数值/名称 | [themeRiver](https://echarts.apache.org/zh/option.html#series-themeRiver) | [themeriver-basic](Sources/EChartsDemoCore/Demos/themeriver-basic.swift) |
| 自定义系列 | `custom` | renderItem 闭包 | [custom](https://echarts.apache.org/zh/option.html#series-custom) | [custom-basic](Sources/EChartsDemoCore/Demos/custom-basic.swift) |

极坐标、日历和地理坐标系需要与系列配合使用：

| 坐标系 | 官方文档 | 示例 |
|---|---|---|
| 极坐标 | [polar](https://echarts.apache.org/zh/option.html#polar) | [polar-basic](Sources/EChartsDemoCore/Demos/polar-basic.swift) |
| 日历 | [calendar](https://echarts.apache.org/zh/option.html#calendar) | [calendar-basic](Sources/EChartsDemoCore/Demos/calendar-basic.swift) |
| 地理坐标系 | [geo](https://echarts.apache.org/zh/option.html#geo) | [geo-basic](Sources/EChartsDemoCore/Demos/geo-basic.swift) |

下面的 option 都可以直接传给 `makeNativeChart(option:)` 或 `chart.setOption(_:)`。

### 折线图与面积图

```swift
let lineOption: [String: Any] = [
    "xAxis": ["type": "category", "data": ["一月", "二月", "三月"]] as [String: Any],
    "yAxis": ["type": "value"],
    "series": [[
        "id": "trend", "type": "line", "smooth": true,
        "data": [18.0, 26.0, 21.0],
        "areaStyle": [:] as [String: Any]
    ] as [String: Any]]
]
```

去掉 `areaStyle` 就是折线图。多个系列使用相同的 `stack` 名称即可堆叠。官方参考：[基础折线图](https://echarts.apache.org/handbook/zh/how-to/chart-types/line/basic-line/)、[areaStyle](https://echarts.apache.org/zh/option.html#series-line.areaStyle)、[connectNulls](https://echarts.apache.org/zh/option.html#series-line.connectNulls)。

### 散点图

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

官方参考：[基础散点图](https://echarts.apache.org/handbook/zh/how-to/chart-types/scatter/basic-scatter/)。

### 饼图与环图

```swift
let pieOption: [String: Any] = [
    "tooltip": ["trigger": "item"],
    "legend": [:] as [String: Any],
    "series": [[
        "type": "pie", "radius": ["40%", "70%"],
        "data": [
            ["name": "直接访问", "value": 45.0] as [String: Any],
            ["name": "搜索", "value": 35.0] as [String: Any],
            ["name": "其他", "value": 20.0] as [String: Any]
        ]
    ] as [String: Any]]
]
```

把 `radius` 改成 `"70%"` 就是实心饼图。官方参考：[基础饼图](https://echarts.apache.org/handbook/zh/how-to/chart-types/pie/basic-pie/)、[radius](https://echarts.apache.org/zh/option.html#series-pie.radius)。

### K 线图与缩放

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

每条数据的顺序是 **`[open, close, lowest, highest]`**，与常见行情数据的 `[open, high, low, close]` 不同。官方参考：[candlestick.data](https://echarts.apache.org/zh/option.html#series-candlestick.data)、[dataZoom-inside](https://echarts.apache.org/zh/option.html#dataZoom-inside)、[dataZoom-slider](https://echarts.apache.org/zh/option.html#dataZoom-slider)。

### 雷达图

```swift
let radarOption: [String: Any] = [
    "radar": ["indicator": [
        ["name": "速度", "max": 100.0] as [String: Any],
        ["name": "容量", "max": 100.0] as [String: Any],
        ["name": "稳定性", "max": 100.0] as [String: Any]
    ]],
    "series": [["type": "radar", "data": [
        ["name": "方案 A", "value": [75.0, 60.0, 90.0]] as [String: Any]
    ]] as [String: Any]]
]
```

`value` 的顺序与 `radar.indicator` 一致。官方参考：[radar.indicator](https://echarts.apache.org/zh/option.html#radar.indicator)、[series-radar](https://echarts.apache.org/zh/option.html#series-radar)。

### 树图、矩形树图与旭日图

三种图表使用相同的层级数据：

```swift
let rootNode: [String: Any] = [
    "name": "总量", "value": 30.0,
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

官方参考：[tree.data](https://echarts.apache.org/zh/option.html#series-tree.data)、[treemap.data](https://echarts.apache.org/zh/option.html#series-treemap.data)、[sunburst.data](https://echarts.apache.org/zh/option.html#series-sunburst.data)。

### 地图

先用 GeoJSON 注册地图，再设置 option。数据项的 `name` 对应 GeoJSON 中的区域名称。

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

官方参考：[registerMap](https://echarts.apache.org/zh/api.html#echarts.registerMap)、[series-map.map](https://echarts.apache.org/zh/option.html#series-map.map)。

### 自定义系列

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

官方参考：[custom.renderItem](https://echarts.apache.org/zh/option.html#series-custom.renderItem)、[renderItem.api](https://echarts.apache.org/zh/option.html#series-custom.renderItem.api)。

## 数据更新与事件

### 更新数据

给系列指定固定的 `id`，更新时只传变化的部分：

```swift
@MainActor
func updateSales(_ chart: EChartsView) {
    chart.setOption([
        "series": [["id": "sales", "data": [22.0, 30.0, 25.0]] as [String: Any]]
    ])
}
```

新配置默认与旧配置合并，没有写到的系列会保留。要换成完全不同的图表，使用 `chart.setOption(pieOption, notMerge: true)`。

官方参考：[setOption](https://echarts.apache.org/zh/api.html#echartsInstance.setOption)、[动态的异步数据](https://echarts.apache.org/handbook/zh/how-to/data/dynamic-data/)。

### 事件与行为

```swift
@MainActor
func configureInteractions(_ chart: EChartsView) {
    chart.on("click") { params in
        print(params.seriesName ?? "", params.name ?? "", params.value as Any)
    }

    var highlight = Payload(type: "highlight")
    highlight.other = ["seriesIndex": 0.0, "dataIndex": 1.0]
    chart.dispatchAction(highlight)

    // 移除监听：chart.off("click")
}
```

事件名和行为名与 ECharts 相同，例如 `click`、`legendselectchanged`、`datazoom`、`highlight`。`seriesIndex`、`dataIndex`、`start`、`end` 等字段放在 `Payload.other` 中。

官方参考：[事件与行为](https://echarts.apache.org/handbook/zh/concepts/event/)、[dispatchAction](https://echarts.apache.org/zh/api.html#echartsInstance.dispatchAction)、[highlight](https://echarts.apache.org/zh/api.html#action.highlight)。

## 尺寸与生命周期

容器尺寸变化后调用 `chart.resize()`。也可以指定宽高：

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

- 宽高单位为 pt，不需要乘以屏幕比例。
- 指定过的宽高会保留，之后不带参数的 `resize()` 仍使用它，不再跟随容器。这与 ECharts 相同。
- 尺寸没有变化，或者宽高不是正数时，`resize` 不做任何事。
- 页面永久移除时调用 `chart.dispose()`，释放图层、帧时钟和图表资源。临时隐藏页面时不需要销毁。

官方参考：[图表容器及大小](https://echarts.apache.org/handbook/zh/concepts/chart-size/)、[resize](https://echarts.apache.org/zh/api.html#echartsInstance.resize)、[dispose](https://echarts.apache.org/zh/api.html#echartsInstance.dispose)。

## 已知限制

以下功能尚未支持：

- **API**：`connect` / `disconnect`、`showLoading` / `hideLoading`，`setOption` 的 `replaceMerge`、`lazyUpdate` 和 `transition` 参数，用 `off` 移除单个监听函数。
- **渲染**：渐进渲染、脏矩形绘制（`useDirtyRect`）、SVG 渲染器与服务端渲染，以及基于 HTML / CSS 的 tooltip。
- **组件**：坐标轴断点的展开与折叠、平行坐标轴的拖动刷选，以及标题、矩形树图节点和旭日图节点的 `link`。
- **旧写法**：`itemStyle.normal`，饼图和仪表盘除外。
- **导出图片**：`getDataURL`。工具箱的 `saveAsImage` 需要应用自行设置 `chart.ec.getRenderedImage`。

option 是动态字典，编译器不会检查拼写错误、未支持的字段或类型不匹配的闭包。配置没有生效时，可以对照[示例](Sources/EChartsDemoCore/Demos)和源码中的 `TODO`。

## 示例与开发

[assets/examples](assets/examples) 中有 433 个示例的 JavaScript 源码，大部分是 [ECharts 官方示例](https://echarts.apache.org/examples/zh/index.html)。示例应用用 [Rust 内核](#rust-内核)渲染它们，也可以改用 echarts.js 渲染同一个示例，便于对照。[Sources/EChartsDemoCore/Demos](Sources/EChartsDemoCore/Demos) 中有其中 300 多个示例的 Swift 写法，供 `EChartsKit` 使用。

iOS 和 macOS 示例应用仿照 ECharts 官网，在一页中列出所有示例。点开后可以看到并修改示例的 JavaScript 源码，停止输入片刻后原生图表随之更新。构建脚本会一并构建 Rust 内核，因此需要安装 [Rust](https://rustup.rs)。

<p align="center">
  <img src="docs/images/gallery-mac.webp" width="49%" alt="macOS 应用：一页列出所有示例，侧栏为图表分类">
  <img src="docs/images/gallery-mac-example.webp" width="49%" alt="macOS 应用：示例源码与图表并排显示，深色模式">
</p>
<p align="center">
  <img src="docs/images/gallery-iphone.webp" width="80%" alt="iOS 应用：示例列表，以及两个带源码的示例页">
</p>

```bash
# 下载锁定版本的 ECharts / ZRender 源码，供测试和对照使用
scripts/sync-upstream.sh

# 构建与测试
swift build
swift test

# iOS 模拟器示例应用
scripts/build-echarts-gallery-ios.sh --release

# macOS 示例应用；加 --zip 会在 build/packages 生成可拷到其他 Mac 的包
scripts/build-echarts-gallery.sh --release --zip

# macOS 的 ZRender 示例应用，需要 RasterizerPainter
git clone https://github.com/andy-sheng/RasterizerPainter.git
scripts/sync-rasterizer.sh
scripts/build-demo-gallery.sh
```

这些步骤只用于开发本项目，在应用中集成时不需要执行。

- [示例应用说明](Examples/PainterGallery/README.md)
- [开发指南](CLAUDE.md)
- [移植规则](PORTING.md)
- [Oracle 测试](Oracle/README.md)

## Rust 内核

图表内核正在用 Rust 重写，供 iOS、macOS 和 Android 共用：option、图形和函数都相同，每个平台只需要一个小小的绘图指令播放器。ECharts 6.1 的全部图表类型和组件都已移植，示例应用已经运行在它上面。在 Rust 内核完全替代之前，上面的 Swift 引擎仍是基准实现。设计和体积见 [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md)，有意与 ECharts 不同的地方见 [docs/DIFFERENCES.md](docs/DIFFERENCES.md)。

### 加入应用

目前还没有预编译的发布包。请先在本仓库里构建一次内核，需要安装 [rustup](https://rustup.rs)。

**iOS 和 macOS**

```bash
scripts/build-echarts-xcframework.sh    # build/ECharts.xcframework
```

在 Xcode 中添加本仓库的包和产品 `ECharts`，再把 `ECharts.xcframework` 拖进 target。它是静态库，请选择 “Do Not Embed”。使用 `Package.swift` 时：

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

这个 framework 有 260 MB，因为它包含五种架构和全部符号，真正进入应用的大约是 4 MB。在移除 Swift 引擎之前，这个包还会带上它，约 8 MB。更新包之后需要重新构建 framework。

**Android**

```bash
scripts/build-android-core.sh           # arm64-v8a 和 x86_64 的内核；用 NDK= 指定 NDK 路径
cd android
./gradlew :echarts-android:assembleRelease :echarts-compose:assembleRelease
```

产物在 [echarts-android](android/echarts-android) 和 [echarts-compose](android/echarts-compose) 各自的 `build/outputs/aar` 里。把它们复制到应用中：

```kotlin
dependencies {
    implementation(files("libs/echarts-android-release.aar"))
    implementation(files("libs/echarts-compose-release.aar"))   // 仅 Compose 需要
}
```

视图要求 Android 9（API 28），没有其他依赖，也不需要 AndroidX。安装包的下载体积增加约 2.4 MB，R8 规则已随库提供。

### Swift

`EChartsView` 在 iOS 上是 `UIView`，在 macOS 上是 `NSView`。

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

在 SwiftUI 中：

```swift
import ECharts
import SwiftUI

struct Chart: UIViewRepresentable {   // macOS 上用 NSViewRepresentable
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

`EChartsView` 是普通的 `View`。长度单位是 dp，对应 iOS 上的点。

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

视图离开窗口只是暂停图表。图表用完时请调用 `view.dispose()`。

### Compose

```kotlin
EChart(
    option = option,   // 或 json = "…"
    modifier = Modifier.fillMaxWidth().height(300.dp),
    theme = if (isSystemInDarkTheme()) "dark" else null,
    configure = { view ->
        view.chart.on("click") { params -> Log.i("App", "${params["name"]}") }
    },
)
```

`option` 换成另一个对象时，会像 `setOption` 一样合并进图表；`notMerge = true` 则是整体替换。因此在 composable 里构造的 option 要用 `remember` 保存。`configure` 只在设置第一个 option 之前运行一次。离开组合时图表随之销毁。

### Option 里的函数

formatter、`renderItem`、`symbolSize` 等 option 里的所有函数都是 `EChartsFunction`，参数是一个列表：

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

参数本身也可能带有函数，例如 `renderItem` 的 `api`。用 `call` 调用它们，并且要在你的函数返回之前调用：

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

### API

名称与 ECharts 一致，Swift 和 Kotlin 也相同。所有调用都要在主线程进行。

| ECharts | 这里 |
|---|---|
| `setOption(option, opts)` | `setOption(option, notMerge, lazyUpdate, silent, replaceMerge)`；JSON 文本在 Swift 中用 `setOption(json:)`，在 Kotlin 中用 `setOptionJson` |
| `on`、`off` | `on` 返回一个编号，`off("click", id)` 只移除这一个监听；`on` 也支持 `query` |
| `getZr().on`、`getZr().off` | `chart.zr.on`、`chart.zr.off` |
| `getOption()` | `chart.option` |
| `getDataURL`、`getConnectedDataURL` | 同名函数，另有返回 `CGImage` 或 `Bitmap` 的 `getImage`、`getConnectedImage` |
| `chart.group`、`echarts.connect` | `chart.group`、`EChartsChart.connect` |
| `registerMap`、`registerTheme`、`registerLocale`、`registerTransform`、`registerCustomSeries` | 都是 `EChartsChart` 的函数；`registerMap` 也接受 GeoJSON 文本 |
| `echarts.format`、`time`、`number`、`color`、`graphic` | `EChartsFormat`、`EChartsTime`、`EChartsNumber`、`EChartsColor`、`EChartsGraphic` |
| `appendData` | `appendData`，传数据项列表；数据是 `EChartsTypedArray` 时传一维数字列表 |
| `null`、`undefined` | `NSNull()` 或 `null`，以及 `EChartsUndefined` |

`dispatchAction`、`resize`、`clear`、`dispose`、`setTheme`、`showLoading`、`hideLoading`、`convertToPixel`、`convertFromPixel`、`convertToLayout`、`containPixel`、`getVisual` 和 `makeActionFromEvent` 也都可用。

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

工具栏、日期和 `aria` 的文字默认是英文，由 `locale` 决定。中文 `"ZH"` 已内置，不需要注册。

图表也可以没有视图。给 `EChartsChart` 宽、高和缩放比例，就能用 `getImage` 得到图片：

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

### 视图负责的事

- **尺寸**：图表的大小就是视图的大小，并随之变化。视图还没有尺寸时会先保存 option，有了尺寸再布局；在此之前没有图片、坐标和 `ariaLabel`。
- **手势**：触摸、鼠标、滚轮和捏合都会交给图表。在列表或滚动视图中，拖动默认滚动页面，除非图表要用这次拖动，例如可漫游的地图、`dataZoom`、`brush` 或其他可拖动的元素。`UIScrollView` 会留下快速的拖动；想让图表得到它们，请把滚动视图的 `delaysContentTouches` 设为 `false`。手指点在小图形附近也能选中它，见 `chart.pointerSize`。
- **图片**：`image://`、`backgroundColor`、`graphic` 和富文本里的图片可以来自 `data:` URL、文件和网络。要使用自己的名称或应用里的图片库，请设置 `EChartsImages.loader`。在 Android 上，网络图片需要应用声明 `INTERNET` 权限。不支持 SVG 图片，支持 `path://`。
- **工具栏**：`saveAsImage` 在 iOS 上打开分享面板，在 macOS 上打开保存面板，在 Android 上保存到相册。`dataView` 打开一个面板或对话框。要改成别的行为，请设置 `chart.onSaveAsImage`，或 `chart.onShowDataView` 和 `chart.onHideDataView`。
- **无障碍**：option 里有 `aria: { enabled: true }` 时，VoiceOver 和 TalkBack 会朗读 ECharts 生成的描述。应用给视图设置的标签优先。
- **日志**：内核的消息输出到 Xcode 控制台或 logcat。想改到别处，在 Swift 中设置 `EChartsPlatform.log`；在 Kotlin 中重写 `EChartsPlatform` 的 `log`，并在创建第一个图表之前用 `EChartsChart.installPlatform` 安装。

### 开发

```bash
scripts/build-rust-core.sh              # 本机的内核
swift test --filter EChartsTests        # 没有内核时会被跳过
(cd rust && cargo test --workspace)

scripts/build-android-core.sh
(cd android && ./gradlew :demo:installDebug :echarts-android:connectedDebugAndroidTest)
```

## 许可证

本项目的原创代码使用 [MIT 许可证](LICENSE)。

`EChartsKit` 移植自 [Apache ECharts](https://github.com/apache/echarts)（Apache-2.0），`ZRenderKit` 移植自 [ZRender](https://github.com/ecomfe/zrender)（BSD-3-Clause），这些移植代码仍受原许可证约束。再分发时请保留 [NOTICE](NOTICE) 和 [licenses](licenses) 中的声明。
