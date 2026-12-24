// What a caller gets that knows a coordinate system only by its protocol: `chart.convertToPixel`, the rect that the
// dataZoom slider is aligned to, the area that clips a series. The values were taken from echarts.js.

import XCTest
@testable import EChartsKit
@testable import ZRenderKit

final class CoordinateSystemMasterTests: XCTestCase {

    private typealias Option = [String: Any]

    private func makeGeoChart(_ geo: Option = [:], _ series: [Option] = []) -> ECharts {
        ECharts.registerMap("CoordinateSystemMasterTests", [
            "type": "FeatureCollection",
            "features": [[
                "type": "Feature", "properties": ["name": "square"] as Option,
                "geometry": [
                    "type": "Polygon", "coordinates": [[[0, 0], [10, 0], [10, 10], [0, 10], [0, 0]]]
                ] as Option
            ] as Option]
        ] as Option)
        let ec = ECharts(width: 400, height: 300)
        ec.setOption([
            "animation": false,
            "geo": ["map": "CoordinateSystemMasterTests", "aspectScale": 1, "left": 100, "top": 50,
                    "width": 200, "height": 200].merging(geo) { $1 },
            "singleAxis": ["left": 20, "right": 20, "top": 260, "bottom": 20, "min": 0, "max": 10] as Option,
            "series": series
        ])
        return ec
    }

    private func assertPoint(_ point: Any?, _ expected: [Double], line: UInt = #line) {
        guard let point = point as? [Double], point.count == 2 else { return XCTFail("\(point ?? "nil")", line: line) }
        for i in 0..<2 {
            if expected[i].isNaN { XCTAssertTrue(point[i].isNaN, "\(point)", line: line) }
            else { XCTAssertEqual(point[i], expected[i], accuracy: 1e-9, line: line) }
        }
    }

    func testConvertOnAGeo() {
        let ec = makeGeoChart()
        assertPoint(ec.convertToPixel(["geoIndex": 0], [5.0, 5.0]), [200, 150])
        assertPoint(ec.convertToPixel(["geoIndex": 0], "square"), [200, 150])
        assertPoint(ec.convertToPixel("geo", [1, 2]), [120, 210])
        assertPoint(ec.convertFromPixel(["geoIndex": 0], [120, 60]), [1, 9.5])
        XCTAssertNil(ec.convertToPixel(["geoIndex": 3], [1.0, 2.0]))
    }

    func testAValueThatIsNotAPointOfTheGeo() {
        let ec = makeGeoChart()
        assertPoint(ec.convertToPixel(["geoIndex": 0], [5.0]), [.nan, .nan])
        assertPoint(ec.convertToPixel(["geoIndex": 0], [Double]()), [.nan, .nan])
        assertPoint(ec.convertToPixel(["geoIndex": 0], [NSNull(), 3.0] as [Any]), [100, 190])
        assertPoint(ec.convertToPixel(["geoIndex": 0], ["a", "b"]), [.nan, .nan])
        assertPoint(ec.convertToPixel(["geoIndex": 0], 5.0), [.nan, .nan])
        XCTAssertNil(ec.convertToPixel(["geoIndex": 0], "no such region"))
        XCTAssertNil(ec.convertToPixel(["geoIndex": 0], NSNull()))
        XCTAssertNil(ec.convertFromPixel(["geoIndex": 0], [1]))
    }

    func testContainPixel() {
        let ec = makeGeoChart()
        XCTAssertTrue(ec.containPixel(["geoIndex": 0], [150, 100]))
        XCTAssertFalse(ec.containPixel(["geoIndex": 0], [10, 10]))
        XCTAssertFalse(ec.containPixel(["singleAxisIndex": 0], [150, 100]))
        XCTAssertTrue(ec.containPixel(["singleAxisIndex": 0], [200, 270]))
    }

    /// The symbols outside of the box of the geo are removed only with `geo.clip`.
    func testAScatterSeriesOnAGeo() {
        let scatter: Option = ["type": "scatter", "coordinateSystem": "geo", "data": [[5, 5], [12, 5], [5, -4]]]
        for (geo, count) in [([:], 3), (["clip": true], 1), (["clip": false], 3)] as [(Option, Int)] {
            let data = makeGeoChart(geo, [scatter]).getModel()!.getSeriesByIndex(0)!.getData()
            XCTAssertEqual((0..<3).filter { data.getItemGraphicEl($0) != nil }.count, count, "\(geo)")
        }
    }

    func testTheRectThroughTheProtocol() {
        let ec = ECharts(width: 400, height: 300)
        ec.setOption([
            "grid": ["left": 10, "top": 20, "width": 100, "height": 50, "containLabel": false] as Option,
            "xAxis": Option(), "yAxis": Option(), "polar": Option(), "angleAxis": Option(), "radiusAxis": Option(),
            "calendar": ["left": 200, "top": 20, "cellSize": 2, "range": "2017"] as Option,
            "matrix": ["left": 200, "top": 200, "width": 100, "height": 50,
                       "x": ["data": ["a"]] as Option, "y": ["data": ["b"]] as Option] as Option,
            "singleAxis": ["left": 10, "top": 200, "width": 100, "height": 50] as Option,
            "parallel": ["left": 10, "top": 260, "width": 100, "height": 30] as Option,
            "parallelAxis": [["dim": 0] as Option, ["dim": 1] as Option],
            "series": [["type": "parallel", "data": [[1, 2]]] as Option]
        ])
        func rect(_ mainType: String) -> [Double]? {
            let host = ec.getModel()!.getComponent(mainType) as? CoordinateSystemHostModel
            guard let rect = host?.coordinateSystem?.getRect() else { return nil }
            return [rect.x, rect.y, rect.width, rect.height]
        }
        XCTAssertEqual(rect("grid"), [10, 20, 100, 50])
        XCTAssertEqual(rect("calendar"), [200, 20, 106, 14])
        XCTAssertEqual(rect("matrix"), [200, 200, 100, 50])
        XCTAssertEqual(rect("singleAxis"), [10, 200, 100, 50])
        XCTAssertEqual(rect("parallel"), [10, 260, 100, 30])
        XCTAssertNil(rect("polar"))
    }
}
