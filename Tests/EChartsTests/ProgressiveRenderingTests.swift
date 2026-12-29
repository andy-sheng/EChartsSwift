// A series that is painted in parts, on a surface that keeps its pixels, looks like one that is painted at once.

#if os(macOS)
import CoreGraphics
import XCTest
@testable import ECharts

final class ProgressiveRenderingTests: CoreTestCase {
    private func pixels(_ series: [[String: Any]], _ progressive: Int) throws -> (pixels: [UInt8], frames: Int) {
        let chart = try XCTUnwrap(EChartsChart(width: 400, height: 300, scale: 2))
        defer { chart.dispose() }
        var image: CGImage?
        chart.onImage = { image = $0 }
        chart.setOption([
            "animation": false, "backgroundColor": "#ffffff",
            "xAxis": ["type": "value", "min": 0, "max": 100], "yAxis": ["min": 0, "max": 100],
            "series": series.map {
                $0.merging([
                    "progressive": progressive, "progressiveThreshold": 100, "progressiveChunkMode": "sequential"
                ]) { $1 }
            }
        ])
        var frames = 0
        while chart.wantsFrames && frames < 300 {
            chart.frame()
            frames += 1
        }
        let last = try XCTUnwrap(image)
        var bytes = [UInt8](repeating: 0, count: last.width * last.height * 4)
        let context = try XCTUnwrap(CGContext(
            data: &bytes, width: last.width, height: last.height, bitsPerComponent: 8, bytesPerRow: last.width * 4,
            space: CGColorSpaceCreateDeviceRGB(), bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue
        ))
        context.draw(last, in: CGRect(x: 0, y: 0, width: last.width, height: last.height))
        return (bytes, frames)
    }

    func testThePictureIsTheSame() throws {
        // The number of parts in a frame depends on the time they take, so the test has a clock of its own.
        let getTime = EChartsPlatform.getTime
        defer { EChartsPlatform.getTime = getTime }
        var time = 1_000_000.0
        EChartsPlatform.getTime = {
            time += 1
            return time
        }
        let points = (0..<20_000).map { i in [Double(i % 1000) / 10, Double(i * 7919 % 9973) / 100] }
        let scatter: [String: Any] = [
            "type": "scatter", "symbolSize": 3, "data": points, "itemStyle": ["color": "#c23531", "opacity": 0.3]
        ]
        let large = scatter.merging(["large": true, "itemStyle": ["color": "#2f4554", "opacity": 0.6]]) { $1 }
        for (name, series) in [("scatter", [scatter]), ("large", [large]), ("both", [scatter, large])] {
            let whole = try pixels(series, 0)
            let parts = try pixels(series, 1000)
            XCTAssertGreaterThan(parts.frames, whole.frames + 5, name)
            // The surface rounds the colors once more.
            let largest = zip(whole.pixels, parts.pixels).map { abs(Int($0) - Int($1)) }.max()
            XCTAssertLessThanOrEqual(try XCTUnwrap(largest), 4, name)
            XCTAssertTrue(whole.pixels.contains { $0 < 200 }, name)
        }
    }
}

#endif
