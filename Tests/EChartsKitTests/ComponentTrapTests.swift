// Options and data that used to stop the app in a component or in a coordinate system.

import XCTest
@testable import EChartsKit
@testable import ZRenderKit

final class ComponentTrapTests: XCTestCase {

    private typealias Option = [String: Any]

    /// Every update path has to cope with the option.
    @discardableResult
    private func render(_ option: Option) -> ECharts {
        let ec = ECharts(width: 600, height: 400)
        var option = option
        if option["baseOption"] == nil { option["animation"] = false }
        ec.setOption(option)
        ec.setOption(option)
        ec.resize(width: 500, height: 300)
        ec.updateView()
        ec.updateVisual()
        return ec
    }

    private func sectorCount(_ ec: ECharts) -> Int {
        return ec.getStorage().getDisplayList(true).filter { $0 is Sector }.count
    }

    func testTimelineWithoutAxisTypeWhoseDataAreNotDates() {
        for data in [["a", "b"], ["1", "2"], ["2002-01-01", "2003-01-01"], []] {
            for axisType in [nil, "category", "time", "value"] {
                var timeline: Option = ["data": data]
                timeline["axisType"] = axisType
                let ec = render([
                    "baseOption": [
                        "animation": false, "timeline": timeline,
                        "xAxis": ["type": "category", "data": ["a", "b"]] as Option, "yAxis": Option(),
                        "series": [["type": "bar", "data": [1.0, 2.0]] as Option]
                    ] as Option,
                    "options": [["title": ["text": "x"] as Option] as Option, Option()]
                ])
                XCTAssertEqual(ec.getModel()!.getSeriesCount(), 1, "\(data), \(axisType ?? "nil")")
            }
        }
    }

    func testAMapThatIsNotRegistered() {
        let pie: Option = ["type": "pie", "data": [1.0, 2.0]]
        let scatter: Option = ["type": "scatter", "coordinateSystem": "geo", "data": [[1.0, 2.0]]]
        let options: [(String, Option)] = [
            ("geo", ["geo": ["map": "no such map"] as Option, "series": [scatter, pie]]),
            ("geo without a map", ["geo": Option(), "series": [scatter, pie]]),
            ("geo with roam and tooltip", ["geo": ["map": "no such map", "roam": true] as Option, "tooltip": Option(),
                                           "series": [scatter, pie]]),
            ("map series", ["series": [["type": "map", "map": "no such map", "data": [["name": "a", "value": 1.0]]] as Option, pie]]),
            ("map series on a geo", ["geo": ["map": "no such map"] as Option,
                                     "series": [["type": "map", "geoIndex": 0.0, "data": []] as Option, pie]]),
            ("map series with a visualMap", ["visualMap": ["max": 5.0] as Option,
                                             "series": [["type": "map", "map": "no such map", "data": []] as Option, pie]])
        ]
        for (name, option) in options {
            XCTAssertEqual(sectorCount(render(option)), 2, name)
        }
    }

    /// The geo component keeps its model when only the name of the map changes.
    func testChangingToAMapThatIsNotRegistered() {
        geoSourceManager.registerMap("ComponentTrapTests", [
            "type": "FeatureCollection",
            "features": [[
                "type": "Feature", "properties": ["name": "square"],
                "geometry": ["type": "Polygon", "coordinates": [[[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0], [0.0, 0.0]]]] as Option
            ] as Option]
        ] as Option, nil)
        let ec = ECharts(width: 600, height: 400)
        ec.setOption(["geo": ["map": "ComponentTrapTests"] as Option])
        XCTAssertTrue(ec.getStorage().getDisplayList(true).contains { $0 is CompoundPath })
        ec.setOption(["geo": ["map": "no such map"] as Option])
        XCTAssertFalse(ec.getStorage().getDisplayList(true).contains { $0 is CompoundPath })
        ec.setOption(["geo": ["map": "ComponentTrapTests"] as Option])
        XCTAssertTrue(ec.getStorage().getDisplayList(true).contains { $0 is CompoundPath })
    }

