// What a chart looks like after updates, highlights, selections, mouse moves and resizes, compared
//   with echarts.js element by element. The recordings are made by Oracle/dump-interactions.js, which
//   also describes the format.

import XCTest
@testable import ZRenderKit
@testable import EChartsKit

final class InteractionGoldenTests: XCTestCase {

    private static let oracle = URL(fileURLWithPath: #filePath)
        .deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent()
        .appendingPathComponent("Oracle")

    private static func json(_ path: String) throws -> [String: Any] {
        let data = try Data(contentsOf: oracle.appendingPathComponent(path))
        return try XCTUnwrap(JSONSerialization.jsonObject(with: data) as? [String: Any])
    }

    private var platform: PlatformAPI?
    private let touchEventsSupported = env.touchEventsSupported

    override func setUp() {
        super.setUp()
        // The recordings use the text widths of zrender without a canvas. Other tests of the process may have
        //   installed those of the system.
        platform = platformApi
        setPlatformAPI(DefaultPlatformAPI())
        installStubRasterizer()
        // iOS looks for elements around the finger. The recordings are those of a mouse.
        env.touchEventsSupported = false
    }

    override func tearDown() {
        if let platform = platform { setPlatformAPI(platform) }
        env.touchEventsSupported = touchEventsSupported
        super.tearDown()
    }

    // One method per part, so that `swift test --parallel` can spread them.
    func testScenariosPart1() throws { try run(part: 0) }
    func testScenariosPart2() throws { try run(part: 1) }
    func testScenariosPart3() throws { try run(part: 2) }
    func testScenariosPart4() throws { try run(part: 3) }

    private func run(part: Int, of parts: Int = 4) throws {
        let input = try Self.json("interactions.json")
        let golden = try Self.json("fixtures/interactions.json")
        for (name, geoJSON) in input["maps"] as? [String: [String: Any]] ?? [:] {
            ECharts.registerMap(name, geoJSON)
        }
        let scenarios = try XCTUnwrap(input["scenarios"] as? [[String: Any]])
        XCTAssertEqual(scenarios.count, golden.count - 1, "run Oracle/dump-interactions.js")
        for (index, scenario) in scenarios.enumerated() where index % parts == part {
            let name = try XCTUnwrap(scenario["name"] as? String)
            var expected: [[[String: Any]]] = []
            for rows in try XCTUnwrap(golden[name] as? [[Any]], name) {
                // 0 is the row of the step before.
                let before = expected.last ?? []
                expected.append(rows.enumerated().map { $1 as? [String: Any] ?? before[$0] })
            }
            try play(name, XCTUnwrap(scenario["steps"] as? [[String: Any]]), expected)
        }
    }

    private func play(_ name: String, _ steps: [[String: Any]], _ expected: [[[String: Any]]]) throws {
        let view = EChartsView(width: 600, height: 400)
        defer { view.dispose() }
        // The test draws the frames, as a display link does for a chart on the screen.
        view.zr.animation.onStartLoop = {}
        for (index, step) in steps.enumerated() {
            if let option = step["option"] as? [String: Any] {
                view.setOption(option, notMerge: step["notMerge"] as? Bool ?? false)
            }
            else if let action = step["action"] as? [String: Any] {
                var payload = Payload(type: try XCTUnwrap(action["type"] as? String))
                payload.other = action.filter { $0.key != "type" }
                view.dispatchAction(payload)
            }
            else if let mouse = step["mouse"] as? [Any], let type = mouse[0] as? String {
                let event = ZRRawEvent()
                event.type = type
                event.zrX = mouse[1] as? Double
                event.zrY = mouse[2] as? Double
                view.zr.handler.dispatch(type, event)
            }
            else if let size = step["resize"] as? [Double] {
                var opts = ZRenderResizeOpt()
                opts.width = size[0]
                opts.height = size[1]
                view.resize(opts)
            }
            let deadline = Date().addingTimeInterval(5)
            repeat {
                view.zr.animation.update()
                usleep(1000)
            } while !view.zr.animation.isFinished() && Date() < deadline
            view.zr.animation.update()

            let rows = view.zr.storage.getDisplayList(true).map(row)
            let differences = compare(expected[index], rows)
            if !differences.isEmpty {
                XCTFail("\(name), step \(index): \(differences.count) differences\n  "
                    + differences.prefix(6).joined(separator: "\n  "))
                return
            }
        }
    }

    // MARK: - one row per element, see dump-interactions.js

    private func row(_ el: Displayable) -> [String: Any] {
        var out: [String: Any] = [:]
        var states = el.currentStates
        if let path = el as? Path, let style = path.pathStyle {
            out["k"] = "path"
            out["d"] = commands(path)
            paint(&out, fill: style.fill, stroke: style.stroke, lineWidth: style.lineWidth, lineDash: style.lineDash)
            out["op"] = style.opacity
            out["blur"] = style.shadowBlur
        }
        else if let text = el as? TSpan, let style = text.tspanStyle {
            out["k"] = "text"
            out["text"] = style.text ?? ""
            let m = el.transform ?? [1, 0, 0, 1, 0, 0]
            let x = style.x ?? 0, y = style.y ?? 0
            out["at"] = [m[0] * x + m[2] * y + m[4], m[1] * x + m[3] * y + m[5], atan2(m[1], m[0])]
            out["font"] = style.font
            out["align"] = style.textAlign
            out["base"] = style.textBaseline
            paint(&out, fill: style.fill, stroke: style.stroke, lineWidth: style.lineWidth, lineDash: style.lineDash)
            out["op"] = style.opacity
            out["blur"] = style.shadowBlur
            states = (el.parent as? Element)?.currentStates ?? []
        }
        else if let image = el as? ZRImage {
            out["k"] = "image"
            out["op"] = image.imageStyle?.opacity
            out["blur"] = image.imageStyle?.shadowBlur
        }
        out["z"] = el.z
        out["z2"] = el.z2
        out["off"] = el.invisible
        out["cs"] = states.joined(separator: " ")
        out["clip"] = (el.__clipPaths ?? []).map(commands).joined(separator: "|")
        return out
    }

    private func commands(_ path: Path) -> String {
        let recorder = Recorder(path.transform ?? [1, 0, 0, 1, 0, 0])
        path.getUpdatedPathProxy().rebuildPath(recorder, 1)
        return recorder.out
    }

    private func paint(
        _ out: inout [String: Any],
        fill: ZRenderKit.ZRColor?, stroke: ZRenderKit.ZRColor?, lineWidth: Double?, lineDash: LineDash?
    ) {
        out["fill"] = paint(fill)
        guard lineWidth != 0, let stroke = paint(stroke) else { return }
        out["stroke"] = stroke
        out["lw"] = lineWidth
        switch lineDash {
        case .dashed: out["dash"] = "dashed"
        case .dotted: out["dash"] = "dotted"
        case .values(let values): out["dash"] = values.map { $0.jsString }.joined(separator: ",")
        default: break
        }
    }

    private func paint(_ value: ZRenderKit.ZRColor?) -> Any? {
        func gradient(_ type: String, _ stops: [GradientColorStop]) -> String {
            type + stops.map { stop in
                " \(stop.offset.jsString) " + (color.parse(stop.color) ?? []).map { $0.jsString }.joined(separator: ",")
            }.joined()
        }
        switch value {
        case nil: return nil
        case .string("none"), .string(""): return nil
        case .string(let string): return color.parse(string) ?? string
        case .linearGradient(let g): return gradient(g.type, g.colorStops)
        case .radialGradient(let g): return gradient(g.type, g.colorStops)
        default: return "pattern"
        }
    }

    // MARK: - comparison

    private static let defaults: [String: Any] = [
        "lw": 1.0, "op": 1.0, "blur": 0.0, "z": 0.0, "z2": 0.0, "off": false, "cs": "", "clip": "", "d": "",
        "align": "left", "base": "alphabetic"
    ]
    private static let keys = ["k", "text", "d", "at", "fill", "stroke", "lw", "op", "dash", "font", "align", "base",
                               "blur", "z", "z2", "off", "cs", "clip"]

    private func compare(_ expected: [[String: Any]], _ actual: [[String: Any]]) -> [String] {
        func name(_ row: [String: Any]) -> String { "\(row["k"] ?? "?") \(row["text"] ?? "")" }
        if expected.count != actual.count {
            let extra = actual.map(name).difference(from: expected.map(name))
            return ["\(actual.count) elements instead of \(expected.count): "
                + extra.map { change -> String in
                    switch change {
                    case .insert(let offset, let element, _): return "+\(offset) \(element)"
                    case .remove(let offset, let element, _): return "-\(offset) \(element)"
                    }
                }.prefix(12).joined(separator: ", ")]
        }
        var out: [String] = []
        for (index, (e, a)) in zip(expected, actual).enumerated() {
            for key in Self.keys {
                let want = e[key] ?? Self.defaults[key], got = a[key] ?? Self.defaults[key]
                if !same(key, want, got) {
                    out.append("#\(index) \(name(e)) \(key): \(got.map { "\($0)" } ?? "nothing") instead of \(want.map { "\($0)" } ?? "nothing")")
                }
            }
        }
        return out
    }

    private func same(_ key: String, _ want: Any?, _ got: Any?) -> Bool {
        switch (want, got) {
        case (nil, nil): return true
        // JSON writes NaN as null.
        case (is NSNull, let g as Double): return g.isNaN
        case (let w as [Any], let g as [Double]):
            let numbers = w.map { $0 as? Double ?? .nan }
            if key == "fill" || key == "stroke" {
                return numbers.count == 4 && g.count == 4 && abs(numbers[3] - g[3]) < 0.011
                    && (g[3] < 0.005 || zip(numbers, g).prefix(3).allSatisfy { abs($0 - $1) < 1.01 })
            }
            return numbers.count == g.count && zip(numbers, g).allSatisfy(Self.near)
        case (let w as Bool, let g as Bool): return w == g
        case (let w as Double, let g as Double): return abs(w - g) < (key == "op" ? 0.011 : 0.06)
        case (let w as String, let g as String): return key == "text" ? w == g : Self.sameNumbers(w, g)
        default: return false
        }
    }

    private static func near(_ a: Double, _ b: Double) -> Bool {
        abs(a - b) < 0.06 || a.isNaN && b.isNaN
    }

    /// Two strings with the same letters whose numbers are almost the same.
    private static func sameNumbers(_ a: String, _ b: String) -> Bool {
        if a == b { return true }
        func split(_ s: String) -> (String, [Double]) {
            var letters = "", numbers: [Double] = []
            let scanner = Scanner(string: s)
            scanner.charactersToBeSkipped = nil
            scanner.locale = Locale(identifier: "en_US_POSIX")
            let digits = CharacterSet(charactersIn: "-.0123456789")
            while !scanner.isAtEnd {
                if let number = scanner.scanCharacters(from: digits) {
                    if let value = Double(number) { numbers.append(value) }
                    letters += Double(number) == nil ? number : "0"
                }
                else if let character = scanner.scanCharacter() { letters.append(character) }
            }
            return (letters, numbers)
        }
        let (lettersA, numbersA) = split(a), (lettersB, numbersB) = split(b)
        return lettersA == lettersB && zip(numbersA, numbersB).allSatisfy(near)
    }
}

private extension Double {
    var jsString: String { util.numberToString(self) }
}

/// Writes the commands of a path in the coordinates of the chart.
private final class Recorder: PathRebuilder {
    var out = ""
    private let m: [Double]
    private let scale: Double
    private let turn: Double

