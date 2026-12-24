import XCTest
import CoreText
import ZRenderKit
@testable import ApplePainterSupport
@testable import NativePainter

final class TextMetricsTests: XCTestCase {

    private let font = "normal normal 12px monospace"

    override func tearDown() {
        NativeFontCache.shared.removeAll()
        super.tearDown()
    }

    /// Layout has to use the widths of the glyphs that will be drawn, also before a painter exists.
    func testInstallerConnectsMeasuringAndImagesWithoutAPainter() {
        installNativePlatformAPI()
        XCTAssertEqual(
            platformApi.measureText("illicit film", font).width, nativeMeasureTextWidth("illicit film", font)
        )
        // Every glyph of a monospaced font has the same width; zrender's approximate table disagrees.
        XCTAssertEqual(
            platformApi.measureText("iiii", font).width, platformApi.measureText("WWWW", font).width
        )
        let pixel = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR4nGP4z8DwHwAFAAH/iZk9HQAAAABJRU5ErkJggg=="
        XCTAssertNotNil(platformApi.loadImage(pixel, {}, {}))
    }

    func testInstallingAgainKeepsLaterOverrides() {
        installNativePlatformAPI()
        let previous = platformApi
        defer { setPlatformAPI(previous) }
        setPlatformAPI(PartialPlatformAPI(measureText: { _, _ in TextMetrics(width: 7) }))
        installNativePlatformAPI()
        _ = CALayerPainter(size: CGSize(width: 1, height: 1), dpr: 1)
        XCTAssertEqual(platformApi.measureText("illicit film", font).width, 7)
    }

    // MARK: Font cache

    func testFontIsResolvedOnce() {
        var style = TextStyle()
        style.font = "italic bold 13px sans-serif"
        let first = style.makeCTFont()
        XCTAssertTrue(first === style.makeCTFont())
        XCTAssertEqual(CTFontGetSize(first), 13)
        XCTAssertTrue(CTFontGetSymbolicTraits(first).contains([.traitBold, .traitItalic]))

        style.fontSize = 20
        XCTAssertEqual(CTFontGetSize(style.makeCTFont()), 20)
        style.fontSize = nil
        style.bold = false
        XCTAssertTrue(first === style.makeCTFont())
    }

    func testCacheIsBounded() {
        let cache = NativeFontCache()
        for i in 0..<(NativeFontCache.capacity * 3) {
            let key = NativeFontCache.Key(font: "\(i)px serif", fontSize: nil, fontFamily: nil, bold: false, italic: false)
            _ = cache.font(for: key) { _ in CTFontCreateWithName("Helvetica" as CFString, 12, nil) }
        }
        XCTAssertLessThanOrEqual(cache.count, NativeFontCache.capacity)
        XCTAssertGreaterThan(cache.count, 0)
    }

    func testCacheIsThreadSafe() {
        let expected = (0..<8).map { nativeMeasureTextWidth("Label", "\(10 + $0)px sans-serif") }
        NativeFontCache.shared.removeAll()
        let lock = NSLock()
        var wrong = 0
        DispatchQueue.concurrentPerform(iterations: 2000) { i in
            if i % 97 == 0 { NativeFontCache.shared.removeAll() }
            let width = nativeMeasureTextWidth("Label", "\(10 + i % 8)px sans-serif")
            if width != expected[i % 8] { lock.lock(); wrong += 1; lock.unlock() }
        }
        XCTAssertEqual(wrong, 0)
    }

    func testCacheForgetsSubstitutesWhenFontsAreRegistered() {
        var style = TextStyle()
        style.font = "12px sans-serif"
        _ = style.makeCTFont()
        XCTAssertGreaterThan(NativeFontCache.shared.count, 0)
        NotificationCenter.default.post(
            name: kCTFontManagerRegisteredFontsChangedNotification as NSNotification.Name, object: nil
        )
        XCTAssertEqual(NativeFontCache.shared.count, 0)
    }

    /// zrender keeps the widths of its own, see `Contain/ContainText.swift`.
    func testMeasuredWidthsAreForgottenWhenFontsAreRegistered() {
        let previous = platformApi
        defer { setPlatformAPI(previous) }
        var charWidth = 7.0
        setPlatformAPI(PartialPlatformAPI(measureText: { text, _ in TextMetrics(width: charWidth * Double(text.count)) }))
        _ = NativeFontCache.shared
        XCTAssertEqual(text.measureWidth(text.ensureFontMeasureInfo("13px later-font"), "abc"), 21)
        charWidth = 9
        NotificationCenter.default.post(
            name: kCTFontManagerRegisteredFontsChangedNotification as NSNotification.Name, object: nil
        )
        XCTAssertEqual(text.measureWidth(text.ensureFontMeasureInfo("13px later-font"), "abc"), 27)
    }
}
