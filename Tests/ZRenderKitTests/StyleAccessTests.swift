// Upstream has one `this.style` object per element. Whichever way a style field is written (init options,
// attr, setStyle, a state, an animation), every reader has to see the same value.

import XCTest
@testable import ZRenderKit

final class StyleAccessTests: XCTestCase {

    // MARK: - one style per element

    func test_commonStyle_isTheRichStyle() {
        let path = Rect(["style": pathStyle { $0.opacity = 0 }])
        XCTAssertEqual(path.style.opacity, 0)

        path.attr(["style": ["opacity": 0.8] as [String: Any]])
        XCTAssertEqual([path.style.opacity, path.pathStyle.opacity], [0.8, 0.8])
        path.pathStyle.opacity = 0.7
        XCTAssertEqual(path.style.opacity, 0.7)
        path.style.opacity = 0.6
        XCTAssertEqual(path.pathStyle.opacity, 0.6)
        path.setStyle("opacity", 0.5)
        XCTAssertEqual([path.style.opacity, path.pathStyle.opacity], [0.5, 0.5])
        path.animate("style").when(0, ["opacity": 0.4, "shadowBlur": 3]).start()
        path.animators.first?.stop(true)
        XCTAssertEqual([path.style.opacity, path.pathStyle.opacity], [0.4, 0.4])
        XCTAssertEqual(path.style.shadowBlur, 3)
    }

    func test_invisibleElement_isPaintedAfterAttrOpacity() {
        let path = Rect(["shape": ["width": 10.0, "height": 10.0], "style": ["opacity": 0] as [String: Any]])
        XCTAssertFalse(path.shouldBePainted(100, 100, false, false))
        path.attr(["style": ["opacity": 1] as [String: Any]])
        XCTAssertTrue(path.shouldBePainted(100, 100, false, false))
    }

    func test_dictStyle_inInitOptions() {
        let options: [String: Any] = ["fill": "red", "lineWidth": 3, "opacity": 0.5, "blend": "lighter"]
        let path = Rect(["style": options])
        assertFill(path, "red")
        XCTAssertEqual(path.pathStyle.lineWidth, 3)
        XCTAssertEqual(path.pathStyle.blend, "lighter")
        XCTAssertEqual(path.pathStyle.lineCap, "butt", "defaults stay")

        let text = ZRText(["style": ["text": 12, "fill": "red", "fontSize": 20, "padding": [1, 2]] as [String: Any]])
        XCTAssertEqual(text.textStyle.text, "12")
        XCTAssertEqual(text.textStyle.fill, "red")
        guard case .number(20)? = text.textStyle.fontSize else { return XCTFail("fontSize") }
        guard case .array([1, 2])? = text.textStyle.padding else { return XCTFail("padding") }

        let image = ZRImage(["style": ["image": "a.png", "x": 1, "width": 20, "opacity": 0.5] as [String: Any]])
        guard case .url("a.png")? = image.imageStyle.image else { return XCTFail("image") }
        XCTAssertEqual([image.imageStyle.x, image.imageStyle.y, image.imageStyle.width], [1, 0, 20])
        XCTAssertEqual(image.style.opacity, 0.5)

        let tspan = TSpan(["style": ["text": "a", "x": 5, "fill": "red"] as [String: Any]])
        XCTAssertEqual(tspan.tspanStyle.text, "a")
        XCTAssertEqual(tspan.tspanStyle.x, 5)
    }

    func test_attrWithTypedStyle_extendsTheStyle() {
        let path = Rect(["style": pathStyle { $0.lineWidth = 4 }])
        path.attr("style", pathStyle { $0.fill = .string("red") })
        assertFill(path, "red")
        XCTAssertEqual(path.pathStyle.lineWidth, 4)

        let image = ZRImage()
        var style = ImageStyleProps()
        style.x = 7
        image.attr("style", style)
        XCTAssertEqual(image.imageStyle.x, 7)
        XCTAssertEqual(image.imageStyle.y, 0)
    }

