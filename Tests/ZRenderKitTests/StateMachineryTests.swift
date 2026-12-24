// StateMachineryTests.swift — exercises the ported Element state machinery
// (ensureState / useState / useStates / clearStates / toggleState + stateTransition), the engine
// behind test/state.html. Self-contained: @testable import only, drives the transition animators'
// clips at deterministic timestamps (no wall clock), exactly like AnimationSmokeTests.

import XCTest
@testable import ZRenderKit

final class StateMachineryTests: XCTestCase {

    /// Build the state.html rect: shape {-50,-50,100,100} at (100,100), red, with the 6 states and an
    /// (non-additive, for deterministic endpoints) cubicOut stateTransition.
    private func makeStatefulRect() -> Rect {
        var rs = RectShape(); rs.x = -50; rs.y = -50; rs.width = 100; rs.height = 100
        let r = Rect(); r.setShape(rs)
        r.x = 100; r.y = 100
        var st = PathStyleProps(); st.fill = .string("red"); st.shadowColor = "rgba(0,0,0,0.5)"
        r.useStyle(st)

        r.ensureState("moveRight").x = 200
        r.ensureState("moveDown").y = 200
        r.ensureState("rotate").rotation = 2
        r.ensureState("enlarge").shape = ["x": -100.0, "y": -100.0, "width": 200.0, "height": 200.0]
        r.ensureState("changeFill").style = ["fill": "green"]   // raw string (html: 'green'); color tween
        r.ensureState("changeNativeFill").style = ["fill": ZRColor.string("green")]
        r.ensureState("shadow").style = ["shadowBlur": 20.0]

        var transition = ElementAnimateConfig()
        transition.duration = 1000
        transition.additive = false   // endpoints are identical to additive; simpler to assert
        transition.easing = .named("cubicOut")
        r.stateTransition = transition
        return r
    }

    private var clock: Double = 0
    /// Drive every running animator on `el` to completion (steps each clip from `clock` to clock+ms).
    private func drive(_ el: Element, _ ms: Double = 1000) {
        let start = clock
        let anims = el.animators
        for a in anims { _ = a.getClip()?.step(start, 0) }      // first step pins _startTime = start
        clock = start + ms
        for a in anims { _ = a.getClip()?.step(clock, ms) }     // jump to end → final keyframe
    }

    private func rectWidth(_ r: Rect) -> Double? { (r.shape as? RectShape)?.width }

    func test_toggle_transform_state_applies_and_restores() throws {
        let r = makeStatefulRect()
        XCTAssertEqual(r.x, 100)
        XCTAssertFalse(r.hasState())

        // Toggle moveRight ON → animates x 100 -> 200.
        r.toggleState("moveRight", true)
        XCTAssertTrue(r.hasState())
        XCTAssertEqual(r.currentStates, ["moveRight"])
        drive(r)
        XCTAssertEqual(r.x, 200, accuracy: 1e-6, "moveRight should animate x to 200")

        // Toggle moveRight OFF → restores x -> 100 (normal).
        r.toggleState("moveRight", false)
        XCTAssertFalse(r.hasState())
        XCTAssertEqual(r.currentStates, [])
        drive(r)
        XCTAssertEqual(r.x, 100, accuracy: 1e-6, "removing moveRight should restore x to 100")
    }

    func test_toggle_shape_state_enlarge() throws {
        let r = makeStatefulRect()
        XCTAssertEqual(rectWidth(r), 100)

        r.toggleState("enlarge", true)
        drive(r)
        XCTAssertEqual(rectWidth(r) ?? 0, 200, accuracy: 1e-6, "enlarge should animate shape.width to 200")

        r.toggleState("enlarge", false)
        drive(r)
        XCTAssertEqual(rectWidth(r) ?? 0, 100, accuracy: 1e-6, "removing enlarge should restore shape.width to 100")
    }

    func test_toggle_style_state_shadow() throws {
        let r = makeStatefulRect()
        XCTAssertEqual(r.pathStyle.shadowBlur ?? 0, 0)

        r.toggleState("shadow", true)
        drive(r)
        XCTAssertEqual(r.pathStyle.shadowBlur ?? 0, 20, accuracy: 1e-6, "shadow should animate shadowBlur to 20")

        r.toggleState("shadow", false)
        drive(r)
        XCTAssertEqual(r.pathStyle.shadowBlur ?? 0, 0, accuracy: 1e-6, "removing shadow should restore shadowBlur to 0")
    }

    /// fill color state (red -> green) — exercises the color tween through the ZRColor↔string bridge.
    private func fillString(_ r: Rect) -> String? {
        if case .some(.string(let s)) = r.pathStyle.fill { return s }
        return nil
    }

