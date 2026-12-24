import XCTest
import CoreGraphics
import QuartzCore
import ZRenderKit
@testable import NativePainter

/// `CALayerPainter` does not draw the elements again that did not change since the last frame. What it shows has to be
/// what a painter shows that draws everything.
final class FrameReuseTests: XCTestCase {

    private let size = CGSize(width: 90, height: 70)

    /// Overlapping translucent elements, so that drawing one of them twice or not at all shows.
    private func scene() -> (Group, [Displayable]) {
        let root = Group(), clipped = Group()
        var clip = RectShape()
        clip.x = 5; clip.y = 5; clip.width = 60; clip.height = 45
        let clipPath = Rect()
        clipPath.setShape(clip)
        clipped.setClipPath(clipPath)
        let elements: [Displayable] = (0..<8).map { i in
            let x = Double(i) * 8 + 0.3
            return i % 2 == 0
                ? rect(x, x / 2, 30, 25) { $0.fill = .string("rgba(200,40,0,0.4)"); $0.stroke = .string("#00f"); $0.lineWidth = 1.5 }
                : circle(x + 10, 30, 14) { $0.fill = .string("rgba(0,140,60,0.5)"); $0.shadowBlur = 4; $0.shadowColor = "#000" }
        }
        for (i, el) in elements.enumerated() { (i < 4 ? clipped : root).add(el) }
        root.add(clipped)
        return (root, elements)
    }

    private func check(
        _ painter: CALayerPainter, _ storage: Storage, _ message: String, file: StaticString = #filePath, line: UInt = #line
    ) throws {
        let list = storage.getDisplayList(true)
        painter.refresh(list)
        let full = CALayerPainter(size: painter.surfaceSize, dpr: painter.dpr, backgroundColor: painter.backgroundColor)
        full.refresh(list)
        XCTAssertEqual(try contents(painter).bytes, try contents(full).bytes, message, file: file, line: line)
    }

    func testShowsWhatDrawingEverythingShows() throws {
        let (root, elements) = scene()
        let storage = Storage()
        storage.addRoot(root)
        let painter = CALayerPainter(size: size, dpr: 2)
        painter._keepPixelsThreshold = 0
        try check(painter, storage, "first frame")

        let top = rect(20, 20, 10, 10, fill: "rgba(0,0,0,0.5)")
        top.z = 5
        root.add(top)
        for step in 0..<4 {
            top.attr("x", Double(step) * 7)
            try check(painter, storage, "an element on top moves, \(step)")
        }
        // `z2` moves an element in the list, as emphasis does.
        for (i, el) in elements.enumerated() {
            el.attr("z2", 10.0)
            try check(painter, storage, "element \(i) comes to the front")
            el.attr("z2", 0.0)
            (el as! Path).setStyle("fill", "rgba(90,0,90,0.5)")
            top.attr("y", Double(i))
            try check(painter, storage, "element \(i) goes back in another color")
        }
        (elements[0].parent as! Group).attr("x", 6.5)
        try check(painter, storage, "a group moves")
        var shape = RectShape()
        shape.x = 0; shape.y = 0; shape.width = 30; shape.height = 30
        ((elements[0].parent as! Group).getClipPath() as! Rect).setShape(shape)
        try check(painter, storage, "a clip changes")
        elements[1].attr("ignore", true)
        try check(painter, storage, "an element is hidden")
        elements[1].attr("ignore", false)
        elements[2].attr("invisible", true)
        try check(painter, storage, "another one is")
        root.remove(elements[6])
        try check(painter, storage, "an element is removed")
        painter.setBackgroundColor("#ffe")
        try check(painter, storage, "a background")
        painter.resize(70, 80, nil)
        try check(painter, storage, "another size")
        painter.resize(nil, nil, 1)
        try check(painter, storage, "another scale")
        painter.clear()
        try check(painter, storage, "after clear")
    }

