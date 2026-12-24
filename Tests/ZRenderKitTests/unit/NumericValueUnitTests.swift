// A property bag filled by the user holds whatever numeric type the literal had. Every one of them is a
// JS `number`, so it has to work wherever upstream reads a number.

import XCTest
import CoreGraphics
@testable import ZRenderKit

final class NumericValueUnitTests: XCTestCase {

    private let sevens: [Any] = [
        7.0, 7, Int8(7), Int64(7), UInt(7), UInt8(7), Float(7), CGFloat(7),
        NSNumber(value: 7), NSNumber(value: 7.0), Decimal(7), Optional<Int>.some(7) as Any
    ]

    // MARK: - util

    func test_numberValue_acceptsEveryNumericType() {
        for value in sevens {
            XCTAssertEqual(util.numberValue(value), 7, "\(type(of: value))")
            XCTAssertTrue(util.isNumber(value), "\(type(of: value))")
            XCTAssertFalse(util.isObject(value), "\(type(of: value))")
        }
        #if arch(arm64)
        XCTAssertEqual(util.numberValue(Float16(7)), 7)
        #endif
        XCTAssertEqual(util.numberValue(NSNumber(value: 0)), 0)
        XCTAssertEqual(util.numberValue(NSNumber(value: 1)), 1)
    }

    func test_numberValue_rejectsOtherTypes() {
        let others: [Any?] = [
            nil, true, false, NSNumber(value: true), NSNumber(value: false), kCFBooleanTrue,
            "7", NSString("7"), NSNull(), [7.0], ["a": 7], NSObject()
        ]
        for value in others {
            XCTAssertNil(util.numberValue(value), "\(String(describing: value))")
            XCTAssertFalse(util.isNumber(value), "\(String(describing: value))")
        }
    }

    func test_numberArrayValue() {
        XCTAssertEqual(util.numberArrayValue([1.0, 2.0]), [1, 2])
        XCTAssertEqual(util.numberArrayValue([1, 2]), [1, 2])
        XCTAssertEqual(util.numberArrayValue([1, 2.5, Float(3)] as [Any]), [1, 2.5, 3])
        XCTAssertEqual(util.numberArrayValue(NSArray(array: [1, 2])), [1, 2])
        XCTAssertEqual(util.numberArrayValue([1, "a"] as [Any])?[1].isNaN, true)
        XCTAssertNil(util.numberArrayValue(1))
        XCTAssertNil(util.numberArrayValue(nil))
    }

    func test_isObject_isArray_isFunction() {
        final class Bag {}
        let closure: (Int) -> Int = { $0 }
        let objects: [Any] = [
            [1.0], ["a"], [] as [Any], [String: Any](), ["a": 1.0], NSArray(), NSDictionary(),
            [1: "a"], ["a": [1.0]],
            Bag(), NSObject(), closure
        ]
        for value in objects {
            XCTAssertTrue(util.isObject(value), "\(type(of: value))")
        }
        let scalars: [Any?] = [nil, NSNull(), 1, 1.0, "a", NSString("a"), true, NSNumber(value: 1)]
        for value in scalars {
            XCTAssertFalse(util.isObject(value), "\(String(describing: value))")
            XCTAssertFalse(util.isFunction(value), "\(String(describing: value))")
            XCTAssertFalse(util.isArray(value), "\(String(describing: value))")
        }
        XCTAssertTrue(util.isNull(nil))
        XCTAssertTrue(util.isNull(NSNull()))
        XCTAssertFalse(util.isNull([1.0]))
        XCTAssertFalse(util.isNull(0))
        XCTAssertTrue(util.isArray([1.0]))
        XCTAssertTrue(util.isArray([1.0, nil] as [Double?]))
        XCTAssertTrue(util.isArray(NSArray(array: [1])))
        XCTAssertTrue(util.isArray(Optional<[Double]>.some([1]) as Any))
        XCTAssertFalse(util.isArray(["a": 1]))
        XCTAssertTrue(util.isFunction(closure))
        XCTAssertFalse(util.isFunction([closure]), "an array of functions is not a function")
    }

    // MARK: - Element / Displayable props

    func test_attr_acceptsEveryNumericType() {
        for value in sevens {
            let el = Rect(["x": value, "scaleX": value, "z2": value])
            XCTAssertEqual(el.x, 7, "\(type(of: value))")
            XCTAssertEqual(el.scaleX, 7, "\(type(of: value))")
            XCTAssertEqual(el.z2, 7, "\(type(of: value))")
            el.attr(["y": value, "rotation": value, "zlevel": value, "z": value])
            XCTAssertEqual([el.y, el.rotation, el.zlevel, el.z], [7, 7, 7, 7], "\(type(of: value))")
        }
    }

