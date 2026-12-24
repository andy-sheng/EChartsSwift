// The option boundary: whatever number, boolean and container types the caller uses, the translated code
// sees `Double`, `Bool`, `[Any]` and `[String: Any]`.

import XCTest
import CoreGraphics
@testable import EChartsKit
@testable import ZRenderKit

final class NormalizeOptionTests: XCTestCase {

    private func json(_ text: String) -> [String: Any] {
        return try! JSONSerialization.jsonObject(with: Data(text.utf8)) as! [String: Any]
    }

    private func typeName(_ value: Any?) -> String {
        return value.map { String(describing: Swift.type(of: $0)) } ?? "nil"
    }

    // MARK: - values

    func testEveryNumberTypeBecomesDouble() {
        let option: [String: Any] = [
            "int": 3, "int8": Int8(3), "int32": Int32(3), "int64": Int64(3), "uint": UInt(3),
            "float": Float(3), "cgFloat": CGFloat(3), "decimal": Decimal(3), "nsNumber": NSNumber(value: 3),
            "optional": Optional<Int>.some(3) as Any, "double": 3.0
        ]
        let result = normalizeOption(option)
        for key in option.keys {
            XCTAssertEqual(typeName(result[key]), "Double", key)
            XCTAssertEqual(result[key] as? Double, 3, key)
        }
    }

