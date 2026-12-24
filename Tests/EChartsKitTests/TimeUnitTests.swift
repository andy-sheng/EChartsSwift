// Ported from echarts/test/ut/spec/util/time.test.ts — keep in sync with upstream

import XCTest
import Foundation
@testable import EChartsKit

final class TimeUnitTests: XCTestCase {

    /// `new Date('... UTC')`
    private func utc(_ text: String) -> Date {
        let formatter = DateFormatter()
        formatter.locale = Locale(identifier: "en_US_POSIX")
        formatter.timeZone = TimeZone(identifier: "UTC")
        formatter.dateFormat = "yyyy-MM-dd HH:mm:ss.SSS"
        return formatter.date(from: text)!
    }

    private func isoString(_ date: Date) -> String {
        let formatter = ISO8601DateFormatter()
        formatter.formatOptions = [.withInternetDateTime, .withFractionalSeconds]
        return formatter.string(from: date)
    }

    // MARK: - format

    private var date: Date { utc("2003-04-09 01:04:02.300") }
    private var anotherTime: Date { utc("2023-12-19 11:44:33.003") }
    private var oneMoreTime: Date { utc("2023-01-12 13:09:01.035") }

    func test_should_format_year() {
        XCTAssertEqual(time.format(date, "{yyyy}", true), "2003")
        XCTAssertEqual(time.format(date, "{yy}", true), "03")

        XCTAssertEqual(time.format(anotherTime, "{yyyy}", true), "2023")
        XCTAssertEqual(time.format(anotherTime, "{yy}", true), "23")
    }

    func test_should_format_quarter() {
        XCTAssertEqual(time.format(date, "{Q}", true), "2")
        XCTAssertEqual(time.format(anotherTime, "{Q}", true), "4")
    }

    func test_should_format_month() {
        XCTAssertEqual(time.format(date, "{MMMM}", true), "April")
        XCTAssertEqual(time.format(date, "{MMM}", true), "Apr")
        XCTAssertEqual(time.format(date, "{MM}", true), "04")
        XCTAssertEqual(time.format(date, "{M}", true), "4")

        XCTAssertEqual(time.format(anotherTime, "{MMMM}", true), "December")
        XCTAssertEqual(time.format(anotherTime, "{MMM}", true), "Dec")
        XCTAssertEqual(time.format(anotherTime, "{MM}", true), "12")
        XCTAssertEqual(time.format(anotherTime, "{M}", true), "12")
    }

    func test_should_format_day() {
        XCTAssertEqual(time.format(date, "{dd}", true), "09")
        XCTAssertEqual(time.format(date, "{d}", true), "9")

        XCTAssertEqual(time.format(anotherTime, "{dd}", true), "19")
        XCTAssertEqual(time.format(anotherTime, "{d}", true), "19")
    }

    func test_should_format_day_of_week() {
        XCTAssertEqual(time.format(date, "{eeee}", true), "Wednesday")
        XCTAssertEqual(time.format(date, "{ee}", true), "Wed")
        XCTAssertEqual(time.format(date, "{e}", true), "3")

        XCTAssertEqual(time.format(anotherTime, "{eeee}", true), "Tuesday")
        XCTAssertEqual(time.format(anotherTime, "{ee}", true), "Tue")
        XCTAssertEqual(time.format(anotherTime, "{e}", true), "2")
    }

    func test_should_format_hour() {
        XCTAssertEqual(time.format(date, "{HH}", true), "01")
        XCTAssertEqual(time.format(date, "{H}", true), "1")

        XCTAssertEqual(time.format(anotherTime, "{HH}", true), "11")
        XCTAssertEqual(time.format(anotherTime, "{H}", true), "11")
    }

    func test_should_format_hour_2() {
        XCTAssertEqual(time.format(date, "{hh}", true), "01")
        XCTAssertEqual(time.format(date, "{h}", true), "1")

        XCTAssertEqual(time.format(anotherTime, "{hh}", true), "11")
        XCTAssertEqual(time.format(anotherTime, "{h}", true), "11")
    }

    func test_should_format_minute() {
        XCTAssertEqual(time.format(date, "{mm}", true), "04")
        XCTAssertEqual(time.format(date, "{m}", true), "4")

        XCTAssertEqual(time.format(anotherTime, "{mm}", true), "44")
        XCTAssertEqual(time.format(anotherTime, "{m}", true), "44")
    }