    init(_ transform: MatrixArray) {
        m = Array(transform)
        scale = abs(m[0] * m[3] - m[1] * m[2]).squareRoot()
        turn = atan2(m[1], m[0])
    }

    private func number(_ value: Double) -> String {
        guard value.isFinite else { return "null" }
        let rounded = (value * 100).rounded() / 100
        return rounded == 0 ? "0" : rounded.jsString
    }
    private func point(_ x: Double, _ y: Double) -> String {
        number(m[0] * x + m[2] * y + m[4]) + " " + number(m[1] * x + m[3] * y + m[5])
    }

    func moveTo(_ x: Double, _ y: Double) { out += "M" + point(x, y) }
    func lineTo(_ x: Double, _ y: Double) { out += "L" + point(x, y) }
    func bezierCurveTo(_ x1: Double, _ y1: Double, _ x2: Double, _ y2: Double, _ x3: Double, _ y3: Double) {
        out += "C" + [point(x1, y1), point(x2, y2), point(x3, y3)].joined(separator: " ")
    }
    func quadraticCurveTo(_ x1: Double, _ y1: Double, _ x2: Double, _ y2: Double) {
        out += "Q" + point(x1, y1) + " " + point(x2, y2)
    }
    func arc(_ cx: Double, _ cy: Double, _ r: Double, _ start: Double, _ end: Double, _ counterClockwise: Bool) {
        out += "A" + [point(cx, cy), number(r * scale), number(start + turn), number(end + turn), counterClockwise ? "1" : "0"].joined(separator: " ")
    }
    func ellipse(_ cx: Double, _ cy: Double, _ rx: Double, _ ry: Double, _ rotation: Double, _ start: Double, _ end: Double, _ counterClockwise: Bool) {
        out += "E" + [point(cx, cy), number(rx * scale), number(ry * scale), number(rotation + turn), number(start), number(end), counterClockwise ? "1" : "0"].joined(separator: " ")
    }
    func rect(_ x: Double, _ y: Double, _ width: Double, _ height: Double) {
        out += "R" + point(x, y) + " " + point(x + width, y + height)
    }
    func closePath() { out += "Z" }
}
