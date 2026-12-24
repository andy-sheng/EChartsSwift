// `axisLabel` options that a Swift caller writes in more than one way: the text box, the formatter closure, the
// colour closure, `customValues`.

import XCTest
@testable import EChartsKit
@testable import ZRenderKit

final class AxisLabelOptionTests: XCTestCase {

    private typealias Option = [String: Any]

    private func labels(_ xAxis: Option, _ others: Option = [:]) -> [ZRText] {
        let ec = ECharts(width: 600, height: 400)
        var option = others
        option["animation"] = false
        option["xAxis"] = xAxis
        option["yAxis"] = ["show": false] as Option
        option["series"] = [["type": "bar", "data": [1.0, 3.0, 5.0]] as Option]
        ec.setOption(option)
        var result: [ZRText] = []
        ec.getRoot().traverse { el -> Bool in
            if let text = el as? ZRText, text.anid?.hasPrefix("label_") == true { result.append(text) }
            return false
        }
        return result
    }

    private func texts(_ xAxis: Option) -> [String] {
        return labels(xAxis).map { $0.textStyle.text ?? "" }
    }

    private func category(_ axisLabel: Option) -> Option {
        return ["type": "category", "data": ["Category 0", "Category 1", "Category 2"], "axisLabel": axisLabel]
    }

    // MARK: text box

    func testOverflowWidthAndEllipsisOfTheLabelsAreUsed() throws {
        for overflow in ["truncate", "break"] {
            let label = try XCTUnwrap(labels(category([
                "width": 30.0, "overflow": overflow, "ellipsis": "~", "interval": 0.0
            ])).first)
            XCTAssertEqual(label.textStyle.overflow, overflow)
            XCTAssertEqual(label.textStyle.width, 30)
            XCTAssertEqual(label.textStyle.ellipsis, "~")
            let rect = try XCTUnwrap(label.getBoundingRect())
            XCTAssertLessThanOrEqual(rect.width, 30.5, overflow)
        }
        let plain = try XCTUnwrap(labels(category(["interval": 0.0])).first?.getBoundingRect())
        XCTAssertGreaterThan(plain.width, 40)
    }

    // MARK: formatter

    func testFormattersOfDifferentTypesOnACategoryAxis() {
        let formatters: [(String, Any, String)] = [
            ("AxisLabelCategoryFormatter", { v, i, _ in "\(v)/\(Int(i))" } as AxisLabelCategoryFormatter, "Category 0/0"),
            ("(Any)", { "\($0)!" } as (Any) -> String, "Category 0!"),
            ("(Any?)", { "\($0 ?? "")!" } as (Any?) -> String, "Category 0!"),
            ("(Any, Double)", { "\($0)/\($1)" } as (Any, Double) -> String, "Category 0/0.0"),
            ("(Any, Int)", { "\($0)/\($1)" } as (Any, Int) -> String, "Category 0/0"),
            ("(Any?, Int)", { "\($0 ?? "")/\($1)" } as (Any?, Int) -> String, "Category 0/0"),
            ("(String)", { $0.uppercased() } as (String) -> String, "CATEGORY 0"),
            ("(String, Double)", { "\($0)/\($1)" } as (String, Double) -> String, "Category 0/0.0"),
            ("(String, Int)", { "\($0)/\($1)" } as (String, Int) -> String, "Category 0/0"),
            // A name is not a number, so the closure cannot be called: the default label.
            ("AxisLabelValueFormatter", { v, _, _ in "\(v)" } as AxisLabelValueFormatter, "Category 0"),
            ("(Double, Int)", { "\($0)/\($1)" } as (Double, Int) -> String, "Category 0")
        ]
        for (name, formatter, expected) in formatters {
            XCTAssertEqual(texts(category(["formatter": formatter, "interval": 0.0])).first, expected, name)
        }
    }