    func test_toggle_fill_color_state() throws {
        let r = makeStatefulRect()
        XCTAssertEqual(fillString(r), "red")

        r.toggleState("changeFill", true)
        drive(r)
        // At completion the fill is the target green (the tween emits an rgba string; parse-compare it).
        let applied = try XCTUnwrap(color.parse(fillString(r) ?? ""))
        let green = try XCTUnwrap(color.parse("green"))
        for i in 0..<3 { XCTAssertEqual(applied[i], green[i], accuracy: 1.0, "changeFill should reach green (channel \(i))") }

        r.toggleState("changeFill", false)
        drive(r)
        let restored = try XCTUnwrap(color.parse(fillString(r) ?? ""))
        let red = try XCTUnwrap(color.parse("red"))
        for i in 0..<3 { XCTAssertEqual(restored[i], red[i], accuracy: 1.0, "removing changeFill should restore red (channel \(i))") }
    }

    func test_native_zrcolor_state_uses_color_tween_instead_of_discrete_jump() throws {
        let r = makeStatefulRect()
        r.toggleState("changeNativeFill", true)

        let animator = try XCTUnwrap(r.animators.first {
            $0.__fromStateTransition != nil && $0.targetName == "style" && $0.getTrack("fill") != nil
        }, "a strongly-typed ZRColor state target must still create a fill tween")
        let clip = try XCTUnwrap(animator.getClip())
        _ = clip.step(0, 0)
        _ = clip.step(500, 500)

        let mid = try XCTUnwrap(color.parse(fillString(r) ?? ""))
        let red = try XCTUnwrap(color.parse("red"))
        let green = try XCTUnwrap(color.parse("green"))
        XCTAssertNotEqual(mid[0], red[0], "mid-frame must have left the source color")
        XCTAssertNotEqual(mid[0], green[0], "mid-frame must not jump directly to the target color")

        _ = clip.step(1000, 500)
        let end = try XCTUnwrap(color.parse(fillString(r) ?? ""))
        for i in 0..<3 { XCTAssertEqual(end[i], green[i], accuracy: 1.0) }

        r.toggleState("changeNativeFill", false)
        let restoreAnimator = try XCTUnwrap(r.animators.first {
            $0.__fromStateTransition != nil && $0.targetName == "style" && $0.getTrack("fill") != nil
        }, "leaving a strongly-typed color state must animate back to the normal fill")
        let restoreClip = try XCTUnwrap(restoreAnimator.getClip())
        _ = restoreClip.step(1000, 0)
        _ = restoreClip.step(1500, 500)
        let restoreMid = try XCTUnwrap(color.parse(fillString(r) ?? ""))
        XCTAssertNotEqual(restoreMid[0], green[0], "restore mid-frame must have left the state color")
        XCTAssertNotEqual(restoreMid[0], red[0], "restore mid-frame must not jump to normal")

        _ = restoreClip.step(2000, 500)
        let restored = try XCTUnwrap(color.parse(fillString(r) ?? ""))
        for i in 0..<3 { XCTAssertEqual(restored[i], red[i], accuracy: 1.0) }
    }

    func test_additive_accumulation_then_clearStates() throws {
        let r = makeStatefulRect()

        // Stack two states: moveRight (x) then enlarge (shape). Both stay active (keepCurrentStates).
        r.toggleState("moveRight", true)
        drive(r)
        r.toggleState("enlarge", true)
        drive(r)
        XCTAssertEqual(r.currentStates, ["moveRight", "enlarge"])
        XCTAssertEqual(r.x, 200, accuracy: 1e-6, "moveRight stays applied while enlarge is added")
        XCTAssertEqual(rectWidth(r) ?? 0, 200, accuracy: 1e-6, "enlarge applied on top of moveRight")

        // clearStates → everything restores to normal.
        r.clearStates()
        XCTAssertFalse(r.hasState())
        drive(r)
        XCTAssertEqual(r.x, 100, accuracy: 1e-6, "clearStates restores x")
        XCTAssertEqual(rectWidth(r) ?? 0, 100, accuracy: 1e-6, "clearStates restores shape.width")
    }

    /// The entries that only one of the arrays has are NaN on the way, as in zrender.js.
    func test_additive_animation_of_arrays_with_another_length() {
        let rect = Rect(["shape": ["width": 10.0, "height": 10.0, "r": [1.0, 2.0, 3.0, 4.0]] as [String: Any]])
        func radii() -> [Double] { rect.shape.animationGet("r") as? [Double] ?? [] }
        func animate(to r: [Double]) {
            var cfg = ElementAnimateConfig()
            cfg.duration = 300
            cfg.additive = true
            cfg.easing = .named("linear")
            rect.animateTo(["shape": ["r": r]], cfg)
        }
        func step(_ time: Double) {
            for animator in rect.animators { _ = animator.getClip()?.step(time, 50) }
        }
        animate(to: [5, 6, 7, 8])
        step(0)
        step(75)
        XCTAssertEqual(radii(), [2, 3, 4, 5])
        animate(to: [9, 9])
        for time in stride(from: 75.0, through: 450, by: 25) { step(time) }
        XCTAssertEqual(radii().prefix(2), [9, 9])
    }

