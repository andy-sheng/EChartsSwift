// universalTransition (animation/universalTransition.swift + morphTransitionHelper.swift + core/lifecycle.swift):
// two series that share an `id` (or `universalTransition.seriesKey`) and set `universalTransition: true`
// MORPH into each other across a setOption, instead of cross-fading. This is the option shape of the
// official `map-bar-morph` example (a `map` series flipped to a `bar` series with `setOption(opt, true)`),
// reduced to a 3-region toy map so the test is self-contained.
//
// What is asserted: the incoming series' Paths are real zrender morph targets (`isMorphing` /
// `isCombineMorphing`), the morph runs in BOTH directions (map→bar and bar→map), stepping the animation
// clip actually moves the path geometry from the source shape to the target shape, and a series WITHOUT
// `universalTransition` does not morph (the feature is opt-in, not always-on).
import XCTest
@testable import EChartsKit
@testable import ZRenderKit

final class UniversalTransitionTests: XCTestCase {

    private func sunburstDataFills(_ ec: ECharts) -> [String: String] {
        var fills: [String: String] = [:]
        guard let series = ec.getModel()?.getSeries().first(where: { $0.subType == "sunburst" }) else {
            return fills
        }
        let data = series.getData()
        for dataIndex in 0..<data.count() {
            guard let style = data.getItemVisual(dataIndex, "style") as? [String: Any],
                  case let .color(fill)? = style["fill"] as? EChartsKit.ZRColor else { continue }
            fills[data.getName(dataIndex)] = fill
        }
        return fills
    }

    func test_treemap_to_sunburst_transition_preserves_final_palette_by_node() throws {
        let data: [Any] = [
            ["name": "Smallest", "value": 30.0],
            ["name": "Largest", "value": 90.0, "children": [
                ["name": "Largest A", "value": 50.0],
                ["name": "Largest B", "value": 40.0]
            ]] as [String: Any],
            ["name": "Middle", "value": 60.0, "children": [
                ["name": "Middle A", "value": 35.0],
                ["name": "Middle B", "value": 25.0]
            ]] as [String: Any]
        ]
        func option(_ type: String, _ universalTransition: Bool) -> [String: Any] {
            [
                "animation": true,
                "series": [[
                    "id": "tree",
                    "type": type,
                    "animationDurationUpdate": 1000.0,
                    "universalTransition": universalTransition,
                    "data": data
                ] as [String: Any]]
            ]
        }

        let direct = EChartsView(width: 520, height: 320)
        direct.setOption(option("sunburst", false))
        let expected = ["Largest": "#5070dd", "Middle": "#b6d634", "Smallest": "#505372"]
        let directTopLevel = sunburstDataFills(direct.ec).filter { expected[$0.key] != nil }
        XCTAssertEqual(directTopLevel, expected,
                       "sunburst palette assignment must follow its value-sorted layout order")

        let transitioned = EChartsView(width: 520, height: 320)
        transitioned.setOption(option("treemap", true))
        transitioned.setOption(option("sunburst", true))
        let transitionedTopLevel = sunburstDataFills(transitioned.ec).filter { expected[$0.key] != nil }
        XCTAssertEqual(transitionedTopLevel, expected,
                       "universalTransition must finish on the authored sunburst palette for each node")
    }

