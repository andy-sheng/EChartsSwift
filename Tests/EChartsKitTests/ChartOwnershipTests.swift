// Ownership regression tests for charts (CONVENTIONS §8). Upstream leaves the many references from a child
// back to its owner to the garbage collector; under ARC each cycle keeps a whole chart alive. The tests
// record every object of a chart weakly and check that
//   - after an update nothing of an earlier update is alive that the chart does not use any more, and
//   - after `dispose()`, or when the chart is just dropped, nothing is alive at all.
// No upstream counterpart.
#if canImport(QuartzCore) && canImport(CoreGraphics)
import XCTest
import CoreGraphics
@testable import EChartsKit
@testable import ZRenderKit
import NativePainter

/// Every series type and coordinate system in a small option, plus the components that keep references to
/// models, elements or the chart.
enum ChartOwnershipCases {
    typealias O = [String: Any]

    static let named: [O] = [
        ["name": "a", "value": 10.0] as O, ["name": "b", "value": 20.0] as O, ["name": "c", "value": 30.0] as O
    ]
    static let links: [O] = [
        ["source": "a", "target": "b", "value": 1.0] as O, ["source": "b", "target": "c", "value": 2.0] as O
    ]
    static let nested: [O] = [
        ["name": "r", "value": 60.0, "children": [
            ["name": "a", "value": 40.0, "children": [["name": "a1", "value": 40.0] as O] as [Any]] as O,
            ["name": "b", "value": 20.0] as O
        ] as [Any]] as O
    ]
    static let mapJSON: O = ["type": "FeatureCollection", "features": [
        ["type": "Feature", "properties": ["name": "a"] as O, "geometry": ["type": "Polygon",
            "coordinates": [[[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0], [0.0, 0.0]]]] as O] as O,
        ["type": "Feature", "properties": ["name": "b"] as O, "geometry": ["type": "Polygon",
            "coordinates": [[[10.0, 0.0], [20.0, 0.0], [20.0, 10.0], [10.0, 10.0], [10.0, 0.0]]]] as O] as O
    ] as [Any]]
    static let renderItem: Any = { (params: CustomSeriesRenderItemParams, api: CustomSeriesRenderItemAPI) -> Any? in
        return ["type": "rect", "shape": ["x": 10.0 * Double(params.dataIndex), "y": 0.0, "width": 8.0, "height": 8.0] as O] as O
    } as Any

    static func series(_ s: O, _ rest: O = [:]) -> O {
        return ["series": [s] as [Any]].merging(rest) { $1 }
    }
    static func xy(_ s: [O], _ rest: O = [:]) -> O {
        return (["xAxis": ["type": "category", "data": ["a", "b", "c", "d"]] as O, "yAxis": O(), "series": s] as O)
            .merging(rest) { $1 }
    }
    static func value(_ s: [O], _ rest: O = [:]) -> O {
        return (["xAxis": O(), "yAxis": O(), "series": s] as O).merging(rest) { $1 }
    }

