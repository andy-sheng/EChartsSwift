// The editor of the gallery: example sources in JavaScript, run against the native engine.

@testable import EChartsDemoCore
import EChartsKit
import NativePainter
import XCTest
import ZRenderKit

@MainActor
final class ExampleScriptTests: XCTestCase {
    private var script: ExampleScript!
    private var charts: [EChartsView] = []

    override func setUp() async throws {
        script = try XCTUnwrap(ExampleScript(), "run scripts/sync-upstream.sh")
    }

    override func tearDown() async throws {
        script.stop()
        charts.forEach { $0.dispose() }
    }

    private func chart() -> EChartsView {
        let painter = CALayerPainter(size: CGSize(width: 400, height: 300), dpr: 1)
        let chart = EChartsView(width: 400, height: 300, painter: painter)
        charts.append(chart)
        return chart
    }

    @discardableResult
    private func run(_ source: String) throws -> EChartsView {
        let chart = chart()
        try script.run(source, chart: chart, isStatic: true)
        return chart
    }

    private func wait(_ seconds: Double) {
        RunLoop.main.run(until: Date(timeIntervalSinceNow: seconds))
    }

    private func series(_ chart: EChartsView) throws -> [String: Any] {
        return try XCTUnwrap((chart.getOption()?["series"] as? [Any])?.first as? [String: Any])
    }

    /// The texts on the chart.
    private func texts(_ chart: EChartsView) -> [String] {
        chart.zr.flush()
        return chart.zr.storage.getDisplayList(true).compactMap { ($0 as? TSpan)?.tspanStyle.text }
    }

    // MARK: The source decides what is drawn

    func testEditedSourceChangesTheChart() throws {
        let source = """
        option = {
          xAxis: { type: 'category', data: ['Mon', 'Tue'] },
          yAxis: {},
          series: [{ type: 'bar', data: [120, 200] }]
        };
        """
        var item = try series(run(source))
        XCTAssertEqual(item["type"] as? String, "bar")
        XCTAssertEqual(item["data"] as? [Double], [120, 200])

        let edited = source.replacingOccurrences(of: "'bar'", with: "'line'")
            .replacingOccurrences(of: "[120, 200]", with: "[5, 6, 7].map(function (x) { return x * 2; })")
        item = try series(run(edited))
        XCTAssertEqual(item["type"] as? String, "line")
        XCTAssertEqual(item["data"] as? [Double], [10, 12, 14])
    }

    func testFunctionsOfTheOptionAreCalled() throws {
        let chart = try run("""
        option = {
          xAxis: { type: 'category', data: ['a', 'b'], axisLabel: { formatter: function (v, i) { return v + '#' + i; } } },
          yAxis: { axisLabel: { formatter: '{value} kg' } },
          series: [{
            type: 'bar', data: [1, 2],
            label: { show: true, formatter: params => params.name + '=' + params.value.toFixed(1) }
          }]
        };
        """)
        let texts = texts(chart)
        for text in ["a#0", "b#1", "2 kg", "a=1.0", "b=2.0"] { XCTAssertTrue(texts.contains(text), "\(text) in \(texts)") }
    }

    func testMyChartAndTimers() throws {
        let chart = try run("""
        var n = 0;
        myChart.setOption({ title: { text: 'n0' }, series: [{ type: 'pie', data: [1] }] });
        setInterval(function () { n++; myChart.setOption({ title: { text: 'n' + n } }); }, 10);
        """)
        XCTAssertTrue(texts(chart).contains("n0"))
        wait(0.3)
        XCTAssertFalse(texts(chart).contains("n0"))
        script.stop()
        let last = texts(chart)
        wait(0.1)
        XCTAssertEqual(texts(chart), last, "stop() stops the timers")
    }

    // MARK: Values

    func testValuesThatSwiftWritesInAnotherWay() throws {
        let item = try series(run("""
        option = {
          xAxis: {}, yAxis: {},
          series: [{
            type: 'scatter', dimensions: ['x', 'y'], data: new Float32Array([1, 2, 3, 4]),
            itemStyle: { normal: { color: '#123456' } }, name: undefined
          }]
        };
        """))
        // One row after the other, as in echarts.js.
        XCTAssertEqual(item["data"] as? ContiguousArray<Double>, [1, 2, 3, 4])
        // The syntax of ECharts 3.
        XCTAssertEqual((item["itemStyle"] as? [String: Any])?["color"] as? String, "#123456")
        XCTAssertTrue(item["name"] is NSNull)
    }