    func testShowTipOnASeriesWithoutCoordinateDimensions() {
        let view = EChartsView(width: 400, height: 300)
        view.setOption([
            "animation": false, "tooltip": Option(), "xAxis": Option(), "yAxis": Option(),
            "series": [["type": "lines", "coordinateSystem": "cartesian2d",
                        "data": [["coords": [[1.0, 1.0], [2.0, 3.0]]] as Option]] as Option]
        ])
        for type in ["showTip", "updateAxisPointer", "hideTip"] {
            var payload = Payload(type: type)
            payload.other = ["seriesIndex": 0.0, "dataIndex": 0.0]
            view.ec.dispatchAction(payload)
        }
        let point = findPointFromSeries(FindPointFinder(seriesIndex: 0, dataIndex: 0.0), view.ec.getModel()!).point
        XCTAssertEqual(point.count, 2)
        XCTAssertTrue(point.allSatisfy { $0.isNaN })
    }

    /// Neither the ticks of the first indicator nor the split number that comes from them exist.
    func testRadarIndicatorWithATinyMax() {
        for shape in ["polygon", "circle"] {
            let ec = render([
                "radar": ["shape": shape, "axisTick": ["show": true] as Option, "axisLabel": ["show": true] as Option,
                          "indicator": [["name": "a", "max": 1e-300], ["name": "b", "max": 110.0], ["name": "c", "max": 120.0]] as [Option]] as Option,
                "series": [["type": "radar", "data": [["value": [10.0, 20.0, 30.0]]] as [Option]] as Option]
            ])
            XCTAssertFalse(ec.getStorage().getDisplayList(true).isEmpty)
        }
    }

    /// echarts.js throws for the line, and draws the series.
    func testMarkLineOnASeriesWithoutAxes() {
        let items: [Any] = [
            ["type": "max"] as Option, ["yAxis": 3.0] as Option, [["type": "min"] as Option, ["type": "max"] as Option],
            [["coord": [1.0, 1.0]] as Option, ["coord": [2.0, 2.0]] as Option]
        ]
        let series: [Option] = [
            ["type": "pie", "data": [1.0, 2.0]], ["type": "funnel", "data": [1.0, 2.0]], ["type": "gauge", "data": [1.0]],
            ["type": "treemap", "data": [["name": "a", "value": 1.0] as Option]],
            ["type": "graph", "layout": "circular", "data": [["name": "a"] as Option, ["name": "b"] as Option]]
        ]
        for item in items {
            for var series in series {
                series["markLine"] = ["data": [item]] as Option
                let ec = render(["series": [series]])
                XCTAssertFalse(ec.getStorage().getDisplayList(true).isEmpty, "\(series["type"]!) \(item)")
            }
        }
    }

    func testPaddingWithLessThanTwoEntries() {
        for padding in [[], [5.0]] {
            render([
                "title": ["text": "x", "padding": padding] as Option, "legend": ["padding": padding] as Option,
                "toolbox": ["padding": padding, "feature": ["restore": Option()] as Option] as Option,
                "visualMap": ["padding": padding, "max": 5.0] as Option,
                "xAxis": Option(), "yAxis": Option(), "series": [["type": "line", "name": "a", "data": [1.0, 2.0]] as Option]
            ])
        }
    }

    /// The missing end of the range is NaN: no datum is in range.
    func testVisualMapRangeWithOneEnd() throws {
        let ec = render([
            "xAxis": Option(), "yAxis": Option(),
            "visualMap": ["min": 0.0, "max": 10.0, "calculable": true, "range": [3.0], "inRange": ["color": ["#f00", "#00f"]]] as Option,
            "series": [["type": "scatter", "data": [[1.0, 2.0], [2.0, 5.0]]] as Option]
        ])
        let data = try XCTUnwrap(ec.getModel()?.getSeriesByIndex(0)).getData()
        for index in 0..<2 {
            let symbol = (data.getItemGraphicEl(index) as? Group)?.childAt(0) as? Path
            guard case .string(let fill)? = symbol?.pathStyle.fill else { return XCTFail("no fill") }
            XCTAssertEqual(fill, "rgba(0,0,0,0)")
        }
    }

