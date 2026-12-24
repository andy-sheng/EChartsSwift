// Ported from echarts/test/ut/spec/component/helper/sliderMove.test.ts — keep in sync with upstream

import XCTest
@testable import EChartsKit

final class SliderMoveUnitTests: XCTestCase {

    // upstream changes the input array and returns it; here it is an `inout` argument, so the
    //   changed argument is compared with the result.
    private func move(
        _ delta: Double, _ handleEnds: [Double], _ extent: [Double], _ handleIndex: SliderMoveHandleIndex,
        _ minSpan: Double? = nil, _ maxSpan: Double? = nil
    ) -> [Double] {
        var ends = handleEnds
        let result = sliderMove(delta, &ends, extent, handleIndex, minSpan, maxSpan)
        XCTAssertEqual(ends, result)
        return result
    }

    func test_normalize() {
        XCTAssertEqual(move(0, [22, 50], [20, 50], .at(0)), [22, 50])

        // delta 0 and normalize
        XCTAssertEqual(move(0, [-10, 70], [20, 50], .at(0)), [20, 50])

        // normalize by minSpec
        XCTAssertEqual(move(0, [20, 22], [20, 50], .at(0), 10), [20, 30])

        // normalize by maxSpec
        XCTAssertEqual(move(0, [20, 42], [20, 50], .at(0), nil, 10), [20, 30])

        // minSpan bigger than extent
        XCTAssertEqual(move(4, [20, 25], [10, 50], .at(0), 300), [10, 50])

        // maxSpan smaller than minSpan
        XCTAssertEqual(move(4, [20, 25], [10, 50], .at(0), 6, 3), [24, 30])

        // extent small then input range
        XCTAssertEqual(move(0, [-10, 70], [20, 50], .all), [20, 50])
        XCTAssertEqual(move(0, [-10, 14], [1, 101], .all), [1, 25])
        XCTAssertEqual(move(0, [99, 110], [1, 101], .all), [90, 101])
        XCTAssertEqual(move(0, [-10, 14], [1, 101], .all, nil, 16), [1, 17])
        XCTAssertEqual(move(0, [-10, 14], [1, 101], .all, 15, 16), [1, 17])
        XCTAssertEqual(move(0, [-10, 14], [1, 101], .all, 50, nil), [1, 51])
        XCTAssertEqual(move(0, [-10, 14], [1, 101], .all, 50, 55), [1, 51])
        XCTAssertEqual(move(0, [-10, 14], [1, 101], .all, 10, 55), [1, 25])
    }

    func test_rigid_move() {
        XCTAssertEqual(move(2, [20, 30], [10, 50], .all), [22, 32])
        XCTAssertEqual(move(200, [20, 30], [10, 50], .all), [40, 50])
        XCTAssertEqual(move(-2, [30, 40], [10, 50], .all), [28, 38])
        XCTAssertEqual(move(-2, [10, 20], [10, 50], .all), [10, 20])
    }

    func test_cross() {
        XCTAssertEqual(move(2, [20, 25], [10, 50], .at(0)), [22, 25])
        XCTAssertEqual(move(200, [20, 25], [10, 50], .at(0)), [50, 25])
        XCTAssertEqual(move(-2, [20, 25], [10, 50], .at(0)), [18, 25])
        XCTAssertEqual(move(-200, [20, 25], [10, 50], .at(0)), [10, 25])
        XCTAssertEqual(move(2, [20, 25], [10, 50], .at(1)), [20, 27])
        XCTAssertEqual(move(200, [20, 25], [10, 50], .at(1)), [20, 50])
        XCTAssertEqual(move(-2, [20, 25], [10, 50], .at(1)), [20, 23])
        XCTAssertEqual(move(-200, [20, 25], [10, 50], .at(1)), [20, 10])
    }

    func test_minSpan_push() {
        XCTAssertEqual(move(1, [20, 25], [10, 50], .at(0), 3), [21, 25])
        XCTAssertEqual(move(4, [20, 25], [10, 50], .at(0), 3), [24, 27])
        XCTAssertEqual(move(200, [20, 25], [10, 50], .at(0), 3), [47, 50])
        XCTAssertEqual(move(-200, [20, 25], [10, 50], .at(0), 3), [10, 25])
        XCTAssertEqual(move(-1, [20, 25], [10, 50], .at(1), 3), [20, 24])
        XCTAssertEqual(move(-4, [20, 25], [10, 50], .at(1), 3), [18, 21])
        XCTAssertEqual(move(-200, [20, 25], [10, 50], .at(1), 3), [10, 13])
        XCTAssertEqual(move(200, [20, 25], [10, 50], .at(1), 3), [20, 50])

        // minSpan is 0.
        XCTAssertEqual(move(10, [20, 25], [10, 50], .at(0), 0), [30, 30])
        XCTAssertEqual(move(-10, [20, 25], [10, 50], .at(1), 0), [15, 15])

        // Input handleEnds[0] === handleEnds[1], should not cross.
        XCTAssertEqual(move(10, [20, 20], [10, 50], .at(0), 0), [30, 30])
        XCTAssertEqual(move(-5, [20, 20], [10, 50], .at(1), 0), [15, 15])
    }

    func test_maxSpan_pull() {
        XCTAssertEqual(move(-8, [20, 25], [10, 50], .at(0), nil, 4), [12, 16])
        XCTAssertEqual(move(14, [20, 25], [10, 50], .at(0), nil, 4), [34, 30])
        XCTAssertEqual(move(200, [20, 25], [10, 50], .at(0), nil, 4), [50, 46])
        XCTAssertEqual(move(-200, [20, 25], [10, 50], .at(0), nil, 4), [10, 14])
        XCTAssertEqual(move(8, [20, 25], [10, 50], .at(1), nil, 4), [29, 33])
        XCTAssertEqual(move(-15, [20, 25], [10, 50], .at(1), nil, 4), [14, 10])
        XCTAssertEqual(move(-200, [20, 25], [10, 50], .at(1), nil, 4), [14, 10])
        XCTAssertEqual(move(200, [20, 25], [10, 50], .at(1), nil, 4), [46, 50])
    }
}
