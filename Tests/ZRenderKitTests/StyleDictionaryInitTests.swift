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
}