    static let all: [(String, O)] = [
        ("bar", xy([["type": "bar", "name": "A", "data": [1.0, 2.0, 3.0, 4.0], "label": ["show": true] as O] as O])),
        ("barStack", xy([["type": "bar", "name": "A", "stack": "s", "data": [1.0, 2.0, 3.0, 4.0]] as O,
                         ["type": "bar", "name": "B", "stack": "s", "data": [1.0, 2.0, 3.0, 4.0]] as O], ["legend": O(), "title": ["text": "t"] as O])),
        ("barRace", ["xAxis": ["max": "dataMax"] as O, "yAxis": ["type": "category", "data": ["a", "b", "c"], "inverse": true] as O,
                     "series": [["type": "bar", "realtimeSort": true, "data": [1.0, 3.0, 2.0], "label": ["show": true, "valueAnimation": true] as O] as O]]),
        ("line", xy([["type": "line", "name": "A", "data": [1.0, 2.0, 3.0, 4.0], "areaStyle": O(), "label": ["show": true] as O] as O])),
        ("lineEndLabel", xy([["type": "line", "name": "A", "data": [1.0, 2.0, 3.0, 4.0], "endLabel": ["show": true] as O] as O])),
        ("markers", xy([["type": "line", "name": "A", "data": [1.0, 2.0, 3.0, 4.0],
                         "markPoint": ["data": [["type": "max"] as O]] as O,
                         "markLine": ["data": [["type": "average"] as O]] as O,
                         "markArea": ["data": [[["xAxis": "a"] as O, ["xAxis": "b"] as O]]] as O] as O])),
        ("scatter", value([["type": "scatter", "data": [[1.0, 2.0], [3.0, 4.0]]] as O])),
        ("scatterLarge", value([["type": "scatter", "large": true, "largeThreshold": 1.0, "data": [[1.0, 2.0], [3.0, 4.0]]] as O])),
        ("effectScatter", value([["type": "effectScatter", "data": [[1.0, 2.0], [3.0, 4.0]]] as O])),
        ("candlestick", xy([["type": "candlestick", "data": [[1.0, 2.0, 0.0, 3.0], [2.0, 1.0, 0.0, 3.0]]] as O])),
        ("boxplot", xy([["type": "boxplot", "data": [[1.0, 2.0, 3.0, 4.0, 5.0], [2.0, 3.0, 4.0, 5.0, 6.0]]] as O])),
        ("pictorialBar", xy([["type": "pictorialBar", "symbol": "circle", "symbolRepeat": true, "symbolSize": [10.0, 10.0], "data": [1.0, 2.0]] as O])),
        ("heatmap", ["xAxis": ["type": "category", "data": ["a", "b"]] as O, "yAxis": ["type": "category", "data": ["c", "d"]] as O,
                     "visualMap": ["min": 0.0, "max": 4.0, "calculable": true] as O,
                     "series": [["type": "heatmap", "data": [[0.0, 0.0, 1.0], [1.0, 1.0, 2.0]]] as O]]),
        ("pie", series(["type": "pie", "data": named], ["legend": O()])),
        ("funnel", series(["type": "funnel", "data": named])),
        ("gauge", series(["type": "gauge", "data": named, "progress": ["show": true] as O])),
        ("graph", series(["type": "graph", "layout": "none", "roam": true, "edgeLabel": ["show": true] as O,
                          "categories": [["name": "k"] as O],
                          "data": [["name": "a", "x": 0.0, "y": 0.0, "category": 0.0] as O, ["name": "b", "x": 10.0, "y": 5.0, "category": 0.0] as O, ["name": "c", "x": 20.0, "y": 0.0] as O],
                          "links": links], ["legend": ["data": ["k"]] as O])),
        ("graphForce", series(["type": "graph", "layout": "force", "draggable": true, "data": named, "links": links])),
        ("graphCircular", series(["type": "graph", "layout": "circular", "data": named, "links": links])),
        ("graphCartesian", xy([["type": "graph", "coordinateSystem": "cartesian2d", "data": [1.0, 2.0, 3.0],
                                "links": [["source": 0.0, "target": 1.0] as O]] as O])),
        ("sankey", series(["type": "sankey", "data": named, "links": links])),
        ("chord", series(["type": "chord", "data": named, "links": links])),
        ("tree", series(["type": "tree", "roam": true, "data": nested, "emphasis": ["focus": "ancestor"] as O])),
        ("treemap", series(["type": "treemap", "data": nested, "levels": [O(), O()]])),
        ("sunburst", series(["type": "sunburst", "data": nested, "levels": [O(), O()], "emphasis": ["focus": "ancestor"] as O])),
        ("polarBar", series(["type": "bar", "coordinateSystem": "polar", "data": [1.0, 2.0]],
                            ["polar": O(), "angleAxis": ["type": "category", "data": ["a", "b"]] as O, "radiusAxis": O()])),
        ("polarLine", series(["type": "line", "coordinateSystem": "polar", "data": [[1.0, 2.0], [2.0, 30.0]]],
                             ["polar": O(), "angleAxis": O(), "radiusAxis": O(), "tooltip": ["trigger": "axis"] as O])),
        ("radar", series(["type": "radar", "data": [["name": "x", "value": [1.0, 2.0, 3.0]] as O]],
                         ["radar": ["indicator": [["name": "a", "max": 5.0] as O, ["name": "b", "max": 5.0] as O, ["name": "c", "max": 5.0] as O]] as O, "legend": O()])),
        ("parallel", series(["type": "parallel", "data": [[1.0, 2.0], [2.0, 3.0]]],
                            ["parallelAxis": [["dim": 0.0] as O, ["dim": 1.0] as O], "parallel": ["axisExpandable": true, "axisExpandCount": 1.0] as O])),
        ("themeRiver", series(["type": "themeRiver", "data": [["2015/11/08", 10.0, "DQ"] as [Any], ["2015/11/09", 15.0, "DQ"] as [Any], ["2015/11/08", 5.0, "TY"] as [Any], ["2015/11/09", 7.0, "TY"] as [Any]]],
                              ["singleAxis": ["type": "time"] as O])),
        ("singleAxisScatter", series(["type": "scatter", "coordinateSystem": "singleAxis", "data": [1.0, 2.0]],
                                     ["singleAxis": ["type": "category", "data": ["a", "b"]] as O])),
        ("calendar", series(["type": "heatmap", "coordinateSystem": "calendar", "data": [["2017-01-02", 3.0] as [Any]]],
                            ["calendar": ["range": "2017"] as O, "visualMap": ["min": 0.0, "max": 4.0, "type": "piecewise"] as O])),
        ("matrix", series(["type": "heatmap", "coordinateSystem": "matrix", "data": [["a", "c", 3.0] as [Any]]],
                          ["matrix": ["x": ["data": ["a", "b"]] as O, "y": ["data": ["c", "d"]] as O] as O, "visualMap": ["min": 0.0, "max": 4.0] as O])),
        ("map", series(["type": "map", "map": "chartOwnership", "roam": true, "label": ["show": true] as O, "data": [["name": "a", "value": 1.0] as O]])),
        ("geoScatter", series(["type": "scatter", "coordinateSystem": "geo", "data": [[5.0, 5.0, 1.0]]],
                              ["geo": ["map": "chartOwnership", "roam": true] as O])),
        ("geoLines", series(["type": "lines", "coordinateSystem": "geo", "effect": ["show": true] as O,
                             "data": [["coords": [[1.0, 1.0], [15.0, 5.0]]] as O]], ["geo": ["map": "chartOwnership"] as O])),
        ("lines", value([["type": "lines", "coordinateSystem": "cartesian2d", "polyline": true, "data": [["coords": [[1.0, 1.0], [2.0, 3.0]]] as O]] as O])),
        ("custom", value([["type": "custom", "renderItem": renderItem, "data": [[1.0, 2.0], [3.0, 4.0]]] as O])),
        ("logTime", ["xAxis": ["type": "time"] as O, "yAxis": ["type": "log"] as O,
                     "series": [["type": "line", "data": [[1.6e12, 1.0], [1.7e12, 100.0]]] as O]]),
        ("axisBreaks", ["xAxis": ["breaks": [["start": 10.0, "end": 90.0, "gap": 5.0] as O]] as O, "yAxis": O(),
                        "series": [["type": "scatter", "data": [[1.0, 1.0], [95.0, 2.0]]] as O]]),
        ("dataset", ["dataset": [["source": [["p", "x"] as [Any], ["a", 1.0] as [Any], ["b", 2.0] as [Any]]] as O,
                                 ["transform": ["type": "sort", "config": ["dimension": "x", "order": "desc"] as O] as O] as O],
                     "xAxis": ["type": "category"] as O, "yAxis": O(),
                     "series": [["type": "bar", "datasetIndex": 1.0] as O, ["type": "pie", "datasetIndex": 0.0] as O]]),
        ("interactive", xy([["type": "bar", "name": "A", "data": [1.0, 2.0, 3.0, 4.0]] as O, ["type": "line", "name": "B", "data": [1.0, 2.0, 3.0, 4.0]] as O],
                           ["tooltip": ["trigger": "axis", "axisPointer": ["type": "cross"] as O] as O, "legend": ["type": "scroll"] as O, "brush": ["toolbox": ["rect"]] as O,
                            "dataZoom": [["type": "inside"] as O, ["type": "slider"] as O],
                            "toolbox": ["feature": ["restore": O(), "dataZoom": O(), "saveAsImage": O(), "dataView": O(), "magicType": ["type": ["line", "bar", "stack"]] as O,
                                                    "myTool": ["icon": "M0 0L9 0L9 9Z", "onclick": {}] as O] as O] as O,
                            "visualMap": ["min": 0.0, "max": 4.0, "calculable": true] as O, "aria": ["enabled": true, "decal": ["show": true] as O] as O,
                            "graphic": [["type": "group", "children": [["type": "text", "style": ["text": "g"] as O] as O]] as O]])),
        ("axisPointerHandle", ["xAxis": ["type": "category", "data": ["a", "b", "c", "d"], "axisPointer": ["show": true, "value": 1.0, "handle": ["show": true] as O] as O] as O,
                               "yAxis": O(), "series": [["type": "line", "data": [1.0, 2.0, 3.0, 4.0]] as O]]),
        ("timeline", ["baseOption": xy([["type": "bar", "data": [1.0, 2.0, 3.0, 4.0]] as O],
                                       ["grid": O(), "timeline": ["data": ["2020-01-01", "2020-01-02"], "autoPlay": true] as O]) as O,
                      "options": [["series": [["data": [4.0, 3.0, 2.0, 1.0]] as O]] as O, O()]]),
    ]
}

