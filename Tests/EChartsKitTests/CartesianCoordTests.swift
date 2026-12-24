// Project-authored tests (no upstream spec): the components of a bar chart option are instantiated,
// and `Grid.create` + `dataToPoint` / `pointToData` give the pixels that the documented arithmetic gives.
// They drive GlobalModel and Grid directly, without a chart instance; the converters of a complete chart
// are tested in ConverterUnitTests.swift and ContainPixelUnitTests.swift.

import XCTest
import ZRenderKit
@testable import EChartsKit

// MARK: - Minimal test doubles

/// A minimal ExtensionAPI supplying a fixed viewport (all layout math reads getWidth/getHeight).
private final class TestExtensionAPI: ExtensionAPI {
    private let w: Double
    private let h: Double
    init(width: Double, height: Double) {
        self.w = width; self.h = height
        super.init(ecInstance: TestEChartsInstance())
    }
    override func getWidth() -> Double { w }
    override func getHeight() -> Double { h }
}
private final class TestEChartsInstance: EChartsType {}

final class CartesianCoordTests: XCTestCase {

    /// A minimal bar-chart option: { xAxis:{category,data}, yAxis:{value}, series:[{bar,data}] }.
    private func barChartOption() -> [String: Any] {
        return [
            "grid": ["left": 50.0, "top": 20.0, "width": 300.0, "height": 200.0] as [String: Any],
            "xAxis": ["type": "category", "data": ["A", "B", "C", "D"], "boundaryGap": false] as [String: Any],
            "yAxis": ["type": "value"] as [String: Any],
            "series": [["type": "bar", "data": [10.0, 20.0, 30.0, 40.0]] as [String: Any]]
        ]
    }

    /// Build a GlobalModel from a raw option, driving the real OptionManager → _mergeOption →
    /// component-instantiation pipeline (Global.swift:537). Returns the model + a fixed-size API.
    private func buildModel(width: Double = 400, height: Double = 300) -> (GlobalModel, ExtensionAPI) {
        ECharts.installOnce()
        let api = TestExtensionAPI(width: width, height: height)
        let om = OptionManager(api)
        let ecModel = GlobalModel()
        ecModel.`init`(nil, nil, nil, [String: Any](), [String: Any](), om)
        ecModel.setOption(barChartOption(), nil, [])
        return (ecModel, api)
    }

    // MARK: 1. Component instantiation

    func testComponentInstantiationReturnsRealModels() {
        let (ecModel, _) = buildModel()

        // grid → a GridModel.
        let gridComp = ecModel.getComponent("grid", 0)
        XCTAssertNotNil(gridComp, "grid component should be instantiated from the option tree")
        XCTAssertTrue(gridComp is GridModel, "grid component should be a real GridModel, got \(String(describing: gridComp))")
        XCTAssertEqual(gridComp?.mainType, "grid")
        // The option bag really flowed into the model.
        XCTAssertEqual(gridComp?.get("left") as? Double, 50.0)

        // xAxis / yAxis → real CartesianAxisModel instances.
        let xAxisComp = ecModel.getComponent("xAxis", 0)
        let yAxisComp = ecModel.getComponent("yAxis", 0)
        XCTAssertTrue(xAxisComp is CartesianAxisModel, "xAxis should be a real CartesianAxisModel")
        XCTAssertTrue(yAxisComp is CartesianAxisModel, "yAxis should be a real CartesianAxisModel")
        XCTAssertEqual(xAxisComp?.get("type") as? String, "category")
        XCTAssertEqual(yAxisComp?.get("type") as? String, "value")

        // series → a real SeriesModel via eachSeries.
        var seriesModels: [SeriesModel] = []
        ecModel.eachSeries { s, _ in seriesModels.append(s) }
        XCTAssertEqual(seriesModels.count, 1, "one bar series should be instantiated")
        XCTAssertTrue(seriesModels.first is BarSeriesModel, "series should be a real (bar) SeriesModel")
        XCTAssertEqual(seriesModels.first?.subType, "bar")
        // getSeriesByType also finds it.
        XCTAssertEqual(ecModel.getSeriesByType("bar").count, 1)
    }

    // MARK: 2. dataToPoint oracle

