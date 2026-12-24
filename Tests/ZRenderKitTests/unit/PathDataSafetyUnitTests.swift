// A path string or path data that is incomplete gives a wrong or empty picture in JS, never an exception.

import XCTest
import CoreGraphics
@testable import ZRenderKit
@testable import NativePainter

final class PathDataSafetyUnitTests: XCTestCase {

    private func proxy(_ d: String) -> PathProxy {
        let proxy = PathProxy()
        createFromString(d, nil).buildPath(proxy, EmptyPathShape(), false)
        return proxy
    }

    func test_compactArcFlags() {
        // The same icon, minified by SVGO and written with separators.
        let compact = "M832 64H192c-17.7 0-32 14.3-32 32v832a32 32 0 0032 32h640a32 32 0 0032-32V96a32 32 0 00-32-32z"
        let spaced = "M832 64H192c-17.7 0-32 14.3-32 32v832a32 32 0 0 0 32 32h640a32 32 0 0 0 32 -32V96"
            + "a32 32 0 0 0 -32 -32z"
        XCTAssertEqual(Array(proxy(compact).data), Array(proxy(spaced).data))
        let rect = createFromString(compact, nil).getBoundingRect()!
        XCTAssertEqual([rect.x, rect.y, rect.width, rect.height], [160, 64, 704, 896])

        XCTAssertEqual(Array(proxy("M0,0A5,5,0,1110,0").data), Array(proxy("M0,0 A5 5 0 1 1 10 0").data))
        XCTAssertEqual(Array(proxy("M0,0a5 5 0 01.5.5").data), Array(proxy("M0,0 a5 5 0 0 1 .5 .5").data))
        XCTAssertEqual(
            Array(proxy("M0 0a5 5 0 1 0 1 1 5 5 0 013 3").data),
            Array(proxy("M0 0a5 5 0 1 0 1 1 a5 5 0 0 1 3 3").data)
        )
        XCTAssertEqual(
            Array(proxy("M0 0a5 5 0 1.0 0.0 1 1").data), Array(proxy("M0 0a5 5 0 1 0 1 1").data),
            "a flag written as a decimal is still read as one number"
        )
    }

    func test_incompletePathStrings_doNotTrap() {
        let commands = ["M", "m", "L", "l", "H", "h", "V", "v", "C", "c", "S", "s", "Q", "q", "T", "t", "A", "a"]
        var strings = ["z", "Z", "z z", "zL10,10", "zC1 2 3 4 5 6", "zA5 5 0 1 0 10 10", "z5", "M10,20 L30", "", "x"]
        for command in commands {
            for count in 1...8 {
                let args = (1...count).map { "\($0)" }.joined(separator: " ")
                strings.append(command + args)
                strings.append("M10 20 C1 2 3 4 5 6 " + command + args + "z")
                strings.append("M10 20 Q1 2 3 4 " + command + args)
            }
        }
        for string in strings {
            let path = createFromString(string, ["style": ["stroke": "red", "strokePercent": 0.5] as [String: Any]])
            _ = path.getBoundingRect()
            _ = path.getPaintRect()
            _ = path.contain(5, 5)
            _ = path.shouldBePainted(100, 100, true, true)
            _ = pathToBezierCurves(proxy(string))
        }
    }

    func test_closeOnlyPath_hasAnEmptyRect() {
        let proxy = PathProxy()
        proxy.closePath()
        let rect = proxy.getBoundingRect()
        XCTAssertEqual([rect.x, rect.y, rect.width, rect.height], [0, 0, 0, 0])
        XCTAssertEqual(proxy.len(), 1)
        XCTAssertFalse(ZRenderKit.path.contain(proxy, 0, 0))
        XCTAssertFalse(ZRenderKit.path.containStroke(proxy, 1, 5, 5))
        XCTAssertEqual(pathToBezierCurves(proxy).count, 0)
    }

    func test_brokenPaths_arePainted() {
        let root = Group()
        for string in ["z", "M10,20 L30", "M10 20 A5 5 0 1", "M0 0C1 2 3", "zQ1 2 3 4", "M0 0L20 20 H"] {
            root.add(createFromString(string, ["style": ["stroke": "red", "lineDash": [2, 1]] as [String: Any]]))
        }
        root.add(Polygon(["shape": ["points": [[Double]]()] as [String: Any]]))
        XCTAssertNotNil(renderToImage(group: root, size: CGSize(width: 40, height: 40)))
    }
}
