// The Rust core through the Swift API: drawing, options with functions, events, input, timers, disposal.

#if os(macOS)
import CoreGraphics
@testable import ECharts
import XCTest

final class EChartsChartTests: CoreTestCase {

    private let bars: [String: Any] = [
        "animation": false,
        "xAxis": ["type": "category", "data": ["a", "b", "c"]],
        "yAxis": [:] as [String: Any],
        "series": [["type": "bar", "data": [3, 1, 2]]]
    ]

    private final class Captured {
        var images: [CGImage] = []
    }

    /// A chart whose images are collected, with the frames driven like a display link would.
    private func make(_ captured: Captured) throws -> EChartsChart {
        let chart = try XCTUnwrap(EChartsChart(width: 400, height: 300, scale: 1))
        chart.onImage = { captured.images.append($0) }
        return chart
    }

    private func runFrames(_ chart: EChartsChart) {
        var count = 0
        while chart.wantsFrames && count < 300 {
            chart.frame()
            count += 1
        }
        XCTAssertLessThan(count, 300, "the chart sleeps when nothing changes")
    }

    func testAChartDrawsAndSleeps() throws {
        let captured = Captured()
        let chart = try make(captured)
        chart.setOption(bars)
        XCTAssertTrue(chart.wantsFrames, "setOption starts the frames")
        runFrames(chart)
        XCTAssertGreaterThanOrEqual(captured.images.count, 1)
        let image = try XCTUnwrap(captured.images.last)
        XCTAssertEqual(image.width, 400)
        XCTAssertEqual(image.height, 300)

        let painted = captured.images.count
        chart.resize(width: 500, height: 350, scale: 2)
        runFrames(chart)
        XCTAssertGreaterThan(captured.images.count, painted, "a resize paints again")
        XCTAssertEqual(captured.images.last?.width, 1000, "at two pixels per point")

        let option = try XCTUnwrap(chart.option)
        let series = option["series"] as? [[String: Any]]
        XCTAssertEqual(series?.first?["type"] as? String, "bar")
        chart.dispose()
        XCTAssertFalse(chart.wantsFrames)
    }

    func testAFunctionInTheOptionIsCalledBack() throws {
        let captured = Captured()
        let chart = try make(captured)
        var seen: [String] = []
        var option = bars
        option["xAxis"] = [
            "type": "category", "data": ["a", "b", "c"],
            "axisLabel": ["formatter": { (args: [Any]) -> Any? in
                seen.append(args.first as? String ?? "?")
                return "L"
            } as EChartsFunction]
        ]
        chart.setOption(option)
        runFrames(chart)
        // The core may format a label more than once: measuring and drawing.
        XCTAssertEqual(Array(seen.prefix(3)), ["a", "b", "c"], "the label formatter got each category")
        chart.dispose()
    }

    func testATransformOfTheHostAndTheAriaLabel() throws {
        var given: [String: Any] = [:]
        EChartsChart.registerTransform("test:sum") { params in
            given = params
            return ["dimensions": ["name", "sum"], "data": [["x", 5], ["y", 7]]] as [String: Any]
        }
        let chart = try make(Captured())
        XCTAssertNil(chart.ariaLabel)
        chart.setOption([
            "aria": [:] as [String: Any], "animation": false,
            "dataset": [
                ["source": [["name", "a"], ["x", 1]] as [[Any]]],
                ["transform": ["type": "test:sum", "config": ["by": "name"]] as [String: Any]]
            ] as [[String: Any]],
            "xAxis": ["type": "category"], "yAxis": [:] as [String: Any],
            "series": [["type": "bar", "datasetIndex": 1] as [String: Any]]
        ])
        runFrames(chart)
        XCTAssertEqual((given["config"] as? [String: Any])?["by"] as? String, "name")
        let source = try XCTUnwrap((given["upstreamList"] as? [[String: Any]])?.first)
        XCTAssertEqual(source["startIndex"] as? Int, 1)
        XCTAssertEqual((source["data"] as? [[Any]])?.count, 2)
        XCTAssertTrue(chart.ariaLabel?.contains("the data for y is 1, 7") ?? false, chart.ariaLabel ?? "none")
        chart.dispose()
    }

    func testALocaleIsRegisteredOrGiven() throws {
        let words = ["series": ["typeNames": ["pie": "Tortendiagramm"]]]
        EChartsChart.registerLocale("de", words)
        for locale in ["DE", words] as [Any] {
            let chart = try XCTUnwrap(EChartsChart(width: 400, height: 300, scale: 1, locale: locale))
            chart.setOption(["aria": [:] as [String: Any], "series": [["type": "pie", "data": [1]] as [String: Any]]])
            XCTAssertTrue(chart.ariaLabel?.contains("with type Tortendiagramm") ?? false, chart.ariaLabel ?? "none")
            chart.dispose()
        }
    }

