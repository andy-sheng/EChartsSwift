// The fonts of texts: resolved once, and again when the app has registered one.

import CoreText
@testable import ECharts
import XCTest

final class FontTests: XCTestCase {

    override func tearDown() {
        NativeFontCache.shared.removeAll()
        super.tearDown()
    }

    func testAFontIsResolvedOnce() {
        let first = FontDescription(css: "italic bold 13px sans-serif").ctFont
        XCTAssertTrue(first === FontDescription(css: "italic bold 13px sans-serif").ctFont)
        XCTAssertEqual(CTFontGetSize(first), 13)
        XCTAssertTrue(CTFontGetSymbolicTraits(first).contains([.traitBold, .traitItalic]))
    }

    func testTheCacheIsBounded() {
        let cache = NativeFontCache()
        for i in 0..<(NativeFontCache.capacity * 3) {
            _ = cache.font(for: FontDescription(css: "\(i)px serif")) { _ in
                CTFontCreateWithName("Helvetica" as CFString, 12, nil)
            }
        }
        XCTAssertLessThanOrEqual(cache.count, NativeFontCache.capacity)
        XCTAssertGreaterThan(cache.count, 0)
    }

    func testTheCacheIsThreadSafe() {
        let expected = (0..<8).map { measureTextWidth("Label", "\(10 + $0)px sans-serif") }
        NativeFontCache.shared.removeAll()
        let lock = NSLock()
        var wrong = 0
        DispatchQueue.concurrentPerform(iterations: 2000) { i in
            if i % 97 == 0 { NativeFontCache.shared.removeAll() }
            let width = measureTextWidth("Label", "\(10 + i % 8)px sans-serif")
            if width != expected[i % 8] { lock.lock(); wrong += 1; lock.unlock() }
        }
        XCTAssertEqual(wrong, 0)
    }

    func testSubstitutesAreForgottenWhenFontsAreRegistered() {
        _ = FontDescription(css: "12px sans-serif").ctFont
        XCTAssertGreaterThan(NativeFontCache.shared.count, 0)
        NotificationCenter.default.post(
            name: kCTFontManagerRegisteredFontsChangedNotification as NSNotification.Name, object: nil
        )
        XCTAssertEqual(NativeFontCache.shared.count, 0)
    }
}
