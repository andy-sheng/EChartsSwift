// The editor of the gallery: example sources in JavaScript, run against charts of the Rust core.

#if os(macOS)
import ECharts
@testable import GalleryCore
import XCTest

@MainActor
final class ExampleScriptTests: CoreTestCase {
    private var script: ExampleScript!
    private var charts: [EChartsChart] = []

    override func setUp() async throws {
        script = try XCTUnwrap(ExampleScript(), "run scripts/sync-upstream.sh")
    }

    override func tearDown() async throws {
        script?.stop()
        charts.forEach { $0.dispose() }
    }

    private func chart() throws -> EChartsChart {
        let chart = try XCTUnwrap(EChartsChart(width: 400, height: 300, scale: 1))
        charts.append(chart)
        return chart
    }

    @discardableResult
    private func run(_ source: String, isStatic: Bool = true) throws -> EChartsChart {
        let chart = try chart()
        try script.run(source, chart: chart, isStatic: isStatic)
        chart.frame()
        return chart
    }

    private func wait(_ seconds: Double) {
        RunLoop.main.run(until: Date(timeIntervalSinceNow: seconds))
    }

    private func series(_ chart: EChartsChart) throws -> [String: Any] {
        return try XCTUnwrap((chart.option?["series"] as? [Any])?.first as? [String: Any])
    }

    private func title(_ chart: EChartsChart) -> String? {
        return ((chart.option?["title"] as? [Any])?.first as? [String: Any])?["text"] as? String
    }

    /// What the source has written with `console.log`
    private func logged(_ source: String, isStatic: Bool = true) throws -> [String] {
        var lines: [String] = []
        script.onLog = { _, message, _ in lines.append(message) }
        try run(source, isStatic: isStatic)
        return lines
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
        let lines = try logged("""
        function log(text) { console.log(text); return text; }
        option = {
          xAxis: { type: 'category', data: ['a', 'b'], axisLabel: { formatter: function (v, i) { return log(v + '#' + i); } } },
          yAxis: { axisLabel: { formatter: '{value} kg' } },
          series: [{
            type: 'bar', data: [1, 2],
            label: { show: true, formatter: params => log(params.name + '=' + params.value.toFixed(1)) }
          }]
        };
        """)
        XCTAssertEqual(Set(lines), ["a#0", "b#1", "a=1.0", "b=2.0"])
    }

    func testRenderItemKeepsItsContextAndCallsItsApi() throws {
        let lines = try logged("""
        option = {
          xAxis: { type: 'category', data: ['a', 'b', 'c'] }, yAxis: {},
          series: [{ type: 'custom', data: [5, 6, 7], renderItem: function (params, api) {
            params.context.count = (params.context.count || 0) + 1;
            var point = api.coord([api.value(0), api.value(1)]);
            if (params.context.count === 3) { console.log(api.value(1), point.length, typeof api.style().fill); }
            return { type: 'circle', shape: { cx: point[0], cy: point[1], r: 5 }, style: { fill: 'red' } };
          } }]
        };
        """)
        XCTAssertEqual(lines, ["7 2 string"])
    }

    func testDuringChainsTheCallsOfItsApi() throws {
        let lines = try logged("""
        option = {
          xAxis: {}, yAxis: {},
          series: [{ type: 'custom', data: [1], renderItem: function () {
            return { type: 'rect', x: 100, shape: { width: 20, height: 20 }, enterFrom: { x: 0 }, during: function (api) {
              api.setTransform('y', 5).setShape('width', 30).setStyle('opacity', 0.5).setExtra('seen', 7);
              console.log(api.getTransform('y'), api.getShape('width'), api.getStyle('opacity'), api.getExtra('seen'));
            } };
          } }]
        };
        """, isStatic: false)
        XCTAssertEqual(Set(lines), ["5 30 0.5 7"])
    }

    func testAnOptionThatComesLater() throws {
        var count = 0
        script.onFirstOption = { count += 1 }
        let source = "function set() { myChart.setOption({ title: { text: 'later' } }); }"
        XCTAssertFalse(try script.run(source + "setTimeout(set, 10); setTimeout(set, 20);", chart: chart()))
        XCTAssertEqual(count, 0)
        wait(0.2)
        XCTAssertEqual(count, 1)
        XCTAssertTrue(try script.run(source + "set();", chart: chart()))
        XCTAssertEqual(count, 2)
    }