    /// echarts.js throws when the pointer is over the visualMap.
    func testVisualMapOfADimensionThatDoesNotExist() throws {
        for type in ["continuous", "piecewise"] {
            for dimension in ["nope", 9.0] as [Any] {
                let chart = EChartsView(width: 600, height: 400)
                defer { chart.dispose() }
                chart.setOption([
                    "animation": false, "xAxis": Option(), "yAxis": Option(),
                    "visualMap": ["type": type, "min": 0.0, "max": 10.0, "dimension": dimension] as Option,
                    "series": [["type": "scatter", "data": [[1.0, 2.0], [2.0, 5.0]]] as Option]
                ])
                let view = try XCTUnwrap(chart.ec._componentsViews.first { $0 is VisualMapView })
                let rect = try XCTUnwrap(view.group.getBoundingRect())
                for step in 0...20 {
                    let x = rect.x + rect.width / 2, y = rect.y + rect.height * Double(step) / 20
                    let point = view.group.transformCoordToGlobal(x, y)
                    chart._injectPointerForTest(type: "mousemove", zrX: point[0], zrY: point[1])
                }
                let visualMap = chart.ec.getModel()?.getComponent("visualMap", 0)
                let targets = (visualMap as? ContinuousModel)?.findTargetDataIndices([0, 10])
                    ?? (visualMap as? PiecewiseModel)?.findTargetDataIndices(0)
                XCTAssertEqual(try XCTUnwrap(targets).map { $0["dataIndex"] as? [Double] }, [[]], "\(type) \(dimension)")
            }
        }
    }

    /// The dimensions that are only there for the stacking do not count.
    func testVisualMapOfASeriesWithoutDimensions() throws {
        for type in ["continuous", "piecewise"] {
            let ec = render([
                "xAxis": Option(), "yAxis": Option(),
                "visualMap": ["type": type, "min": 0.0, "max": 10.0, "splitNumber": 1.0] as Option,
                "series": [["type": "scatter", "data": [[1.0, 2.0]]] as Option, ["type": "scatter", "data": [[1.0, 2.0]]] as Option]
            ])
            let series = try XCTUnwrap(ec.getModel()?.getSeriesByIndex(0))
            let dimension = SeriesDimensionDefine()
            dimension.name = "stack"
            dimension.isCalculationCoord = true
            let data = SeriesData([dimension], series)
            data.initData([[1.0]])
            series.setData(data)
            let visualMap = ec.getModel()?.getComponent("visualMap", 0)
            let targets = (visualMap as? ContinuousModel)?.findTargetDataIndices([0, 10])
                ?? (visualMap as? PiecewiseModel)?.findTargetDataIndices(0)
            XCTAssertEqual(try XCTUnwrap(targets).map { $0["dataIndex"] as? [Double] }, [[], [0]], type)
        }
    }

    /// The value is NaN, which echarts.js cannot place either. It throws for the average and the median.
    func testMarkLineOfADimensionThatDoesNotExist() {
        for type in ["min", "max", "average", "median"] {
            let ec = render([
                "xAxis": ["type": "category"] as Option, "yAxis": Option(),
                "series": [["type": "candlestick", "data": [[1.0, 2.0, 0.0, 3.0], [2.0, 1.0, 0.0, 3.0]],
                            "markLine": ["data": [["type": type, "valueDim": "High"]]] as Option] as Option]
            ])
            XCTAssertEqual(ec.getModel()!.getSeriesByIndex(0)!.getData().count(), 2, type)
        }
    }

    /// An axis of a grid without the other axis has no `axis`.
    func testDataZoomOnAnAxisWithoutTheOtherOne() {
        for type in ["slider", "inside"] {
            for index in ["xAxisIndex", "yAxisIndex"] {
                let axis = index == "xAxisIndex" ? "xAxis" : "yAxis"
                let ec = render([
                    axis: ["type": "category", "data": ["a", "b"]] as Option,
                    "dataZoom": [["type": type, index: 0.0, "start": 10.0, "end": 60.0] as Option],
                    "series": [["type": "pie", "data": [1.0, 2.0]] as Option]
                ])
                ec.dispatchAction({ var zoom = Payload(type: "dataZoom"); zoom.other["start"] = 20.0; return zoom }())
                XCTAssertEqual(sectorCount(ec), 2, "\(type) \(axis)")
            }
        }
    }

    func testVisualMapPiecesThatAreNoNumbers() {
        for (key, value) in [("splitNumber", NSNull()), ("splitNumber", "auto"), ("splitNumber", 0.0), ("splitNumber", -3.0),
                             ("categories", [[1.0]]), ("categories", [[]]), ("categories", [NSNull(), 2.0]),
                             ("pieces", [["value": [1.0]]]), ("precision", NSNull())] as [(String, Any)] {
            for formatter in [nil, "{value} to {value2}"] {
                var visualMap: Option = ["type": "piecewise", "min": 0.0, "max": 5.0, key: value]
                visualMap["formatter"] = formatter
                let ec = render(["visualMap": visualMap, "xAxis": Option(), "yAxis": Option(),
                                 "series": [["type": "scatter", "data": [[1.0, 2.0]]] as Option]])
                XCTAssertNotNil(ec.getModel()!.getSeriesByIndex(0)!.getData().getItemGraphicEl(0), "\(key) \(value)")
            }
        }
    }

