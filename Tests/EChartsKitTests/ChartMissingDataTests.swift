// Series whose data is empty, too short or partly missing: what can be drawn is drawn, the rest is left out.

import XCTest
@testable import EChartsKit
@testable import ZRenderKit

final class ChartMissingDataTests: XCTestCase {

    private typealias Option = [String: Any]

    // MARK: - radar

    private func radar(_ values: [[Any?]]) -> ECharts {
        return render([
            "radar": ["indicator": ["a", "b", "c"].map { ["name": $0, "max": 10.0] as Option }],
            "series": [["type": "radar", "data": values.map { ["value": $0] as Option }]]
        ])
    }

    func testRadarWithoutData() {
        XCTAssertEqual(all(radar([]), ECPolygon.self).filter { $0.name == "polygon" }.count, 0)
    }

    func testRadarItemShorterThanTheIndicators() throws {
        let ec = radar([[5.0, 5.0], [1.0]])
        let data = try XCTUnwrap(ec.getModel()?.getSeriesByIndex(0)?.getData())
        // An indicator that no item has a value for gets no point. The first point is repeated at the end.
        for idx in 0..<2 {
            let points = try XCTUnwrap(data.getItemLayout(idx) as? [[Double]])
            XCTAssertEqual(points.count, 3)
            XCTAssertEqual(points.first, points.last)
            XCTAssertFalse(points.joined().contains { $0.isNaN })
        }
    }

    // MARK: - heatmap

    private func heatmap(_ series: Option, _ others: Option = [:], visualMap: Bool = true) -> ECharts {
        var option = others
        if visualMap { option["visualMap"] = ["min": 0.0, "max": 10.0, "show": false] as Option }
        var series = series
        series["type"] = "heatmap"
        option["series"] = [series]
        return render(option)
    }

    private let categories: Option = [
        "xAxis": ["type": "category", "data": ["a", "b"]], "yAxis": ["type": "category", "data": ["c", "d"]]
    ]

    private func cells(_ ec: ECharts) -> [Rect] {
        return all(ec, Rect.self).filter { innerStore.getECData($0).dataIndex != nil }
    }

    func testHeatmapWithoutCompleteItems() {
        let incomplete: [[Any]] = [[], [[Double]()], [[0.0]], [[0.0, 1.0]], [NSNull()]]
        for data in incomplete {
            XCTAssertEqual(cells(heatmap(["data": data], categories)).count, 0, "\(data)")
            XCTAssertEqual(
                cells(heatmap(["data": data, "coordinateSystem": "calendar"], ["calendar": ["range": "2024-01"]])).count,
                0, "\(data)")
            XCTAssertEqual(
                cells(heatmap(
                    ["data": data, "coordinateSystem": "matrix"],
                    ["matrix": ["x": ["data": ["a", "b"]], "y": ["data": ["c", "d"]]] as Option])).count,
                // A cell of a matrix needs no value, as in upstream.
                (data as? [[Double]]) == [[0, 1]] ? 1 : 0, "\(data)")
        }
        XCTAssertEqual(cells(heatmap(["data": [[0.0, 1.0, 5.0]]], categories)).count, 1)
    }

    /// Upstream throws for these in its development build. Here it is as in the production build, and the series
    /// is left out if its cells have no size there.
    func testHeatmapThatCannotBeDrawn() throws {
        let item: Option = ["data": [[0.0, 1.0, 5.0]]]
        // As in the production build of upstream, see HeatmapWithoutVisualMapTests.
        XCTAssertEqual(cells(heatmap(item, categories, visualMap: false)).count, 1)
        XCTAssertEqual(cells(heatmap(item, ["xAxis": Option(), "yAxis": Option()])).count, 0)
        var axes = categories
        axes["yAxis"] = Option()
        XCTAssertEqual(cells(heatmap(item, axes)).count, 0)
        axes = ["xAxis": ["type": "category", "boundaryGap": false, "data": ["a", "b", "c"]], "yAxis": ["type": "category", "data": ["a", "b", "c"]]]
        let cell = try XCTUnwrap(cells(heatmap(["data": [[1.0, 2.0, 3.0]]], axes)).first?.shape as? RectShape)
        XCTAssertGreaterThan(cell.width, 0)
    }

