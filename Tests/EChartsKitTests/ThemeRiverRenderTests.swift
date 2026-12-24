// END-TO-END RENDER TEST for the Phase-16 themeRiver (streamgraph) vertical on the SINGLE coordinate
// system: SingleAxisView draws the axis backdrop (an axisLine Line across the coord rect) and
// ThemeRiverView draws one filled Polygon band per named layer, positioned by the themeRiverLayout stage
// (each datum → {layerIndex,x,y0,y} band point via Single.dataToPoint). Drives ECharts with a real
// themeRiver option on a singleAxis and asserts BOTH the singleAxis backdrop (an axis Line) AND the layer
// stream bands (one Polygon per layer) reach the ZRenderKit scene graph, plus a GEOMETRY guard: every
// band has a non-empty finite point ring that lands inside the chart view rect.
import XCTest
import ZRenderKit
@testable import EChartsKit

extension ECPolygonShape {
    private func pairs(_ values: [Double]) -> [VectorArray] {
        return stride(from: 0, to: values.count, by: 2).map { VectorArray(values[$0], values[$0 + 1]) }
    }
    /// The edges of a band of the river: (x, y0) and (x, y0 + y).
    var lowerPoints: [VectorArray] { return pairs(points) }
    var upperPoints: [VectorArray] { return pairs(stackedOnPoints) }
}

final class ThemeRiverRenderTests: XCTestCase {
    func testTimeSingleAxisInheritsLabelAndSplitLineDefaults() {
        let ec = ECharts(width: 520, height: 380)
        ec.setOption([
            "singleAxis": [
                "type": "time",
                "left": "10%",
                "right": "10%",
                "top": "10%",
                "bottom": "10%",
                "splitLine": [
                    "show": true,
                    "lineStyle": ["type": "dashed", "opacity": 0.2] as [String: Any]
                ] as [String: Any]
            ] as [String: Any],
            "series": [[
                "type": "themeRiver",
                "data": [
                    ["2015/11/08", 10.0, "Alpha"],
                    ["2015/11/09", 12.0, "Alpha"],
                    ["2015/11/10", 8.0, "Alpha"]
                ]
            ] as [String: Any]]
        ])

        guard let axisModel = ec.getModel()?.getComponent("singleAxis", 0) as? SingleAxisModel else {
            return XCTFail("singleAxis model")
        }
        XCTAssertEqual(axisModel.get(["axisLabel", "margin"]) as? Double, 8)
        XCTAssertEqual(axisModel.get(["axisLabel", "color"]) as? String, tokens.color.axisLabel)
        XCTAssertEqual(axisModel.get(["splitLine", "lineStyle", "color"]) as? String,
                       tokens.color.axisSplitLine)
        XCTAssertEqual(axisModel.get(["splitLine", "lineStyle", "width"]) as? Double, 1)

        var dashedSplitPaths = 0
        _ = ec.getRoot().traverse { element in
            guard let path = element as? Path,
                  path.pathStyle?.stroke != nil,
                  path.pathStyle?.lineDash != nil else {
                return false
            }
            dashedSplitPaths += 1
            return false
        }
        XCTAssertGreaterThan(dashedSplitPaths, 0, "time singleAxis split lines must have a visible dashed stroke")
    }