    /// Nothing of the axis is left. echarts.js stops at an assertion in its development build.
    func testAxisBreaksThatCoverTheAxis() {
        for (start, end) in [(0.0, 10.0), (-5.0, 20.0)] {
            for axisType in ["value", "log"] {
                let ec = render([
                    "xAxis": ["type": axisType, "min": 0.0, "max": 10.0, "breaks": [["start": start, "end": end, "gap": 0.0]]] as Option,
                    "yAxis": Option(), "series": [["type": "scatter", "data": [[1.0, 1.0], [5.0, 2.0]]] as Option]
                ])
                XCTAssertFalse(ec.getStorage().getDisplayList(true).isEmpty)
            }
        }
    }

    func testMarkAreaWithEndsThatAreNotOnTheAxis() {
        let area: [Any] = [["xAxis": "a"] as Option, ["xAxis": "no such category"] as Option]
        for area in [area, [["xAxis": NSNull()] as Option, ["xAxis": "b"] as Option], [["coord": []] as Option, Option()]] {
            let ec = render([
                "xAxis": ["type": "category", "data": ["a", "b"]] as Option, "yAxis": Option(),
                "series": [["type": "bar", "data": [1.0, 2.0], "markArea": ["data": [area]] as Option] as Option]
            ])
            XCTAssertEqual(ec.getModel()!.getSeriesByIndex(0)!.getData().count(), 2)
        }
    }

    /// The break has no length on the scale. echarts.js throws.
    func testAxisBreakWithoutAFiniteStart() {
        for (type, start) in [("log", 0.0), ("log", -5.0), ("value", -Double.infinity)] {
            let ec = render([
                "xAxis": ["type": type, "breaks": [["start": start, "end": 7.0] as Option]] as Option, "yAxis": Option(),
                "series": [["type": "scatter", "data": [[1.0, 1.0], [5.0, 2.0], [10.0, 3.0]]] as Option]
            ])
            let texts = ec.getStorage().getDisplayList(true).compactMap { ($0 as? TSpan)?.tspanStyle?.text }
            XCTAssertTrue(texts.contains("10"), "\(type) \(start): \(texts)")
        }
    }

    /// A projection cannot be applied to an SVG map. The option is ignored.
    func testSVGMapWithAProjection() {
        final class Mirror: GeoProjection {
            func project(_ point: [Double]) -> [Double]? { return [-point[0], point[1]] }
            func unproject(_ point: [Double]) -> [Double]? { return [-point[0], point[1]] }
        }
        ECharts.registerMap("componentTrapSVG", [
            "svg": "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 10 10\"><path name=\"a\" d=\"M0 0L10 0L10 10Z\"/></svg>"
        ] as Option)
        func rects(_ extra: Option) -> [String] {
            let ec = render(["geo": (["map": "componentTrapSVG"] as Option).merging(extra) { $1 }])
            return ec.getStorage().getDisplayList(true).compactMap { $0.getPaintRect().map { "\($0.x) \($0.y) \($0.width) \($0.height)" } }
        }
        XCTAssertFalse(rects(Option()).isEmpty)
        XCTAssertEqual(rects(["projection": Mirror()]), rects(Option()))
    }