    func testCalendarDayWithoutValueHasNoCell() {
        let ec = heatmap(
            [
                "coordinateSystem": "calendar",
                "data": [["2024-01-01", 1.0], ["2024-01-02", NSNull()], ["2024-01-03", "-"], ["2024-01-04", 4.0]] as [[Any]]
            ],
            ["calendar": ["range": "2024-01"]])
        XCTAssertEqual(cells(ec).map { innerStore.getECData($0).dataIndex }, [0, 3])
    }

    // MARK: - boxplot and candlestick

    private let boxplot: Option = [
        "xAxis": ["type": "category", "data": ["a", "b"]], "yAxis": Option(),
        "series": [["type": "boxplot", "data": [[1.0, 2.0, 3.0, 4.0, 5.0], [2.0, 3.0, 4.0, 5.0, 6.0]]]]
    ]

    /// The category index is only added to the items while the series data is prepared.
    func testBoxplotKeepsItsDataWhenTheSameOptionIsSetAgain() throws {
        let ec = render(boxplot)
        for _ in 0..<2 {
            let series = try XCTUnwrap(ec.getModel()?.getSeriesByIndex(0))
            let data = series.getData()
            XCTAssertEqual(data.get("min", 0) as? Double, 1)
            XCTAssertEqual(data.get("max", 1) as? Double, 6)
            XCTAssertEqual((series.get("data") as? [[Double]])?.map { $0.count }, [5, 5])
            ec.setOption(["series": [["name": "again"]]])
        }
    }

    func testCandlestickWithoutAxesIsLeftOut() {
        for type in ["candlestick", "boxplot"] {
            let ec = render(["series": [["type": type, "data": [[1.0, 2.0, 3.0, 4.0, 5.0]]], ["type": "pie", "data": [1.0]]]])
            XCTAssertEqual(ec.getModel()?.getCurrentSeriesIndices(), [1], type)
            XCTAssertEqual(all(ec, Sector.self).count, 1, type)
        }
    }

    // MARK: - nodes and links

    private let nodeLists: [[Any]] = [
        [], [NSNull()], [Option()], [["value": NSNull()]], [["name": "a", "children": [NSNull(), 1.0, "b"] as [Any]] as Option]
    ]

    func testTreemapNodeWithoutValueIsNotPaintedBlack() {
        for data in nodeLists + [[["value": 0.0]], [["name": "a", "value": 1.0]]] {
            let ec = render(["series": [["type": "treemap", "data": data]]])
            for rect in all(ec, Rect.self) {
                if case .string(let color)? = rect.pathStyle.fill { XCTAssertNotEqual(color, "#000", "\(data)") }
            }
        }
    }

    func testHierarchyWithNodesThatAreNoObjects() throws {
        for type in ["tree", "treemap", "sunburst"] {
            for data in nodeLists {
                let ec = render(["series": [["type": type, "data": data]]])
                let tree = try XCTUnwrap(ec.getModel()?.getSeriesByIndex(0)?.getData().tree)
                let children = ((data.first as? Option)?["children"] as? [Any])?.count ?? 0
                XCTAssertEqual(tree.root.children.first?.children.count ?? 0, children, "\(type) \(data)")
            }
        }
    }