    func test_useStates_merges_and_restores_dropped() throws {
        let r = makeStatefulRect()

        // Apply moveRight + moveDown together.
        r.useStates(["moveRight", "moveDown"])
        drive(r)
        XCTAssertEqual(r.x, 200, accuracy: 1e-6)
        XCTAssertEqual(r.y, 200, accuracy: 1e-6)

        // Switch to just moveDown → x should drop back to normal (100), y stays 200.
        r.useStates(["moveDown"])
        drive(r)
        XCTAssertEqual(r.x, 100, accuracy: 1e-6, "dropping moveRight restores x to normal")
        XCTAssertEqual(r.y, 200, accuracy: 1e-6, "moveDown still keeps y at 200")
    }

    // ───────────────────────────── attached-text state propagation (the label restyle seam) ─────────────────────────────
    //
    // When a HOST element enters a state, its attached `textContent` must switch to its own state style
    // too (upstream Element.useState/useStates propagate the state to `_textContent`). And a `ZRText`
    // reads its per-state `ElementState.textStyle` (written by `label/labelStyle.swift`) back onto its
    // live `textStyle` when the state activates — restoring the normal style on downplay.

    /// Build a host Rect with an attached label ZRText whose "emphasis" state carries a red fill.
    private func makeLabeledHost() -> (Rect, ZRText) {
        var rs = RectShape(); rs.x = -50; rs.y = -50; rs.width = 100; rs.height = 100
        let host = Rect(); host.setShape(rs); host.x = 100; host.y = 100
        var hs = PathStyleProps(); hs.fill = .string("blue"); host.useStyle(hs)
        // The host carries its own emphasis state (as `setStatesStylesFromModel` gives every data el):
        //   without it, single `useState('emphasis')` early-returns ("state not exists") before the
        //   textContent propagation — the `useStates` interaction path has no such guard.
        host.ensureState("emphasis").style = ["fill": "green"]

        let label = ZRText()
        var ns = TextStyleProps(); ns.text = "hi"; ns.fill = "black"; ns.x = 5; ns.y = 6
        label.useStyle(ns)
        // The per-state textStyle side-channel (as `setLabelStyle` writes it).
        var es = TextStyleProps(); es.fill = "red"; es.fontWeight = .bold
        label.ensureState("emphasis").textStyle = es
        host.setTextContent(label)
        return (host, label)
    }

    func test_host_useState_propagates_to_textContent_and_restores() throws {
        let (host, label) = makeLabeledHost()
        XCTAssertEqual(label.textStyle.fill, "black", "label starts at its normal fill")
        XCTAssertNil(label.textStyle.fontWeight, "label starts with no weight override")

        // Host enters emphasis → label must switch to its emphasis textStyle.
        host.useState("emphasis")
        XCTAssertEqual(label.currentStates, ["emphasis"], "state propagated to the attached textContent")
        XCTAssertEqual(label.textStyle.fill, "red", "label restyles to the emphasis fill")
        if case .bold = label.textStyle.fontWeight {} else {
            XCTFail("label picks up the emphasis fontWeight (bold)")
        }
        // Layout position (x/y) preserved across the restyle.
        XCTAssertEqual(label.textStyle.x, 5)
        XCTAssertEqual(label.textStyle.y, 6)

        // Host returns to normal → label restores its normal fill and drops the weight override.
        host.clearStates()
        XCTAssertTrue(label.currentStates.isEmpty, "downplay propagated to the attached textContent")
        XCTAssertEqual(label.textStyle.fill, "black", "label restores its normal fill on downplay")
        XCTAssertNil(label.textStyle.fontWeight, "label drops the emphasis weight on downplay")
    }

    func test_host_useStates_propagates_to_textContent() throws {
        // The primary interaction path (states.applyElementStates → useStates([...])).
        let (host, label) = makeLabeledHost()
        host.useStates(["emphasis"])
        XCTAssertEqual(label.currentStates, ["emphasis"])
        XCTAssertEqual(label.textStyle.fill, "red", "useStates path also restyles the attached label")

        host.useStates([])   // clear
        XCTAssertTrue(label.currentStates.isEmpty)
        XCTAssertEqual(label.textStyle.fill, "black", "clearing states restores the label")
    }