    func testTypedArrays() throws {
        // The second one starts inside its buffer.
        for (array, expected) in [
            ("new Float64Array([1.5, 2, 3])", [1.5, 2, 3]), ("new Float32Array([9, 1, 2]).subarray(1)", [1, 2]),
            ("new Int16Array([-3, 4])", [-3, 4]), ("new Uint8Array([255, 0])", [255, 0]), ("new Float32Array()", []),
        ] as [(String, ContiguousArray<Double>)] {
            let item = try series(run(
                "option = { xAxis: {}, yAxis: {}, series: [{ type: 'scatter', dimensions: ['x', 'y'], data: \(array) }] };"))
            XCTAssertEqual(item["data"] as? ContiguousArray<Double>, expected, array)
        }
    }

    func testAppendDataInParts() throws {
        let chart = try run("""
        myChart.setOption({ xAxis: { max: 9 }, yAxis: { max: 9 }, series: [{ type: 'scatter', data: [[1, 1]] }] });
        myChart.appendData({ seriesIndex: 0, data: [[2, 2]] });
        myChart.appendData({ seriesIndex: 0, data: [[3, 3], [4, 4]] });
        """)
        XCTAssertEqual(chart.ec.getModel()?.getSeriesByIndex(0)?.getData().count(), 4)
    }

    // MARK: Errors

    func testErrorsNameTheLineOfTheSource() throws {
        func failure(_ source: String) -> ExampleScript.Failure? {
            var failure: ExampleScript.Failure?
            XCTAssertThrowsError(try run(source)) { failure = $0 as? ExampleScript.Failure }
            return failure
        }
        XCTAssertEqual(failure("var a = 1;\n\noption = { title: { text: missing } };")?.line, 3)
        XCTAssertEqual(failure("var a = 1;\noption = { title: { };\n")?.line, 2)
        XCTAssertEqual(failure("throw new Error('no');")?.message, "Error: no")
    }

    func testFailedRunLeavesTheLastOneRunning() throws {
        let chart = try run("""
        myChart.setOption({ title: { text: 'n0' } });
        var n = 0;
        setInterval(function () { n++; myChart.setOption({ title: { text: 'n' + n } }); }, 10);
        """)
        XCTAssertThrowsError(try run("setInterval(function () {}, 10); option = {"))
        XCTAssertThrowsError(try run("myChart.nothing();"))
        let before = texts(chart)
        wait(0.2)
        XCTAssertNotEqual(texts(chart), before)
    }

    func testCallbackErrorIsReportedOnce() throws {
        var logged: [(String, Int?)] = []
        script.onLog = { level, message, line in if level == .error { logged.append((message, line)) } }
        try run("""
        option = {
          xAxis: { type: 'category', data: ['a', 'b', 'c'] }, yAxis: {},
          series: [{ type: 'bar', data: [1, 2, 3], label: { show: true, formatter: function (p) {
            return p.no.name;
          } } }]
        };
        """)
        XCTAssertEqual(logged.count, 1)
        XCTAssertEqual(logged.first?.1, 4)
    }

    func testEndlessLoopIsStopped() throws {
        XCTAssertThrowsError(try run("while (true) {}")) {
            XCTAssertTrue(($0 as? ExampleScript.Failure)?.message.contains("已停止") == true, "\($0)")
        }
        // The page goes on with the next source.
        XCTAssertEqual(try series(run("option = { series: [{ type: 'pie', data: [1] }] };"))["type"] as? String, "pie")
    }

    /// An error in a formatter of 100 000 points must not take seconds.
    func testFailingCallbackIsGivenUp() throws {
        var calls = 0
        script.onLog = { level, message, _ in if message == "called" { calls += 1 } }
        try run("""
        option = { xAxis: {}, yAxis: {}, series: [{
          type: 'scatter', data: Array.from({ length: 1000 }, function (_, i) { return [i, i]; }),
          symbolSize: function () { app.calls = (app.calls || 0) + 1; if (app.calls > 20) console.log('called'); return no; }
        }] };
        """)
        XCTAssertEqual(calls, 0)
    }