    func testPointOfADatumOnEveryCoordinateSystem() throws {
        func point(_ option: Option) -> [Double] {
            let ec = ECharts(width: 400, height: 300)
            ec.setOption(option)
            return findPointFromSeries(FindPointFinder(seriesIndex: 0, dataIndex: 1.0), ec.getModel()!).point
        }
        let axis: Option = ["type": "category", "data": ["a", "b"]]
        let cartesian = point(["xAxis": axis, "yAxis": Option(), "series": [["type": "line", "data": [1.0, 2.0]] as Option]])
        XCTAssertTrue(cartesian.count == 2 && cartesian.allSatisfy { $0.isFinite }, "\(cartesian)")
        let polar = point(["polar": Option(), "angleAxis": axis, "radiusAxis": Option(),
                           "series": [["type": "line", "coordinateSystem": "polar", "data": [1.0, 2.0]] as Option]])
        XCTAssertTrue(polar.count == 2 && polar.allSatisfy { $0.isFinite }, "\(polar)")
        let single = point(["singleAxis": ["type": "value"] as Option,
                            "series": [["type": "scatter", "coordinateSystem": "singleAxis", "data": [1.0, 2.0]] as Option]])
        XCTAssertTrue(single.count == 2 && single.allSatisfy { $0.isFinite }, "\(single)")
        let calendar = point(["calendar": ["range": "2020"] as Option, "visualMap": ["max": 5.0] as Option,
                              "series": [["type": "heatmap", "coordinateSystem": "calendar",
                                          "data": [["2020-01-01", 1.0], ["2020-02-01", 2.0]] as [[Any]]] as Option]])
        XCTAssertTrue(calendar.count == 2 && calendar.allSatisfy { $0.isFinite }, "\(calendar)")
        let radar = point(["radar": ["indicator": [["name": "a", "max": 5.0], ["name": "b", "max": 5.0], ["name": "c", "max": 5.0]] as [Option]] as Option,
                           "series": [["type": "radar", "data": [["value": [1.0, 2.0, 3.0]], ["value": [3.0, 2.0, 3.0]]] as [Option]] as Option]])
        XCTAssertTrue(radar.count == 2 && radar.allSatisfy { $0.isFinite }, "\(radar)")
    }

    func testAScaleOfAnUnknownTypeKeepsItsExtent() {
        let scale = IntervalScale()
        scale.setExtent(0.3, 9.7)
        scale.type = "myScale"
        scaleCalcNiceDirectly(scale, ScaleCalcNiceMethodOpt())
        XCTAssertEqual(scale.getExtent(), [0.3, 9.7])
    }

    func testACoordinateDimensionWithoutANameIsNotEncoded() throws {
        let ec = render([
            "dataset": ["source": [["k", "a", "b"], ["x", 1.0, 2.0], ["y", 3.0, 4.0]] as [[Any]]] as Option,
            "xAxis": ["type": "category"] as Option, "yAxis": Option(), "series": [["type": "bar"] as Option]
        ])
        let series = try XCTUnwrap(ec.getModel()?.getSeriesByIndex(0))
        var x = CoordDimensionDefinition()
        x.name = "x"
        x.type = .ordinal
        let encode = sourceHelper.makeSeriesEncodeForAxisCoordSys([x, CoordDimensionDefinition()], series, series.getSource())
        XCTAssertEqual(encode.keys.filter { $0 != "itemName" && $0 != "seriesName" }, ["x"])
    }

    func testLinkedDataOfASeriesData() throws {
        let ec = render(["series": [
            ["type": "graph", "layout": "circular", "data": [["name": "a"], ["name": "b"]], "links": [["source": "a", "target": "b"]]] as Option,
            ["type": "pie", "data": [1.0]] as Option
        ]])
        let graph = try XCTUnwrap(ec.getModel()?.getSeriesByIndex(0) as? GraphSeriesModel)
        let nodes = graph.getData()
        XCTAssertTrue(nodes.getLinkedData() === nodes)
        XCTAssertTrue(nodes.getLinkedData(.edge) === graph.getEdgeData())
        XCTAssertTrue(graph.getEdgeData().getLinkedData() === nodes)
        XCTAssertEqual(nodes.getLinkedDataAll().compactMap { $0.type }, [.node, .edge], "the main data is the first one")
        let pie = try XCTUnwrap(ec.getModel()?.getSeriesByIndex(1)).getData()
        XCTAssertNil(pie.getLinkedData())
        XCTAssertNil(pie.getLinkedDataAll().first?.data)
    }

    func testThemeRiverWithTwoValuesForOneTimeIsLeftOut() {
        let rows: [[Any]] = [["2015/11/08", 10.0, "a"], ["2015/11/08", 5.0, "a"], ["2015/11/09", 7.0, "b"]]
        let ec = render([
            "singleAxis": ["type": "time"] as Option, "series": [["type": "themeRiver", "data": rows] as Option]
        ])
        XCTAssertNil(ec.getModel()?.getSeriesByIndex(0)?.getData().getLayout("layoutInfo"))
    }
}