/// A weakly held object of a chart.
private final class TrackedObject {
    weak var object: AnyObject?
    let name: String
    init(_ object: AnyObject) {
        self.object = object
        self.name = String(describing: type(of: object))
    }
}

/// Collects the objects of EChartsKit and ZRenderKit that a chart reaches through stored properties.
private final class ObjectCollector {
    private(set) var objects: [ObjectIdentifier: TrackedObject] = [:]
    private static var isOwnClass: [ObjectIdentifier: Bool] = [:]

    init(_ ec: ECharts) {
        collect(ec)
        // The data that `linkSeriesData` ties together is not reachable through stored properties.
        ec.getModel()?.eachSeries { seriesModel, _ in
            for linked in linkSeriesData.getLinkedDataAll(seriesModel.getData()) {
                if let data = linked.data { self.collect(data) }
            }
        }
        ec.getRoot().traverse { (el: Element) in self.collect(el); return }
    }

    private func isTracked(_ object: AnyObject) -> Bool {
        // The regions belong to the registered map. An element keeps the style, and with it the pattern, it
        // had in the previous update (`saveOldStyle`). The clips belong to the animation of the zrender.
        // An animator that runs keeps the target it has, also when the element has got another style.
        if object is EChartsKit.Region || object is ZRenderKit.Pattern || object is Clip
            || object is StyleAnimationAccessor || object is ShapeAnimationAccessor { return false }
        let cls: AnyClass = type(of: object)
        if let known = Self.isOwnClass[ObjectIdentifier(cls)] { return known }
        let name = String(reflecting: cls)
        let isOwn = name.hasPrefix("EChartsKit.") || name.hasPrefix("ZRenderKit.")
        Self.isOwnClass[ObjectIdentifier(cls)] = isOwn
        return isOwn
    }

