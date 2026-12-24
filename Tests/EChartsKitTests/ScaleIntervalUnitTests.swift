// Ported from echarts/test/ut/spec/scale/interval.test.ts — keep in sync with upstream

import XCTest
@testable import EChartsKit

final class ScaleIntervalUnitTests: XCTestCase {

    private typealias Option = [String: Any]

    private var chart: ECharts!

    override func setUp() {
        super.setUp()
        chart = createChart()
    }

    override func tearDown() {
        chart.dispose()
        chart = nil
        super.tearDown()
    }

    // MARK: - extreme

    func test_extreme_ticks_min_max() throws {
        let min = 0.0
        let max = 54.090909
        let splitNumber = 5.0

        chart.setOption([
            "xAxis": Option(),
            "yAxis": [
                "type": "value",
                "min": min,
                "max": max,
                "interval": max / splitNumber,
                "splitNumber": splitNumber
            ] as Option,
            "series": [["type": "line", "data": [Any]()] as Option]
        ])

        let yAxis = getECModel(chart).getComponent("yAxis", 0) as? CartesianAxisModel
        let axis = try XCTUnwrap(yAxis?.axis as? Axis)
        let ticks = axis.scale.getTicks()

        XCTAssertEqual(ticks.first?.value, min)
        XCTAssertEqual(ticks.last?.value, max)
    }

    func test_extreme_ticks_small_value() throws {
        chart.setOption([
            "tooltip": Option(),
            "xAxis": [
                [
                    "type": "category",
                    "data": ["Mon"],
                    "axisTick": ["alignWithLabel": true]
                ] as Option
            ],
            "yAxis": [
                ["type": "value"]
            ],
            "series": [
                [
                    "name": "",
                    "type": "bar",
                    "data": [0.0000034]
                ] as Option
            ]
        ])

        let yAxis = getECModel(chart).getComponent("yAxis", 0) as? CartesianAxisModel
        let axis = try XCTUnwrap(yAxis?.axis as? Axis)
        let scale = try XCTUnwrap(axis.scale as? IntervalScale)
        let ticks = scale.getTicks()
        let labels = axis.getViewLabels().map { $0.formattedLabel }

        var opt = IntervalScaleGetLabelOpt()
        opt.precision = 10.0
        let labelPrecisioned = scale.getLabel(ScaleTick(value: 0.0000005), opt)

        XCTAssertEqual(
            ticks.map { $0.value },
            [0, 0.0000005, 0.000001, 0.0000015, 0.000002, 0.0000025, 0.000003, 0.0000035]
        )
        XCTAssertEqual(
            labels,
            // Should not be '5e-7'
            ["0", "0.0000005", "0.000001", "0.0000015", "0.000002", "0.0000025", "0.000003", "0.0000035"]
        )
        XCTAssertEqual(labelPrecisioned, "0.0000005000")
    }

    // MARK: - ticks

    private func doSingleTest(
        _ extent: [Double], _ splitNumber: Double, _ fixMinMax: Bool,
        file: StaticString = #filePath, line: UInt = #line
    ) {
        let inputs = "[RAW_INPUTS] extent: \(extent), splitNumber: \(splitNumber), fixMinMax: \(fixMinMax)."

        let span = extent[1] - extent[0]
        let result = helper.intervalScaleNiceTicks(extent, span, splitNumber)
        let intervalPrecision = result.intervalPrecision
        let resultInterval = result.interval
        let niceTickExtent = result.niceTickExtent

        XCTAssertTrue(resultInterval.isFinite, inputs, file: file, line: line)
        XCTAssertTrue(intervalPrecision.isFinite, inputs, file: file, line: line)
        XCTAssertTrue(niceTickExtent[0].isFinite, inputs, file: file, line: line)
        XCTAssertTrue(niceTickExtent[1].isFinite, inputs, file: file, line: line)

        XCTAssertGreaterThanOrEqual(niceTickExtent[0], extent[0], inputs, file: file, line: line)
        XCTAssertLessThanOrEqual(niceTickExtent[1], extent[1], inputs, file: file, line: line)

        let intervalScale = IntervalScale()
        var option: Option = [
            "splitNumber": splitNumber
        ]
        if fixMinMax {
            option["min"] = extent[0]
            option["max"] = extent[1]
        }
        let axisModel = CartesianAxisModel(option, nil, nil)
        scaleCalcNice2(intervalScale, axisModel, nil, nil, extent)

        let ticks = intervalScale.getTicks()
        guard let first = ticks.first?.value, let last = ticks.last?.value else {
            XCTFail("no ticks. " + inputs, file: file, line: line)
            return
        }

        if fixMinMax {
            XCTAssertEqual(first, extent[0], inputs, file: file, line: line)
            XCTAssertEqual(last, extent[1], inputs, file: file, line: line)
        }
        else {
            XCTAssertLessThanOrEqual(first, extent[0], inputs, file: file, line: line)
            XCTAssertGreaterThanOrEqual(last, extent[1], inputs, file: file, line: line)
        }

        for i in 1..<ticks.count {
            XCTAssertLessThan(ticks[i - 1].value, ticks[i].value, inputs, file: file, line: line)

            if ticks[i].value != extent[0] && ticks[i].value != extent[1] {
                let tickPrecision = number.getPrecisionSafe(ticks[i].value)
                XCTAssertLessThanOrEqual(tickPrecision, intervalPrecision, inputs, file: file, line: line)
            }
        }
    }

    func test_ticks_cases() {
        doSingleTest([-4.487313802559083e-9, -3.371319349409791e-9], 5, false)
        doSingleTest([3.7210923755786733e-8, 176.4352516752083], 1, true)
        doSingleTest([1550932.3941785, 1550932.3941786], 5, true)
        doSingleTest([-3711126.9907707, -3711126.990770699], 5, true)
    }

    // Upstream draws new numbers for each run. Now and then one of them has an extent like
    //   [-14909567614.400002, -14909567613.400002], whose ticks are rounded to its outside. The assert of
    //   `setConfig` fails for it in echarts.js as well.
    func test_ticks_randomCover() {
        var state: UInt64 = 20
        // SplitMix64, in [0, 1).
        func random() -> Double {
            state &+= 0x9E37_79B9_7F4A_7C15
            var z = state
            z = (z ^ (z >> 30)) &* 0xBF58_476D_1CE4_E5B9
            z = (z ^ (z >> 27)) &* 0x94D0_49BB_1331_11EB
            return Double((z ^ (z >> 31)) >> 11) * 0x1p-53
        }
        func randomSign() -> Double {
            return (random() - 0.5) > 0 ? 1 : -1
        }
        func randomNumber(_ quantity: Double) -> Double {
            return randomSign() * (1 + random()) * pow(10, randomSign() * quantity)
        }
        func doRandomTest(_ count: Int, _ splitNumber: Double, _ quantity: Double) {
            for _ in 0..<count {
                var extent = [Double](repeating: 0, count: 2)
                extent[0] = randomNumber(quantity)
                extent[1] = extent[0] + randomNumber(quantity)
                if extent[1] == extent[0] {
                    extent[1] = extent[0] + 1
                }
                if extent[0] > extent[1] {
                    extent.reverse()
                }
                doSingleTest(extent, splitNumber, false)
                doSingleTest(extent, splitNumber, true)
            }
        }
        doRandomTest(500, 5, 10)
        doRandomTest(200, 1, 10)
    }
}
