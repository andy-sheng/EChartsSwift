// Values between Swift and the core. rust/crates/ffi/src/value.rs tests the other side.

#if os(macOS)
import CECharts
import CoreGraphics
@testable import ECharts
import XCTest

final class ValueCodingTests: XCTestCase {

    /// The value as the core would send it back. (A core that is not built is not needed.)
    private func roundTrip(_ value: Any) -> Any? {
        return ValueWriter.with(value) { ValueReader.read($0) }
    }

    func testTheTypesOfSwiftBecomeValuesOfJavaScript() throws {
        let date = Date(timeIntervalSince1970: 1.5)
        let value: [String: Any] = [
            "int": 3, "double": 1.5, "float": Float(0.5), "cgFloat": CGFloat(2), "int8": Int8(-1), "true": true,
            "nsTrue": NSNumber(value: true), "nsOne": NSNumber(value: 1), "null": NSNull(), "date": date,
            "string": "ä€😀", "substring": "abc".dropFirst(), "nsString": NSString("n"),
            "none": Optional<Int>.none as Any, "some": Optional<Int>.some(4) as Any,
            "doubles": [1.0, .nan, .infinity, -.infinity], "ints": [1, 2], "nested": [[1.0, 2.0], [3.0]],
            "mixed": ["a", 1, NSNull()] as [Any], "options": [1, nil] as [Int?],
            "typed": EChartsTypedArray([1, 2]), "strings": ["k": "v"],
            "nsArray": NSArray(array: [1, "b"]), "nsDictionary": NSDictionary(dictionary: ["c": 1])
        ]
        let back = try XCTUnwrap(roundTrip(value) as? [String: Any])
        XCTAssertEqual(back["int"] as? Int, 3)
        XCTAssertEqual(back["int"] as? Double, 3, "a number is an integer and a double, as with JSON")
        XCTAssertEqual("\(back["int"] ?? "")", "3")
        XCTAssertEqual(back["double"] as? Double, 1.5)
        XCTAssertEqual(back["float"] as? Double, 0.5)
        XCTAssertEqual(back["cgFloat"] as? Double, 2)
        XCTAssertEqual(back["int8"] as? Int, -1)
        XCTAssertEqual(back["true"] as? Bool, true)
        XCTAssertTrue(type(of: try XCTUnwrap(back["nsTrue"])) == Bool.self)
        XCTAssertFalse(type(of: try XCTUnwrap(back["nsOne"])) == Bool.self)
        XCTAssertTrue(back["null"] is NSNull)
        XCTAssertEqual(back["date"] as? Double, 1500)
        XCTAssertEqual(back["string"] as? String, "ä€😀")
        XCTAssertEqual(back["substring"] as? String, "bc")
        XCTAssertEqual(back["nsString"] as? String, "n")
        XCTAssertTrue(back["none"] is NSNull)
        XCTAssertEqual(back["some"] as? Int, 4)
        let doubles = try XCTUnwrap(back["doubles"] as? [Double])
        XCTAssertTrue(doubles[1].isNaN)
        XCTAssertEqual([doubles[0], doubles[2], doubles[3]], [1, .infinity, -.infinity])
        XCTAssertEqual(back["ints"] as? [Int], [1, 2])
        XCTAssertEqual(back["nested"] as? [[Double]], [[1, 2], [3]])
        XCTAssertEqual((back["mixed"] as? [Any])?.count, 3)
        XCTAssertTrue((back["options"] as? [Any])?[1] is NSNull)
        XCTAssertEqual(back["typed"] as? EChartsTypedArray, EChartsTypedArray([1, 2]))
        XCTAssertEqual(back["strings"] as? [String: String], ["k": "v"])
        XCTAssertEqual((back["nsArray"] as? [Any])?.last as? String, "b")
        XCTAssertEqual(back["nsDictionary"] as? [String: Int], ["c": 1])

        XCTAssertNil(ValueWriter.with(nil) { ValueReader.read($0) })
        XCTAssertEqual(roundTrip("text") as? String, "text")
        XCTAssertEqual(roundTrip([:] as [String: Any]) as? [String: Int], [:])
        XCTAssertEqual(roundTrip([] as [Any]) as? [Int], [])
    }

    func testAnEmptyLiteralIsAnObject() throws {
        // Swift has no other type for it than `[AnyHashable: Any]`.
        let option: [String: Any] = [
            "yAxis": [:], "list": [], "numbers": [2: "b", 1: "a"], "mixed": ["a": 1, 2: "x"] as [AnyHashable: Any]
        ]
        let back = try XCTUnwrap(roundTrip(option) as? [String: Any])
        XCTAssertEqual(back["yAxis"] as? [String: Int], [:])
        XCTAssertEqual(back["list"] as? [Int], [])
        XCTAssertEqual(back["numbers"] as? [String: String], ["1": "a", "2": "b"])
        XCTAssertEqual((back["mixed"] as? [String: Any])?.count, 2)
    }