    // Oracle arithmetic (documented):
    //   Container = 400 × 300, grid option { left: 50, top: 20, width: 300, height: 200 }, so the grid
    //   rect is { x: 50, y: 20, w: 300, h: 200 }. Grid.resize sets each axis PIXEL extent to [0, gridWH]:
    //       xAxis (horizontal, bottom): pixel extent [0, 300], toGlobalCoord(c) = c + gridX = c + 50
    //       yAxis (vertical,   left):   pixel extent [0, 200], axisExtentSum = 0 + 200 = 200,
    //                                   toGlobalCoord(c) = axisExtentSum − c + gridY = 200 − c + 20 = 220 − c
    //   The DATA extents are set by hand (upstream: `Grid#update`, which also makes them nice), so that
    //   the arithmetic stays simple:
    //       yAxis value scale extent = [0, 100]   → dataToCoord(v) = linearMap(v, [0,100], [0,200]) = 2v
    //       xAxis ordinal scale extent = [0, 3]   (N = 4 categories; onBand=false because of
    //                                   `boundaryGap: false`)
    //                                   → dataToCoord(rank) = linearMap(rank, [0,3], [0,300]) = rank/3·300
    //   Composed pixel:
    //       X(rank) = rank/3 · 300 + 50
    //       Y(v)    = 220 − 2v
    func testDataToPointOracleAndInverse() {
        let (ecModel, api) = buildModel(width: 400, height: 300)

        let grids = Grid.create(ecModel, api)
        XCTAssertEqual(grids.count, 1, "one grid coordinate system should be created")
        let grid = grids[0]
        let cartesian = grid.getCartesian(0, 0)
        XCTAssertNotNil(cartesian, "cartesian2d (x0,y0) should exist")
        guard let c = cartesian else { return }

        let xAxis = c.getAxis("x")!
        let yAxis = c.getAxis("y")!

        // Confirm the PIXEL extents the oracle math relies on: gridWidth=300, gridHeight=200.
        XCTAssertEqual(xAxis.getExtent(), [0.0, 300.0], "x pixel extent (grid width)")
        XCTAssertEqual(yAxis.getExtent(), [0.0, 200.0], "y pixel extent (grid height)")
        XCTAssertEqual(xAxis.type, "category")
        XCTAssertEqual(yAxis.type, "value")
        XCTAssertFalse(xAxis.onBand, "boundaryGap: false")

        // DATA-space scale extents, see above.
        yAxis.scale.setExtent(0, 100)   // value axis: [0, 100]
        xAxis.scale.setExtent(0, 3)     // ordinal axis: ranks 0..3 (4 categories)
        XCTAssertEqual((xAxis.scale as? OrdinalScale)?.count(), 4.0, "ordinal count = 4 categories")

        let acc = 1e-9

        // Independent re-derivation via the SAME public linearMap the axis uses, as a cross-check.
        let N = 4.0
        let gridX = 50.0, gridY = 20.0, gridW = 300.0, gridH = 200.0
        func expectX(_ rank: Double) -> Double {
            // dataToCoord(rank) = linearMap(rank, [0, N-1], [0, gridW]); toGlobal adds gridX.
            return number.linearMap(rank, [0, N - 1], [0, gridW], nil) + gridX
        }
        func expectY(_ v: Double) -> Double {
            let coord = number.linearMap(v, [0, 100], [0, gridH], nil)  // dataToCoord
            return gridH - coord + gridY                                // toGlobalCoord (vertical)
        }

        // --- Concrete oracle assertions (known pairs → expected pixels) ---
        // (categoryIndex 0, value 0) → left-bottom corner of the plot.
        assertPoint(c.dataToPoint([0.0, 0.0]), [50.0, 220.0], acc)
        // (0, 100) → left-top: max value near the top (small y).
        assertPoint(c.dataToPoint([0.0, 100.0]), [50.0, 20.0], acc)
        // (3, 50) → right edge, mid value.
        assertPoint(c.dataToPoint([3.0, 50.0]), [350.0, 120.0], acc)
        // (1, 25) → 1/3·300 + 50 = 150, 220 − 50 = 170.
        assertPoint(c.dataToPoint([1.0, 25.0]), [150.0, 170.0], 1e-9)
        // (2, 75) → 2/3·300 + 50 = 250, 220 − 150 = 70.
        assertPoint(c.dataToPoint([2.0, 75.0]), [250.0, 70.0], 1e-9)

        // Cross-check every pair against the independent linearMap oracle.
        for (rank, value) in [(0.0, 0.0), (1.0, 25.0), (2.0, 75.0), (3.0, 50.0), (0.0, 100.0)] {
            assertPoint(c.dataToPoint([rank, value]), [expectX(rank), expectY(value)], 1e-9)
        }

        // --- Bounds / orientation ---
        let first = c.dataToPoint([0.0, 40.0])
        let last = c.dataToPoint([3.0, 40.0])
        XCTAssertEqual(first[0], gridX, accuracy: acc, "first category is at the left grid edge")
        XCTAssertEqual(last[0], gridX + gridW, accuracy: acc, "last category is at the right grid edge")
        XCTAssertLessThan(first[0], last[0], "categories increase left→right")

        let low = c.dataToPoint([1.0, 10.0])
        let high = c.dataToPoint([1.0, 90.0])
        XCTAssertGreaterThan(low[1], high[1], "larger values map to SMALLER y (top), i.e. inverted screen axis")
        XCTAssertEqual(high[1], 220 - 2 * 90, accuracy: acc)

        // --- pointToData inverts dataToPoint ---
        for (rank, value) in [(0.0, 0.0), (1.0, 25.0), (2.0, 75.0), (3.0, 100.0)] {
            let pt = c.dataToPoint([rank, value])
            guard let back = c.pointToData(pt) as? [Double] else {
                XCTFail("pointToData did not return [Double]"); continue
            }
            XCTAssertEqual(back[0], rank, accuracy: 1e-9, "pointToData inverts x (rank)")
            XCTAssertEqual(back[1], value, accuracy: 1e-9, "pointToData inverts y (value)")
        }
    }

    private func assertPoint(_ actual: [Double], _ expected: [Double], _ acc: Double,
                             file: StaticString = #filePath, line: UInt = #line) {
        XCTAssertEqual(actual.count, 2, "point should have 2 components", file: file, line: line)
        guard actual.count == 2 else { return }
        XCTAssertEqual(actual[0], expected[0], accuracy: acc, "x pixel", file: file, line: line)
        XCTAssertEqual(actual[1], expected[1], accuracy: acc, "y pixel", file: file, line: line)
    }
}
