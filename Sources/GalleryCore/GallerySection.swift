// GallerySection.swift — how the gallery apps group and search the examples. Hand-written.

/// A category of the website, or the demos of the port.
public struct GallerySection {
    public let id: String
    public let title: String
    /// An SF Symbol, which an older system may not have.
    public let symbol: String
    public let examples: [GalleryExample]

    private static let names: [String: (title: String, symbol: String)] = [
        "line": ("折线图", "chart.xyaxis.line"), "bar": ("柱状图", "chart.bar.fill"), "pie": ("饼图", "chart.pie.fill"),
        "scatter": ("散点图", "circle.grid.3x3.fill"), "map": ("地理坐标/地图", "map"),
        "candlestick": ("K 线图", "chart.bar.xaxis"), "radar": ("雷达图", "pentagon"),
        "boxplot": ("盒须图", "square.split.1x2"), "heatmap": ("热力图", "square.grid.3x3.fill"),
        "graph": ("关系图", "point.3.connected.trianglepath.dotted"), "lines": ("路径图", "airplane"),
        "tree": ("树图", "list.bullet.indent"), "treemap": ("矩形树图", "rectangle.3.offgrid"),
        "sunburst": ("旭日图", "sun.max"), "parallel": ("平行坐标系", "line.3.horizontal"),
        "sankey": ("桑基图", "arrow.triangle.branch"), "funnel": ("漏斗图", "line.3.horizontal.decrease"),
        "gauge": ("仪表盘", "gauge"), "pictorialBar": ("象形柱图", "leaf"),
        "themeRiver": ("主题河流图", "water.waves"), "calendar": ("日历坐标系", "calendar"),
        "matrix": ("矩阵坐标系", "tablecells"), "chord": ("和弦图", "circle.hexagonpath"),
        "custom": ("自定义系列", "slider.horizontal.3"), "dataset": ("数据集", "cylinder.split.1x2"),
        "dataZoom": ("数据区域缩放", "plus.magnifyingglass"), "graphic": ("图形组件", "scribble"),
        "rich": ("富文本", "textformat"),
    ]

    /// The order of the website.
    private static let order = [
        "line", "bar", "pie", "scatter", "map", "candlestick", "radar", "boxplot", "heatmap", "graph", "lines", "tree",
        "treemap", "sunburst", "parallel", "sankey", "funnel", "gauge", "pictorialBar", "themeRiver", "calendar",
        "matrix", "chord", "custom", "dataset", "dataZoom", "graphic", "rich",
    ]

    public static let all: [GallerySection] = {
        var examples: [String: [GalleryExample]] = [:]
        for example in GalleryExample.all where example.isOfficial {
            for category in [example.category] + (example.alsoIn ?? []) {
                examples[category, default: []].append(example)
            }
        }
        let others = examples.keys.filter { !order.contains($0) }.sorted()
        return (order + others).compactMap { id in
            guard let examples = examples[id] else { return nil }
            return GallerySection(
                id: id, title: names[id]?.title ?? id, symbol: names[id]?.symbol ?? "chart.bar", examples: examples)
        } + [
            GallerySection(
                id: "port", title: "移植用例", symbol: "hammer", examples: GalleryExample.all.filter { !$0.isOfficial })
        ]
    }()

    /// The examples that contain all words of `query`, in their title, their name or their category.
    public static func matching(_ query: String) -> [GallerySection] {
        // An input method puts narrow spaces between the syllables that it is still composing.
        let words = query.lowercased().split(whereSeparator: \.isWhitespace)
        return words.isEmpty ? all : all.compactMap { section in
            let examples = section.examples.filter { example in
                let text = "\(section.title) \(section.id) \(example.name) \(example.summary)".lowercased()
                return words.allSatisfy { text.contains($0) }
            }
            return examples.isEmpty ? nil : GallerySection(
                id: section.id, title: section.title, symbol: section.symbol, examples: examples)
        }
    }
}