    func testMyChartAndTimers() throws {
        let chart = try run("""
        var n = 0;
        myChart.setOption({ title: { text: 'n0' }, series: [{ type: 'pie', data: [1] }] });
        setInterval(function () { n++; myChart.setOption({ title: { text: 'n' + n } }); }, 10);
        """)
        XCTAssertEqual(title(chart), "n0")
        wait(0.3)
        XCTAssertNotEqual(title(chart), "n0")
        script.stop()
        let last = title(chart)
        wait(0.1)
        XCTAssertEqual(title(chart), last, "stop() stops the timers")
    }

    func testEventsOfTheChartAndOfTheCanvas() throws {
        var lines: [String] = []
        script.onLog = { _, message, _ in lines.append(message) }
        let chart = try run("""
        myChart.on('click', 'series', function (params) { console.log('chart', params.name, params.event.offsetX); });
        myChart.getZr().on('click', function (event) { console.log('canvas', event.offsetX, !event.target); });
        option = { series: [{ type: 'pie', radius: '80%', data: [{ name: 'all', value: 1 }] }] };
        """)
        for (x, y) in [(200.0, 100.0), (2, 2)] {
            chart.mouseMoved(x: x, y: y)
            chart.mouseDown(x: x, y: y)
            chart.mouseUp(x: x, y: y)
        }
        // The chart comes last, whoever listened first: `zrEventfulCallAtLast` of ECharts.
        XCTAssertEqual(lines, ["canvas 200 false", "chart all 200", "canvas 2 true"])
    }

    /// The component `graphic` draws what an example adds to the canvas.
    func testAnElementOfTheExample() throws {
        let chart = try run("""
        option = { xAxis: {}, yAxis: {}, series: [] };
        var zr = myChart.getZr(), el;
        setTimeout(function () {
          el = new echarts.graphic.Rect({ shape: { x: 10, y: 20, width: 30, height: 40 }, style: { fill: 'red' }, z: 100 });
          zr.add(el);
          el.attr('position', [100, 0]);
        }, 0);
        setTimeout(function () { zr.remove(el); }, 100);
        """)
        func elements() -> [[String: Any]] {
            let graphic = (chart.option?["graphic"] as? [Any])?.first as? [String: Any]
            return graphic?["elements"] as? [[String: Any]] ?? []
        }
        wait(0.05)
        chart.frame()
        XCTAssertEqual(elements().count, 1)
        XCTAssertEqual(elements().first?["type"] as? String, "rect")
        XCTAssertEqual(elements().first?["x"] as? Double, 100)
        wait(0.1)
        chart.frame()
        XCTAssertEqual(elements().count, 0)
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
        XCTAssertEqual((item["data"] as? EChartsTypedArray)?.numbers, [1, 2, 3, 4])
        // The syntax of ECharts 3.
        XCTAssertEqual((item["itemStyle"] as? [String: Any])?["color"] as? String, "#123456")
    }

    /// As in `official-line-draggable`
    func testAnElementIsThisInItsHandlers() throws {
        var lines: [String] = []
        script.onLog = { _, message, _ in lines.append(message) }
        let chart = try run("""
        option = { graphic: { elements: [{ type: 'group', children: [{
          type: 'circle', x: 50, y: 60, shape: { r: 10 }, draggable: true,
          ondrag: function (event) { console.log(this.x, this.y, event.offsetX); }
        }] }] } };
        """)
        chart.frame()
        chart.mouseMoved(x: 52, y: 60)
        chart.mouseDown(x: 52, y: 60)
        chart.mouseMoved(x: 72, y: 90, which: 1)
        chart.mouseUp(x: 72, y: 90)
        XCTAssertEqual(lines.first, "70 90 72")
    }

    func testAlert() throws {
        var lines: [String] = []
        script.onLog = { level, message, _ in lines.append("\(level) \(message)") }
        try run("alert('Conflict!'); alert(1); option = {};")
        XCTAssertEqual(lines, ["alert Conflict!", "alert 1"])
    }

    /// What the button for patterns puts over the option of an example.
    func testOverrides() throws {
        let chart = try chart()
        try script.run(
            "option = { series: [{ type: 'pie', data: [1] }] };", chart: chart,
            overrides: ["aria": ["enabled": true, "decal": ["show": true]] as [String: Any]])
        let aria = try XCTUnwrap(chart.option?["aria"] as? [String: Any])
        XCTAssertEqual((aria["decal"] as? [String: Any])?["show"] as? Bool, true)
    }