    func test_treemap_to_sunburst_keeps_the_old_authored_container_transform_for_morph_source() throws {
        let data: [Any] = [
            ["name": "A", "value": 60.0],
            ["name": "B", "value": 40.0]
        ]
        let view = EChartsView(width: 520, height: 360)
        view.setOption([
            "animation": true,
            "series": [[
                "id": "tree", "type": "treemap",
                "left": 40.0, "top": 100.0, "width": 440.0, "height": 180.0,
                "animationDurationUpdate": 1000.0,
                "universalTransition": true,
                "data": data
            ] as [String: Any]]
        ])

        let treemap = try XCTUnwrap(
            view.ec.getModel()?.getSeriesByIndex(0) as? TreemapSeriesModel
        )
        let aIndex = treemap.getData().indexOfName("A")
        let aGroup = try XCTUnwrap(treemap.getData().getItemGraphicEl(aIndex) as? Group)
        var oldContent: Rect?
        _ = aGroup.traverse { element in
            if let rect = element as? Rect, !getMorphInner(rect).disableMorphing {
                oldContent = rect
            }
            return false
        }
        let source = try XCTUnwrap(oldContent)
        _ = source.getComputedTransform()
        let before = source.transformCoordToGlobal(0, 0)
        XCTAssertGreaterThanOrEqual(before[0], 40,
                                    "the treemap source must include its authored left offset")
        XCTAssertGreaterThanOrEqual(before[1], 100,
                                    "the treemap source must include its authored top offset")

        view.setOption([
            "animation": true,
            "series": [[
                "id": "tree", "type": "sunburst",
                "radius": ["20%", "90%"],
                "animationDurationUpdate": 1000.0,
                "universalTransition": true,
                "data": data
            ] as [String: Any]]
        ], notMerge: true)

        // Upstream prepareView removes the dead ChartView root and calls dispose; it does not call
        // ChartView.remove. Universal transition still owns the old SeriesData and reads each source
        // path through its complete parent transform chain. Clearing TreemapView's container here
        // detached the old node hierarchy and made the official transition start at (0, 0).
        // The first frame of the morph is the old tile, at its old place on the canvas.
        let firstFrames = paths(view.ec, Sector.self).filter { isMorphing($0) }.compactMap { sector -> BoundingRect? in
            sector.__morphT = 0
            sector.dirtyShape()
            guard let rect = sector.getBoundingRect()?.clone() else { return nil }
            if let transform = sector.getComputedTransform() { rect.applyTransform(transform) }
            return rect
        }
        XCTAssertFalse(firstFrames.isEmpty)
        for rect in firstFrames {
            XCTAssertGreaterThanOrEqual(rect.x, 39)
            XCTAssertGreaterThanOrEqual(rect.y, 99)
        }
        XCTAssertTrue(
            firstFrames.contains { abs($0.x - before[0]) < 3 && abs($0.y - before[1]) < 3 }, "\(firstFrames), \(before)"
        )

        let incoming = paths(view.ec, Sector.self)
        XCTAssertFalse(incoming.isEmpty)
        XCTAssertTrue(incoming.contains { isMorphing($0) || isCombineMorphing($0) },
                      "the preserved treemap paths must be consumed by the incoming sunburst morph")
    }

    // 3 side-by-side square regions (same shape as GeoRenderTests' toy map).
    private func makeToyGeoJSON() -> [String: Any] {
        func feature(_ name: String, _ lng0: Double, _ lng1: Double) -> [String: Any] {
            [
                "type": "Feature",
                "properties": ["name": name] as [String: Any],
                "geometry": [
                    "type": "Polygon",
                    "coordinates": [[[lng0, 0.0], [lng1, 0.0], [lng1, 10.0], [lng0, 10.0], [lng0, 0.0]]]
                ] as [String: Any]
            ]
        }
        return [
            "type": "FeatureCollection",
            "features": [feature("West", 0.0, 10.0),
                         feature("Central", 10.0, 20.0),
                         feature("East", 20.0, 30.0)] as [Any]
        ]
    }

    private let names = ["West", "Central", "East"]
    private let values: [Double] = [500000.0, 2000000.0, 9000000.0]

    /// `mapOption` — the example's map half (series id 'population', universalTransition on).
    private func mapOption(_ universalTransition: Bool = true) -> [String: Any] {
        let data: [Any] = zip(names, values).map { ["name": $0.0, "value": $0.1] as [String: Any] }
        return [
            "animation": true,
            "series": [[
                "id": "population",
                "type": "map",
                "map": "toyUT",
                "animationDurationUpdate": 1000.0,
                "universalTransition": universalTransition,
                "data": data
            ] as [String: Any]]
        ]
    }

