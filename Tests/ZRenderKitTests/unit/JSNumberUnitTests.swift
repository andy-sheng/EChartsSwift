// Numbers and colours that JS reads without complaint. Expected values come from running the same
// calls in node. No upstream counterpart.
import XCTest
@testable import ZRenderKit

final class JSNumberUnitTests: XCTestCase {

    func testNumberToStringMatchesJS() {
        let cases: [(Double, String)] = [
            (0, "0"), (-0.0, "0"), (1, "1"), (-12, "-12"), (0.5, "0.5"), (-1.25, "-1.25"),
            (0.0001, "0.0001"), (0.00001, "0.00001"), (0.0000012, "0.0000012"), (1e-7, "1e-7"),
            (-1.5e-9, "-1.5e-9"), (9007199254740992, "9007199254740992"),
            (9007199254740994, "9007199254740994"), (1e16, "10000000000000000"),
            (1e19, "10000000000000000000"), (1e20, "100000000000000000000"),
            (123456789012345680000, "123456789012345680000"), (1e21, "1e+21"), (-1.5e300, "-1.5e+300"),
            (5e-324, "5e-324"), (.nan, "NaN"), (.infinity, "Infinity"), (-.infinity, "-Infinity")
        ]
        for (n, expected) in cases {
            XCTAssertEqual(util.numberToString(n), expected)
        }
    }

    func testToInt32MatchesJSBitwiseOperand() {
        XCTAssertEqual(util.toInt32(.nan), 0)
        XCTAssertEqual(util.toInt32(.infinity), 0)
        XCTAssertEqual(util.toInt32(-1.9), -1)
        XCTAssertEqual(util.toInt32(2147483648), -2147483648)
        XCTAssertEqual(util.toInt32(-2147483649), 2147483647)
        XCTAssertEqual(util.toInt32(4294967297), 1)
        XCTAssertEqual(util.toInt32(1e300), 0)
    }

    func testLRUAcceptsAnyNumberAsKey() {
        let lru = LRU<String>(5)
        for n in [1e19, 1e300, .nan, .infinity, -5e18] {
            lru.put(.number(n), "v\(n)")
        }
        XCTAssertEqual(lru.get(.number(1e19)), "v1e+19")
        XCTAssertEqual(lru.get(.string("10000000000000000000")), "v1e+19")
        XCTAssertEqual(lru.get(.number(.nan)), "vnan")
        XCTAssertEqual(lru.get("Infinity"), "vinf")
    }

    func testColorsWithComponentsThatAreNotNumbers() {
        XCTAssertEqual(color.lift("rgba(a,b,c,1)", -0.1), "rgba(0,0,0,1)")
        XCTAssertEqual(color.lift("rgba(a,b,c,1)", 0.1), "rgba(0,0,0,1)")
        XCTAssertEqual(color.toHex("rgb(,,)"), "000000")
        XCTAssertEqual(color.toHex("rgba(1e300,0,16)"), "000010")
        XCTAssertNotNil(color.modifyHSL("rgb(a,b,c)", 10))
        XCTAssertEqual(color.stringify([1, 2, 3], "rgba"), "rgba(1,2,3,undefined)")
    }

    func testParsedColorsMatchUpstream() {
        let cases: [(String, [Double])] = [
            (" RGBA( 10 , 20%, 30.6 , 50% )", [10, 51, 30, 0.5]),
            ("hsla(120, 100%, 50%, 0.3)", [0, 255, 0, 0.3]),
            ("rgba(1,2.5,3)", [1, 2.5, 3, 1]),
            ("#ABCD", [170, 187, 204, 13.0 / 15]),
            (" Light Blue ", [173, 216, 230, 1])
        ]
        for (string, expected) in cases {
            XCTAssertEqual(color.parse(string), expected, string)
            // The second read comes from the cache.
            XCTAssertEqual(color.parse(string), expected, string)
        }
        XCTAssertEqual(color.lift("hsl(200,50%,50%)", 0.1), "rgba(83,159,197,1)")
        XCTAssertEqual(color.toHex("#abc"), "aabbcc")
    }

    func testStringsThatAreNotColors() {
        XCTAssertNil(color.lerp(0.5, ["#fff", "nope"]))
        XCTAssertNil(color.lerp(0, ["", "#fff"]))
        XCTAssertNil(color.modifyHSL("nope", 10))
        XCTAssertNil(color.modifyHSL("", 10))
        for s in ["#", "#é12", "(", ")", ")(", "rgb(", "rgb)(", "rgba()", "hsl(,)", "\u{1F600}"] {
            XCTAssertNil(color.lift(s, 0.1).flatMap { $0.contains("NaN") ? $0 : nil }, s)
        }
    }

    func testAnimatedColorWithComponentsThatAreNotNumbers() {
        let rect = Rect()
        rect.animationGet("style").flatMap { $0 as? AnimationTarget }?
            .animationSet("fill", [Double.nan, 10.7, 300, 0.5])
        guard case .string(let fill)? = rect.pathStyle?.fill else { return XCTFail("no fill") }
        XCTAssertEqual(fill, "rgba(0,10,300,0.5)")
    }

    func testDividingAShapeWithoutSize() {
        XCTAssertEqual(split(Rect(), 4).count, 0)
        let star = Star()
        var shape = StarShape()
        shape.n = 5.5
        shape.r = 10
        star.shape = shape
        XCTAssertGreaterThan(star.getBoundingRect()?.width ?? 0, 0)
    }
}