    func testTypedArrays() throws {
        // The second one starts inside its buffer.
        for (array, expected) in [
            ("new Float64Array([1.5, 2, 3])", [1.5, 2, 3]), ("new Float32Array([9, 1, 2]).subarray(1)", [1, 2]),
            ("new Int16Array([-3, 4])", [-3, 4]), ("new Uint8Array([255, 0])", [255, 0]), ("new Float32Array()", []),
        ] as [(String, [Double])] {
            let item = try series(run(
                "option = { xAxis: {}, yAxis: {}, series: [{ type: 'scatter', dimensions: ['x', 'y'], data: \(array) }] };"))
            XCTAssertEqual((item["data"] as? EChartsTypedArray)?.numbers, expected, array)
        }
    }

    /// The columns of a dataset are the keys of its first row, in their order.
    func testTheKeysOfARowKeepTheirOrder() throws {
        let lines = try logged("""
        option = {
          dataset: { source: [{ z: 'a', m: 1, b: 7 }] }, xAxis: { type: 'category' }, yAxis: {},
          series: [{ type: 'bar', label: { show: true, formatter: function (p) {
            console.log(p.dimensionNames, p.encode); return '';
          } } }]
        };
        """)
        XCTAssertTrue(lines.first?.hasPrefix(#"["z","m","b"]"#) == true, "\(lines)")
    }

    func testAppendDataInParts() throws {
        let lines = try logged("""
        myChart.setOption({ xAxis: { max: 9 }, yAxis: { max: 9 }, series: [{
          type: 'scatter', data: [[1, 1]], symbolSize: function (value) { console.log(value[0]); return 5; }
        }] });
        myChart.appendData({ seriesIndex: 0, data: [[2, 2]] });
        myChart.appendData({ seriesIndex: 0, data: [[3, 3], [4, 4]] });
        """)
        XCTAssertEqual(lines, ["1", "2", "3", "4"])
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
        let before = title(chart)
        wait(0.2)
        XCTAssertNotEqual(title(chart), before)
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
            try run("clearTimeout(\(value)); myChart.setOption({});")
            XCTAssertThrowsError(try run("myChart.appendData({ seriesIndex: \(value), data: [1] });"))
        }
    }

    func testClosedPageIsFreed() throws {
        weak var bridge: ScriptBridge?
        try autoreleasepool {
            let page = try XCTUnwrap(ExampleScript())
            bridge = page.bridge
            let chart = try chart()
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
                let chart = try chart()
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

    func testBigDataIsFoldedAndComesBack() throws {
        let numbers = (0..<900).map(String.init).joined(separator: ",")
        let source = ExampleSource("""
        // data: [1, 2]
        var twice = function (x) { return x * 2; };
        option = { title: { text: 'big' }, series: [{ type: 'pie', data: [\(numbers)].map(twice) }] };
        """)
        XCTAssertEqual(source.folds.map(\.name), ["$data1"])
        XCTAssertTrue(source.text.contains("data: $data1 /* 已折叠：900 项"), source.text)
        XCTAssertTrue(source.text.contains("// data: [1, 2]"))

        let chart = try chart()
        try script.run(source.text, folds: source.folds, chart: chart, isStatic: true)
        XCTAssertEqual((try series(chart)["data"] as? [Double])?.last, 1798)
        XCTAssertTrue(source.standalone(source.text).hasPrefix("var $data1 = [0,1,2,"))
    }

    func testShortSourceIsNotChanged() {
        let script = "var re = /[\"']/g; // it's\noption = { a: `${1}`, b: 'x' };\n"
        XCTAssertEqual(ExampleSource(script).text, script)
        XCTAssertTrue(ExampleSource(script).folds.isEmpty)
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
        XCTAssertEqual(Set(GallerySection.all.flatMap(\.examples).map(\.name)), Set(GalleryExample.all.map(\.name)))
        XCTAssertGreaterThan(GalleryExample.all.count, 400)
        for query in ["折线图 堆叠", "LINE stack", "line\u{2006}stack"] {
            let found = GallerySection.matching(query).flatMap(\.examples).map(\.name)
            XCTAssertTrue(found.contains("official-line-stack"), query)
            XCTAssertFalse(found.contains("official-line-simple"), query)
        }
        XCTAssertTrue(GallerySection.matching("no such example").isEmpty)
    }

    /// The data of an example is in files, which its source names.
    func testASourceGetsItsFiles() throws {
        let example = try XCTUnwrap(GalleryExample.named("official-geo-svg-map"))
        let source = try example.readSource()
        XCTAssertFalse(source.contains("{{"))
        XCTAssertTrue(source.contains(#"<svg\n"#))
        XCTAssertEqual(example.titles.title, String(example.summary.components(separatedBy: " — ")[0]))
    }
}

#endif