    /// `barOption` — the example's bar half (same series id, same data order).
    private func barOption(_ universalTransition: Bool = true) -> [String: Any] {
        [
            "animation": true,
            "xAxis": ["type": "value"] as [String: Any],
            "yAxis": ["type": "category", "data": names] as [String: Any],
            "animationDurationUpdate": 1000.0,
            "series": [[
                "id": "population",
                "type": "bar",
                "data": values,
                "universalTransition": universalTransition
            ] as [String: Any]]
        ]
    }

    private func paths<T: Path>(_ ec: ECharts, _ type: T.Type) -> [T] {
        var found: [T] = []
        _ = ec.getRoot().traverse { el in
            if let p = el as? T { found.append(p) }
            return false
        }
        return found
    }

    // map → bar: every bar Rect is a live morph target whose source is its state's polygon.
    func test_map_to_bar_morphs() throws {
        ECharts.registerMap("toyUT", makeToyGeoJSON())

        let view = EChartsView(width: 520, height: 320)
        view.setOption(mapOption())                     // myChart.setOption(mapOption)
        view.setOption(barOption(), notMerge: true)     // setInterval → myChart.setOption(barOption, true)

        let bars = paths(view.ec, Rect.self)
        XCTAssertEqual(bars.count, names.count, "one bar per data item")
        for bar in bars {
            XCTAssertTrue(isMorphing(bar) || isCombineMorphing(bar),
                          "each bar must MORPH from its map region (universalTransition), not cross-fade")
        }

        // Stepping the morph clip moves the geometry from the region polygon to the bar rect.
        let probe = bars[0]
        let clip = try XCTUnwrap(probe.animators.first?.getClip(), "no morph animator on the bar")
        _ = clip.step(0, 0)
        let atStart = try XCTUnwrap(probe.getBoundingRect())
        _ = clip.step(500, 500)
        let atMid = try XCTUnwrap(probe.getBoundingRect())
        _ = clip.step(1000, 500)
        let atEnd = try XCTUnwrap(probe.getBoundingRect())

        XCTAssertEqual(probe.__morphT, 1.0, accuracy: 1e-9, "the morph runs to completion")
        XCTAssertNotEqual(atStart.width, atMid.width, "geometry must move while the morph runs")
        XCTAssertNotEqual(atMid.width, atEnd.width, "geometry must keep moving to the bar shape")
        // The end state is the bar's own rect (its final shape), the start state is not.
        let barShape = try XCTUnwrap(probe.shape as? RectShape)
        XCTAssertEqual(atEnd.width, Swift.abs(barShape.width), accuracy: 1e-6,
                       "the morph lands exactly on the bar's final rect")
        XCTAssertNotEqual(atStart.width, Swift.abs(barShape.width), accuracy: 1e-6,
                          "the morph starts from the map region, not from the bar")
    }

    // bar → map: the round trip morphs too (the region CompoundPaths become morph targets).
    func test_bar_to_map_morphs() throws {
        ECharts.registerMap("toyUT", makeToyGeoJSON())

        let view = EChartsView(width: 520, height: 320)
        view.setOption(barOption())
        view.setOption(mapOption(), notMerge: true)

        let regions = paths(view.ec, CompoundPath.self)
        XCTAssertEqual(regions.count, names.count, "one region CompoundPath per feature")
        for region in regions {
            XCTAssertTrue(isMorphing(region) || isCombineMorphing(region),
                          "each map region must MORPH back from its bar")
        }
    }

