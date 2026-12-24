// END-TO-END RENDER TEST for the Phase-20 CALENDAR coordinate system (the 6th coord system) + its
// component view. Drives ECharts with a calendar option (a one-month range) and asserts the calendar
// BACKDROP reaches the ZRenderKit scene graph: the month/grid outline (Polylines from _renderLines), the
// day-cell Rect(s), and the day/week/month/year label texts (ZRText). Also guards the coord-sys wiring:
// CoordinateSystemManager.register("calendar", ...) → Calendar.create builds the coord, CalendarView
// reads its cell geometry (Calendar.dataToRect / getRangeInfo) back. Without any of these the backdrop
// would render empty.
import XCTest
import ZRenderKit
@testable import EChartsKit

final class CalendarRenderTests: XCTestCase {
    func testCalendarRendersBackdrop() {
        let ec = ECharts(width: 520, height: 300)
        ec.setOption([
            "calendar": [
                "top": 60.0, "left": 40.0, "right": 40.0,
                "cellSize": ["auto", 24.0] as [Any],
                "range": "2017-02",
                "dayLabel": ["firstDay": 1] as [String: Any],
                "monthLabel": ["show": true] as [String: Any],
                "yearLabel": ["show": true] as [String: Any]
            ] as [String: Any]
        ])

        var polylines = 0   // month/grid outline (_renderLines)
        var rects = 0       // day-rect background (_renderDayRect)
        var texts = 0       // day/week/month/year labels
        _ = ec.getRoot().traverse { el in
            if el is ZRenderKit.Polyline { polylines += 1 }
            else if el is ZRenderKit.Rect { rects += 1 }
            else if el is ZRenderKit.ZRText { texts += 1 }
            return false
        }

        // The calendar backdrop draws its month outline as Polylines and a day-rect background, plus
        // month/week/year label texts — all from the Calendar coord cell geometry.
        XCTAssertGreaterThan(polylines + rects, 0, "calendar backdrop → grid outline Polylines / day Rects")
        XCTAssertGreaterThan(texts, 0, "calendar backdrop → day/month/year label texts")
    }

    /// The label texts of February 2020, first the days of the week.
    private func labels(_ calendar: [String: Any]) -> (day: [String?], month: String?, year: String?) {
        let ec = ECharts(width: 400, height: 300)
        ec.setOption([
            "calendar": calendar.merging(["range": "2020-02", "left": 60.0, "top": 60.0, "cellSize": 20.0]) { a, _ in a }
        ])
        var days: [String?] = [], month: String?, year: String?
        _ = ec.getRoot().traverse { el in
            guard let text = el as? ZRText else { return false }
            if text.rotation != 0 { year = text.textStyle.text }
            else if text.textStyle.verticalAlign == .bottom { month = text.textStyle.text }
            else { days.append(text.textStyle.text) }
            return false
        }
        ec.dispose()
        return (days, month, year)
    }

    /// `nameMap` can be anything. A name that it does not have is not drawn.
    func testNameMapWithoutTheName() {
        XCTAssertEqual(labels([:]).day, ["S", "M", "T", "W", "T", "F", "S"])
        for nameMap in [5.0, [Any](), true, ["a": 1.0]] as [Any] {
            XCTAssertEqual(labels(["dayLabel": ["nameMap": nameMap]]).day, [nil, nil, nil, nil, nil, nil, nil])
        }
        XCTAssertEqual(
            labels(["dayLabel": ["nameMap": ["a", NSNull(), 3.0] as [Any]]]).day, ["a", nil, "3", nil, nil, nil, nil]
        )
        XCTAssertEqual(labels([:]).month, "Feb")
        XCTAssertNil(labels(["monthLabel": ["nameMap": 5.0]]).month)
        XCTAssertNil(labels(["monthLabel": ["nameMap": ["a"]]]).month)
        XCTAssertEqual(labels(["monthLabel": ["nameMap": [1.0, 2.0, 3.0]]]).month, "2")
        XCTAssertEqual(labels(["monthLabel": ["nameMap": ["1": "u"]]]).month, "u")
        XCTAssertEqual(labels(["yearLabel": ["nameMap": 5.0]]).year, "2020")
    }

    func testFormatterOfMonthAndYear() {
        func month(_ nameMap: [Any]) -> String? {
            return labels(["monthLabel": ["nameMap": nameMap, "formatter": "{nameMap}-{MM}-{M}"] as [String: Any]]).month
        }
        XCTAssertEqual(month(["a"]), "undefined-02-2")
        XCTAssertEqual(month([1.0, 2.0, 3.0]), "2-02-2")
        XCTAssertEqual(labels(["monthLabel": ["formatter": 7.0]]).month, "Feb")
        XCTAssertEqual(labels(["yearLabel": ["formatter": 7.0]]).year, "2020")
    }

    /// Upstream throws an error for this position. Only the year is not drawn here.
    func testUnknownPositionOfTheYear() {
        let texts = labels(["yearLabel": ["position": "middle"]])
        XCTAssertNil(texts.year)
        XCTAssertEqual(texts.month, "Feb")
        XCTAssertEqual(texts.day.count, 7)
    }

    func testEmptyPositionOfTheYear() {
        XCTAssertEqual(labels(["yearLabel": ["position": ""]]).year, "2020")
    }

    /// The month border has a point for each day of the week that `firstDay` leaves.
    func testFirstDayBeyondTheWeek() {
        XCTAssertEqual(labels(["dayLabel": ["firstDay": 9.0]]).day, ["T", "W", "T", "F", "S", "S", "M"])
    }
}
