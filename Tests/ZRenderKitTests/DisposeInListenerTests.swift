import XCTest
@testable import ZRenderKit

/// A listener may dispose the instance while an event is handled.
final class DisposeInListenerTests: XCTestCase {

    private final class NoPainter: PainterBase {
        func refresh(_ displayList: [Displayable]) {}
        func resize(_ width: Double?, _ height: Double?, _ dpr: Double?) {}
        func clear() {}
        func getWidth() -> Double { return 100 }
        func getHeight() -> Double { return 100 }
        func dispose() {}
    }

    /// After `drag` the element under the pointer is looked up, for `dragenter`, `dragover` and `dragleave`.
    func testWhileAnElementIsDragged() {
        for name in ["dragstart", "drag", "dragend", "drop"] {
            let zr = ZRenderKit.`init`(nil, nil, painter: NoPainter(), proxy: nil)
            var shape = RectShape()
            shape.width = 50
            shape.height = 50
            let el = Rect(), below = Rect()
            for rect in [below, el] {
                rect.setShape(shape)
                zr.add(rect)
            }
            el.draggable = .true
            var calls = 0
            (name == "drop" ? below : el).on(name, { _, _ in
                calls += 1
                zr.dispose()
                return nil
            })
            for (type, x) in [("mousemove", 10.0), ("mousedown", 10), ("mousemove", 20), ("mouseup", 20)] where calls == 0 {
                let event = ZRRawEvent()
                event.zrX = x
                event.zrY = 10
                event.which = 1
                zr.handler.dispatch(type, event)
            }
            XCTAssertEqual(calls, 1, name)
            XCTAssertTrue(zr.isDisposed, name)
        }
    }
}
