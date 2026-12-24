// Ported from echarts/test/ut/spec/util/layout.test.ts — keep in sync with upstream

import XCTest
import Foundation
@testable import EChartsKit

final class LayoutUnitTests: XCTestCase {

    private func testMerge(
        _ targetOption: [String: Any], _ newOption: [String: Any],
        _ result: [String: Any], _ resultIgnoreSize: [String: Any]? = nil,
        file: StaticString = #filePath, line: UInt = #line
    ) {
        var t1 = targetOption
        var t2 = targetOption
        layout.mergeLayoutParam(&t1, newOption, nil)
        layout.mergeLayoutParam(&t2, newOption, ["ignoreSize": true])
        // The given obj has exactly the given props, has no other props.
        XCTAssertEqual(t1 as NSDictionary, result as NSDictionary, file: file, line: line)
        XCTAssertEqual(t2 as NSDictionary, (resultIgnoreSize ?? result) as NSDictionary, "ignoreSize", file: file, line: line)
    }

    func test_mergeLayoutParam_all() {
        let names = ["width", "left", "right", "height", "top", "bottom"]
        let values: [Any] = [10, "30%", "left", "right", "center"]

        // singleValueAdd
        for val in values {
            for name in names {
                testMerge([:], [name: val], [name: val])
            }
        }

        // singleValueReplace
        for val in values {
            for name in names {
                testMerge([name: -999], [name: val], [name: val])
            }
        }

        testMerge(
            [:], ["width": 10, "left": 20, "right": 30],
            ["width": 10, "left": 20, "right": 30],
            ["width": 10, "left": 20]
        )

        testMerge(
            [:], ["height": 10, "top": 20, "bottom": 30],
            ["height": 10, "top": 20, "bottom": 30],
            ["height": 10, "top": 20]
        )

        testMerge(
            [:], ["width": 10, "left": 20, "right": 30, "height": 10, "top": 20, "bottom": 30],
            ["width": 10, "left": 20, "right": 30, "height": 10, "top": 20, "bottom": 30],
            ["width": 10, "left": 20, "height": 10, "top": 20]
        )

        testMerge(
            ["width": 111, "top": 555], ["width": 10, "left": 20, "right": 30],
            ["width": 10, "left": 20, "right": 30, "top": 555],
            ["width": 10, "left": 20, "top": 555]
        )

        testMerge(
            ["width": 111, "left": 222, "top": "bottom"], ["right": 30],
            ["width": 111, "right": 30, "top": "bottom"]
        )

        testMerge(
            ["width": 111, "right": 222, "top": "bottom"], ["left": 30],
            ["width": 111, "left": 30, "top": "bottom"]
        )

        testMerge(
            ["height": 111, "top": 222, "left": "right"], ["bottom": 30],
            ["height": 111, "bottom": 30, "left": "right"]
        )

        testMerge(
            ["height": 111, "bottom": 222, "left": "right"], ["top": 30],
            ["height": 111, "top": 30, "left": "right"]
        )

        testMerge(
            ["left": 222, "top": "bottom"], ["width": "33%", "right": 30],
            ["width": "33%", "right": 30, "top": "bottom"]
        )

        testMerge(
            ["right": 222, "top": "bottom"], ["width": "33%", "left": 30],
            ["width": "33%", "left": 30, "top": "bottom"]
        )

        testMerge(
            ["top": 222, "left": "right"], ["height": "33%", "bottom": 30],
            ["height": "33%", "bottom": 30, "left": "right"]
        )

        testMerge(
            ["bottom": 222, "left": "right"], ["height": "33%", "top": 30],
            ["height": "33%", "top": 30, "left": "right"]
        )

        testMerge(
            ["left": 222, "top": "center"], ["width": "33%"],
            ["width": "33%", "left": 222, "top": "center"]
        )

        testMerge(
            ["right": 222, "top": "center"], ["width": "33%"],
            ["width": "33%", "right": 222, "top": "center"]
        )

        testMerge(
            ["top": 222, "left": "center"], ["height": "33%"],
            ["height": "33%", "top": 222, "left": "center"]
        )

        testMerge(
            ["bottom": 222, "left": "center"], ["height": "33%"],
            ["height": "33%", "bottom": 222, "left": "center"]
        )

        testMerge(
            ["width": 222, "top": "center"], ["left": "33%", "right": 55, "bottom": 3],
            ["left": "33%", "right": 55, "top": "center", "bottom": 3],
            ["width": 222, "left": "33%", "bottom": 3]
        )

        testMerge(
            ["height": 222, "left": "center"], ["top": "33%", "bottom": 55, "right": 3],
            ["top": "33%", "bottom": 55, "left": "center", "right": 3],
            ["height": 222, "top": "33%", "right": 3]
        )

        testMerge(
            ["left": 222, "top": 999], ["right": "33%", "bottom": 3],
            ["left": 222, "top": 999, "right": "33%", "bottom": 3],
            ["right": "33%", "bottom": 3]
        )

        testMerge(
            ["right": 222, "bottom": 999], ["left": "33%", "top": 3],
            ["right": 222, "bottom": 999, "left": "33%", "top": 3],
            ["left": "33%", "top": 3]
        )
    }
}
