// Ownership regression tests. Upstream leaves reference cycles to the garbage collector; under ARC each of
// these would keep the objects alive forever. No upstream counterpart.
import XCTest
@testable import ZRenderKit

final class OwnershipTests: XCTestCase {

    private final class NullPainter: PainterBase {
        func refresh(_ displayList: [Displayable]) {}
        func resize(_ width: Double?, _ height: Double?, _ dpr: Double?) {}
        func clear() {}
        func getWidth() -> Double { return 100 }
        func getHeight() -> Double { return 100 }
        func dispose() {}
    }

    func testElementWithListenerIsReleased() {
        weak var weakEl: Element?
        autoreleasepool {
            let el = Circle()
            el.on("click", { _, _ in nil })
            weakEl = el
        }
        XCTAssertNil(weakEl)
    }

    func testListenerContextDefaultsToElement() {
        let el = Circle()
        let explicit = NSObject()
        var received: [AnyObject?] = []
        el.on("click", { ctx, _ in received.append(ctx); return nil })
        el.on("click", { ctx, _ in received.append(ctx); return nil }, explicit)
        el.trigger("click")
        XCTAssertEqual(received.count, 2)
        XCTAssertTrue(received[0] === el)
        XCTAssertTrue(received[1] === explicit)
    }

    func testStandaloneEventfulPassesItselfAsContext() {
        let eventful = Eventful()
        var received: AnyObject?
        eventful.on("a", { ctx, _ in received = ctx; return nil })
        eventful.trigger("a")
        XCTAssertTrue(received === eventful)
    }

    func testAttachedComponentsDoNotRetainHost() {
        weak var weakHost: Element?
        weak var weakText: Element?
        weak var weakClip: Element?
        weak var weakLine: Element?
        autoreleasepool {
            let host = Rect()
            let text = ZRText()
            let clip = Rect()
            let line = Polyline()
            host.setTextContent(text)
            host.setClipPath(clip)
            host.setTextGuideLine(line)
            XCTAssertTrue(text.__hostTarget === host)
            weakHost = host
            weakText = text
            weakClip = clip
            weakLine = line
        }
        XCTAssertNil(weakHost)
        XCTAssertNil(weakText)
        XCTAssertNil(weakClip)
        XCTAssertNil(weakLine)
    }

    func testUnfinishedAnimationDoesNotRetainElement() {
        weak var weakEl: Element?
        autoreleasepool {
            let el = Circle()
            el.animate(nil, true).when(1000, ["x": 100.0]).start()
            XCTAssertEqual(el.animators.count, 1)
            weakEl = el
        }
        XCTAssertNil(weakEl)
    }

    func testDisposeReleasesZRenderHandlerAndElements() {
        weak var weakZr: ZRender?
        weak var weakHandler: Handler?
        weak var weakEl: Element?
        autoreleasepool {
            let zr = ZRenderKit.`init`(nil, nil, painter: NullPainter())
            let el = Circle()
            var shape = CircleShape()
            shape.cx = 50
            shape.cy = 50
            shape.r = 20
            _ = el.setShape(shape)
            let group = Group()
            group.add(el)
            zr.add(group)
            zr.on("click", { _, _ in nil })
            // An unfinished animation whose `done` captures the element, as fade-out removal does.
            var cfg = ElementAnimateConfig()
            cfg.duration = 1000
            cfg.done = { group.remove(el) }
            el.animateTo(["x": 100.0], cfg)
            zr.refreshImmediately()
            let event = ZRRawEvent()
            event.zrX = 50
            event.zrY = 50
            zr.handler.mousemove(event)
            weakZr = zr
            weakHandler = zr.handler
            weakEl = el
            zr.dispose()
        }
        XCTAssertNil(weakZr)
        XCTAssertNil(weakHandler)
        XCTAssertNil(weakEl)
    }

    // Between the change and the next refresh the pointer still hits the elements that were painted.
    func testRemovedPaintedElementStillBubblesToItsOldParent() {
        let zr = ZRender(1, painter: NullPainter())
        var clicks = 0
        weak var weakGroup: Group?
        autoreleasepool {
            let group = Group()
            let rect = Rect()
            rect.setShape("width", 20.0)
            rect.setShape("height", 20.0)
            group.add(rect)
            group.on("click", { _, _ in clicks += 1; return nil })
            let root = Group()
            root.add(group)
            zr.add(root)
            zr.refreshImmediately()
            root.remove(group)
            weakGroup = group
        }
        for type in ["mousedown", "mouseup", "click"] {
            let e = ZRRawEvent()
            e.type = type
            e.zrX = 10
            e.zrY = 10
            zr.handler.dispatch(type, e)
        }
        XCTAssertEqual(clicks, 1)
        zr.refreshImmediately()
        zr.handler.dispatch("mousemove", ZRRawEvent())
        XCTAssertNil(weakGroup)
        zr.dispose()
    }

    // A click on a legend item rebuilds the legend. The old item still has to get its 'mouseout'.
    func testRemovedHoveredElementStillBubblesToItsOldParent() {
        let zr = ZRender(1, painter: NullPainter())
        var events: [String] = []
        weak var weakGroup: Group?
        autoreleasepool {
            let group = Group()
            let rect = Rect()
            rect.setShape("width", 20.0)
            rect.setShape("height", 20.0)
            rect.draggable = .true
            group.add(rect)
            for name in ["mouseover", "mouseout", "dragstart", "dragend"] {
                group.on(name, { _, _ in events.append(name); return nil })
            }
            zr.add(group)
            zr.refreshImmediately()
            weakGroup = group
        }
        func move(_ type: String, _ x: Double) {
            let e = ZRRawEvent()
            e.type = type
            e.zrX = x
            e.zrY = 10
            zr.handler.dispatch(type, e)
        }
        move("mousemove", 10)
        move("mousedown", 10)
        XCTAssertEqual(events, ["mouseover", "dragstart"])
        autoreleasepool { zr.storage.delAllRoots() }
        XCTAssertNotNil(weakGroup)
        move("mousemove", 90)
        move("mouseup", 90)
        XCTAssertEqual(events, ["mouseover", "dragstart", "mouseout", "dragend"])
        XCTAssertNil(weakGroup, "nothing may keep the old element once the pointer has left it")
        zr.dispose()
    }

    func testWeakMapReleasesTheValueWithItsKey() {
        final class Key: WeakMapKey { var __weakMapValues = WeakMapValues() }
        let map = WeakMap<Key, NSObject>()
        let other = WeakMap<Key, String>()
        weak var weakValue: NSObject?
        autoreleasepool {
            let key = Key()
            let value = NSObject()
            weakValue = value
            map.set(key, value)
            XCTAssertNil(other.get(key))
            other.set(key, "")
            XCTAssertTrue(map.get(key) === value)
            XCTAssertTrue(map.has(key))
            // A falsy value is not "had", as in upstream.
            XCTAssertFalse(other.has(key))
            XCTAssertEqual(other.get(key), "")
        }
        XCTAssertNil(weakValue)

        let key = Key()
        map.set(key, NSObject())
        XCTAssertTrue(map.delete(key))
        XCTAssertNil(map.get(key))
        XCTAssertFalse(map.delete(key))
    }
}