    private func collect(_ value: Any) {
        if value is Double || value is String || value is Bool || value is [Double] || value is [String] { return }
        let mirror = Mirror(reflecting: value)
        guard mirror.displayStyle == .class else {
            for child in mirror.children { collect(child.value) }
            return
        }
        let object = value as AnyObject
        guard isTracked(object), objects[ObjectIdentifier(object)] == nil else { return }
        objects[ObjectIdentifier(object)] = TrackedObject(object)
        if object is Animator<Any> { return }
        var current: Mirror? = mirror
        while let m = current {
            // The hidden bags (`makeInner`) of other objects are associated objects and are not reached either. An
            // element has a stored property for them.
            for child in m.children where child.label != "__ecInner" { collect(child.value) }
            current = m.superclassMirror
        }
    }
}

/// A chart, with or without a view that hosts it, and a weak record of all it had.
private final class ChartUnderTest {
    let name: String
    let option: [String: Any]
    private(set) var view: EChartsView?
    private(set) var ec: ECharts!
    private var recorded: [ObjectIdentifier: TrackedObject] = [:]
    /// Objects whose address was used again.
    private var older: [TrackedObject] = []

    init(_ name: String, _ option: [String: Any], hosted: Bool, animationDuration: Double) {
        self.name = name
        let animation: [String: Any] = hosted
            ? ["animationDuration": animationDuration, "animationDurationUpdate": animationDuration]
            : ["animation": false]
        var option = option
        if let base = option["baseOption"] as? [String: Any] {
            option["baseOption"] = base.merging(animation) { $1 }
        }
        else {
            option.merge(animation) { $1 }
        }
        self.option = option
        if hosted {
            let size = CGSize(width: 400, height: 300)
            view = EChartsView(width: 400, height: 300, painter: CALayerPainter(size: size, dpr: 1))
            ec = view!.ec
        }
        else {
            ec = ECharts(width: 400, height: 300)
        }
    }

    func setOption(_ option: [String: Any], notMerge: Bool = false) {
        autoreleasepool {
            if let view = view { view.setOption(option, notMerge: notMerge) }
            else { ec.setOption(option, notMerge: notMerge) }
        }
        interact()
        record()
    }

    /// Lets the pointer and some actions run through the code that keeps elements and models for later.
    private func interact() {
        autoreleasepool {
            for type in ["highlight", "downplay"] {
                var payload = Payload(type: type)
                payload.other = ["seriesIndex": 0.0, "dataIndex": 0.0]
                ec.dispatchAction(payload)
            }
            guard let view = view else { return }
            for x in stride(from: 20.0, to: 400, by: 90) {
                for y in stride(from: 20.0, to: 300, by: 70) {
                    view._injectPointerForTest(type: "mousemove", zrX: x, zrY: y)
                }
            }
            for type in ["mousedown", "mouseup", "click"] {
                view._injectPointerForTest(type: type, zrX: 200, zrY: 150)
            }
            view.zr.animation.update()
        }
    }

    func record() {
        autoreleasepool {
            for (id, tracked) in ObjectCollector(ec).objects {
                if let known = recorded[id] {
                    if known.object != nil { continue }
                    older.append(known)
                }
                recorded[id] = tracked
            }
        }
    }

    func runAnimations() {
        guard let view = view else { return }
        autoreleasepool { view.zr.animation.update() }
        autoreleasepool { _ = view.zr.storage.getDisplayList(true) }
    }

    func dispose() {
        autoreleasepool {
            if let view = view { view.dispose() }
            else { ec.dispose() }
        }
    }

    func drop() {
        autoreleasepool {
            view = nil
            ec = nil
        }
    }

    /// The recorded objects that are alive, but are no part of the chart.
    func survivors(where isIncluded: (AnyObject) -> Bool = { _ in true }) -> [String: Int] {
        return autoreleasepool {
            let current = ec.map { ObjectCollector($0).objects } ?? [:]
            var result: [String: Int] = [:]
            for tracked in older + Array(recorded.values) {
                guard let object = tracked.object, isIncluded(object) else { continue }
                if current[ObjectIdentifier(object)] == nil { result[tracked.name, default: 0] += 1 }
            }
            return result
        }
    }

    var recordedCount: Int { return recorded.count }