    func test_setStyleByKey_reachesEveryField() {
        let path = Rect()
        path.setStyle("fill", "red").setStyle("lineWidth", 5).setStyle("lineCap", "round")
        assertFill(path, "red")
        XCTAssertEqual(path.pathStyle.lineWidth, 5)
        XCTAssertEqual(path.pathStyle.lineCap, "round")
        path.setStyle("fill", nil)
        XCTAssertNil(path.pathStyle.fill)

        let text = ZRText()
        text.setStyle("x", 10).setStyle("text", "a")
        XCTAssertEqual(text.textStyle.x, 10)
        XCTAssertEqual(text.textStyle.text, "a")
    }

    // MARK: - states

    func test_state_restoresDiscreteStyleFields() {
        let normals: [LineDash?] = [nil, .false, .solid, .dashed, .values([4, 2])]
        for normal in normals {
            let path = Rect(["style": pathStyle { $0.lineDash = normal }])
            path.ensureState("emphasis").style = ["lineDash": "dotted"]
            path.useState("emphasis")
            XCTAssertEqual(describe(path.pathStyle.lineDash), describe(.dotted))
            path.removeState("emphasis")
            XCTAssertEqual(describe(path.pathStyle.lineDash), describe(normal))
        }
    }

    func test_state_appliesAndRestoresEveryStyleField() {
        let decal = Pattern(.url("p.png"), .repeat)
        let path = Rect(["style": pathStyle { $0.lineCap = "square" }])
        path.ensureState("emphasis").style = [
            "lineCap": "round", "lineJoin": "bevel", "blend": "lighter",
            "strokeNoScale": true, "strokeFirst": true, "decal": decal, "stroke": "red", "miterLimit": 3
        ]
        for noAnimation in [true, false] {
            // A field that cannot be tweened changes at once, also when the state is animated.
            var transition = ElementAnimateConfig()
            transition.duration = 100
            path.stateTransition = transition
            path.useState("emphasis", false, noAnimation)
            let style = path.pathStyle!
            XCTAssertEqual([style.lineCap, style.lineJoin, style.blend], ["round", "bevel", "lighter"])
            XCTAssertEqual([style.strokeNoScale, style.strokeFirst], [true, true])
            XCTAssertTrue(style.decal === decal)
            path.clearStates(noAnimation)
            let restored = path.pathStyle!
            XCTAssertEqual([restored.lineCap, restored.lineJoin, restored.blend], ["square", nil, "source-over"])
            XCTAssertEqual([restored.strokeNoScale, restored.strokeFirst], [false, false])
            XCTAssertNil(restored.decal)
            XCTAssertNil(restored.stroke)
        }
        XCTAssertEqual(path.pathStyle.miterLimit, 10)
    }

    func test_state_patternAndGradientFill() {
        let normal = Pattern(.url("n.png"), .repeat)
        let gradient = LinearGradient(0, 0, 0, 1, [GradientColorStop(offset: 0, color: "red")])
        let path = Rect(["style": pathStyle { $0.fill = .pattern(normal) }])
        path.ensureState("emphasis").style = ["fill": ZRColor.linearGradient(gradient)]
        path.ensureState("select").style = ["fill": ZRColor.pattern(Pattern(.url("s.png"), .repeat))]

        path.useState("emphasis")
        guard case .linearGradient(let applied)? = path.pathStyle.fill else { return XCTFail("gradient") }
        XCTAssertTrue(applied === gradient)
        path.useState("select")
        guard case .pattern(let selected)? = path.pathStyle.fill else { return XCTFail("pattern") }
        XCTAssertFalse(selected === normal)
        path.clearStates()
        guard case .pattern(let restored)? = path.pathStyle.fill else { return XCTFail("restore") }
        XCTAssertTrue(restored === normal)
    }

    func test_state_ofImage() {
        let image = ZRImage(["style": ["image": "a.png", "width": 10, "opacity": 1] as [String: Any]])
        image.ensureState("emphasis").style = ["opacity": 0.5, "width": 20]
        image.useState("emphasis")
        XCTAssertEqual([image.imageStyle.opacity, image.imageStyle.width], [0.5, 20])
        image.clearStates()
        XCTAssertEqual([image.imageStyle.opacity, image.imageStyle.width], [1, 10])
    }

