import XCTest
@testable import ZRenderKit

final class ZRTextStateTests: XCTestCase {
    /// The normal style that a state is left to is the one that the running animation leads to, as in
    /// `Element.saveCurrentToNormalState`.
    func testStateEnteredWhileTheStyleIsAnimated() {
        for useStates in [false, true] {
            let text = ZRText(["style": ["text": "a", "fill": "red", "opacity": 1.0] as [String: Any]])
            text.ensureState("emphasis").style = ["fill": "blue"]
            text.textStyle.opacity = 0
            text.animate("style").when(1000, ["opacity": 1.0]).start()
            let clip = text.animators[0].getClip()!
            _ = clip.step(0, 0)
            _ = clip.step(250, 250)
            XCTAssertEqual(text.textStyle.opacity ?? 1, 0.25, accuracy: 1e-9)

            if useStates { text.useStates(["emphasis"]) } else { text.useState("emphasis") }
            XCTAssertEqual(text.textStyle.fill, "blue")
            _ = clip.step(1000, 750)
            text.clearStates()
            XCTAssertEqual(text.textStyle.opacity, 1, "useStates: \(useStates)")
            XCTAssertEqual(text.textStyle.fill, "red")
        }
    }
}

/// A container that an app wrote itself.
private final class Box: Element, GroupLike {
    let child = Rect(["shape": ["width": 10.0, "height": 10.0] as [String: Any]])
    func childrenRef() -> [Element] { return [child] }
    override func activeChildrenRef() -> [Element]? { return childrenRef() }
}

final class CustomContainerTests: XCTestCase {
    func testChildrenAreListed() {
        let storage = Storage()
        let box = Box()
        storage.addRoot(box)
        XCTAssertTrue(storage.getDisplayList(true).first === box.child)
    }
}