    /// Numbers that JavaScript takes as an index or a key. Swift stops the app at `Int(Double.infinity)`.
    func testNumbersThatAreNoIndex() throws {
        for value in ["Infinity", "-Infinity", "NaN", "1e300", "0.5"] {
            try run("""
            option = { matrix: { x: { data: ['a', 'b'] }, y: { data: ['c'] }, body: { data: [{ coord: [\(value), 0], value: 1 }] } } };
            """)
            try run("""
            option = { series: [{
              type: 'sankey', data: [{ name: 'a', depth: \(value) }, { name: 'b' }], links: [{ source: 'a', target: 'b', value: 1 }],
              levels: [{ depth: \(value) }]
            }] };
            """)
            try run("clearTimeout(\(value)); myChart.setOption({}); myChart.appendData({ seriesIndex: \(value), data: [1] });")
        }
    }

    func testClosedPageIsFreed() throws {
        weak var bridge: ScriptBridge?
        try autoreleasepool {
            let page = try XCTUnwrap(ExampleScript())
            bridge = page.bridge
            let chart = chart()
            try page.run("""
            myChart.on('click', function () {});
            setInterval(function () {}, 10);
            option = { tooltip: { formatter: function (p) { return p.name; } }, series: [{
              type: 'custom', coordinateSystem: 'none', data: [1],
              renderItem: function (params, api) { return { type: 'rect', shape: { width: api.getWidth(), height: 9 } }; }
            }] };
            """, chart: chart)
            wait(0.05)
            page.stop()
            chart.dispose()
            charts.removeAll()
        }
        wait(0.05)
        XCTAssertNil(bridge)
    }

    /// The option leads from the script back to the script, by its functions.
    func testClosedPageThatKeepsItsOptionIsFreed() throws {
        for _ in 0..<5 {
            weak var bridge: ScriptBridge?
            try autoreleasepool {
                let page = try XCTUnwrap(ExampleScript())
                bridge = page.bridge
                let chart = chart()
                try page.run("""
                myChart.setOption({
                  xAxis: { data: ['a'] }, yAxis: {},
                  series: [{ type: 'line', data: [1], label: { show: true, formatter: function (p) { return p.name; } } }]
                });
                window.kept = [myChart.getOption(), myChart];
                for (var i = 0; i < 200; i++) { myChart.getOption(); }
                """, chart: chart)
                page.stop()
                chart.dispose()
                charts.removeAll()
            }
            wait(0.05)
            XCTAssertNil(bridge)
        }
    }

    func testChinesePunctuationIsCodeOutsideOfStrings() {
        func typed(_ character: String, _ source: String) -> String {
            let parts = source.components(separatedBy: "|")   // the cursor
            let units = Array(parts.joined().utf16)
            return scriptPunctuation(character, at: parts[0].utf16.count, in: units, scriptTokens(units)) ?? character
        }
        XCTAssertEqual(typed("」", "option = { a: 1 |"), "}")
        XCTAssertEqual(typed("，", "a: 'x'|"), ",")
        XCTAssertEqual(typed("，", "a: '|'"), "，")
        XCTAssertEqual(typed("，", "a: '你好|"), "，")
        XCTAssertEqual(typed("，", "a: '你好|\n b: 1"), "，")
        XCTAssertEqual(typed("’", "a: '你好|"), "'")
        XCTAssertEqual(typed("。", "// 说明|"), "。")
        XCTAssertEqual(typed("；", "/* 说明 */|"), ";")
        XCTAssertEqual(typed("好", "a: |"), "好")
    }

    // MARK: ExampleSource

    private func source(_ script: String) -> ExampleSource {
        return ExampleSource(EChartsDemo(name: "test", category: "", summary: "", webOptionJS: script, option: [:]))
    }

    func testBigDataIsFoldedAndComesBack() throws {
        let numbers = (0..<900).map(String.init).joined(separator: ",")
        let source = source("""
        // data: [1, 2]
        var twice = function (x) { return x * 2; };
        option = { title: { text: 'big' }, series: [{ type: 'pie', data: [\(numbers)].map(twice) }] };
        """)
        XCTAssertEqual(source.folds.map(\.name), ["$data1"])
        XCTAssertTrue(source.text.contains("data: $data1 /* 已折叠：900 项"), source.text)
        XCTAssertTrue(source.text.contains("// data: [1, 2]"))

        let chart = chart()
        try script.run(source.text, folds: source.folds, chart: chart, isStatic: true)
        XCTAssertEqual((try series(chart)["data"] as? [Double])?.last, 1798)
        XCTAssertTrue(source.standalone(source.text).hasPrefix("var $data1 = [0,1,2,"))
    }

    func testShortSourceIsNotChanged() {
        let script = "var re = /[\"']/g; // it's\noption = { a: `${1}`, b: 'x' };\n"
        XCTAssertEqual(source(script).text, script)
        XCTAssertTrue(source(script).folds.isEmpty)
    }

