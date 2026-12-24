// The events of a selection. The expected values are those of echarts.js 6.1.0 for the same option.

import XCTest
@testable import EChartsKit
@testable import ZRenderKit

final class SelectEventTests: XCTestCase {

    private var view: EChartsView!
    private var events: [ECActionEvent] = []

    override func setUp() {
        super.setUp()
        view = EChartsView(width: 600, height: 400)
        view.setOption([
            "animation": false,
            "legend": ["selected": ["a": false]],
            "series": [[
                "type": "pie", "selectedMode": "single", "center": [300, 200], "radius": 100,
                "data": [["value": 1, "name": "a"], ["value": 2, "name": "b"], ["value": 2, "name": "c"]]
            ] as [String: Any]]
        ])
        events = []
        for name in ["select", "unselect", "toggleselect", "selectchanged",
                     "pieselectchanged", "pieselected", "pieunselected", "mapselectchanged"] {
            view.ec.on(name) { [unowned self] event in
                if let event = event as? ECActionEvent { self.events.append(event) }
            }
        }
    }

    override func tearDown() {
        view.dispose()
        view = nil
        super.tearDown()
    }

    private func click(_ x: Double, _ y: Double) {
        for type in ["mousemove", "mousedown", "mouseup", "click"] {
            let event = ZRRawEvent()
            event.type = type
            event.zrX = x
            event.zrY = y
            view.zr.handler.dispatch(type, event)
        }
        view.zr.animation.update()
    }

    private func dispatch(_ type: String, _ other: [String: Any] = [:], batch: [[String: Any]]? = nil) {
        var payload = Payload(type: type)
        payload.other = other
        payload.batch = batch?.map { other in
            var item = PayloadItem()
            item.other = other
            return item
        }
        view.dispatchAction(payload)
        view.zr.animation.update()
    }

    private func check(
        _ names: [String], selected: [Double], fromAction: String, isFromClick: Bool, line: UInt = #line
    ) {
        XCTAssertEqual(events.map(\.type).sorted(), names.sorted(), line: line)
        let changed = events.first { $0.type == "selectchanged" }
        XCTAssertEqual((changed?["selected"] as? [SelectedItem])?.flatMap(\.dataIndex), selected, line: line)
        XCTAssertEqual(changed?["fromAction"] as? String, fromAction, line: line)
        XCTAssertEqual((changed?["fromActionPayload"] as? Payload)?.type, fromAction, line: line)
        XCTAssertEqual(changed?["isFromClick"] as? Bool, isFromClick, line: line)
        events = []
    }

    /// 'a' is filtered, so the pointer is on the first item of the data and the second one of the option.
    func testClick() {
        click(350, 200)
        let legacy = events.first { $0.type == "pieselectchanged" }
        XCTAssertEqual(legacy?.name, "b")
        XCTAssertEqual(legacy?["selected"] as? [String: Bool], ["b": true])
        XCTAssertEqual(events.first?["dataIndexInside"] as? Double, 0)
        check(["select", "selectchanged", "pieselectchanged", "mapselectchanged"],
              selected: [1], fromAction: "select", isFromClick: true)
        click(350, 200)
        check(["unselect", "selectchanged"], selected: [], fromAction: "unselect", isFromClick: true)
    }

    func testActions() {
        dispatch("select", ["seriesIndex": 0, "dataIndex": 2])
        XCTAssertEqual(events.first { $0.type == "pieselected" }?.name, "c")
        check(["select", "selectchanged", "pieselected"], selected: [2], fromAction: "select", isFromClick: false)
        dispatch("toggleSelect", ["seriesIndex": 0, "name": "b"])
        check(["toggleselect", "selectchanged"], selected: [1], fromAction: "toggleSelect", isFromClick: false)
        dispatch("unselect", batch: [["seriesIndex": 0, "dataIndex": 1], ["seriesIndex": 0, "dataIndex": 2]])
        XCTAssertEqual(events.first?.batch?.count, 2)
        check(["unselect", "selectchanged"], selected: [], fromAction: "unselect", isFromClick: false)
        dispatch("pieSelect", ["seriesIndex": 0, "name": "c"])
        check(["select", "selectchanged", "pieselected"], selected: [2], fromAction: "select", isFromClick: false)
    }
}
