import XCTest
@testable import ZRenderKit

/// A style given as a dictionary at creation is merged key by key, as with `attr('style', …)`.
final class StyleDictionaryInitTests: XCTestCase {
    func testAStyleDictionaryAtCreationIsApplied() {
        let rect = Rect(["shape": ["x": 1.0, "y": 2.0, "width": 3.0, "height": 4.0],
                         "style": ["fill": "red", "opacity": 0.5]])
        XCTAssertEqual(rect.pathStyle.opacity, 0.5)
        let other = Rect()
        other.attr("style", ["fill": "red", "opacity": 0.5])
        XCTAssertEqual("\(String(describing: rect.pathStyle.fill))", "\(String(describing: other.pathStyle.fill))")

        let text = ZRText(["style": ["text": "abc"]])
        XCTAssertEqual(text.textStyle.text, "abc")

        let image = ZRImage(["style": ["width": 5.0]])
        XCTAssertEqual(image.imageStyle.width, 5)
    }

    /// The own properties of a path are set from a dictionary too.
    func testPathPropertiesInADictionary() {
        let path = Path(["segmentIgnoreThreshold": 2.0, "strokeContainThreshold": 8.0, "subPixelOptimize": true,
                         "autoBatch": true])
        XCTAssertEqual(path.segmentIgnoreThreshold, 2)
        XCTAssertEqual(path.strokeContainThreshold, 8)
        XCTAssertTrue(path.subPixelOptimize)
        XCTAssertTrue(path.autoBatch)
        path.attr(["segmentIgnoreThreshold": 0.0, "subPixelOptimize": false])
        XCTAssertEqual(path.segmentIgnoreThreshold, 0)
        XCTAssertFalse(path.subPixelOptimize)
    }

    /// A property that is rarely set is stored outside of the element, also when it is changed in place.
    func testRarelySetProperties() {
        let el = Rect()
        XCTAssertNil(el.textConfig)
        el.textConfig = ElementTextConfig()
        el.textConfig?.position = "top"
        let config = el.textConfig
        el.textConfig?.position = "left"
        XCTAssertEqual(config?.position as? String, "top")
        XCTAssertEqual(el.textConfig?.position as? String, "left")
        el.textConfig = nil
        XCTAssertNil(el.textConfig)
    }
}
