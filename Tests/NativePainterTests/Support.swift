import XCTest
import CoreGraphics
import ZRenderKit
@testable import ApplePainterSupport
@testable import NativePainter

/// Run the main run loop until `done`, at most `seconds`. Returns whether it was done in time.
func spin(_ seconds: TimeInterval = 5, until done: () -> Bool) -> Bool {
    let end = Date().addingTimeInterval(seconds)
    while !done() {
        if Date() > end { return false }
        RunLoop.main.run(until: Date().addingTimeInterval(0.01))
    }
    return true
}

/// The seconds that this thread has worked. What else the machine does has no influence on it.
func cpuTime() -> Double {
    return Double(clock_gettime_nsec_np(CLOCK_THREAD_CPUTIME_ID)) / 1e9
}

/// The pixels of an image, premultiplied RGBA, row 0 at the top.
struct Pixels {
    let width: Int
    let height: Int
    private(set) var bytes: [UInt8]

    init(_ image: CGImage) {
        let width = image.width, height = image.height
        self.width = width
        self.height = height
        bytes = [UInt8](repeating: 0, count: width * height * 4)
        bytes.withUnsafeMutableBytes { buffer in
            let ctx = CGContext(
                data: buffer.baseAddress, width: width, height: height, bitsPerComponent: 8, bytesPerRow: width * 4,
                space: CGColorSpaceCreateDeviceRGB(), bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue
            )!
            ctx.draw(image, in: CGRect(x: 0, y: 0, width: width, height: height))
        }
    }

    typealias RGBA = (r: Int, g: Int, b: Int, a: Int)

    func at(_ x: Int, _ y: Int) -> RGBA {
        let i = (y * width + x) * 4
        return (Int(bytes[i]), Int(bytes[i + 1]), Int(bytes[i + 2]), Int(bytes[i + 3]))
    }

    /// The smallest rect around all pixels for which `matches` is true, in pixels.
    func extent(where matches: (RGBA) -> Bool) -> CGRect? {
        var minX = Int.max, minY = Int.max, maxX = -1, maxY = -1
        for y in 0..<height {
            for x in 0..<width where matches(at(x, y)) {
                minX = min(minX, x); maxX = max(maxX, x)
                minY = min(minY, y); maxY = max(maxY, y)
            }
        }
        if maxX < 0 { return nil }
        return CGRect(x: minX, y: minY, width: maxX - minX + 1, height: maxY - minY + 1)
    }

    func maxDifference(from other: Pixels) -> Int {
        XCTAssertEqual(width, other.width)
        XCTAssertEqual(height, other.height)
        return zip(bytes, other.bytes).map { abs(Int($0) - Int($1)) }.max() ?? 0
    }

    var paintedCount: Int {
        return stride(from: 3, to: bytes.count, by: 4).reduce(0) { $0 + (bytes[$1] > 0 ? 1 : 0) }
    }
}

func render(
    _ elements: [Element], width: Double = 120, height: Double = 120, dpr: Double = 1,
    background: CGColor? = nil
) throws -> Pixels {
    let root = Group()
    for el in elements { root.add(el) }
    let image = try XCTUnwrap(renderToImage(
        group: root, size: CGSize(width: width, height: height), dpr: dpr, backgroundColor: background
    ))
    return Pixels(image)
}

func contents(_ painter: CALayerPainter) throws -> Pixels {
    let contents = try XCTUnwrap(painter.rootLayer.contents) as CFTypeRef
    XCTAssertEqual(CFGetTypeID(contents), CGImage.typeID)
    return Pixels(contents as! CGImage)
}

func rect(
    _ x: Double, _ y: Double, _ width: Double, _ height: Double, _ style: (inout PathStyleProps) -> Void
) -> Rect {
    var shape = RectShape()
    shape.x = x; shape.y = y; shape.width = width; shape.height = height
    let el = Rect()
    el.setShape(shape)
    var s = PathStyleProps()
    style(&s)
    el.useStyle(s)
    return el
}

func rect(_ x: Double, _ y: Double, _ width: Double, _ height: Double, fill: String) -> Rect {
    return rect(x, y, width, height) { $0.fill = .string(fill) }
}

func circle(_ cx: Double, _ cy: Double, _ r: Double, _ style: (inout PathStyleProps) -> Void) -> Circle {
    var shape = CircleShape()
    shape.cx = cx; shape.cy = cy; shape.r = r
    let el = Circle()
    el.setShape(shape)
    var s = PathStyleProps()
    style(&s)
    el.useStyle(s)
    return el
}

/// A gradient that is the same as a solid fill.
func flatGradient(_ color: String) -> ZRColor {
    return .linearGradient(LinearGradient(0, 0, 0, 1, [
        GradientColorStop(offset: 0, color: color), GradientColorStop(offset: 1, color: color)
    ]))
}