    // MANY-TO-ONE (`combineMorph`): the `scatter-aggregate-bar` shape — two scatter series
    // (dataGroupId 'female'/'male') collapse into ONE bar series whose items carry the matching
    // `groupId` and whose `universalTransition.seriesKey` is the array of both old series' keys.
    func test_many_to_one_combine_morphs() throws {
        let view = EChartsView(width: 520, height: 320)
        view.setOption([
            "animation": true,
            "xAxis": ["scale": true] as [String: Any],
            "yAxis": ["scale": true] as [String: Any],
            "series": [
                ["type": "scatter", "id": "female", "dataGroupId": "female",
                 "animationDurationUpdate": 1000.0,
                 "universalTransition": ["enabled": true] as [String: Any],
                 "data": [[161.2, 51.6], [167.5, 59.0], [159.5, 49.2]]] as [String: Any],
                ["type": "scatter", "id": "male", "dataGroupId": "male",
                 "animationDurationUpdate": 1000.0,
                 "universalTransition": ["enabled": true] as [String: Any],
                 "data": [[174.0, 65.6], [175.3, 71.8], [193.5, 80.7]]] as [String: Any]
            ]
        ])
        view.setOption([
            "animation": true,
            "xAxis": ["type": "category", "data": ["Female", "Male"]] as [String: Any],
            "yAxis": ["type": "value"] as [String: Any],
            "animationDurationUpdate": 1000.0,
            "series": [[
                "type": "bar", "id": "total",
                "universalTransition": ["enabled": true,
                                        "seriesKey": ["female", "male"],
                                        "divideShape": "clone"] as [String: Any],
                "data": [["value": 162.7, "groupId": "female"] as [String: Any],
                         ["value": 180.9, "groupId": "male"] as [String: Any]]
            ] as [String: Any]]
        ], notMerge: true)

        let bars = paths(view.ec, Rect.self)
        XCTAssertEqual(bars.count, 2, "two aggregated bars")
        for bar in bars {
            // 3 symbols → 1 bar is the `combineMorph` branch of applyMorphAnimation (fromIsMany).
            XCTAssertTrue(isCombineMorphing(bar),
                          "each bar must COMBINE-morph from its group's 3 scatter symbols")
        }
    }

    // ONE-TO-MANY (`separateMorph`): the `bar-drilldown` shape — one bar (groupId 'fruits') splits
    // into the child series' bars (dataGroupId 'fruits'), keyed parent→child.
    func test_one_to_many_separate_morphs() throws {
        let view = EChartsView(width: 520, height: 320)
        view.setOption([
            "animation": true,
            "xAxis": ["type": "category", "data": ["Fruits", "Veg"]] as [String: Any],
            "yAxis": ["type": "value"] as [String: Any],
            "animationDurationUpdate": 1000.0,
            "series": [["type": "bar", "id": "main",
                        "universalTransition": true,
                        "data": [["value": 6.0, "groupId": "fruits"] as [String: Any],
                                 ["value": 4.0, "groupId": "veg"] as [String: Any]]] as [String: Any]]
        ])
        view.setOption([
            "animation": true,
            "xAxis": ["type": "category", "data": ["Apple", "Pear", "Plum"]] as [String: Any],
            "yAxis": ["type": "value"] as [String: Any],
            "animationDurationUpdate": 1000.0,
            "series": [["type": "bar", "id": "main",
                        "dataGroupId": "fruits",
                        "universalTransition": true,
                        "data": [3.0, 2.0, 1.0]] as [String: Any]]
        ], notMerge: true)

        let bars = paths(view.ec, Rect.self)
        // The 3 child bars morph out of the parent 'fruits' bar (which `removeEl` detached as the morph
        // source). The unmatched 'veg' parent bar is still in the group, fading out (a 'leave'-scoped
        // animator) — that is the normal basicTransition leave, not a morph.
        let morphing = bars.filter { isMorphing($0) || isCombineMorphing($0) }
        XCTAssertEqual(morphing.count, 3, "each child bar must SEPARATE-morph out of the parent bar")
        for leftover in bars where !(isMorphing(leftover) || isCombineMorphing(leftover)) {
            XCTAssertNotNil(leftover.animators.first { $0.scope == "leave" },
                            "a non-morphing leftover must be an element on its way out (fade-out)")
        }
    }

    // Opt-in: without `universalTransition` the same option flip does NOT morph.
    func test_no_morph_without_universal_transition() {
        ECharts.registerMap("toyUT", makeToyGeoJSON())

        let view = EChartsView(width: 520, height: 320)
        view.setOption(mapOption(false))
        view.setOption(barOption(false), notMerge: true)

        let bars = paths(view.ec, Rect.self)
        XCTAssertGreaterThan(bars.count, 0, "bars still render")
        for bar in bars {
            XCTAssertFalse(isMorphing(bar) || isCombineMorphing(bar),
                           "universalTransition is opt-in — no morph without it")
        }
    }
}
