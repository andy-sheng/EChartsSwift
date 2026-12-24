// Values of an element while states come and go, also in the middle of an animation. The expected values
// are those of zrender.js 6.1.0 for the same calls.

import XCTest
@testable import ZRenderKit

final class ElementStateValueTests: XCTestCase {

    private var time = 1000.0

    private func step(_ el: Element, _ delta: Double) {
        time += delta
        for animator in el.animators {
            if let clip = animator.getClip(), clip.step(time, delta) { clip.ondestroy() }
        }
    }

    private func config(_ duration: Double) -> ElementAnimateConfig {
        var cfg = ElementAnimateConfig()
        cfg.duration = duration
        return cfg
    }

    private func number(_ value: NumberOrString?) -> Double? {
        if case .number(let number)? = value { return number }
        return nil
    }

    private func style(_ el: Path) -> PathStyleProps { return el.pathStyle }

    /// The normal state gets the value that the entrance animation goes to, not the one it is at.
    func testStateDuringAnAnimationSavesItsFinalValue() {
        for transition in [false, true] {
            let el = Rect(["style": ["fill": "red", "opacity": 0.0, "lineWidth": 1.0] as [String: Any]])
            el.ensureState("emphasis").style = ["opacity": 0.5]
            if transition { el.stateTransition = config(100) }
            el.animateTo(["style": ["opacity": 1.0, "lineWidth": 5.0]], config(100))
            step(el, 0)
            step(el, 50)

            el.useState("emphasis")
            step(el, 0)
            step(el, 100)
            XCTAssertEqual(style(el).opacity, 0.5)
            XCTAssertEqual(style(el).lineWidth, 5)

            el.clearStates()
            step(el, 0)
            step(el, 100)
            XCTAssertEqual(style(el).opacity, 1, "transition: \(transition)")
            XCTAssertEqual(style(el).lineWidth, 5, "transition: \(transition)")
        }
    }

    func testStateDuringAShapeAnimationSavesItsFinalValue() {
        let el = Polyline(["shape": ["points": [[0.0, 0.0], [10.0, 10.0]], "percent": 0.0] as [String: Any]])
        el.ensureState("emphasis").shape = ["percent": 0.5]
        let shape = { el.shape as! PolylineShape }
        el.animateTo(["shape": ["percent": 1.0, "points": [[0.0, 0.0], [20.0, 20.0]]] as [String: Any]], config(100))
        step(el, 0)
        step(el, 50)

        el.useState("emphasis")
        XCTAssertEqual(shape().percent, 0.5)
        XCTAssertEqual(shape().points?.last?.x, 20)
        step(el, 50)
        XCTAssertEqual(shape().percent, 0.5)

        el.clearStates()
        XCTAssertEqual(shape().percent, 1)
        XCTAssertEqual(shape().points?.last?.x, 20)
    }

    /// `useStyle` gives the element another style object. The transition goes on with the old one.
    func testTransitionDoesNotWriteIntoAStyleThatCameLater() {
        let el = Rect(["style": ["fill": "#ff0000", "opacity": 1.0] as [String: Any]])
        el.ensureState("emphasis").style = ["opacity": 0.0]
        el.stateTransition = config(100)
        el.useState("emphasis")
        step(el, 0)
        step(el, 50)
        XCTAssertEqual(style(el).opacity ?? -1, 0.5, accuracy: 1e-9)

        var next = PathStyleProps()
        next.fill = .string("blue")
        next.opacity = 0.8
        el.useStyle(next)
        step(el, 20)
        XCTAssertEqual(style(el).opacity, 0.8)
        step(el, 100)
        XCTAssertEqual(style(el).opacity, 0.8)
        guard case .string("blue")? = style(el).fill else { return XCTFail("\(String(describing: style(el).fill))") }
    }

    /// Leaving a state brings the whole normal style back, not only the fields that the state names.
    func testLeavingAStateRestoresTheWholeStyle() {
        let el = ZRText(["style": ["text": "a", "fill": "red", "fontSize": 12.0] as [String: Any]])
        el.ensureState("emphasis").style = ["fill": "blue"]
        el.useState("emphasis")
        XCTAssertEqual(el.textStyle.fill, "blue")
        el.setStyle("fontSize", 30.0)
        el.setStyle("text", "b")
        el.clearStates()
        XCTAssertEqual(number(el.textStyle.fontSize), 12)
        XCTAssertEqual(el.textStyle.fill, "red")
        XCTAssertEqual(el.textStyle.text, "a")
    }

