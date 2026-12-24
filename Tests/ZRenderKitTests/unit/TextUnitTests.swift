// Ported from zrender/test/ut/spec/graphic/Text.test.ts — keep in sync with upstream

import XCTest
@testable import ZRenderKit

final class TextUnitTests: XCTestCase {

    func test_richTextToken_synchronizesTextShadowToPainterStyle() throws {
        var token = TextStylePropsPart()
        token.fill = "#fff"
        token.textShadowBlur = 3
        token.textShadowColor = "#123456"
        token.textShadowOffsetX = 4
        token.textShadowOffsetY = 5

        var style = TextStyleProps()
        style.text = "{city|City Alpha}"
        style.rich = ["city": token]

        let text = ZRText()
        text.useStyle(style)
        XCTAssertNotNil(text.getBoundingRect())

        let span = try XCTUnwrap(text.childrenRef().compactMap { $0 as? TSpan }.first)
        XCTAssertEqual(span.tspanStyle.shadowBlur, 3)
        XCTAssertEqual(span.style.shadowBlur, 3)
        XCTAssertEqual(span.style.shadowColor, "#123456")
        XCTAssertEqual(span.style.shadowOffsetX, 4)
        XCTAssertEqual(span.style.shadowOffsetY, 5)
    }

    // upstream: it('Text#useState should merge rich style property.')
    func test_Text_useState_should_merge_rich_style_property() throws {
        var foo = TextStylePropsPart()
        foo.fill = "red"
        var style = TextStyleProps()
        style.rich = ["foo": foo]
        let text = ZRText(["style": style])

        var emphasisFoo = TextStylePropsPart()
        emphasisFoo.stroke = "blue"
        var emphasisStyle = TextStyleProps()
        emphasisStyle.rich = ["foo": emphasisFoo]

        // a state carries the style of a text either as the typed `textStyle` (this is what
        // the labels of ECharts use) or in the untyped `style` bag, like every other element.
        let typed = text.ensureState("emphasis")
        typed.textStyle = emphasisStyle
        let untyped = text.ensureState("select")
        untyped.style = ["rich": ["foo": ["stroke": "blue"]]]

        for state in ["emphasis", "select"] {
            text.useState(state)

            let merged = try XCTUnwrap(text.textStyle?.rich?["foo"])
            XCTAssertEqual(merged.fill, "red", state)
            XCTAssertEqual(merged.stroke, "blue", state)

            text.clearStates()
            let normal = try XCTUnwrap(text.textStyle?.rich?["foo"])
            XCTAssertEqual(normal.fill, "red", state)
            XCTAssertNil(normal.stroke, state)
        }
    }
}