    func testJSONZeroAndOneStayNumbersAndJSONBooleansBecomeBool() {
        let result = normalizeOption(json(#"{"zero": 0, "one": 1, "no": false, "yes": true, "null": null}"#))
        XCTAssertEqual(typeName(result["zero"]), "Double")
        XCTAssertEqual(typeName(result["one"]), "Double")
        XCTAssertEqual(typeName(result["no"]), "Bool")
        XCTAssertEqual(typeName(result["yes"]), "Bool")
        XCTAssertEqual(result["no"] as? Bool, false)
        XCTAssertEqual(result["yes"] as? Bool, true)
        XCTAssertTrue(result["null"] is NSNull)
        // What the translated code asks for `false`.
        XCTAssertFalse(number.isJSBoolean(result["zero"]))
    }

    func testStringsClosuresAndInstancesAreUntouched() {
        final class Image {}
        let image = Image()
        let formatter: (Double) -> String = { "\($0)" }
        let gradient = LinearGradient(0, 0, 0, 1, [])
        let result = normalizeOption([
            "text": "5", "image": image, "formatter": formatter, "color": gradient
        ] as [String: Any])
        XCTAssertEqual(result["text"] as? String, "5")
        XCTAssertTrue(result["image"] as? Image === image)
        XCTAssertNotNil(result["formatter"] as? (Double) -> String)
        XCTAssertNotNil(result["color"] as? LinearGradient)
    }

    // MARK: - containers

    func testTypedContainersAreConverted() {
        let result = normalizeOption([
            "padding": [5, 10], "center": ["50%", 10] as [Any], "range": ["min": 0, "max": 5],
            "mixed": [1, 2.5] as [Any], "optionals": [1, nil, 3] as [Int?],
            "nested": [["width": 2], ["width": 3]], "matrix": [[1, 2], [3, 4]]
        ] as [String: Any])
        XCTAssertEqual(result["padding"] as? [Double], [5, 10])
        XCTAssertEqual((result["center"] as? [Any])?[1] as? Double, 10)
        XCTAssertEqual((result["range"] as? [String: Any])?["max"] as? Double, 5)
        XCTAssertEqual(result["mixed"] as? [Double], [1, 2.5])
        let optionals = result["optionals"] as? [Any?]
        XCTAssertEqual(optionals?.first.flatMap { number.optionNumber($0) }, 1)
        XCTAssertEqual((result["nested"] as? [[String: Any]])?[1]["width"] as? Double, 3)
        XCTAssertEqual(result["matrix"] as? [[Double]], [[1, 2], [3, 4]])
    }

    func testFoundationContainersBecomeSwiftContainers() {
        let option = NSDictionary(dictionary: [
            "series": NSArray(array: [NSDictionary(dictionary: ["type": "line", "z": NSNumber(value: 3)])])
        ]) as! [String: Any]
        let result = normalizeOption(option)
        let series = result["series"] as? [Any]
        XCTAssertEqual((series?.first as? [String: Any])?["z"] as? Double, 3)
    }

    // MARK: - raw data

    func testRawDataKeepsItsTypes() {
        let result = normalizeOption([
            "xAxis": ["data": [2019, 2020]] as [String: Any],
            "dataset": ["source": [["a", 1], ["b", 2]] as [[Any]], "sourceHeader": 1] as [String: Any],
            "series": [[
                "type": "bar",
                "data": [1, [2, 3], ["value": 4, "itemStyle": ["borderWidth": 2]] as [String: Any]] as [Any]
            ] as [String: Any]]
        ] as [String: Any])

        XCTAssertNotNil((result["xAxis"] as? [String: Any])?["data"] as? [Int])
        let dataset = result["dataset"] as? [String: Any]
        XCTAssertEqual(typeName((dataset?["source"] as? [[Any]])?[0][1]), "Int")
        XCTAssertEqual(typeName(dataset?["sourceHeader"]), "Double")

        let data = ((result["series"] as? [[String: Any]])?[0]["data"] as? [Any]) ?? []
        XCTAssertEqual(typeName(data[0]), "Int")
        XCTAssertEqual(typeName((data[1] as? [Any])?.first), "Int")
        let item = data[2] as? [String: Any]
        XCTAssertEqual(typeName(item?["value"]), "Int")
        XCTAssertEqual((item?["itemStyle"] as? [String: Any])?["borderWidth"] as? Double, 2)
    }

    func testBothEndsOfAMarkLineAreConverted() {
        let result = normalizeOption(["markLine": ["data": [
            [["xAxis": 0, "symbolSize": 5], ["xAxis": 1, "symbolSize": 6]]
        ]]] as [String: Any])
        let ends = ((result["markLine"] as? [String: Any])?["data"] as? [Any])?.first as? [[String: Any]]
        XCTAssertEqual(ends?[1]["symbolSize"] as? Double, 6)
    }

    func testChildrenOfTreeDataAreConverted() {
        let result = normalizeOption(["series": [[
            "type": "treemap",
            "data": [["name": "a", "children": [["name": "b", "value": 3, "itemStyle": ["gapWidth": 1]] as [String: Any]]] as [String: Any]]
        ] as [String: Any]]] as [String: Any])
        let data = (result["series"] as? [[String: Any]])?[0]["data"] as? [[String: Any]]
        let child = (data?[0]["children"] as? [[String: Any]])?[0]
        XCTAssertEqual(typeName(child?["value"]), "Int")
        XCTAssertEqual((child?["itemStyle"] as? [String: Any])?["gapWidth"] as? Double, 1)
    }

    /// The storage of a large array must be the caller's own, not a copy.
    func testLargeDataIsNotCopied() {
        let points: [Any] = (0..<100_000).map { [Double($0), 1.0] as [Double] }
        let typed: [[Double]] = (0..<100_000).map { [Double($0), 1.0] }
        let result = normalizeOption(["a": ["data": points] as [String: Any], "b": ["data": typed] as [String: Any]] as [String: Any])
        let kept = ((result["a"] as? [String: Any])?["data"] as? [Any]) ?? []
        points.withUnsafeBufferPointer { before in
            kept.withUnsafeBufferPointer { after in XCTAssertEqual(before.baseAddress, after.baseAddress) }
        }
        let keptTyped = ((result["b"] as? [String: Any])?["data"] as? [[Double]]) ?? []
        typed.withUnsafeBufferPointer { before in
            keptTyped.withUnsafeBufferPointer { after in XCTAssertEqual(before.baseAddress, after.baseAddress) }
        }
    }

    // MARK: - payload

    func testPayloadKeepsIndicesForTheEventHandler() {
        var payload = Payload(type: "highlight")
        payload.other = ["seriesIndex": 0, "dataIndex": [1, 2], "start": 10, "areas": [["range": [[1, 2]]]]]
        let other = normalizePayload(payload).other
        XCTAssertEqual(other["seriesIndex"] as? Int, 0)
        XCTAssertEqual(other["dataIndex"] as? [Int], [1, 2])
        XCTAssertEqual(other["start"] as? Double, 10)
        XCTAssertEqual((other["areas"] as? [[String: Any]])?[0]["range"] as? [[Double]], [[1, 2]])
    }

    // An app's own payload fields come back in the event as they were.
    func testPayloadKeepsTheFieldsOfTheApp() {
        var payload = Payload(type: "highlight")
        payload.other = ["dataIndexInside": 2, "requestId": Int64(1_234_567_890_123_456_789)]
        let other = normalizePayload(payload).other
        XCTAssertEqual(other["dataIndexInside"] as? Int, 2)
        XCTAssertEqual(other["requestId"] as? Int64, 1_234_567_890_123_456_789)
    }

    // MARK: - what callbacks and events get back

    func testCallbackGetsTheItemAsTheAppWroteIt() {
        let items: [Any] = [
            ["value": 5, "userId": 1_234_567_890_123_456_789, "tags": [1, 2], "meta": ["count": 3]] as [String: Any],
            json(#"{"value": 5, "userId": 1234567890123456789, "tags": [1, 2], "meta": {"count": 3}}"#)
        ]
        for item in items {
            var seen: [String: Any]?
            let formatter: LabelFormatterCallback<CallbackDataParams> = { params in
                seen = params.data as? [String: Any]
                return "x"
            }
            let ec = ECharts(width: 400, height: 300)
            ec.setOption([
                "animation": false, "xAxis": ["type": "category", "data": ["a"]] as [String: Any],
                "yAxis": [String: Any](),
                "series": [[
                    "type": "bar", "data": [item], "label": ["show": true, "formatter": formatter] as [String: Any]
                ] as [String: Any]]
            ])
            XCTAssertEqual(seen?["userId"] as? Int, 1_234_567_890_123_456_789)
            XCTAssertEqual(seen?["tags"] as? [Int], [1, 2])
            XCTAssertEqual((seen?["meta"] as? [String: Any])?["count"] as? Int, 3)
            XCTAssertEqual(seen?["value"] as? Int, 5)
            ec.dispose()
        }
    }

    /// `"\(params.value)"` must not read `Optional(32.0)`.
    func testCallbackValueIsNotWrapped() {
        for animation in [true, false] {
            var seen: [String] = []
            let formatter: LabelFormatterCallback<CallbackDataParams> = { params in
                seen.append("\(params.value)")
                return (params.value as? NSNumber)?.stringValue ?? "-"
            }
            let ec = ECharts(width: 400, height: 300)
            ec.setOption(["animation": animation, "series": [[
                "type": "pie", "label": ["formatter": formatter] as [String: Any],
                "data": [["name": "A", "value": 32.0], ["name": "B", "value": 7]] as [[String: Any]]
            ] as [String: Any]]])
            XCTAssertEqual(Set(seen), ["32.0", "7"])
            ec.dispose()
        }
    }

    /// A Double can not tell these ids apart.
    func testLongIntegerIdsOfAGraph() {
        let ids: [Int64] = [1_234_567_890_123_456_701, 1_234_567_890_123_456_702, 1_234_567_890_123_456_703]
        let ec = ECharts(width: 400, height: 300)
        ec.setOption(["animation": false, "series": [[
            "type": "graph", "layout": "circular",
            "data": ids.map { ["id": $0, "name": $0, "symbolSize": 12] as [String: Any] },
            // A number is the index of a node, the text of the id is its id.
            "links": [
                ["source": "\(ids[0])", "target": "\(ids[1])"], ["source": 1, "target": 2] as [String: Any]
            ] as [Any]
        ] as [String: Any]]])
        let series = ec.getModel()!.getSeriesByIndex(0)!
        let data = series.getData()
        XCTAssertEqual((0..<data.count()).map { data.getId($0) }, ids.map { String($0) })
        XCTAssertEqual((0..<data.count()).map { data.getName($0) }, ids.map { String($0) })
        XCTAssertEqual((series as? GraphSeriesModel)?.getGraph().edges.count, 2)
        ec.dispose()
    }
}
