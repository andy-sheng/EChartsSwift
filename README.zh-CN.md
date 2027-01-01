# ChartsNative

<img align="right" src="docs/images/echarts-swift-icon.svg" width="108" height="108" alt="ChartsNative">

[English](README.md) | 简体中文

[![Version](https://img.shields.io/badge/version-6.1.0-blue)](https://github.com/andy-sheng/ChartsNative/tags)
[![Swift](https://img.shields.io/badge/Swift-5.9%2B-F05138?logo=swift&logoColor=white)](https://www.swift.org)
[![Kotlin](https://img.shields.io/badge/Kotlin-Views%20%7C%20Compose-7F52FF?logo=kotlin&logoColor=white)](android)
[![Platforms](https://img.shields.io/badge/platforms-iOS%2015%2B%20%7C%20macOS%2012%2B%20%7C%20Android%209%2B-lightgrey)](docs/ARCHITECTURE.md)
[![License](https://img.shields.io/badge/license-MIT-green)](LICENSE)

ChartsNative 是面向 iOS、macOS 和 Android 的原生图表库。你可以在 Swift 和 Kotlin 中复用 [Apache ECharts](https://echarts.apache.org/zh/index.html) 的 option。它支持 ECharts 的全部图表类型和组件，通过 Core Graphics 或 Android Canvas 绘制，无需 WebView 或 JavaScript 运行时。

<p align="center">
  <img src="docs/images/gallery-charts.webp" width="100%" alt="ChartsNative 绘制的 16 个图表，包括堆叠面积图、旭日图、K 线图、关系图、雷达图、桑基图、矩形树图和地图等">
</p>

图表由一个 Rust 内核计算，它移植自 ECharts 6.1 和 ZRender。[示例应用](#示例与开发)里的 433 个示例，每个元素都与 echarts.js 的结果一致。设计和体积见 [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md)，有意与 ECharts 不同的地方见 [docs/DIFFERENCES.md](docs/DIFFERENCES.md)。

> 这是非官方移植，与 Apache 软件基金会没有关联。项目仍处于实验阶段，见[已知限制](#已知限制)。

## 目录

- [安装](#安装)
- [快速开始](#快速开始)
- [编写 option](#编写-option)
- [图表类型](#图表类型)
- [更新与事件](#更新与事件)
- [API](#api)
- [视图负责的事](#视图负责的事)
- [已知限制](#已知限制)
- [从 EChartsKit 迁移](#从-echartskit-迁移)
- [示例与开发](#示例与开发)
- [许可证](#许可证)

## 安装

目前还没有预编译的发布包。请先在本仓库里构建一次内核，需要安装 [rustup](https://rustup.rs)。应用本身不需要 Rust。

### iOS 和 macOS

如果已在使用 Rust 内核版 EChartsSwift，请按下方示例更新仓库地址和 SwiftPM 的 `package:` 参数。产品名和 `import ECharts` 保持不变。

```bash
scripts/build-echarts-xcframework.sh    # build/ECharts.xcframework
```

在 Xcode 中添加本仓库的包和产品 `ECharts`，再把 `ECharts.xcframework` 拖进 target。它是静态库，请选择 “Do Not Embed”。使用 `Package.swift` 时：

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

这个 framework 有 260 MB，因为它包含五种架构和全部符号，真正进入应用的大约是 4 MB。更新包之后需要重新构建 framework。

### Android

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

### 版本号

主版本号和次版本号与 ECharts 相同，最后一位由 ECharts 的补丁版本和本项目的修订号组成：`ECharts 补丁版本 × 100 + 修订号`。

| ChartsNative | ECharts | 修订号 |
|---|---|---|
| 6.1.0 | 6.1.0 | 0 |
| 6.1.1 | 6.1.0 | 1 |
| 6.1.100 | 6.1.1 | 0 |
| 6.1.102 | 6.1.1 | 2 |
| 6.2.0 | 6.2.0 | 0 |

所用 ECharts 和 ZRender 的确切提交见 [upstream.lock](upstream/upstream.lock)。已发布的 6.1.0 仍是以前的 Swift 引擎，见[从 EChartsKit 迁移](#从-echartskit-迁移)。

## 快速开始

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

## 编写 option

字段名、大小写和层级都与 [ECharts 配置项手册](https://echarts.apache.org/zh/option.html)一致。各种值的写法如下：

| JavaScript | Swift | Kotlin |
|---|---|---|
| `{ key: value }` | `["key": value]` | `mapOf("key" to value)` |
| `[a, b]` | `[a, b]` | `listOf(a, b)` |
| 数字、`true`、`"60%"` | `Int`、`Double`、`Bool`、`String` | `Number`、`Boolean`、`String` |
| `null` | `NSNull()` | `null` |
| `undefined` | 不写这个键，或 `EChartsUndefined()` | 不写这个键，或 `EChartsUndefined` |
| `new Date(…)` | `Date` | `Date` |
| `function (…) { … }` | `EChartsFunction` | `EChartsFunction` |

下面的例子都用 Swift。

### 数据项与样式

数据项可以是一个值，也可以是带有自己样式的对象：

```swift
"data": [18, ["value": 26, "itemStyle": ["color": "#ee6666"]], 21]
```

### 数据集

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

官方参考：[数据集](https://echarts.apache.org/handbook/zh/concepts/dataset/)、[series.encode](https://echarts.apache.org/zh/option.html#series-bar.encode)。示例：[official-dataset-simple0](assets/examples/official-dataset-simple0.js)。

### 函数

字符串模板可以直接用，例如 `"formatter": "{b}: {c}"`。formatter、`renderItem`、`symbolSize` 等 option 里的所有函数都是 `EChartsFunction`，参数是一个列表：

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

tooltip 与 ECharts 一样可以显示 HTML，支持表格、列表、浮动和行内样式。`trigger: axis` 的 tooltip 传给 formatter 的是一组数据项。

### JSON

Swift 的 `setOption(json:)` 和 Kotlin 的 `setOptionJson` 接受 option 的 JSON 文本。JSON 不能包含函数，可以再调用一次 `setOption` 把函数合并进去。

## 图表类型

| 图表 | `series.type` | 主要配置 | 官方文档 | 示例 |
|---|---|---|---|---|
| 折线图、面积图 | `line` | xAxis、yAxis、areaStyle | [line](https://echarts.apache.org/zh/option.html#series-line) | [line-basic](assets/examples/line-basic.js) |
| 柱状图、条形图 | `bar` | xAxis、yAxis | [bar](https://echarts.apache.org/zh/option.html#series-bar) | [bar-basic](assets/examples/bar-basic.js) |
| 象形柱图 | `pictorialBar` | xAxis、yAxis、symbol | [pictorialBar](https://echarts.apache.org/zh/option.html#series-pictorialBar) | [pictorialBar-dotted](assets/examples/official-pictorialBar-dotted.js) |
| 散点图 | `scatter` | 坐标系、二维 data | [scatter](https://echarts.apache.org/zh/option.html#series-scatter) | [scatter-basic](assets/examples/scatter-basic.js) |
| 涟漪散点图 | `effectScatter` | 坐标系、rippleEffect | [effectScatter](https://echarts.apache.org/zh/option.html#series-effectScatter) | [effectscatter-basic](assets/examples/effectscatter-basic.js) |
| 饼图、环图 | `pie` | name/value 数据、radius | [pie](https://echarts.apache.org/zh/option.html#series-pie) | [pie-basic](assets/examples/pie-basic.js) |
| 漏斗图 | `funnel` | name/value 数据 | [funnel](https://echarts.apache.org/zh/option.html#series-funnel) | [funnel-basic](assets/examples/funnel-basic.js) |
| 仪表盘 | `gauge` | value、min、max | [gauge](https://echarts.apache.org/zh/option.html#series-gauge) | [gauge-basic](assets/examples/gauge-basic.js) |
| K 线图 | `candlestick` | 分类轴、四元组 data | [candlestick](https://echarts.apache.org/zh/option.html#series-candlestick) | [candlestick-basic](assets/examples/candlestick-basic.js) |
| 箱线图 | `boxplot` | 分类轴、五数概括 data | [boxplot](https://echarts.apache.org/zh/option.html#series-boxplot) | [boxplot-basic](assets/examples/boxplot-basic.js) |
| 雷达图 | `radar` | radar.indicator、value 数组 | [radar](https://echarts.apache.org/zh/option.html#series-radar) | [radar-basic](assets/examples/radar-basic.js) |
| 热力图 | `heatmap` | 坐标系、visualMap | [heatmap](https://echarts.apache.org/zh/option.html#series-heatmap) | [heatmap-basic](assets/examples/heatmap-basic.js) |
| 树图 | `tree` | 根节点与 children | [tree](https://echarts.apache.org/zh/option.html#series-tree) | [tree-basic](assets/examples/tree-basic.js) |
| 矩形树图 | `treemap` | 层级 name/value/children | [treemap](https://echarts.apache.org/zh/option.html#series-treemap) | [treemap-basic](assets/examples/treemap-basic.js) |
| 旭日图 | `sunburst` | 层级数据、radius | [sunburst](https://echarts.apache.org/zh/option.html#series-sunburst) | [sunburst-basic](assets/examples/sunburst-basic.js) |
| 关系图 | `graph` | data、links、layout | [graph](https://echarts.apache.org/zh/option.html#series-graph) | [graph-basic](assets/examples/graph-basic.js) |
| 桑基图 | `sankey` | data、带 value 的 links | [sankey](https://echarts.apache.org/zh/option.html#series-sankey) | [sankey-basic](assets/examples/sankey-basic.js) |
| 和弦图 | `chord` | data、links | [chord](https://echarts.apache.org/zh/option.html#series-chord) | [chord-basic](assets/examples/chord-basic.js) |
| 路径图 | `lines` | coordinateSystem、coords | [lines](https://echarts.apache.org/zh/option.html#series-lines) | [lines-basic](assets/examples/lines-basic.js) |
| 地图 | `map` | registerMap、map | [map](https://echarts.apache.org/zh/option.html#series-map) | [map-basic](assets/examples/map-basic.js) |
| 平行坐标 | `parallel` | parallelAxis、多维 data | [parallel](https://echarts.apache.org/zh/option.html#series-parallel) | [parallel-basic](assets/examples/parallel-basic.js) |
| 主题河流 | `themeRiver` | singleAxis、时间/数值/名称 | [themeRiver](https://echarts.apache.org/zh/option.html#series-themeRiver) | [themeriver-basic](assets/examples/themeriver-basic.js) |
| 自定义系列 | `custom` | renderItem 函数 | [custom](https://echarts.apache.org/zh/option.html#series-custom) | [custom-basic](assets/examples/custom-basic.js) |

极坐标、日历和地理坐标系需要与系列配合使用：

| 坐标系 | 官方文档 | 示例 |
|---|---|---|
| 极坐标 | [polar](https://echarts.apache.org/zh/option.html#polar) | [polar-basic](assets/examples/polar-basic.js) |
| 日历 | [calendar](https://echarts.apache.org/zh/option.html#calendar) | [calendar-basic](assets/examples/calendar-basic.js) |
| 地理坐标系 | [geo](https://echarts.apache.org/zh/option.html#geo) | [geo-basic](assets/examples/geo-basic.js) |

### 折线图与面积图

```swift
let lineOption: [String: Any] = [
    "xAxis": ["type": "category", "data": ["Jan", "Feb", "Mar"]],
    "yAxis": ["type": "value"],
    "series": [["type": "line", "smooth": true, "areaStyle": [:], "data": [18, 26, 21]]]
]
```

去掉 `areaStyle` 就是普通折线图。`stack` 名称相同的系列会堆叠。官方参考：[基础折线图](https://echarts.apache.org/handbook/zh/how-to/chart-types/line/basic-line/)、[areaStyle](https://echarts.apache.org/zh/option.html#series-line.areaStyle)、[connectNulls](https://echarts.apache.org/zh/option.html#series-line.connectNulls)。

### 散点图

```swift
let scatterOption: [String: Any] = [
    "xAxis": ["type": "value"],
    "yAxis": ["type": "value"],
    "series": [["type": "scatter", "symbolSize": 12, "data": [[1, 8], [2, 5], [3, 11]]]]
]
```

官方参考：[基础散点图](https://echarts.apache.org/handbook/zh/how-to/chart-types/scatter/basic-scatter/)。

### 饼图与环图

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

`radius` 设为 `"70%"` 就是实心饼图。官方参考：[基础饼图](https://echarts.apache.org/handbook/zh/how-to/chart-types/pie/basic-pie/)、[radius](https://echarts.apache.org/zh/option.html#series-pie.radius)。

### K 线图与缩放

```swift
let candleOption: [String: Any] = [
    "tooltip": ["trigger": "axis"],
    "xAxis": ["type": "category", "data": ["09-01", "09-02", "09-03"]],
    "yAxis": ["type": "value", "scale": true],
    "dataZoom": [["type": "inside"], ["type": "slider"]],
    "series": [["type": "candlestick", "data": [[20, 24, 18, 26], [24, 22, 21, 28], [22, 27, 20, 29]]]]
]
```

每项的顺序是 **`[开盘, 收盘, 最低, 最高]`**，与行情数据常见的 `[开, 高, 低, 收]` 不同。官方参考：[candlestick.data](https://echarts.apache.org/zh/option.html#series-candlestick.data)、[dataZoom-inside](https://echarts.apache.org/zh/option.html#dataZoom-inside)、[dataZoom-slider](https://echarts.apache.org/zh/option.html#dataZoom-slider)。

### 雷达图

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

`value` 的顺序对应 `radar.indicator`。官方参考：[radar.indicator](https://echarts.apache.org/zh/option.html#radar.indicator)、[series-radar](https://echarts.apache.org/zh/option.html#series-radar)。

### 树图、矩形树图与旭日图

三种图表使用同样的层级数据：

```swift
let root: [String: Any] = [
    "name": "Total",
    "children": [["name": "A", "value": 12], ["name": "B", "value": 18]]
]
let treeOption: [String: Any] = ["series": [["type": "tree", "data": [root], "orient": "LR"]]]
let treemapOption: [String: Any] = ["series": [["type": "treemap", "data": [root]]]]
let sunburstOption: [String: Any] = ["series": [["type": "sunburst", "data": [root]]]]
```

官方参考：[tree.data](https://echarts.apache.org/zh/option.html#series-tree.data)、[treemap.data](https://echarts.apache.org/zh/option.html#series-treemap.data)、[sunburst.data](https://echarts.apache.org/zh/option.html#series-sunburst.data)。

### 地图

先注册地图，再设置使用它的 option。数据项的 `name` 对应 GeoJSON 中的区域名称。

```swift
EChartsChart.registerMap("regions", json: geoJSON)
view.chart?.setOption([
    "series": [[
        "type": "map", "map": "regions", "roam": true,
        "data": [["name": "Region A", "value": 42]]
    ]]
])
```

官方参考：[registerMap](https://echarts.apache.org/zh/api.html#echarts.registerMap)、[series-map.map](https://echarts.apache.org/zh/option.html#series-map.map)。

## 更新与事件

### 更新数据

给系列一个固定的 `id`，只传变化的部分：

```swift
view.chart?.setOption(["series": [["id": "sales", "data": [22, 30, 25]]]])
```

新的 option 会与旧的合并，没有写到的系列会保留。要换成不相关的图表，请用 `notMerge: true`。官方参考：[setOption](https://echarts.apache.org/zh/api.html#echartsInstance.setOption)、[动态数据](https://echarts.apache.org/handbook/zh/how-to/data/dynamic-data/)。

### 事件与行为

```swift
let id = view.chart?.on("click") { params in
    print(params["seriesName"] ?? "", params["name"] ?? "", params["value"] ?? "")
}
view.chart?.dispatchAction(["type": "highlight", "seriesIndex": 0, "dataIndex": 1])
view.chart?.off("click", id: id)
```

事件、行为及其字段的名称都与 ECharts 一致，例如 `click`、`legendselectchanged`、`datazoom` 和 `highlight`。官方参考：[事件与行为](https://echarts.apache.org/handbook/zh/concepts/event/)、[action](https://echarts.apache.org/zh/api.html#action)。

## API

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

## 视图负责的事

- **尺寸**：图表的大小就是视图的大小，并随之变化。视图还没有尺寸时会先保存 option，有了尺寸再布局；在此之前没有图片、坐标和 `ariaLabel`。
- **手势**：触摸、鼠标、滚轮和捏合都会交给图表。在列表或滚动视图中，拖动默认滚动页面，除非图表要用这次拖动，例如可漫游的地图、`dataZoom`、`brush` 或其他可拖动的元素。`UIScrollView` 会留下快速的拖动；想让图表得到它们，请把滚动视图的 `delaysContentTouches` 设为 `false`。手指点在小图形附近也能选中它，见 `chart.pointerSize`。
- **图片**：`image://`、`backgroundColor`、`graphic` 和富文本里的图片可以来自 `data:` URL、文件和网络。要使用自己的名称或应用里的图片库，请设置 `EChartsImages.loader`。在 Android 上，网络图片需要应用声明 `INTERNET` 权限。不支持 SVG 图片，支持 `path://`。
- **工具栏**：`saveAsImage` 在 iOS 上打开分享面板，在 macOS 上打开保存面板，在 Android 上保存到相册。`dataView` 打开一个面板或对话框。要改成别的行为，请设置 `chart.onSaveAsImage`，或 `chart.onShowDataView` 和 `chart.onHideDataView`。
- **无障碍**：option 里有 `aria: { enabled: true }` 时，VoiceOver 和 TalkBack 会朗读 ECharts 生成的描述。应用给视图设置的标签优先。
- **日志**：内核的消息输出到 Xcode 控制台或 logcat。想改到别处，在 Swift 中设置 `EChartsPlatform.log`；在 Kotlin 中重写 `EChartsPlatform` 的 `log`，并在创建第一个图表之前用 `EChartsChart.installPlatform` 安装。

## 已知限制

- **还没有预编译的发布包**，见[安装](#安装)。
- **不能裁剪**：库里总是包含全部图表，Android 下载体积约 2.4 MB。
- **不绘制 SVG 图片**，但支持 `path://` 和 SVG 地图。没有 SVG 渲染器。
- **不能运行用 JavaScript 写的 ECharts 扩展**，例如 `echarts-gl`、`echarts-wordcloud`、`ecStat`。应用可以用 `registerCustomSeries` 或 `renderItem` 添加系列，用 `registerShape` 添加图形，也可以注册数据转换。
- **网页元素**：不支持 tooltip 的 `appendTo` 和 `className`，也不支持返回元素的 formatter。

option 是字典，编译器不会检查拼写错误和值的类型。配置没有生效时，可以对照[示例](assets/examples)。其余差异见 [docs/DIFFERENCES.md](docs/DIFFERENCES.md)。

## 从 EChartsKit 迁移

在 6.1.0 及之前，这个包是用 Swift 写的引擎，产品是 `EChartsKit`、`EChartsApple` 和 `ZRenderKit`，现在已经移除。除了其中的函数，option 不用改。

| 以前 | 现在 |
|---|---|
| `import EChartsKit`、`import EChartsApple` | `import ECharts` |
| `echarts.use([CanvasRenderer.self])` | 不再需要 |
| `NativeChartHost` 与 ``echarts.`init`(host, theme, opts)`` | `EChartsView(frame:theme:locale:)`，图表实例是它的 `chart` |
| 布局后调用 `chart.resize()` | 不再需要，图表跟随视图的大小 |
| `chart.ec.convertToPixel(finder, value)` 等 `chart.ec` 的函数 | `chart` 的函数：`convertToPixel(finder:value:)` |
| `ECEventParams` 的 `params.name` | 字典的 `params["name"]` |
| `Payload(type: "highlight")` 及其 `other` | `["type": "highlight", "seriesIndex": 0]` |
| 带类型的闭包，如 `(CallbackDataParams) -> String` | `EChartsFunction`，见[函数](#函数) |
| `ECharts.registerMap(name, geoJSON)`、`echarts.registerTheme` | `EChartsChart.registerMap`、`EChartsChart.registerTheme` |
| `ZRenderKit`、`chart.getZr()` | `chart.zr` 只提供事件。不能直接操作 ZRender 的元素，请使用 `graphic` 和 `renderItem` |
| `RasterizerPainter` | 不再支持 |

## 示例与开发

[assets/examples](assets/examples) 中有 433 个示例的 JavaScript 源码，大部分是 [ECharts 官方示例](https://echarts.apache.org/examples/zh/index.html)。iOS、macOS 和 Android 示例应用仿照 ECharts 官网，在一页中列出所有示例。点开后可以看到并修改源码，停止输入片刻后原生图表随之更新。同一个示例也可以改用 echarts.js 渲染，便于对照。

<p align="center">
  <img src="docs/images/gallery-mac.webp" width="49%" alt="macOS 应用：一页列出所有示例，侧栏为图表分类">
  <img src="docs/images/gallery-mac-example.webp" width="49%" alt="macOS 应用：示例源码与图表并排显示，深色模式">
  <br><strong>macOS</strong>
</p>
<p align="center">
  <img src="docs/images/gallery-iphone.webp" width="80%" alt="iOS 应用：示例列表，以及两个带源码的示例页">
  <br><strong>iOS</strong>
</p>
<p align="center">
  <img src="docs/images/gallery-android.webp" width="80%" alt="Android 应用中的饼图示例列表、渐变堆叠面积图和深色模式下的空气质量雷达图">
  <br><strong>Android</strong>
</p>

```bash
# 锁定版本的 ECharts 和 ZRender 源码，供测试和对照使用
scripts/sync-upstream.sh

# 内核及其测试
(cd rust && cargo test --workspace)
scripts/compare-examples.sh             # 全部示例与真正的 ECharts 对比

# Swift API 及其测试，没有内核时会被跳过
scripts/build-rust-core.sh
swift test
scripts/test-ios.sh                     # UIKit 视图，在模拟器中运行

# 示例应用；加 --zip 会在 build/packages 生成可拷到其他 Mac 的包
scripts/build-echarts-gallery.sh --release --zip
scripts/build-echarts-gallery-ios.sh --release

# Android；加 --run 会把示例应用装到已连接的设备上
scripts/build-echarts-gallery-android.sh --release --run
scripts/build-android-core.sh
(cd android && ./gradlew test :echarts-android:connectedDebugAndroidTest)
```

- [架构](docs/ARCHITECTURE.md)
- [开发指南](CLAUDE.md)
- [移植规则](rust/PORTING.md)
- [ECharts 的录制数据](Oracle/README.md)

## 许可证

本项目的原创代码使用 [MIT 许可证](LICENSE)。

内核移植自 [Apache ECharts](https://github.com/apache/echarts)（Apache-2.0，`rust/crates/echarts`）和 [ZRender](https://github.com/ecomfe/zrender)（BSD-3-Clause，`rust/crates/zrender`），这些移植代码仍受原许可证约束。再分发时请保留 [NOTICE](NOTICE) 和 [licenses](licenses) 中的声明。
