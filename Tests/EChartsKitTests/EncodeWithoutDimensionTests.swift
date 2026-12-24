import XCTest
@testable import EChartsKit
@testable import ZRenderKit

/// `encode: { x: -1 }` leaves a coordinate without a column of the data. The items have no position then
/// and are not drawn, as in echarts.js.
final class EncodeWithoutDimensionTests: XCTestCase {

    private func chart(_ type: String, _ coordinates: [String: Any], _ encode: [String: Any], _ extra: [String: Any] = [:]) -> ECharts {
        let chart = ECharts(width: 400, height: 300)
        var series: [String: Any] = ["type": type, "encode": encode, "data": [[1, 2, 3], [2, 3, 4], [3, 1, 2]]]
        series.merge(extra) { $1 }
        var option = coordinates
        option["animation"] = false
        option["series"] = [series]
        chart.setOption(option)
        return chart
    }

    private let systems: [(name: String, option: [String: Any], dims: [String])] = [
        ("cartesian2d", ["xAxis": [String: Any](), "yAxis": [String: Any]()], ["x", "y"]),
        ("polar", ["polar": [String: Any](), "angleAxis": [String: Any](), "radiusAxis": [String: Any]()], ["radius", "angle"]),
        ("singleAxis", ["singleAxis": [String: Any]()], ["single"]),
        ("matrix", ["matrix": ["x": ["data": ["1", "2", "3"]], "y": ["data": ["1", "2", "3"]]]], ["x", "y"])
    ]

    func testNothingIsDrawnWithoutAPosition() {
        for type in ["scatter", "effectScatter", "bar", "line", "pictorialBar"] {
            for system in systems {
                if ["bar", "line"].contains(type), !["cartesian2d", "polar"].contains(system.name) { continue }
                if type == "pictorialBar", system.name != "cartesian2d" { continue }
                for missing in [[system.dims[0]], [system.dims.last!], system.dims] {
                    let encode = Dictionary(uniqueKeysWithValues: missing.map { ($0, -1 as Any) })
                    for large in [false, true] {
                        let chart = chart(type, system.option, encode, ["coordinateSystem": system.name, "large": large, "largeThreshold": 1])
                        let data = (chart.getModel()?.getSeriesByIndex(0))!.getData()
                        for i in 0..<data.count() {
                            guard let el = data.getItemGraphicEl(i), let rect = el.getBoundingRect() else { continue }
                            el.updateTransform()
                            let center = [rect.x + (el.transform?[4] ?? el.x), rect.y + (el.transform?[5] ?? el.y)]
                            XCTAssertFalse(center.allSatisfy { $0.isFinite } && rect.width > 0, "\(type) on \(system.name) without \(missing), large: \(large)")
                        }
                        chart.dispose()
                    }
                }
            }
        }
    }

    func testAnEffectScatterOnAMatrixIsDrawn() {
        let chart = chart("effectScatter", systems[3].option, [:], ["coordinateSystem": "matrix", "data": [["1", "2", 5], ["3", "1", 6]]])
        defer { chart.dispose() }
        let data = (chart.getModel()?.getSeriesByIndex(0))!.getData()
        for i in 0..<2 {
            guard let el = data.getItemGraphicEl(i) else { return XCTFail("item \(i) is not drawn") }
            let expected = data.getItemLayout(i) as? [Double]
            XCTAssertEqual([el.x, el.y], expected)
        }
    }
}