    func testAppendedDataIsPaintedInTheNextFrames() throws {
        let captured = Captured()
        let chart = try make(captured)
        defer { chart.dispose() }
        let scatter: [String: Any] = ["type": "scatter", "symbolSize": 20, "itemStyle": ["color": "#ff0000"]]
        chart.setOption([
            "animation": false,
            "grid": ["left": 0, "top": 0, "right": 0, "bottom": 0],
            "xAxis": ["show": false, "min": 0, "max": 4], "yAxis": ["show": false, "min": 0, "max": 3],
            "series": [
                scatter.merging(["data": [[1, 1]]]) { $1 },
                scatter.merging(["data": EChartsTypedArray(), "dimensions": ["x", "y"]]) { $1 }
            ]
        ])
        runFrames(chart)
        func isPainted(_ x: Double, _ y: Double) throws -> Bool {
            let image = try XCTUnwrap(captured.images.last)
            let pixel = try XCTUnwrap(image.cropping(to: CGRect(x: x * 100, y: 300 - y * 100, width: 1, height: 1)))
            var bytes = [UInt8](repeating: 0, count: 4)
            let context = CGContext(data: &bytes, width: 1, height: 1, bitsPerComponent: 8, bytesPerRow: 4,
                                    space: CGColorSpaceCreateDeviceRGB(), bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)
            context?.draw(pixel, in: CGRect(x: 0, y: 0, width: 1, height: 1))
            return bytes[0] > 200 && bytes[1] < 100
        }
        XCTAssertTrue(try isPainted(1, 1))
        XCTAssertFalse(try isPainted(2, 2))

        chart.appendData(seriesIndex: 0, data: [[2, 2]])
        chart.appendData(seriesIndex: 1, numbers: [3, 1, 3, 2])
        XCTAssertTrue(chart.wantsFrames)
        runFrames(chart)
        for (x, y) in [(1, 1), (2, 2), (3, 1), (3, 2)] {
            XCTAssertTrue(try isPainted(Double(x), Double(y)), "\(x), \(y)")
        }
    }

    func testEventsArriveAndCanBeTakenOff() throws {
        let captured = Captured()
        let chart = try make(captured)
        chart.setOption(bars)
        runFrames(chart)
        var clicks: [[String: Any]] = []
        let id = chart.on("click") { clicks.append($0) }

        let pixel = try XCTUnwrap(chart.convertToPixel(finder: ["seriesIndex": 0], value: [0, 1.5]) as? [Double])
        let tap = [(id: 1.0, x: pixel[0], y: pixel[1])]
        XCTAssertTrue(chart.touch(.began, touches: tap), "the touch began on a bar")
        chart.touch(.ended, touches: tap)
        XCTAssertEqual(clicks.count, 1)
        XCTAssertEqual(clicks.first?["seriesIndex"] as? Double, 0)

        chart.off("click", id: id)
        chart.touch(.began, touches: tap)
        chart.touch(.ended, touches: tap)
        XCTAssertEqual(clicks.count, 1, "off unsubscribed")
        chart.dispose()
    }

    func testInputReportsWhetherTheChartUsedIt() throws {
        let captured = Captured()
        let chart = try make(captured)
        chart.setOption(bars)
        runFrames(chart)

        let pixel = try XCTUnwrap(chart.convertToPixel(finder: ["seriesIndex": 0], value: [0, 1.5]) as? [Double])
        XCTAssertFalse(chart.touch(.began, touches: [(id: 9, x: 398, y: 2)]), "empty space is for the scroll view")
        chart.touch(.cancelled, touches: [(id: 9, x: 398, y: 2)])
        XCTAssertFalse(chart.wheel(x: pixel[0], y: pixel[1], dx: 0, dy: -3, precise: false),
                       "nothing scrolls without roam")
        XCTAssertTrue(chart.containPixel(finder: ["gridIndex": 0], x: pixel[0], y: pixel[1]))
        XCTAssertFalse(chart.containPixel(finder: ["gridIndex": 0], x: 2, y: 2))
        chart.dispose()
    }

    func testTimersFireAndCancelThroughThePlatform() {
        EChartsPlatform.install()
        let fired = expectation(description: "the timer came back through the main queue")
        let before = EChartsPlatform.onTimer
        defer { EChartsPlatform.onTimer = before }
        var seen: [Double] = []
        EChartsPlatform.onTimer = { id in
            seen.append(id)
            fired.fulfill()
        }
        EChartsPlatform.schedule(id: 7, delay: 10)
        EChartsPlatform.schedule(id: 8, delay: 10)
        EChartsPlatform.cancel(id: 8)
        wait(for: [fired], timeout: 2)
        // The cancelled one stays silent.
        RunLoop.main.run(until: Date(timeIntervalSinceNow: 0.05))
        XCTAssertEqual(seen, [7])
    }

    func testDisposalLeavesNothingBehind() throws {
        weak var leaked: EChartsChart?
        try autoreleasepool {
            let captured = Captured()
            let chart = try make(captured)
            chart.setOption(bars)
            runFrames(chart)
            chart.on("click") { _ in }
            leaked = chart
            chart.dispose()
        }
        XCTAssertNil(leaked, "a disposed chart deallocates")

        weak var leakedView: EChartsChart?
        autoreleasepool {
            let view = EChartsView(frame: CGRect(x: 0, y: 0, width: 300, height: 200))
            view.chart?.setOption(bars)
            leakedView = view.chart
            view.dispose()
        }
        XCTAssertNil(leakedView, "a disposed view lets go of its chart")
    }
}

#endif