    /// The option of a demo without a script, printed and read again.
    func testPrintedOptionIsTheSame() throws {
        let option: [String: Any] = [
            "title": ["text": "it's\n\\ \"中文\"", "show": true] as [String: Any],
            "series": [["type": "pie", "data": [1.0, 2.5, -3e-7, NSNull()] as [Any], "a-b": [:] as [String: Any]] as [String: Any]],
        ]
        let demo = EChartsDemo(name: "test", category: "", summary: "", option: option)
        let text = ExampleSource(demo).text
        let result = try series(run(text))
        XCTAssertEqual(try texts(run(text)).filter { $0.contains("it's") }, ["it's"])
        let data = try XCTUnwrap(result["data"] as? [Any])
        XCTAssertEqual(data.prefix(3).map { $0 as? Double }, [1, 2.5, -3e-7])
        XCTAssertTrue(data[3] is NSNull)
        XCTAssertNotNil(result["a-b"])
    }

    // MARK: The editors and the first page

    /// The colours after a number of edits are those of the whole source.
    func testHighlighterFindsWhatAnEditChanges() {
        let edits = [
            "option = { a: 'x', b: 12 };", "option = { a: 'xy', b: 12 };", "option = { a: 'xy, b: 12 };",
            "/* option = { a: 'xy, b: 12 };", "/* option */ = { a: 'xy', b: 12 };\n\n// 12",
            "/* option */ = { a: 'xy', b: 12 };\n\n// 12", "", "12",
        ]
        var highlighter = ScriptHighlighter()
        var colours: [ScriptToken.Kind?] = []
        var last: [UInt16] = []
        for text in edits {
            let units = Array(text.utf16)
            // What a text view does: the text outside of the edit keeps its colours.
            var start = 0, end = 0
            while start < min(last.count, units.count), last[start] == units[start] { start += 1 }
            while end < min(last.count, units.count) - start,
                  last[last.count - 1 - end] == units[units.count - 1 - end] { end += 1 }
            colours.replaceSubrange(
                start..<(last.count - end), with: Array(repeating: nil, count: units.count - end - start))
            last = units
            if let (range, tokens) = highlighter.update(units) {
                for index in range { colours[index] = nil }
                for token in tokens { for index in token.range { colours[index] = token.kind } }
            }
            var expected = [ScriptToken.Kind?](repeating: nil, count: units.count)
            for token in scriptTokens(units) { for index in token.range { expected[index] = token.kind } }
            // An edit in a gap between two tokens changes no token.
            XCTAssertEqual(colours, expected, text)
            XCTAssertEqual(highlighter.lineStarts.count, text.components(separatedBy: "\n").count)
            XCTAssertNil(highlighter.update(units), "nothing has changed")
        }
    }

    func testIndentationOfTheNextLine() {
        XCTAssertEqual(scriptIndentation(after: "option = {"), "  ")
        XCTAssertEqual(scriptIndentation(after: "    data: [ "), "      ")
        XCTAssertEqual(scriptIndentation(after: "    name: 'x',"), "    ")
        XCTAssertEqual(scriptIndentation(after: ""), "")
    }

    func testExamplesAreFoundByAllWords() {
        XCTAssertEqual(GallerySection.matching(" ").count, GallerySection.all.count)
        XCTAssertEqual(
            Set(GallerySection.all.flatMap(\.demos).map(\.name)), Set(EChartsDemoRegistry.everything.map(\.name)))
        for query in ["折线图 堆叠", "LINE stack", "line\u{2006}stack"] {
            let found = GallerySection.matching(query).flatMap(\.demos).map(\.name)
            XCTAssertTrue(found.contains("official-line-stack"), query)
            XCTAssertFalse(found.contains("official-line-simple"), query)
        }
        XCTAssertTrue(GallerySection.matching("no such example").isEmpty)
    }

    // MARK: The registry

    /// Options are built on first use, so a demo can not rely on the maps that another one registers.
    func testDemosDeclareTheirMaps() {
        for demo in EChartsDemoRegistry.portDemos {
            let parts = [demo.option["geo"], demo.option["series"]].flatMap { value -> [[String: Any]] in
                (value as? [[String: Any]]) ?? (value as? [String: Any]).map { [$0] } ?? []
            }
            for case let map as String in parts.map({ $0["map"] }) {
                XCTAssertNotNil(demo.mapRegistrations[map], "\(demo.name) uses the map \(map)")
            }
        }
    }
}