    func test_host_useStates_applies_and_restores_stateTextConfig() {
        let (host, _) = makeLabeledHost()
        var normal = ElementTextConfig()
        normal.position = "center"
        normal.local = true
        normal.distance = 7
        host.setTextConfig(normal)

        var emphasis = ElementTextConfig()
        emphasis.position = "right"
        host.ensureState("emphasis").textConfig = emphasis

        host.useStates(["emphasis"])
        XCTAssertEqual(host.textConfig?.position as? String, "right")
        XCTAssertEqual(host.textConfig?.local, true, "partial state must preserve normal positioning fields")
        XCTAssertEqual(host.textConfig?.distance, 7)

        host.useStates([])
        XCTAssertEqual(host.textConfig?.position as? String, "center")
    }

    func test_host_useState_applies_and_restores_stateTextConfig() {
        let (host, _) = makeLabeledHost()
        var normal = ElementTextConfig()
        normal.position = "center"
        normal.local = true
        normal.distance = 7
        host.setTextConfig(normal)

        var emphasis = ElementTextConfig()
        emphasis.position = "right"
        host.ensureState("emphasis").textConfig = emphasis

        _ = host.useState("emphasis")
        XCTAssertEqual(host.textConfig?.position as? String, "right")
        XCTAssertEqual(host.textConfig?.local, true, "partial state must preserve normal positioning fields")
        XCTAssertEqual(host.textConfig?.distance, 7)

        host.clearStates()
        XCTAssertEqual(host.textConfig?.position as? String, "center")
    }

    // MARK: a state and an animation of the same style. The values are those of zrender.js.

    private func animatedElements(_ transition: Double?) -> [Displayable] {
        let style: [String: Any] = ["text": "a", "fill": "red", "stroke": "red", "lineWidth": 1.0, "opacity": 1.0]
        let elements = [Rect(["style": style]), ZRText(["style": style])]
        for el in elements {
            if let transition = transition {
                var config = ElementAnimateConfig()
                config.duration = transition
                el.stateTransition = config
            }
        }
        return elements
    }

    private func animateLineWidthAndOpacity(_ el: Displayable) {
        var config = ElementAnimateConfig()
        config.duration = 150
        el.animateTo(["style": ["lineWidth": 7.0, "opacity": 0.6]], config)
    }

    /// The steps of `drive`: the new clips start, then `ms` go by.
    private func pass(_ el: Element, _ ms: Double) {
        for ms in [0, ms] {
            clock += ms
            for animator in el.animators {
                if let clip = animator.getClip(), clip.step(clock, ms) { clip.ondestroy() }
            }
        }
    }

    private func check(_ el: Displayable, _ lineWidth: Double, _ opacity: Double, _ message: String, line: UInt = #line) {
        let values = (el as? ZRText).map { ($0.textStyle.lineWidth, $0.textStyle.opacity) }
            ?? (el as? Path).map { ($0.pathStyle.lineWidth, $0.pathStyle.opacity) }
        XCTAssertEqual(values?.0 ?? 1, lineWidth, accuracy: 1e-3, "lineWidth, \(message)", line: line)
        XCTAssertEqual(values?.1 ?? 1, opacity, accuracy: 1e-3, "opacity, \(message)", line: line)
    }

    /// Leaving a state also restores what an animation has changed during the state.
    func test_leaving_a_state_while_the_style_is_animated() {
        for transition in [nil, 100.0] {
            for el in animatedElements(transition) {
                let name = "\(type(of: el)), transition \(transition ?? 0)"
                el.ensureState("emphasis").style = ["fill": "blue"]
                el.useState("emphasis")
                pass(el, 200)
                animateLineWidthAndOpacity(el)
                pass(el, 50)
                check(el, 3, 0.8667, name)
                el.clearStates()
                if transition == nil {
                    check(el, 1, 1, name)
                }
                else {
                    check(el, 3, 0.8667, name)
                    pass(el, 50)
                    check(el, 2, 0.9333, name)
                }
                pass(el, 300)
                check(el, 1, 1, name)
            }
        }
    }

    /// A state lets the animation of the other fields go on, and leaving it restores the end of it.
    func test_entering_a_state_while_the_style_is_animated() {
        for transition in [nil, 100.0] {
            for el in animatedElements(transition) {
                let name = "\(type(of: el)), transition \(transition ?? 0)"
                el.ensureState("blur").style = ["opacity": 0.1]
                animateLineWidthAndOpacity(el)
                pass(el, 50)
                check(el, 3, 0.8667, name)
                el.useState("blur")
                pass(el, 50)
                check(el, 5, transition == nil ? 0.4 : 0.4833, name)
                pass(el, 300)
                check(el, 7, 0.1, name)
                el.clearStates()
                pass(el, 300)
                check(el, 7, 0.6, name)
            }
        }
    }
}