    /// Upstream throws. Here the series is left out, and the elements of the previous option are removed.
    func testSankeyWithACycleIsLeftOut() {
        func sankey(_ links: [(String, String)]) -> Option {
            return [
                "type": "sankey", "data": ["a", "b", "c"].map { ["name": $0] },
                "links": links.map { ["source": $0.0, "target": $0.1, "value": 1.0] as Option }
            ]
        }
        let pie: Option = ["type": "pie", "data": [1.0]]
        let ec = render(["series": [sankey([("a", "b"), ("b", "c")]), pie]])
        XCTAssertEqual(all(ec, SankeyPath.self).count, 2)
        ec.setOption(["series": [sankey([("a", "b"), ("b", "a")]), pie]])
        XCTAssertEqual(all(ec, SankeyPath.self).count, 0)
        XCTAssertEqual(all(ec, Rect.self).count, 0)
        XCTAssertEqual(all(ec, Sector.self).count, 1)
        ec.setOption(["series": [sankey([("a", "b"), ("b", "c"), ("a", "c")]), pie]])
        XCTAssertEqual(all(ec, SankeyPath.self).count, 3)
    }

    // MARK: - lines

    private func lines(_ data: Any, _ series: Option = [:], _ others: Option = [:]) -> ECharts {
        var option: Option = ["xAxis": ["type": "category", "data": ["a", "b", "c"]], "yAxis": ["max": 10.0]]
        option.merge(others) { $1 }
        option["series"] = [(["type": "lines", "coordinateSystem": "cartesian2d", "data": data] as Option).merging(series) { $1 }]
        return render(option)
    }

    func testLinesWithIncompleteItems() throws {
        let incomplete: [Any] = [
            [Any](), [[NSNull()]], [[NSNull(), NSNull()]], [[[0.0, 1.0]]], [["coords": [[0.0], [1.0]]]], [["value": [Any]()]],
            [["coords": NSNull()]], [NSNull()], [0.0], [2.0, 1.0], NSNull(), Option(), "abc", 0.0
        ]
        for polyline in [false, true] {
            for data in incomplete {
                let ec = lines(data, ["polyline": polyline])
                let drawn = ec.getStorage().getDisplayList(true).filter { $0 is Line || $0 is Polyline }.filter { $0.name == "line" }
                XCTAssertEqual(drawn.count, 0, "\(data)")
                // The same as a later option.
                ec.setOption(["series": [["data": [["coords": [[0.0, 1.0], [1.0, 2.0]]]]]]])
                ec.setOption(["series": [["data": data]]])
            }
        }
    }

    /// A coord is a value of the axis, so it may be the name of a category, and the coordinate system may be polar.
    func testLinesBetweenCategories() throws {
        let points = try [[["a", 0.0], ["c", 10.0]], [[0.0, 0.0], [2.0, 10.0]]].map { coords in
            let ec = lines([["coords": coords]] as [Option])
            return try XCTUnwrap(ec.getModel()?.getSeriesByIndex(0)?.getData().getItemLayout(0) as? [[Double]])
        }
        XCTAssertEqual(points[0], points[1])
        XCTAssertFalse(points[0].joined().contains { $0.isNaN })

        let polar = lines(
            [["coords": [[0.0, "a"], [10.0, "c"]]]] as [Option], ["coordinateSystem": "polar"],
            ["polar": Option(), "angleAxis": ["type": "category", "data": ["a", "b", "c"]], "radiusAxis": ["max": 10.0]])
        XCTAssertEqual(all(polar, Line.self).filter { $0.name == "line" && $0.parent is ECLine }.count, 1)
    }

    // MARK: - layouts without a usable coordinate system

    func testSeriesOnAnotherCoordinateSystem() {
        for name in ["none", "zz", "view"] {
            _ = render(["singleAxis": Option(), "series": [["type": "themeRiver", "coordinateSystem": name, "data": [["2024-01-01", 1.0, "a"]] as [[Any]]]]])
            for layout in ["none", "circular", "force", "zz"] {
                _ = render(["series": [[
                    "type": "graph", "coordinateSystem": name, "layout": layout, "edgeSymbol": ["none", "arrow"],
                    "data": [["name": "a", "x": 0.0, "y": 0.0], ["name": "b", "x": 1.0, "y": 1.0]], "links": [["source": "a", "target": "b"]]
                ] as Option]])
            }
        }
    }