    func test_animateTo_intTarget_isInterpolated() {
        let el = Rect(["shape": ["width": 0, "height": 10] as [String: Any]])
        var cfg = ElementAnimateConfig()
        cfg.duration = 100
        cfg.easing = .named("linear")
        el.animateTo(["x": 100, "shape": ["width": 50] as [String: Any]], cfg)
        XCTAssertEqual(el.animators.count, 2)
        for animator in el.animators {
            let clip = animator.getClip()
            _ = clip?.step(0, 0)
            _ = clip?.step(50, 50)
        }
        XCTAssertEqual(el.x, 50, accuracy: 1e-9)
        XCTAssertEqual((el.shape as! RectShape).width, 25, accuracy: 1e-9)
    }

    func test_state_intProps() {
        let el = Rect(["x": 1])
        let state = el.ensureState("emphasis")
        state.props["x"] = 20
        XCTAssertEqual(state.x, 20)
        el.useState("emphasis")
        XCTAssertEqual(el.x, 20)
        el.removeState("emphasis")
        XCTAssertEqual(el.x, 1)
    }

    func test_textConfigOrigin_intAndPercent() {
        let host = Rect(["shape": ["width": 100, "height": 40] as [String: Any]])
        let label = ZRText()
        host.setTextContent(label)
        var config = ElementTextConfig()
        config.position = [10, "50%"] as [Any]
        config.rotation = 0
        config.origin = [10, "50%"] as [Any]
        host.setTextConfig(config)
        host.updateInnerText()
        let inner = label.innerTransformable!
        XCTAssertEqual([inner.x, inner.y], [10, 20])
        XCTAssertEqual([inner.originX, inner.originY], [0, 0], "origin is relative to the text position")
    }

    // MARK: - shapes and styles

    func test_shape_acceptsIntsOnEveryPath() {
        let rect = Rect(["shape": ["width": 1, "height": CGFloat(2), "r": [3, 4]] as [String: Any]])
        XCTAssertEqual(rectValues(rect), [0, 0, 1, 2])
        guard case .array(let radii)? = (rect.shape as! RectShape).r else { return XCTFail("r not set") }
        XCTAssertEqual(radii, [3, 4])
        rect.attr(["shape": ["x": 5, "r": 6] as [String: Any]])
        guard case .number(let radius)? = (rect.shape as! RectShape).r else { return XCTFail("r not set") }
        XCTAssertEqual(radius, 6)
        rect.setShape("y", Float(7))
        XCTAssertEqual(rectValues(rect), [5, 7, 1, 2])
        rect.animate("shape").when(0, ["width": 9]).start()
        rect.animators.first?.stop(true)
        XCTAssertEqual(rectValues(rect), [5, 7, 9, 2])
    }

    func test_shape_nonNumberFields() {
        let line = Polyline(["shape": ["points": [[0, 1], [2, 3]]] as [String: Any]])
        XCTAssertEqual((line.shape as! PolylineShape).points?.map { [$0.x, $0.y] }, [[0, 1], [2, 3]])
        let polygon = Polygon(["shape": ["points": [[0, 1.5], [CGFloat(2), 3]] as [Any]] as [String: Any]])
        XCTAssertEqual((polygon.shape as! PolygonShape).points?.map { [$0.x, $0.y] }, [[0, 1.5], [2, 3]])
        let rose = Rose(["shape": ["r": [10, 20]] as [String: Any]])
        XCTAssertEqual((rose.shape as! RoseShape).r, [10, 20])

        let sector = Sector(["shape": ["r": 5, "cornerRadius": 2, "clockwise": false] as [String: Any]])
        let sectorShape = sector.shape as! SectorShape
        XCTAssertEqual(sectorShape.cornerRadius, .number(2))
        XCTAssertFalse(sectorShape.clockwise)
        sector.setShape("cornerRadius", [1, 2])
        XCTAssertEqual((sector.shape as! SectorShape).cornerRadius, .array([1, 2]))
        let arc = Arc(["shape": ["clockwise": false] as [String: Any]])
        XCTAssertEqual((arc.shape as! ArcShape).clockwise, false)
    }

    func test_style_intValues() {
        let path = Rect()
        path.attr(["style": ["opacity": NSNumber(value: 0), "lineWidth": 3, "lineDash": [4, 2]] as [String: Any]])
        XCTAssertEqual(path.pathStyle.opacity, 0)
        XCTAssertEqual(path.pathStyle.lineWidth, 3)
        guard case .values(let dash)? = path.pathStyle.lineDash else { return XCTFail("no dash") }
        XCTAssertEqual(dash, [4, 2])
        path.attr(["style": ["opacity": NSNumber(value: true)] as [String: Any]])
        XCTAssertEqual(path.pathStyle.opacity, 0, "a boxed Bool is not a number")
    }

    private func rectValues(_ rect: Rect) -> [Double] {
        let shape = rect.shape as! RectShape
        return [shape.x, shape.y, shape.width, shape.height]
    }
}
