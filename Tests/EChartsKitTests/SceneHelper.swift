// Helpers of the tests that compare what a chart draws with what echarts.js draws for the same option.
import XCTest
import ZRenderKit
@testable import EChartsKit

/// One element of the display list, with its bounding rect in the coordinates of the chart.
struct SceneItem {
    let el: Displayable
    let rect: BoundingRect

    var text: String? { (el as? TSpan)?.tspanStyle?.text }

    /// nil: nothing is filled.
    var fill: String? { SceneItem.color((el as? Path)?.pathStyle?.fill) }

    static func color(_ color: ZRenderKit.ZRColor?) -> String? {
        guard case .string(let string)? = color, string != "none" else { return nil }
        return string
    }

    func isAt(_ expected: [Double], accuracy: Double = 1) -> Bool {
        return zip([rect.x, rect.y, rect.width, rect.height], expected).allSatisfy { abs($0 - $1) <= accuracy }
    }
}

func jsonOption(_ json: String) -> [String: Any] {
    return try! JSONSerialization.jsonObject(with: Data(json.utf8)) as! [String: Any]
}

func jsonChart(_ json: String, width: Double = 600, height: Double = 400) -> EChartsView {
    let chart = EChartsView(width: width, height: height)
    chart.setOption(jsonOption(json))
    return chart
}

func scene(_ chart: EChartsView) -> [SceneItem] {
    return chart.zr.storage.getDisplayList(true).map { el in
        let rect = el.getBoundingRect()?.clone() ?? BoundingRect(0, 0, 0, 0)
        if let transform = el.getComputedTransform() { rect.applyTransform(transform) }
        return SceneItem(el: el, rect: rect)
    }
}

/// The texts from top to bottom that `isIncluded` accepts.
func texts(_ chart: EChartsView, where isIncluded: (String) -> Bool) -> [String] {
    return scene(chart).filter { $0.text.map(isIncluded) ?? false }.sorted { $0.rect.y < $1.rect.y }.map { $0.text! }
}

func assertRects(
    _ items: [SceneItem], _ expected: [[Double]], _ message: String = "", accuracy: Double = 1,
    file: StaticString = #filePath, line: UInt = #line
) {
    let isEqual = items.count == expected.count && expected.allSatisfy { rect in
        items.contains { $0.isAt(rect, accuracy: accuracy) }
    }
    XCTAssertTrue(
        isEqual, "\(message): \(items.map { [$0.rect.x, $0.rect.y, $0.rect.width, $0.rect.height] }) is not \(expected)",
        file: file, line: line
    )
}
