// The order in which components are created, laid out and painted when their z / zlevel are equal comes
// from the registration order of the main types. The expected lists are what
// `echarts.ComponentModel.getAllClassMainTypes()` / `topologicalTravel` return in upstream's dist build,
// without the main types that are not ported (`thumbnail`, and the nameless 'component' that upstream
// registers by accident for the abstract ParallelAxisModel).

import XCTest
@testable import EChartsKit
import ZRenderKit

final class ComponentRegistrationOrderTests: XCTestCase {

    private static let upstreamMainTypes = [
        "series", "grid", "xAxis", "yAxis", "radar", "geo", "parallel", "parallelAxis", "axisPointer", "polar",
        "angleAxis", "radiusAxis", "singleAxis", "calendar", "matrix", "graphic", "toolbox", "dataZoom",
        "tooltip", "brush", "title", "timeline", "markPoint", "markLine", "markArea", "legend", "visualMap",
        "dataset",
    ]
    private static let upstreamTravelOrder = [
        "dataset", "timeline", "title", "toolbox", "graphic", "matrix", "calendar", "singleAxis", "radiusAxis",
        "angleAxis", "polar", "axisPointer", "tooltip", "parallelAxis", "parallel", "geo", "radar", "yAxis",
        "xAxis", "grid", "series", "visualMap", "legend", "markArea", "markLine", "markPoint", "brush",
        "dataZoom",
    ]

    func testMainTypesFollowUpstreamInstallOrder() throws {
        ECharts.installOnce()
        let known = Set(Self.upstreamMainTypes)
        // Other tests may have registered their own throw-away main types in this process.
        let mainTypes = ComponentModel.getAllClassMainTypes().filter { known.contains($0) }
        XCTAssertEqual(mainTypes, Self.upstreamMainTypes)

        var travelled: [String] = []
        try ComponentModel.topologicalTravel(mainTypes, mainTypes, { type, _ in travelled.append(type) })
        XCTAssertEqual(travelled, Self.upstreamTravelOrder)
    }

    func testSubTypesKeepRegistrationOrder() {
        final class A: ComponentModel { override class var type: ComponentFullType { "croOrder.zzz" } }
        final class B: ComponentModel { override class var type: ComponentFullType { "croOrder.aaa" } }
        final class C: ComponentModel { override class var type: ComponentFullType { "croOrder.mmm" } }
        let manager = clazz.enableClassManagement()
        manager.registerClass(A.self)
        manager.registerClass(B.self)
        manager.registerClass(C.self)
        manager.registerClass(A.self)   // registering again keeps the position, like assigning a JS key
        XCTAssertEqual(manager.getClassesByMainType("croOrder").map { $0.type },
                       ["croOrder.zzz", "croOrder.aaa", "croOrder.mmm"])
    }

    /// `visualMap` is created before `legend`, and `legend` before `markPoint` (all depend on series).
    func testComponentsAreCreatedInTravelOrder() {
        let ec = ECharts(width: 400, height: 300)
        ec.setOption([
            "legend": [:] as [String: Any],
            "title": ["text": "t"],
            "tooltip": [:] as [String: Any],
            "visualMap": ["min": 0.0, "max": 10.0],
            "toolbox": [:] as [String: Any],
            "xAxis": ["type": "category", "data": ["a", "b"]],
            "yAxis": [:] as [String: Any],
            "series": [["type": "bar", "data": [1.0, 2.0]] as [String: Any]],
        ])
        var created: [String] = []
        ec.getModel()!.eachComponent { mainType, _, _ in created.append(mainType) }
        // `initBase` seeds the components map with an empty `series` list, so series are listed first.
        let expected = ["series"] + Self.upstreamTravelOrder.filter { $0 != "series" && created.contains($0) }
        XCTAssertEqual(created, expected)
        ec.dispose()
    }
}
