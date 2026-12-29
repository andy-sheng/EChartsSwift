// The tests of the target ECharts need the Rust core. The package links it weakly, so they can say what is missing.

#if os(macOS) || os(iOS)
import CoreGraphics
import Darwin
@testable import ECharts
import XCTest

class CoreTestCase: XCTestCase {

    override func setUpWithError() throws {
        try XCTSkipIf(dlsym(dlopen(nil, RTLD_NOW), "ech_set_platform") == nil,
                      "The Rust core is not built. Run scripts/build-rust-core.sh first.")
    }

    /// A chart that has painted
    func make(_ option: [String: Any], width: Double = 400, height: Double = 300) throws -> EChartsChart {
        let chart = try XCTUnwrap(EChartsChart(width: width, height: height, scale: 1))
        chart.setOption(["animation": false].merging(option) { $1 })
        runFrames(chart)
        return chart
    }

    /// Drives the chart like a display link would.
    func runFrames(_ chart: EChartsChart) {
        var count = 0
        while chart.wantsFrames && count < 300 {
            chart.frame()
            count += 1
        }
        XCTAssertLessThan(count, 300, "the chart sleeps when nothing changes")
    }

    /// Red, green, blue and alpha of a pixel
    func color(_ image: CGImage?, _ x: Int, _ y: Int) throws -> [UInt8] {
        let image = try XCTUnwrap(image)
        var pixel = [UInt8](repeating: 0, count: 4)
        let context = try XCTUnwrap(CGContext(
            data: &pixel, width: 1, height: 1, bitsPerComponent: 8, bytesPerRow: 4,
            space: CGColorSpaceCreateDeviceRGB(), bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue
        ))
        context.draw(image, in: CGRect(x: -x, y: y - image.height + 1, width: image.width, height: image.height))
        return pixel
    }
}

#endif