    func testFormattersOfDifferentTypesOnAValueAndATimeAxis() {
        let formatters: [(String, Any, String)] = [
            ("AxisLabelValueFormatter", { v, i, _ in "\(v)/\(Int(i))" } as AxisLabelValueFormatter, "2.0/1"),
            ("AxisLabelCategoryFormatter", { v, i, _ in "\(v)/\(Int(i))" } as AxisLabelCategoryFormatter, "2.0/1"),
            ("(Double)", { "\($0)!" } as (Double) -> String, "2.0!"),
            ("(Double, Double)", { "\($0)/\($1)" } as (Double, Double) -> String, "2.0/1.0"),
            ("(Double, Int)", { "\($0)/\($1)" } as (Double, Int) -> String, "2.0/1"),
            ("(Any)", { "\($0)!" } as (Any) -> String, "2.0!"),
            ("(String)", { $0 + "!" } as (String) -> String, "2!")
        ]
        for (name, formatter, expected) in formatters {
            let axis: Option = ["min": 0.0, "max": 4.0, "interval": 2.0, "axisLabel": ["formatter": formatter] as Option]
            var value = axis
            value["type"] = "value"
            XCTAssertEqual(texts(value)[1], expected, name)
            var time = axis
            time["type"] = "time"
            XCTAssertEqual(texts(time).last?.isEmpty, false, name)
            XCTAssertEqual(texts(time).allSatisfy { $0.contains("!") || $0.contains("/") }, true, name)
        }
    }

    func testAFormatterOfAnUnknownTypeIsIgnored() {
        let formatter: (Bool) -> Bool = { $0 }
        XCTAssertEqual(texts(category(["formatter": formatter, "interval": 0.0])).first, "Category 0")
        XCTAssertEqual(
            texts(["type": "value", "min": 0.0, "max": 4.0, "interval": 2.0, "axisLabel": ["formatter": formatter] as Option]),
            ["0", "2", "4"])
        XCTAssertFalse(texts(["type": "time", "min": 0.0, "max": 4.0, "axisLabel": ["formatter": formatter] as Option]).isEmpty)
    }

    // MARK: color

    func testAFunctionAsColorGetsTheValueAndTheIndexOfEachLabel() {
        let value: Option = ["type": "value", "min": 0.0, "max": 4000.0, "interval": 2000.0]
        let log: Option = ["type": "log", "min": 1.0, "max": 100.0]
        // The value of a value axis is a string without the separators of the label.
        for (axis, expected) in [
            (category(["interval": 0.0]), ["Category 0", "Category 1", "Category 2"]),
            (value, ["0", "2000", "4000"]),
            (log, [1.0, 10.0, 100.0])
        ] as [(Option, [AnyHashable])] {
            var calls: [(value: AnyHashable?, index: Double)] = []
            let color: (Any, Double) -> String = { value, index in
                calls.append((value as? AnyHashable, index))
                return index.truncatingRemainder(dividingBy: 2) == 0 ? "#0000ff" : "#ff0000"
            }
            var axis = axis
            axis["axisLabel"] = (axis["axisLabel"] as? Option ?? [:]).merging(["color": color]) { $1 }
            let colors = labels(axis).map { $0.textStyle.fill }
            XCTAssertEqual(calls.map { $0.value }, expected)
            XCTAssertEqual(calls.map { $0.index }, [0, 1, 2])
            XCTAssertEqual(colors, ["#0000ff", "#ff0000", "#0000ff"])
        }
    }

    // MARK: customValues

    func testCustomValues() {
        func value(_ customValues: Any) -> Option {
            return ["type": "value", "min": 0.0, "max": 4.0,
                    "axisLabel": ["customValues": customValues] as Option, "axisTick": ["customValues": customValues] as Option]
        }
        XCTAssertEqual(texts(value([1.0, 3.0])), ["1", "3"])
        // Not an array, so there is nothing to show.
        XCTAssertEqual(texts(value("1")), [])
        XCTAssertEqual(texts(value(["a": 1.0])), [])
        // Not specified.
        XCTAssertFalse(texts(value(NSNull())).isEmpty)
        XCTAssertFalse(texts(value(false)).isEmpty)
    }
}