    func testThemeRiverRendersAxisBackdropAndLayerBands() {
        let w = 520.0, h = 380.0
        let ec = ECharts(width: w, height: h)
        // 3 named layers (Alpha/Beta/Gamma) over 5 time points (0…4) on a value-type singleAxis.
        ec.setOption([
            "singleAxis": ["type": "value", "left": "10%", "right": "10%",
                           "top": "10%", "bottom": "10%"] as [String: Any],
            "series": [["type": "themeRiver",
                        "data": [
                            [0.0, 10.0, "Alpha"], [1.0, 15.0, "Alpha"], [2.0, 12.0, "Alpha"],
                            [3.0, 18.0, "Alpha"], [4.0, 14.0, "Alpha"],
                            [0.0,  8.0, "Beta"],  [1.0,  6.0, "Beta"],  [2.0, 11.0, "Beta"],
                            [3.0,  9.0, "Beta"],  [4.0, 13.0, "Beta"],
                            [0.0,  5.0, "Gamma"], [1.0,  9.0, "Gamma"], [2.0,  7.0, "Gamma"],
                            [3.0,  4.0, "Gamma"], [4.0, 10.0, "Gamma"]
                        ]] as [String: Any]]
        ])

        var axisLines = 0        // singleAxis backdrop: axisLine / tick / splitLine Line elements
        var bands: [ECPolygon] = [] // one ECPolygon-style band per layer (named "item")
        _ = ec.getRoot().traverse { el in
            if el.name == "item", let band = el as? ECPolygon {
                bands.append(band)
            }
            else if el is ZRenderKit.Line {
                axisLines += 1
            }
            return false
        }

        // Backdrop: the singleAxis reaches the scene graph as at least one Line (axisLine + ticks).
        XCTAssertGreaterThan(axisLines, 0, "singleAxis backdrop → axis Line(s)")

        // One band per named layer (3 layers: Alpha/Beta/Gamma).
        XCTAssertEqual(bands.count, 3, "themeRiver → one band per layer")

        // GEOMETRY GUARD: every band has non-empty, finite upper/lower edges. Each of the 5 time points
        // contributes one upper vertex (points1) and one lower vertex (points0). The `x` of each vertex
        // comes straight from Single.dataToPoint, so it must land inside the coord rect's horizontal span
        // [0, width]; the `y0`/`y0+y` values are group-local (the series group is translated by
        // group.y = rect.y + boundaryGap), so only finiteness + within-height are checked after adding the
        // group's y offset.
        for band in bands {
            guard let shape = band.shape as? ECPolygonShape else {
                return XCTFail("band must carry a ECPolygonShape")
            }
            let points = shape.upperPoints + shape.lowerPoints
            XCTAssertEqual(shape.upperPoints.count, 5, "5 time points → 5 upper-edge vertices")
            XCTAssertEqual(shape.lowerPoints.count, 5, "5 time points → 5 lower-edge vertices")
            // The series group carries the vertical offset; walk up the parent chain to accumulate it.
            var groupY = 0.0
            var node: Transformable? = band.parent
            while let n = node {
                groupY += n.y
                node = n.parent
            }
            for p in points {
                XCTAssertTrue(p.x.isFinite && p.y.isFinite, "band vertex must be finite")
                XCTAssertTrue(p.x >= -1 && p.x <= w + 1, "band x \(p.x) within view width \(w)")
                let gy = p.y + groupY   // add the accumulated series-group y offset
                XCTAssertTrue(gy >= -1 && gy <= h + 1, "band y \(gy) within view height \(h)")
            }
        }
    }

    /// The control points stay between the values of the two points of their segment.
    func testCurveOfABandStaysBetweenItsPoints() throws {
        let ec = ECharts(width: 600, height: 400)
        ec.setOption([
            "singleAxis": ["type": "time"],
            "series": [["type": "themeRiver", "data": [
                ["2015/11/08", 1, "DQ"], ["2015/11/09", 2, "DQ"], ["2015/11/10", 3, "DQ"],
                ["2015/11/08", 2, "TY"], ["2015/11/09", 3, "TY"], ["2015/11/10", 1, "TY"]
            ]] as [String: Any]]
        ])
        let band = try XCTUnwrap(ec.getModel()?.getSeriesByIndex(0)?.getData().getItemGraphicEl(0) as? Path)
        let recorder = CurveRecorder()
        band.getUpdatedPathProxy().rebuildPath(recorder, 1)
        // echarts.js 6.1.0
        let expected = [
            [30, 57.6, 191.104, 0, 300, 0], [407.104, 0, 570, 28.8, 570, 28.8],
            [570, 201.6, 410.632, 115.2, 300, 115.2], [194.632, 115.2, 30, 115.2, 30, 115.2]
        ]
        XCTAssertEqual(recorder.curves.count, expected.count)
        for (curve, values) in zip(recorder.curves, expected) {
            for (a, b) in zip(curve, values) { XCTAssertEqual(a, b, accuracy: 0.001) }
        }
    }
}

private final class CurveRecorder: PathRebuilder {
    var curves: [[Double]] = []
    func moveTo(_ x: Double, _ y: Double) {}
    func lineTo(_ x: Double, _ y: Double) {}
    func bezierCurveTo(_ x: Double, _ y: Double, _ x2: Double, _ y2: Double, _ x3: Double, _ y3: Double) {
        curves.append([x, y, x2, y2, x3, y3])
    }
    func quadraticCurveTo(_ x: Double, _ y: Double, _ x2: Double, _ y2: Double) {}
    func arc(_ cx: Double, _ cy: Double, _ r: Double, _ start: Double, _ end: Double, _ anticlockwise: Bool) {}
    func ellipse(
        _ cx: Double, _ cy: Double, _ rx: Double, _ ry: Double, _ rotation: Double,
        _ start: Double, _ end: Double, _ anticlockwise: Bool
    ) {}
    func rect(_ x: Double, _ y: Double, _ width: Double, _ height: Double) {}
    func closePath() {}
}