    func testPolarBarWithoutBaseValue() throws {
        let ec = render([
            "polar": Option(), "angleAxis": ["type": "category", "data": ["a", "b"]], "radiusAxis": Option(),
            "series": ["s", "s"].map { ["type": "bar", "coordinateSystem": "polar", "stack": $0, "data": [[], [1.0, 0.0]] as [[Double]]] as Option }
        ])
        let data = try XCTUnwrap(ec.getModel()?.getSeriesByIndex(1)).getData()
        let layout = try XCTUnwrap(data.getItemLayout(1) as? Option)
        XCTAssertGreaterThan(try XCTUnwrap(layout["r0"] as? Double), 0, "stacked on the item of the first series")
    }

    // MARK: - extreme options

    /// Upstream does not return for these.
    func testLayoutsThatWouldNeverEnd() {
        let nodes: [Option] = [["name": "a", "value": 3.0], ["name": "b", "value": 2.0], ["name": "c", "value": 1.0]]
        let links: [Option] = [["source": "a", "target": "b", "value": 1.0], ["source": "a", "target": "c", "value": 2.0]]
        let series: [Option] = [
            ["type": "treemap", "squareRatio": Double.nan], ["type": "treemap", "top": 1e300],
            ["type": "treemap", "itemStyle": ["gapWidth": 1e300]], ["type": "sankey", "layoutIterations": 1e300],
            ["type": "graph", "layout": "force", "force": ["friction": Double.nan, "layoutAnimation": false]],
            ["type": "graph", "layout": "force", "force": ["friction": Double.infinity, "layoutAnimation": false, "repulsion": [Double](), "edgeLength": [1.0]] as Option]
        ]
        for option in series {
            _ = render(["series": [option.merging(["data": nodes, "links": links]) { $1 }]])
        }
        for size in [0, 1e-300, Double.infinity, Double.nan] {
            for value in [5.0, Double.infinity] {
                _ = render([
                    "xAxis": ["type": "category", "data": ["a"]], "yAxis": Option(),
                    "series": [["type": "pictorialBar", "symbolRepeat": true, "symbolSize": size, "data": [value]] as Option]
                ])
            }
        }
    }

    // MARK: - lists of numbers in the option

    func testShortListsInTheOption() {
        let axes: Option = ["xAxis": ["type": "category", "data": ["a"]], "yAxis": Option()]
        for list in [[], [4.0]] as [[Double]] {
            for type in ["scatter", "effectScatter", "line", "pictorialBar", "bar", "graph"] {
                var option = type == "graph" ? [:] : axes
                option["series"] = [[
                    "type": type, "coordinateSystem": type == "graph" ? NSNull() : "cartesian2d" as Any,
                    "symbolSize": list, "symbolOffset": list, "symbolMargin": list, "symbol": "rect",
                    "itemStyle": ["borderRadius": list, "borderColor": "#123"], "label": ["show": true, "padding": list, "borderRadius": list],
                    "data": type == "graph" ? [["x": 0.0, "y": 0.0], ["x": 1.0, "y": 1.0]] : [5.0]
                ] as Option]
                let ec = render(option)
                XCTAssertNotNil(ec.getModel()?.getSeriesByIndex(0)?.getData().getItemGraphicEl(0), "\(type) \(list)")
            }
            // Centre and radius need two entries. A missing one is NaN, as in upstream.
            for type in ["pie", "sunburst", "tree", "graph", "chord", "sankey", "treemap"] {
                _ = render(["series": [["type": type, "center": list, "radius": list, "edgeSymbol": list, "label": ["position": list],
                                        "data": [["name": "a", "value": 1.0]], "links": [["source": "a", "target": "a", "value": 1.0]]] as Option]])
            }
        }
    }

    // MARK: - helpers

    private func render(_ option: Option) -> ECharts {
        let ec = ECharts(width: 400, height: 300)
        var option = option
        option["animation"] = false
        ec.setOption(option)
        return ec
    }

    private func all<T: Displayable>(_ ec: ECharts, _ type: T.Type) -> [T] {
        return ec.getStorage().getDisplayList(true).compactMap { $0 as? T }
    }
}