    /// Only plain values are animated. An array gets its new value at once.
    func testArrayOfAShapeIsNotAnimated() {
        let el = Sector(["shape": ["r": 10.0, "cornerRadius": [0.0, 0.0, 0.0, 0.0]] as [String: Any]])
        el.ensureState("emphasis").shape = ["r": 20.0, "cornerRadius": [8.0, 8.0, 8.0, 8.0]] as [String: Any]
        el.stateTransition = config(100)
        let shape = { el.shape as! SectorShape }
        el.useState("emphasis")
        XCTAssertEqual(shape().cornerRadius, .array([8, 8, 8, 8]))
        XCTAssertEqual(shape().r, 10)
        step(el, 0)
        step(el, 50)
        XCTAssertEqual(shape().r, 15)
        step(el, 50)
        el.clearStates()
        XCTAssertEqual(shape().cornerRadius, .array([0, 0, 0, 0]))
        XCTAssertEqual(shape().r, 20)
        step(el, 0)
        step(el, 100)
        XCTAssertEqual(shape().r, 10)
    }

    func testOrderAndVisibilityAreNotAnimated() {
        let el = Rect(["z2": 1.0, "x": 0.0])
        el.ensureState("emphasis").props = ["z2": 11.0, "z": 2.0, "invisible": true, "ignore": true, "x": 10.0]
        el.stateTransition = config(100)
        el.useState("emphasis")
        XCTAssertEqual([el.z2, el.z, el.x], [11, 2, 0])
        XCTAssertTrue(el.invisible)
        XCTAssertTrue(el.ignore)
        el.clearStates()
        XCTAssertEqual([el.z2, el.z, el.x], [1, 0, 0])
        XCTAssertFalse(el.invisible)
        XCTAssertFalse(el.ignore)
    }

    func testRichStylesOfAStateAreMergedIntoTheCurrentOnes() {
        let rich: [String: Any] = ["a": ["fill": "red", "fontSize": 20.0] as [String: Any], "b": ["fill": "green"]]
        let el = ZRText(["style": ["text": "{a|x}", "rich": rich] as [String: Any]])
        el.ensureState("emphasis").style = ["rich": ["a": ["fill": "blue"]]]
        el.useState("emphasis", true)
        XCTAssertEqual(el.textStyle.rich?["a"]?.fill, "blue")
        XCTAssertEqual(number(el.textStyle.rich?["a"]?.fontSize), 20)
        XCTAssertEqual(el.textStyle.rich?["b"]?.fill, "green")
        el.clearStates()
        XCTAssertEqual(el.textStyle.rich?["a"]?.fill, "red")
        XCTAssertEqual(number(el.textStyle.rich?["a"]?.fontSize), 20)
    }

    /// Intended difference to zrender.js, which leaves the opacity of the state in the normal style: a
    /// transition that is cut off ends with the normal value.
    func testStateThatIsLeftDuringItsTransition() {
        let el = Rect(["style": ["fill": "red"]])
        el.ensureState("emphasis").style = ["opacity": 0.2]
        el.stateTransition = config(100)
        el.useState("emphasis")
        step(el, 0)
        step(el, 50)
        el.clearStates(true)
        step(el, 100)
        XCTAssertEqual(style(el).opacity, 1)
    }

    /// `noAnimation` is for the states that are entered. Upstream leaves all of them with `clearStates()`.
    func testNoStatesAtAllIsATransition() {
        let el = Rect(["style": ["fill": "red", "opacity": 1.0] as [String: Any]])
        el.ensureState("emphasis").style = ["opacity": 0.2]
        el.useState("emphasis", true)
        XCTAssertEqual(style(el).opacity, 0.2)
        el.stateTransition = config(100)
        el.useStates([], true)
        step(el, 0)
        step(el, 50)
        XCTAssertEqual(try XCTUnwrap(style(el).opacity), 0.6, accuracy: 1e-9)
        step(el, 50)
        XCTAssertEqual(style(el).opacity, 1)
    }