    func testUnchangedFrameIsNotDrawnAgain() throws {
        let (root, elements) = scene()
        let storage = Storage()
        storage.addRoot(root)
        let painter = CALayerPainter(size: size, dpr: 1)
        painter.refresh(storage.getDisplayList(true))
        let first = try XCTUnwrap(painter.rootLayer.contents) as AnyObject
        painter.refresh(storage.getDisplayList(true))
        XCTAssertTrue(try XCTUnwrap(painter.rootLayer.contents) as AnyObject === first)
        (elements[3] as! Path).setStyle("opacity", 0.9)
        painter.refresh(storage.getDisplayList(true))
        XCTAssertFalse(try XCTUnwrap(painter.rootLayer.contents) as AnyObject === first)
    }

    /// An incremental element draws only what was added to it, in every frame.
    func testIncrementalElementsAreDrawnInEveryFrame() throws {
        let painter = CALayerPainter(size: size, dpr: 1)
        painter._keepPixelsThreshold = 0
        let below = rect(0, 0, 40, 40, fill: "#f00"), incremental = IncrementalDisplayable()
        let above = rect(30, 30, 30, 30, fill: "rgba(0,0,255,0.5)")
        let list = [below, incremental, above]
        for i in 0..<4 {
            incremental.addDisplayable(rect(Double(i) * 10, 50, 10, 10, fill: "#0f0"))
            painter.refresh(list)
            XCTAssertEqual(try contents(painter).at(i * 10 + 5, 55).g, i == 3 ? 127 : 255, accuracy: 1)
            XCTAssertEqual(try contents(painter).at(5, 55).g, 255, "what was added first stays")
            above.markRedraw()
        }
    }

    /// The shape of an element that was not drawn has to be built when the element is shown.
    func testShapeOfAnElementThatIsNotDrawnStaysDirty() throws {
        let storage = Storage()
        let el = rect(0, 0, 10, 10, fill: "#f00")
        storage.addRoot(el)
        let painter = CALayerPainter(size: size, dpr: 1)
        painter.refresh(storage.getDisplayList(true))
        el.attr("invisible", true)
        var shape = RectShape()
        shape.x = 40; shape.y = 40; shape.width = 10; shape.height = 10
        el.setShape(shape)
        painter.refresh(storage.getDisplayList(true))
        el.attr("invisible", false)
        painter.refresh(storage.getDisplayList(true))
        XCTAssertEqual(try contents(painter).at(45, 45).r, 255)
        XCTAssertEqual(try contents(painter).at(5, 5).a, 0)
    }

    /// A platform API of an app can load an image later. The next refresh has to show it.
    func testAnImageThatIsLoadedLaterIsShown() throws {
        let context = try XCTUnwrap(CGContext(
            data: nil, width: 4, height: 4, bitsPerComponent: 8, bytesPerRow: 0, space: CGColorSpaceCreateDeviceRGB(),
            bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue
        ))
        context.setFillColor(CGColor(srgbRed: 1, green: 0, blue: 0, alpha: 1))
        context.fill(CGRect(x: 0, y: 0, width: 4, height: 4))
        let picture = try XCTUnwrap(context.makeImage())
        var isLoaded = false
        installNativePlatformAPI()
        let native = platformApi
        defer { setPlatformAPI(native) }
        setPlatformAPI(PartialPlatformAPI(loadImage: { src, onload, onerror in
            src == "test:later" ? (isLoaded ? picture : nil) : native.loadImage(src, onload, onerror)
        }))

        let image = ZRImage(["style": ["image": "test:later", "x": 0.0, "y": 0.0, "width": 20.0, "height": 20.0]])
        let pattern = rect(30, 0, 20, 20) { $0.fill = .pattern(Pattern(.url("test:later"), .repeat)) }
        for el in [image, pattern] as [Displayable] {
            isLoaded = false
            let storage = Storage()
            storage.addRoot(rect(60, 0, 10, 10, fill: "#00f"))
            storage.addRoot(el)
            let painter = CALayerPainter(size: size, dpr: 1)
            painter._keepPixelsThreshold = 0
            let x = el === image ? 10 : 40
            painter.refresh(storage.getDisplayList(true))
            painter.refresh(storage.getDisplayList(true))
            XCTAssertEqual(try contents(painter).at(x, 10).r, 0)
            isLoaded = true
            painter.refresh(storage.getDisplayList(true))
            XCTAssertEqual(try contents(painter).at(x, 10).r, 255)
        }
    }
}
