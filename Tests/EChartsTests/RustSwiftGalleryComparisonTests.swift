// The pictures of gallery examples: the Swift core and the Rust core, through the SAME draw-list reader
// and Core Graphics renderer, so every difference is a difference of the cores, not of the pixels.

#if os(macOS)
import CoreGraphics
import ECharts
import EChartsApple
import EChartsDemoCore
import EChartsKit
import RenderCore
import XCTest
import ZRenderKit

final class RustSwiftGalleryComparisonTests: CoreTestCase {

    /// Demos whose chart types the Rust core has. Grows with the port.
    private static let names = [
        "bar-basic", "bar-stack", "bar-negative", "bar-horizontal",
        "line-area", "line-smooth", "line-stack", "pie-doughnut"
    ]

    private let dpr = 2.0

    func testTheRustCoreDrawsTheGalleryLikeTheSwiftCore() throws {
        for name in Self.names {
            guard let demo = EChartsDemoRegistry.everything.first(where: { $0.name == name }) else {
                XCTFail("there is no demo \(name)")
                continue
            }
            var option = demo.option
            option["animation"] = false
            option["backgroundColor"] = "#fff"
            guard JSONSerialization.isValidJSONObject(option),
                  let data = try? JSONSerialization.data(withJSONObject: option),
                  let json = String(data: data, encoding: .utf8) else {
                XCTFail("\(name): the option does not serialize; take it off the list")
                continue
            }
            let swift = try XCTUnwrap(renderSwiftCore(option, demo), "\(name): the Swift core drew")
            let rust = try XCTUnwrap(renderRustCore(json, demo), "\(name): the Rust core drew")
            let difference = try XCTUnwrap(share(ofDifferentPixelsIn: swift, rust), "\(name): comparable sizes")
            XCTAssertLessThan(difference, 0.02, "\(name): the cores draw the same picture")
        }
    }

    /// The Swift core through `DrawListPainter` and the reader — the gallery's own draw-list pipeline.
    private func renderSwiftCore(_ option: [String: Any], _ demo: EChartsDemo) -> CGImage? {
        let reader = DrawListReader<CGRenderer> { CGRenderer(width: $0, height: $1, dpr: $2) }
        let painter = DrawListPainter(width: demo.width, height: demo.height, dpr: dpr) { frame in
            try? reader.load(frame)
        }
        let view = EChartsKit.EChartsView(
            ec: EChartsKit.ECharts(width: demo.width, height: demo.height), width: demo.width, height: demo.height,
            painter: painter
        )
        defer { view.dispose() }
        view.setOption(option)
        RunLoop.main.run(until: Date(timeIntervalSinceNow: 0.03))
        view.getZr().refresh()
        view.getZr().flush()
        return image(of: reader)
    }

    /// The Rust core over the border, into the same reader.
    private func renderRustCore(_ optionJSON: String, _ demo: EChartsDemo) -> CGImage? {
        guard let chart = EChartsChart(width: demo.width, height: demo.height, scale: dpr) else { return nil }
        defer { chart.dispose() }
        var last: CGImage?
        chart.onImage = { last = $0 }
        chart.setOption(json: optionJSON)
        var count = 0
        while chart.wantsFrames && count < 300 {
            chart.frame()
            count += 1
        }
        return last
    }

    private func image(of reader: DrawListReader<CGRenderer>) -> CGImage? {
        let size = CGSize(width: reader.width, height: reader.height)
        let background = reader.background?.cgColor
        guard let canvas = CGRenderer(size: size, dpr: reader.dpr, prepare: { context, bounds in
            context.setFillColor(background ?? CGColor(gray: 0, alpha: 0))
            context.fill(bounds)
        }) else { return nil }
        try? reader.draw(into: canvas)
        return canvas.ctx.makeImage()
    }

    /// The share of pixels whose color differs by more than antialiasing noise.
    private func share(ofDifferentPixelsIn a: CGImage, _ b: CGImage) -> Double? {
        guard a.width == b.width, a.height == b.height, let left = rgba(a), let right = rgba(b) else { return nil }
        var different = 0
        for i in stride(from: 0, to: left.count, by: 4) {
            if abs(Int(left[i]) - Int(right[i])) > 16 || abs(Int(left[i + 1]) - Int(right[i + 1])) > 16
                || abs(Int(left[i + 2]) - Int(right[i + 2])) > 16 {
                different += 1
            }
        }
        return Double(different) / Double(a.width * a.height)
    }

    private func rgba(_ image: CGImage) -> [UInt8]? {
        var bytes = [UInt8](repeating: 0, count: image.width * image.height * 4)
        let space = CGColorSpace(name: CGColorSpace.sRGB)!
        let drawn = bytes.withUnsafeMutableBytes { buffer -> Bool in
            guard let context = CGContext(
                data: buffer.baseAddress, width: image.width, height: image.height, bitsPerComponent: 8,
                bytesPerRow: image.width * 4, space: space,
                bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue
            ) else { return false }
            context.draw(image, in: CGRect(x: 0, y: 0, width: image.width, height: image.height))
            return true
        }
        return drawn ? bytes : nil
    }
}

#endif
