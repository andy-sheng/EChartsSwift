// The shortcuts for a line with many points must end in the same shapes as the general path.
import XCTest
import ZRenderKit
@testable import EChartsKit

final class LargeLineViewTests: XCTestCase {

    private typealias Option = [String: Any]

    private func elements<T: Element>(_ ec: ECharts, _ type: T.Type) -> [T] {
        var result: [T] = []
        _ = ec.getRoot().traverse { el in
            if let el = el as? T { result.append(el) }
            return false
        }
        return result
    }

    private func zoomAction(_ start: Double, _ end: Double) -> Payload {
        var payload = Payload(type: "dataZoom")
        payload.other["start"] = start
        payload.other["end"] = end
        return payload
    }

    private func text(_ points: [Double]) -> String { points.map { "\($0)" }.joined(separator: ",") }

    /// The points of every line and area of the chart.
    private func shapes(_ ec: ECharts) -> [String] {
        elements(ec, ECPolyline.self).compactMap { $0.shape as? ECPolylineShape }.map { text($0.points) }
            + elements(ec, ECPolygon.self).compactMap { $0.shape as? ECPolygonShape }
                .flatMap { [text($0.points), text($0.stackedOnPoints)] }
    }

    private func option(animation: Bool, series: Option, count: Int = 40) -> Option {
        func values(_ seed: Int) -> [Double] {
            (0..<count).map { $0 % 11 == 7 ? Double.nan : Double(($0 * 37 + seed) % 23) - 5 }
        }
        return [
            "animation": animation,
            "animationThreshold": 1.0,
            "xAxis": ["type": "category", "data": (0..<count).map { "c\($0)" }] as Option,
            "yAxis": ["type": "value"] as Option,
            "dataZoom": [["type": "inside", "start": 0.0, "end": 100.0]] as [Option],
            "series": [0, 9].map { seed in
                series.merging(["type": "line", "data": values(seed)]) { $1 }
            }
        ]
    }

    /// `animation: true` with more points than `animationThreshold` takes the shortcut of `_doUpdateAnimation`,
    /// `animation: false` does not call that function.
    func testUpdateWithoutAnimationMatches() throws {
        for series: Option in [
            [:], ["areaStyle": [:] as Option], ["areaStyle": [:] as Option, "stack": "a"],
            ["step": "middle", "areaStyle": [:] as Option], ["step": "end", "connectNulls": true],
            ["smooth": true, "areaStyle": ["origin": "start"] as Option]
        ] {
            let charts = [true, false].map { animation -> ECharts in
                let ec = ECharts(width: 480, height: 320)
                ec.setOption(option(animation: animation, series: series))
                return ec
            }
            XCTAssertEqual(shapes(charts[0]), shapes(charts[1]))
            for zoom in [[25.0, 75], [40, 90], [0, 30], [0, 100]] {
                var before: [String] = []
                for ec in charts {
                    before = shapes(ec)
                    ec.dispatchAction(zoomAction(zoom[0], zoom[1]))
                }
                XCTAssertEqual(shapes(charts[0]), shapes(charts[1]), "\(series) \(zoom)")
                XCTAssertNotEqual(shapes(charts[0]), before)
                for line in elements(charts[0], ECPolyline.self) {
                    XCTAssertTrue(line.animators.isEmpty)
                }
            }
        }
    }

    func testTheBaseLineOfAnAreaMatchesGetStackedOnPoint() throws {
        for horizontal in [false, true] {
            for stack in [false, true] {
                var option = option(animation: false, series: ["areaStyle": [:] as Option])
                if stack {
                    option["series"] = (option["series"] as? [Option])?.map { $0.merging(["stack": "s"]) { $1 } }
                }
                if horizontal { (option["xAxis"], option["yAxis"]) = (option["yAxis"], option["xAxis"]) }
                let ec = ECharts(width: 480, height: 320)
                ec.setOption(option)
                let polygons = elements(ec, ECPolygon.self).compactMap { $0.shape as? ECPolygonShape }
                XCTAssertEqual(polygons.count, 2)
                for (i, polygon) in polygons.enumerated() {
                    let series = try XCTUnwrap(ec.getModel()?.getSeriesByIndex(Double(i)))
                    let data = series.getData()
                    let coordSys = try XCTUnwrap(LineCoordSys.from(series.coordinateSystem))
                    let info = prepareDataCoordInfo(coordSys, data, nil)
                    XCTAssertEqual(info.baseDataOffset, horizontal ? 1 : 0)
                    let expected = (0..<data.count()).flatMap { getStackedOnPoint(info, coordSys, data, $0) }
                    XCTAssertTrue([text(expected), text(reversedPairs(expected))].contains(text(polygon.stackedOnPoints)),
                                  "horizontal: \(horizontal), stack: \(stack), series: \(i)")
                }
            }
        }
    }

    private func reversedPairs(_ points: [Double]) -> [Double] {
        stride(from: points.count - 2, through: 0, by: -2).flatMap { [points[$0], points[$0 + 1]] }
    }

    // MARK: - The shadow of the slider

    /// The points of the shadow: the largest polygon and polyline of the chart that are not of a series.
    private func shadow(_ ec: ECharts) -> [String] {
        elements(ec, Polygon.self).compactMap { $0.shape as? PolygonShape }.map { "\($0.points ?? [])" }
            + elements(ec, Polyline.self).compactMap { $0.shape as? PolylineShape }.map { "\($0.points ?? [])" }
    }

    func testTheShadowOfTheSliderFollowsTheData() {
        func option(_ data: Any, _ xAxis: String) -> Option {
            [
                "animation": false,
                "xAxis": ["type": xAxis] as Option, "yAxis": ["type": "value"] as Option,
                "dataZoom": [["type": "slider"]] as [Option],
                "series": [["type": "line", "data": data, "showSymbol": false]] as [Option]
            ]
        }
        func rows(_ seed: Int) -> [[Double]] {
            (0..<900).map { [Double($0) * 1000, $0 % 100 < 7 ? Double.nan : Double(($0 * 31 + seed) % 17)] }
        }
        for xAxis in ["value", "time"] {
            let ec = ECharts(width: 480, height: 320)
            ec.setOption(option(rows(0), xAxis))
            let first = shadow(ec)
            XCTAssertTrue(first.contains { $0.count > 1000 })

            // `[[Any]]` with an item that is not a number is read value by value.
            let general = ECharts(width: 480, height: 320)
            general.setOption(option(rows(0).map { $0.map { $0.isNaN ? "-" as Any : $0 } }, xAxis))
            XCTAssertEqual(shadow(general), first)

            // The cached points stay for another window, and only for the same data and size.
            ec.dispatchAction(zoomAction(20, 60))
            XCTAssertEqual(shadow(ec), first)
            for (change, size) in [(rows(5), 480.0), (rows(5), 400), (rows(0), 480)] {
                ec.resize(width: size, height: 320)
                ec.setOption(option(change, xAxis))
                let fresh = ECharts(width: size, height: 320)
                fresh.setOption(option(change, xAxis))
                XCTAssertEqual(shadow(ec), shadow(fresh))
            }
        }
    }
}