    func elements() -> [Element] {
        return recorded.values.compactMap { $0.object as? Element }
    }
}

final class ChartOwnershipTests: XCTestCase {

    private typealias O = [String: Any]

    override class func setUp() {
        super.setUp()
        // The first chart registers the components.
        _ = ECharts(width: 10, height: 10)
        ECharts.registerMap("chartOwnership", ChartOwnershipCases.mapJSON)
    }

    /// Runs `body` for every option without a host, and then hosted in a view with running animations.
    private func check(
        animationDuration: Double = 1, where isIncluded: (AnyObject) -> Bool = { _ in true },
        _ body: (ChartUnderTest) -> Void,
        file: StaticString = #filePath, line: UInt = #line
    ) {
        for hosted in [false, true] {
            let charts = ChartOwnershipCases.all.map { name, option -> ChartUnderTest in
                let chart = ChartUnderTest(name, option, hosted: hosted, animationDuration: animationDuration)
                chart.setOption(chart.option)
                body(chart)
                return chart
            }
            if hosted, charts.contains(where: { $0.view != nil }) {
                // An element that fades out belongs to the chart until its animation (200 ms) has ended.
                charts.forEach { $0.runAnimations() }
                usleep(250_000)
                charts.forEach { $0.runAnimations() }
            }
            for chart in charts {
                XCTAssertGreaterThan(chart.recordedCount, 30, chart.name, file: file, line: line)
                let survivors = chart.survivors(where: isIncluded)
                XCTAssertTrue(
                    survivors.isEmpty,
                    "\(chart.name)\(hosted ? " in a view" : ""): \(survivors.sorted { $0.key < $1.key })",
                    file: file, line: line
                )
            }
        }
    }

    func testTableCoversEverySeriesTypeAndCoordinateSystem() {
        var seriesTypes = Set<String>()
        var options = ""
        for (_, option) in ChartOwnershipCases.all {
            options += "\(option)"
            let base = (option["baseOption"] as? O) ?? option
            for series in (base["series"] as? [Any]) ?? [] {
                if let type = (series as? O)?["type"] as? String { seriesTypes.insert(type) }
            }
        }
        let registered = ComponentModel.getClassesByMainType("series").map { $0.type }
        XCTAssertGreaterThan(registered.count, 20)
        for type in registered {
            let subType = String(type.dropFirst("series.".count))
            XCTAssertTrue(seriesTypes.contains(subType), "no option for \(type)")
        }
        for component in ["xAxis", "polar", "radar", "parallelAxis", "singleAxis", "calendar", "matrix", "geo"] {
            XCTAssertTrue(options.contains("\"\(component)\""), "no option for \(component)")
        }
    }

    func testMergeUpdatesReleaseThePreviousUpdate() {
        check { chart in
            for _ in 0..<3 { chart.setOption(chart.option) }
        }
    }

    func testNotMergeReleasesTheOldModel() {
        check { chart in
            for _ in 0..<3 { chart.setOption(chart.option, notMerge: true) }
        }
    }

    func testClearReleasesEverythingOfTheOldOption() {
        check { chart in
            if chart.view == nil { chart.ec.clear() }
            else { chart.setOption(["series": [Any]()], notMerge: true) }
        }
    }

    /// A registered SVG map keeps a graphic for every chart that shows it, and reuses the ones that are free.
    func testChartGivesItsSVGMapGraphicBack() {
        ECharts.registerMap("chartOwnershipSVG", [
            "svg": "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 10 10\"><path name=\"a\" d=\"M0 0L10 0L10 10Z\"/></svg>"
        ] as O)
        func svgRoots(_ group: Group) -> [GeoSVGGraphicRootGroup] {
            var roots: [GeoSVGGraphicRootGroup] = []
            group.traverse { (element: Element) -> Void in
                if let root = element as? GeoSVGGraphicRootGroup { roots.append(root) }
            }
            return roots
        }
        let option: O = ["animation": false, "geo": ["map": "chartOwnershipSVG"] as O]
        var used: [GeoSVGGraphicRootGroup] = []
        for disposes in [false, false, true, false] {
            autoreleasepool {
                let ec = ECharts(width: 100, height: 100)
                for _ in 0..<2 {
                    ec.setOption(option, notMerge: true)
                    let roots = svgRoots(ec.getRoot())
                    XCTAssertEqual(roots.count, 1)
                    used += roots
                }
                if disposes { ec.dispose() }
            }
        }
        // With notMerge the old and the new view overlap, so there may be two.
        XCTAssertLessThanOrEqual(Set(used.map { ObjectIdentifier($0) }).count, 2)

        // A host may go on painting the elements of a chart that it has dropped.
        let painted = autoreleasepool { () -> Group in
            let ec = ECharts(width: 100, height: 100)
            ec.setOption(option)
            return ec.getRoot()
        }
        XCTAssertEqual(svgRoots(painted).count, 1)
    }