    func test_should_format_second() {
        XCTAssertEqual(time.format(date, "{ss}", true), "02")
        XCTAssertEqual(time.format(date, "{s}", true), "2")

        XCTAssertEqual(time.format(anotherTime, "{ss}", true), "33")
        XCTAssertEqual(time.format(anotherTime, "{s}", true), "33")
    }

    func test_should_format_millisecond() {
        XCTAssertEqual(time.format(date, "{SSS}", true), "300")
        XCTAssertEqual(time.format(anotherTime, "{SSS}", true), "003")
    }

    func test_should_format_millisecond_2() {
        XCTAssertEqual(time.format(date, "{S}", true), "300")
        XCTAssertEqual(time.format(anotherTime, "{S}", true), "3")
    }

    func test_should_format_meridian() {
        XCTAssertEqual(time.format(date, "{a}", true), "am")
        XCTAssertEqual(time.format(anotherTime, "{a}", true), "am")
        XCTAssertEqual(time.format(oneMoreTime, "{a}", true), "pm")
    }

    func test_should_format_meridian_in_uppercase() {
        XCTAssertEqual(time.format(date, "{A}", true), "AM")
        XCTAssertEqual(time.format(anotherTime, "{A}", true), "AM")
        XCTAssertEqual(time.format(oneMoreTime, "{A}", true), "PM")
    }

    // MARK: - roundTime

    func test_roundTime_UTC() {
        XCTAssertEqual(isoString(time.roundTime(Date(timeIntervalSince1970: 0), .year, true)), "1970-01-01T00:00:00.000Z")

        let time1 = Date(timeIntervalSince1970: 3600 * 24 * 6122 + 12345.678) // '1986-10-06T03:25:45.678Z'
        let expected: [(PrimaryTimeUnit, String)] = [
            (.year, "1986-01-01T00:00:00.000Z"),
            (.month, "1986-10-01T00:00:00.000Z"),
            (.day, "1986-10-06T00:00:00.000Z"),
            (.hour, "1986-10-06T03:00:00.000Z"),
            (.minute, "1986-10-06T03:25:00.000Z"),
            (.second, "1986-10-06T03:25:45.000Z"),
            (.millisecond, "1986-10-06T03:25:45.678Z")
        ]
        for (unit, text) in expected {
            XCTAssertEqual(isoString(time.roundTime(time1, unit, true)), text, unit.rawValue)
        }
    }

    // upstream writes the offset of the running machine at the epoch into the date strings. Local
    //   calendar components say the same and do not depend on a time zone that changed its offset since 1970.
    func test_roundTime_locale() {
        func local(_ month: Int, _ day: Int, _ hour: Int, _ minute: Int, _ second: Int, _ millisecond: Int) -> Date {
            var calendar = Calendar(identifier: .gregorian)
            calendar.timeZone = .current
            let whole = calendar.date(from: DateComponents(
                year: 1986, month: month, day: day, hour: hour, minute: minute, second: second
            ))!
            return whole.addingTimeInterval(Double(millisecond) / 1000)
        }
        let time1 = local(10, 6, 11, 25, 45, 678)
        let expected: [(PrimaryTimeUnit, Date)] = [
            (.year, local(1, 1, 0, 0, 0, 0)),
            (.month, local(10, 1, 0, 0, 0, 0)),
            (.day, local(10, 6, 0, 0, 0, 0)),
            (.hour, local(10, 6, 11, 0, 0, 0)),
            (.minute, local(10, 6, 11, 25, 0, 0)),
            (.second, local(10, 6, 11, 25, 45, 0)),
            (.millisecond, local(10, 6, 11, 25, 45, 678))
        ]
        for (unit, date) in expected {
            XCTAssertEqual(
                time.roundTime(time1, unit, false).timeIntervalSince1970, date.timeIntervalSince1970,
                accuracy: 1e-4, unit.rawValue
            )
        }
    }

    // MARK: - native only

    // A JS date holds whole milliseconds, a `Date` does not. All fields have to come from the same instant.
    func testDateJustBeforeAFullSecond() {
        let date = utc("2023-12-31 23:59:59.000").addingTimeInterval(0.9995)
        XCTAssertEqual(time.format(date, "{yyyy}-{MM}-{dd} {HH}:{mm}:{ss} {SSS}", true), "2024-01-01 00:00:00 000")
        XCTAssertEqual(time.getUnitFromValue(date, true), .year)
        let earlier = utc("2023-12-31 23:59:59.000").addingTimeInterval(0.9992)
        XCTAssertEqual(time.format(earlier, "{yyyy}-{MM}-{dd} {HH}:{mm}:{ss} {SSS}", true), "2023-12-31 23:59:59 999")
    }
}