    func testTheKeysKeepTheirOrder() {
        func bytes(_ value: Any) -> [UInt8] {
            return ValueWriter.with(value) { Array(UnsafeBufferPointer(start: $0.bytes, count: $0.length)) }
        }
        let object: KeyValuePairs<String, Any> = ["z": 1, "a": 2]
        XCTAssertEqual(bytes(object)[9], UInt8(ascii: "z"))
        var made = EChartsObject([("z", 1), ("m", "x")])
        made["a"] = 2
        made["z"] = nil
        made["m"] = [1]
        XCTAssertEqual(made.members.map(\.key), ["m", "a"], "a changed key stays where it is")
        XCTAssertEqual(made["a"] as? Int, 2)
        XCTAssertEqual(bytes(["o": made])[19], UInt8(ascii: "m"), "an order that is known at run time")
        XCTAssertEqual(bytes(["z": 1, "a": 2] as [String: Any])[9], UInt8(ascii: "a"), "sorted, not random")
        XCTAssertEqual(bytes(["z": 1, "a": 2])[9], UInt8(ascii: "a"))
    }

    func testAFunctionStaysUntilItIsReleased() throws {
        let count = CallbackRegistry.count
        let function = try XCTUnwrap(roundTrip(["f": { args in args.count } as EChartsFunction]) as? [String: Any])
        XCTAssertEqual(function.call("f", 1, 2) as? Int, 2)
        let text = try XCTUnwrap(roundTrip({ (args: [Any]) -> String in "\(args[0])!" }) as? EChartsFunction)
        XCTAssertEqual(text(["a"]) as? String, "a!", "a closure can say what it returns")
        let list = try XCTUnwrap(roundTrip({ (args: [Any]) -> Any? in args } as EChartsFunction) as? EChartsFunction)
        let three: Any? = NSNumber(value: 3)
        let given = ["f": list].call("f", [three, 1]) as? [[Any]]
        XCTAssertEqual(given?.count, 1, "a list is one argument")
        XCTAssertEqual(given?.first?.count, 2)
        XCTAssertEqual(CallbackRegistry.count, count + 3)
    }

    /// The core tells `undefined` from `null`, but the reader of the app does not. So the bytes have to show it.
    func testUndefinedIsNotNull() throws {
        let before = EChartsPlatform.log
        defer { EChartsPlatform.log = before }
        EChartsPlatform.log = { XCTFail($0) }
        func bytes(_ value: Any) -> [UInt8] {
            return ValueWriter.with(value) { Array(UnsafeBufferPointer(start: $0.bytes, count: $0.length)) }
        }
        XCTAssertEqual(bytes(EChartsUndefined()), [0x80])
        XCTAssertEqual(bytes([NSNull(), EChartsUndefined()] as [Any]), [0x86, 2, 0, 0, 0, 0x81, 0x80])
        XCTAssertEqual(bytes(["a": EChartsUndefined()]), [0x87, 1, 0, 0, 0, 1, 0, 0, 0, 0x61, 0x80])

        // `0 + null` is 0, and `0 + undefined` is NaN, which a chart shows as "-".
        let chart = try XCTUnwrap(EChartsChart(width: 100, height: 100, scale: 1))
        defer { chart.dispose() }
        chart.setOption(["dataset": ["source": [["a", 1, EChartsUndefined()], ["b", 1, NSNull()]] as [Any]]])
        let formatter: EChartsFunction = { _ in EChartsUndefined() }
        chart.setOption(["xAxis": ["data": ["a"], "axisLabel": ["formatter": formatter]], "yAxis": [String: Any]()])
    }

    func testWhatHasNoValueIsLeftOutWithALog() throws {
        let before = EChartsPlatform.log
        defer { EChartsPlatform.log = before }
        var logs: [String] = []
        EChartsPlatform.log = { logs.append($0) }
        let back = try XCTUnwrap(roundTrip([IndexPath(index: 1), 2] as [Any]) as? [Any])
        XCTAssertTrue(back[0] is NSNull)
        XCTAssertEqual(back[1] as? Int, 2)
        XCTAssertEqual(logs.count, 1)
        XCTAssertTrue(logs[0].contains("IndexPath"), logs[0])
        XCTAssertNil(["a": 1].call("missing"))
    }
}

#endif