    /// The handler of the zr keeps the element under the pointer until the pointer moves again, and an app may
    /// keep elements too.
    func testKeptElementsDoNotKeepTheOldModel() {
        var elements: [Element] = []
        check(where: {
            $0 is ComponentModel || $0 is GlobalModel || $0 is SeriesData || $0 is Axis || $0 is CoordinateSystem || $0 is CoordinateSystemMaster
                || $0 is ComponentView || $0 is ChartView || $0 is Tree || $0 is Graph
        }) { chart in
            elements += chart.elements()
            chart.setOption(["series": [Any]()], notMerge: true)
        }
        XCTAssertGreaterThan(elements.count, 1000)
    }

    func testSeriesTypeChangeReleasesTheOldSeries() {
        check { chart in
            for type in ["gauge", "funnel", "gauge"] {
                chart.setOption(["series": [["type": type, "data": ChartOwnershipCases.named] as O]])
            }
        }
    }

    func testDisposeReleasesEverything() {
        // The long duration leaves the animations unfinished.
        check(animationDuration: 5000) { chart in
            chart.dispose()
            chart.drop()
        }
    }

    func testDroppedChartReleasesEverything() {
        check(animationDuration: 5000) { chart in
            chart.drop()
        }
    }

    /// A component whose type changes gets a new model and a new view.
    func testComponentTypeChangeReleasesTheOldComponent() {
        let base = ChartOwnershipCases.all.first { $0.0 == "interactive" }!.1
        let changes: [O] = [
            ["xAxis": ["type": "value"] as O, "yAxis": ["type": "category"] as O],
            ["xAxis": ["type": "time"] as O, "yAxis": ["type": "log"] as O],
            ["legend": ["type": "plain"] as O],
            ["legend": ["type": "scroll"] as O],
            ["visualMap": ["type": "piecewise"] as O],
            ["visualMap": ["type": "continuous"] as O],
            ["dataZoom": [["type": "slider"] as O, ["type": "inside"] as O]],
        ]
        let chart = ChartUnderTest("components", base, hosted: false, animationDuration: 0)
        chart.setOption(chart.option)
        for change in changes {
            chart.setOption(change)
            let survivors = chart.survivors()
            XCTAssertTrue(survivors.isEmpty, "\(change): \(survivors)")
        }
    }

    /// An action runs a full update too.
    func testActionsReleaseThePreviousUpdate() {
        let actions: [(String, [O])] = [
            ("interactive", [
                ["type": "legendToggleSelect", "name": "A"], ["type": "legendToggleSelect", "name": "A"],
                ["type": "legendInverseSelect"], ["type": "legendAllSelect"],
                ["type": "dataZoom", "start": 20.0, "end": 60.0], ["type": "restore"],
                ["type": "changeMagicType", "newOption": ["series": [["type": "line"] as O]] as O, "currentType": "line"],
                ["type": "brush", "areas": [["brushType": "rect", "range": [[50.0, 200.0], [50.0, 200.0]], "transformable": true] as O]],
                ["type": "brush", "areas": [O]()],
                ["type": "toggleSelect", "seriesIndex": 0.0, "dataIndex": 0.0],
                ["type": "updateAxisPointer", "currTrigger": "mousemove", "x": 200.0, "y": 150.0],
            ]),
            ("graph", [["type": "legendToggleSelect", "name": "k"], ["type": "legendToggleSelect", "name": "k"], ["type": "graphRoam", "zoom": 2.0]]),
            ("tree", [["type": "treeExpandAndCollapse", "seriesIndex": 0.0, "dataIndex": 1.0], ["type": "treeRoam", "zoom": 2.0]]),
            ("treemap", [["type": "treemapRootToNode", "seriesIndex": 0.0, "targetNodeId": "a"], ["type": "treemapRender"]]),
            ("sunburst", [["type": "sunburstRootToNode", "seriesIndex": 0.0, "targetNode": "a"]]),
            ("map", [["type": "geoRoam", "zoom": 2.0], ["type": "toggleSelect", "seriesIndex": 0.0, "name": "a"]]),
            ("timeline", [["type": "timelineChange", "currentIndex": 1.0], ["type": "timelinePlayChange", "playState": false]]),
            ("parallel", [["type": "axisAreaSelect", "parallelAxisIndex": 0.0, "intervals": [[1.0, 2.0]]]]),
        ]
        for (name, payloads) in actions {
            for hosted in [false, true] {
                let option = ChartOwnershipCases.all.first { $0.0 == name }!.1
                let chart = ChartUnderTest(name, option, hosted: hosted, animationDuration: 1)
                chart.setOption(chart.option)
                for action in payloads {
                    var payload = Payload(type: action["type"] as! String)
                    payload.other = action.filter { $0.key != "type" }
                    autoreleasepool {
                        chart.ec.dispatchAction(payload)
                        chart.view?.syncAfterAction()
                    }
                    chart.record()
                }
                if hosted {
                    chart.runAnimations()
                    usleep(250_000)
                    chart.runAnimations()
                }
                let survivors = chart.survivors()
                XCTAssertTrue(survivors.isEmpty, "\(name)\(hosted ? " in a view" : ""): \(survivors)")
            }
        }
    }