    func test_state_ofText_untypedStyle() {
        let text = ZRText(["style": ["text": "a", "fontSize": 12, "overflow": "truncate"] as [String: Any]])
        text.ensureState("emphasis").style = [
            "fontSize": 20, "backgroundColor": "red", "fontWeight": "bold", "overflow": NSNull()
        ]
        text.useState("emphasis")
        XCTAssertEqual(text.textStyle.animationGet("fontSize") as? Double, 20)
        XCTAssertEqual(text.textStyle.animationGet("backgroundColor") as? String, "red")
        XCTAssertEqual(text.textStyle.animationGet("fontWeight") as? String, "bold")
        XCTAssertNil(text.textStyle.overflow)
        text.clearStates()
        XCTAssertEqual(text.textStyle.animationGet("fontSize") as? Double, 12)
        XCTAssertNil(text.textStyle.backgroundColor)
        XCTAssertNil(text.textStyle.fontWeight)
        XCTAssertEqual(text.textStyle.overflow, "truncate")
    }

    // MARK: - text animation

    func test_animateTo_everyTextAnimationProp() throws {
        let from: [String: Any] = [
            "fontSize": 10, "lineHeight": 10, "width": 10, "height": 10, "borderWidth": 10,
            "textShadowBlur": 10, "textShadowOffsetX": 10, "textShadowOffsetY": 10,
            "shadowBlur": 10, "shadowOffsetX": 10, "shadowOffsetY": 10,
            "opacity": 0, "fillOpacity": 0, "strokeOpacity": 0, "lineWidth": 10,
            "padding": 10, "borderRadius": [10, 10],
            "fill": "rgba(0,0,0,1)", "stroke": "rgba(0,0,0,1)", "shadowColor": "rgba(0,0,0,1)",
            "textShadowColor": "rgba(0,0,0,1)", "backgroundColor": "rgba(0,0,0,1)", "borderColor": "rgba(0,0,0,1)"
        ]
        let animatable = try XCTUnwrap(DEFAULT_TEXT_ANIMATION_PROPS["style"] as? [String: Bool])
        XCTAssertEqual(Set(from.keys), Set(animatable.keys))

        let target = from.mapValues { value -> Any in
            if value is String { return "rgba(200,100,50,1)" }
            if value is [Int] { return [20, 30] }
            return value as? Int == 0 ? 1 : 20
        }
        let text = ZRText(["style": from])
        var cfg = ElementAnimateConfig()
        cfg.duration = 100
        cfg.easing = .named("linear")
        text.animateTo(["style": target], cfg)
        let clip = try XCTUnwrap(text.animators.first?.getClip())
        _ = clip.step(0, 0)
        _ = clip.step(50, 50)
        for (key, value) in from {
            let current = text.textStyle.animationGet(key)
            if value is String {
                XCTAssertEqual(current as? String, "rgba(100,50,25,1)", key)
            }
            else if value is [Int] {
                XCTAssertEqual(current as? [Double], [15, 20], key)
            }
            else {
                XCTAssertEqual(current as? Double, value as? Int == 0 ? 0.5 : 15, key)
            }
        }
    }

    func test_richStyle_fromOptionBag() throws {
        let text = ZRText(["style": [
            "text": "{a|x}", "rich": ["a": ["fontSize": 20, "width": "50%", "align": "right"] as [String: Any]]
        ] as [String: Any]])
        let token = try XCTUnwrap(text.textStyle.rich?["a"])
        guard case .number(20)? = token.fontSize, case .string("50%")? = token.width else {
            return XCTFail("rich token")
        }
        XCTAssertEqual(token.align, .right)
    }

    // MARK: - helpers

    private func pathStyle(_ build: (inout PathStyleProps) -> Void) -> PathStyleProps {
        var style = PathStyleProps()
        build(&style)
        return style
    }

    private func assertFill(_ path: Path, _ expected: String, line: UInt = #line) {
        guard case .string(let s)? = path.pathStyle.fill else { return XCTFail("no fill", line: line) }
        XCTAssertEqual(s, expected, line: line)
    }

    private func describe(_ dash: LineDash?) -> String { dash.map { "\($0)" } ?? "nil" }
}