    func testSmoothConstraintAndLocationInAState() {
        let line = Polyline(["shape": ["points": [[0.0, 0.0], [10.0, 5.0], [20.0, 0.0]], "smooth": 0.5] as [String: Any]])
        line.ensureState("emphasis").shape = ["smoothConstraint": [[0.0, 0.0], [5.0, 5.0]]]
        let shape = { line.shape as! PolylineShape }
        line.useState("emphasis")
        XCTAssertEqual(shape().smoothConstraint?.last?.x, 5)
        line.clearStates()
        XCTAssertNil(shape().smoothConstraint)

        let trochoid = Trochoid(["shape": ["location": "out", "r": 10.0] as [String: Any]])
        trochoid.ensureState("emphasis").shape = ["location": "in"]
        let location = { (trochoid.shape as! TrochoidShape).location }
        trochoid.useState("emphasis")
        XCTAssertEqual(location(), "in")
        trochoid.clearStates()
        XCTAssertEqual(location(), "out")
    }

    /// The typed colour of the port is as good as the string.
    func testTypedColourInAKeyframe() {
        for color in [ZRColor.string("#ffffff"), "#ffffff"] as [Any] {
            let el = Rect(["style": ["fill": "#000000"]])
            el.animate("style").when(100, ["fill": color]).start()
            step(el, 0)
            step(el, 50)
            guard case .string(let fill)? = style(el).fill else { return XCTFail("no colour") }
            XCTAssertEqual(fill, "rgba(127,127,127,1)", "\(type(of: color))")
        }
    }

    /// The box needs two corners and a point two coordinates. JS reads `undefined` there.
    func testPointsThatAreIncomplete() {
        let points = [[0.0, 0.0], [10.0, 5.0], [20.0, 0.0]]
        for constraint in [[], [[0.0, 0.0]]] as [[[Double]]] {
            for path in [Polyline(["shape": ["points": points, "smooth": 0.5]]), Polygon(["shape": ["points": points, "smooth": 0.5]])] as [Path] {
                let free = path.getUpdatedPathProxy(false).data
                path.attr(["shape": ["smoothConstraint": constraint]])
                XCTAssertEqual(path.getUpdatedPathProxy(false).data, free)
            }
        }
        let line = Polyline(["shape": ["points": points]])
        var cfg = ElementAnimateConfig()
        cfg.duration = 100
        line.animateTo(["shape": ["points": [[1.0], [2.0], [3.0]]]], cfg)
        step(line, 0)
        step(line, 50)
        let point = (line.shape as! PolylineShape).points?[0]
        XCTAssertEqual(point?.x, 0.5)
        XCTAssertEqual(point?.y.isNaN, true)
    }

    /// Rows of different length in the keyframes: a missing number of the last one is NaN, one of the first one is
    /// filled from the last one.
    func testKeyframesWithIncompletePoints() {
        for (first, last, expected) in [
            ([[0.0, 0.0], [50.0, 80.0]], [[1.0], [2.0]], [[0.5, .nan], [26.0, .nan]]),
            ([[0.0, 0.0], [50.0]], [[1.0, 1.0], [2.0, 2.0]], [[0.5, 0.5], [26.0, 2.0]])
        ] as [([[Double]], [[Double]], [[Double]])] {
            let line = Polyline(["shape": ["points": [[0.0, 0.0], [1.0, 1.0]]]])
            line.animate("shape", false).when(0, ["points": first]).when(100, ["points": last]).start()
            step(line, 0)
            step(line, 50)
            let points = ((line.shape as! PolylineShape).points ?? []).map { [$0.x, $0.y] }
            XCTAssertEqual("\(points)", "\(expected)")
        }
    }

    /// Nothing to animate: no animator, but `done` is called.
    func testTransitionToTheSameStyle() {
        let el = Rect(["style": ["fill": "#000000"]])
        var done = 0
        var cfg = ElementAnimateConfig()
        cfg.duration = 100
        cfg.done = { done += 1 }
        el.stateTransition = cfg
        el.ensureState("emphasis").style = ["fill": "#000000"]
        el.useState("emphasis")
        XCTAssertEqual(el.animators.count, 0)
        XCTAssertEqual(done, 1)
    }
}