    // MARK: - Handlers of the app

    private static let barOption: O = [
        "animation": false, "xAxis": ["type": "category", "data": ["a", "b"]] as O, "yAxis": O(),
        "series": [["type": "bar", "data": [1.0, 2.0]] as O]
    ]

    func testDisposeReleasesHandlersThatCaptureTheChart() {
        weak var weakChart: ECharts?
        weak var weakView: EChartsView?
        autoreleasepool {
            let ec = ECharts(width: 200, height: 100)
            ec.setOption(Self.barOption)
            ec.on("click") { _ in _ = ec.getModel() }
            ec.on("updated") { _ in _ = ec.getModel() }
            ec.dispose()
            weakChart = ec

            let size = CGSize(width: 200, height: 100)
            let view = EChartsView(width: 200, height: 100, painter: CALayerPainter(size: size, dpr: 1))
            view.setOption(Self.barOption)
            view.ec.on("click") { _ in _ = view.ec }
            view.dispose()
            weakView = view
        }
        XCTAssertNil(weakChart)
        XCTAssertNil(weakView)
    }

    func testHandlerBoundAfterDisposeIsIgnored() {
        weak var weakChart: ECharts?
        autoreleasepool {
            let ec = ECharts(width: 200, height: 100)
            ec.setOption(Self.barOption)
            ec.dispose()
            ec.on("click") { _ in _ = ec.getModel() }
            weakChart = ec
        }
        XCTAssertNil(weakChart)
    }

    func testChartCanBeDisposedByItsOwnHandlers() {
        weak var weakModel: GlobalModel?
        for event in ["legendselectchanged", "updated"] {
            autoreleasepool {
                let ec = ECharts(width: 200, height: 100)
                ec.setOption(Self.barOption.merging(["legend": O()]) { $1 })
                weakModel = ec.getModel()
                ec.on(event) { _ in ec.dispose() }
                var payload = Payload(type: "legendToggleSelect")
                payload.other = ["name": "series0"]
                ec.dispatchAction(payload)
                XCTAssertTrue(ec.isDisposed(), event)
                ec.dispatchAction(payload)
                ec.setOption(Self.barOption)
                ec.resize(width: 100, height: 100)
            }
            XCTAssertNil(weakModel, event)
        }
    }

    // MARK: - Objects that the app keeps

    /// The references from a model to its owner are gone when the chart is gone. Reading them must be safe.
    func testObjectsKeptByTheAppAreUsableWithoutTheirChart() {
        for (name, option) in ChartOwnershipCases.all {
            var seriesModels: [SeriesModel] = []
            var data: [SeriesData] = []
            var providers: [LegendVisualProviderLike] = []
            var names: [[String]] = []
            weak var weakModel: GlobalModel?
            autoreleasepool {
                let ec = ECharts(width: 400, height: 300)
                ec.setOption(option.merging(["animation": false]) { $1 })
                weakModel = ec.getModel()
                seriesModels = ec.getModel()!.getSeries()
                data = seriesModels.flatMap { linkSeriesData.getLinkedDataAll($0.getData()).compactMap { $0.data } }
                providers = seriesModels.compactMap { $0.legendVisualProvider as? LegendVisualProviderLike }
                names = providers.map { $0.getAllNames() }
            }
            XCTAssertNil(weakModel, name)
            for seriesModel in seriesModels {
                XCTAssertNil(seriesModel.ecModel, name)
                XCTAssertNotNil(seriesModel.get("type"), name)
                XCTAssertGreaterThan(seriesModel.getRawData().count(), 0, name)
                _ = seriesModel.isAnimationEnabled()
                _ = seriesModel.getColorFromPalette("a", nil)
            }
            XCTAssertEqual(providers.map { $0.getAllNames() }, names, name)
            seriesModels = []
            for provider in providers {
                XCTAssertEqual(provider.getAllNames(), [], name)
                XCTAssertFalse(provider.containName("a"), name)
                XCTAssertEqual(provider.indexOfName("a"), -1, name)
                XCTAssertNil(provider.getItemVisual(0, "style"), name)
            }
            for list in data {
                for index in 0..<list.count() {
                    _ = list.getName(index)
                    _ = list.getItemModel(index).get("itemStyle")
                    _ = list.getItemVisual(index, "style")
                }
            }
        }
    }

    // MARK: - Single objects

    func testScalesAreReleased() {
        installScaleBreakHelper()
        let breaks = [AxisBreakOption(start: 20.0, end: 80.0, gap: 5.0, isExpanded: nil)]
        let makers: [(String, () -> Scale)] = [
            ("ordinal", { OrdinalScale(OrdinalScaleSetting(ordinalMeta: ["a", "b"])) }),
            ("interval", { IntervalScale() }),
            ("interval, breaks", { IntervalScale(IntervalScaleSetting(breakOption: breaks)) }),
            ("time", { TimeScale(TimeScaleSetting(locale: Model(), useUTC: true)) }),
            ("time, breaks", { TimeScale(TimeScaleSetting(locale: Model(), useUTC: true, breakOption: breaks)) }),
            ("log", { LogScale(LogScaleSetting()) }),
            ("log, breaks", { LogScale(LogScaleSetting(breakOption: breaks)) }),
        ]
        for (name, make) in makers {
            weak var weakScale: Scale?
            autoreleasepool {
                let scale = make()
                scale.setExtent(1, 100)
                _ = scale.normalize(50)
                _ = scale.scale(0.5)
                weakScale = scale
            }
            XCTAssertNil(weakScale, name)
        }
    }

    func testLinkedDataIsReleasedTogether() {
        for name in ["graph", "sankey", "chord", "tree", "treemap", "sunburst"] {
            weak var weakMain: SeriesData?
            weak var weakEdge: SeriesData?
            weak var weakTree: Tree?
            weak var weakGraph: Graph?
            autoreleasepool {
                let ec = ECharts(width: 400, height: 300)
                let option = ChartOwnershipCases.all.first { $0.0 == name }!.1
                ec.setOption(option.merging(["animation": false]) { $1 })
                let data = ec.getModel()!.getSeriesByIndex(0)!.getData()
                weakMain = data
                weakTree = data.tree
                weakGraph = data.graph
                weakEdge = data.graph?.edgeData
                XCTAssertTrue(weakTree != nil || (weakGraph != nil && weakEdge != nil), name)
                ec.setOption(option)
                XCTAssertNotNil(ec.getModel()?.getSeriesByIndex(0)?.getData().count(), name)
            }
            XCTAssertNil(weakMain, name)
            XCTAssertNil(weakEdge, name)
            XCTAssertNil(weakTree, name)
            XCTAssertNil(weakGraph, name)
        }
    }

    // MARK: - Things a view keeps over updates

    func testAxisPointersOfRemovedAxesAreRemoved() {
        let size = CGSize(width: 400, height: 300)
        let view = EChartsView(width: 400, height: 300, painter: CALayerPainter(size: size, dpr: 1))
        let before = view.zr.storage.getRoots().count
        view.setOption(Self.barOption.merging(["tooltip": ["trigger": "axis"] as O]) { $1 })
        view._injectPointerForTest(type: "mousemove", zrX: 150, zrY: 150)
        XCTAssertGreaterThan(view.zr.storage.getRoots().count, before + 1, "the pointer is shown")
        view.setOption(["animation": false, "series": [["type": "pie", "data": ChartOwnershipCases.named] as O]], notMerge: true)
        let pointers = view.zr.storage.getRoots().filter { root in
            var found = false
            root.traverse { (el: Element) in if el is Line { found = true }; return }
            return found && root !== view.ec.getRoot()
        }
        XCTAssertTrue(pointers.isEmpty, "\(pointers)")
        view.dispose()
    }

    func testDisabledRoamControllerReleasesTheModel() {
        let size = CGSize(width: 400, height: 300)
        let view = EChartsView(width: 400, height: 300, painter: CALayerPainter(size: size, dpr: 1))
        for name in ["graph", "tree", "map", "geoScatter"] {
            weak var weakSeries: SeriesModel?
            autoreleasepool {
                let option = ChartOwnershipCases.all.first { $0.0 == name }!.1
                view.setOption(option.merging(["animation": false]) { $1 }, notMerge: true)
                weakSeries = view.ec.getModel()?.getSeriesByIndex(0)
                XCTAssertNotNil(weakSeries)
                view.setOption(Self.barOption, notMerge: true)
                _ = view.zr.storage.getDisplayList(true)
            }
            XCTAssertNil(weakSeries, name)
        }
        view.dispose()
    }

    /// The pieces of the previous update are asked for their node ids in the next one, when the old tree has no
    /// other owner any more.
    func testSunburstReplacesItsPiecesWithNewData() {
        let ec = ECharts(width: 400, height: 300)
        func option(_ names: [String]) -> O {
            let children = names.map { ["name": $0, "value": 1.0] as O }
            return ["animation": false, "series": [["type": "sunburst", "data": children] as O]]
        }
        func shownNames() -> Set<String> {
            var names = Set<String>()
            ec.getRoot().traverse { (el: Element) in
                if let piece = el as? SunburstPiece, let name = piece.node?.name { names.insert(name) }
                return
            }
            return names
        }
        for names in [["a", "b"], ["b", "c", "d"], ["e"], ["a", "b", "c"]] {
            autoreleasepool { ec.setOption(option(names)) }
            XCTAssertTrue(shownNames().isSuperset(of: names), "\(names): \(shownNames())")
            XCTAssertTrue(shownNames().subtracting(names).allSatisfy { $0.isEmpty }, "\(names): \(shownNames())")
        }
    }
}
#endif
