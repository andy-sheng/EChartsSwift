// ExampleScript.swift — runs the source of an example against a chart of the Rust core. Hand-written.
//
// The source is the JavaScript of the official editor. JavaScriptCore evaluates it; `myChart` in its scope is an
// `EChartsChart`, so the option that it sets, the actions that it dispatches and the timers that it starts drive the
// native chart. This is what makes an example editable in the app: a Swift option is compiled, a script is not.

import ECharts
import Foundation
import JavaScriptCore

@MainActor
public final class ExampleScript {

    /// `alert` is for whoever looks at the chart.
    public enum LogLevel: String { case log, warn, error, alert }

    public struct Failure: Error {
        public let message: String
        /// The line in the source, from 1.
        public let line: Int?

        public init(message: String, line: Int?) {
            self.message = message
            self.line = line
        }
    }

    /// `console.log`, the errors of callbacks and timers, which happen after `run` has returned, and what the chart says.
    public var onLog: ((LogLevel, _ message: String, _ line: Int?) -> Void)?

    /// The source has set its first option. Some do it in a callback, after `run` has returned.
    public var onFirstOption: (() -> Void)?

    private let context: JSContext
    let bridge: ScriptBridge
    private var run: Run?
    /// A callback such as a formatter fails for each of its items, the page shows that once.
    private var reported: Set<String> = []

    /// The chart that a source runs against, and what the source has started for it.
    private final class Run {
        let chart: EChartsChart
        var isApplied = false
        var isEnded = false
        var timers: [Int: Timer] = [:]

        init(_ chart: EChartsChart) { self.chart = chart }

        func end() {
            isEnded = true
            timers.values.forEach { $0.invalidate() }
            timers.removeAll()
        }
    }
    private var nextID = 1

    /// nil if echarts.js, whose helpers the examples use, can not be read.
    public init?() {
        guard let echarts = try? String(contentsOf: GalleryFiles.echarts, encoding: .utf8),
              let script = try? String(contentsOf: GalleryFiles.gallery("prelude.js"), encoding: .utf8),
              let context = JSContext() else { return nil }
        self.context = context
        self.bridge = ScriptBridge(context)
        context.evaluateScript(echarts, withSourceURL: URL(string: "echarts.js"))
        let prelude = context.evaluateScript(script, withSourceURL: URL(string: "prelude.js"))!
        bridge.scope {
            _ = bridge.function(prelude.jsValueRef)?.call([context.globalObject.jsValueRef, makeNative()])
        }
        bridge.didLoadPrelude()
        bridge.onException = { [weak self] message, line in
            MainActor.assumeIsolated {
                guard let self else { return }
                guard self.bridge.clock.isOver else { return self.logOnce(.error, message, line) }
                // A timer would do it again.
                self.run?.end()
                self.logOnce(.error, ExampleScript.timeout, nil)
            }
        }
    }

    deinit { bridge.close() }

    /// Runs `source` against `chart`, which is new. What the last run has started is stopped if this one succeeds;
    /// if it fails, the last one keeps running.
    ///
    /// - Parameters:
    ///   - folds: what the source calls `$data1` and so on, see `ExampleSource`.
    ///   - overrides: put over every option the source sets, such as `aria`. They are values of JSON.
    ///   - isStatic: for a picture: no animation, and the same random numbers each time.
    /// - Returns: whether the source has set an option. Some do it later, in a callback.
    @discardableResult
    public func run(
        _ source: String, folds: [ExampleSource.Fold] = [], chart: EChartsChart, overrides: [String: Any] = [:],
        isStatic: Bool = false
    ) throws -> Bool {
        let previous = run
        let current = Run(chart)
        run = current
        reported.removeAll()
        // The chart says there what is wrong with an option.
        EChartsPlatform.log = { [weak self] message in
            MainActor.assumeIsolated {
                self?.logOnce(message.contains("panicked") ? .error : .warn, message, nil) ?? print(message)
            }
        }
        do {
            // Each time, because an example may change its data.
            for fold in folds where source.contains(fold.name) {
                _ = try evaluate("this.\(fold.name) = \(fold.script)", "data.js")
            }
            try runMain(source, isStatic, overrides)
            previous?.end()
            return current.isApplied
        }
        catch {
            current.end()
            run = previous
            throw error
        }
    }

    /// Stops the timers. Call it before the chart is disposed.
    public func stop() {
        run?.end()
        run = nil
    }

    /// Tells the example that the chart has got another size: `window.onresize`.
    public func chartDidResize() {
        guard run != nil else { return }
        _ = bridge.function(context.objectForKeyedSubscript("__resized").jsValueRef)?.call([])
    }

    /// The colour of a chart or of a style, as numbers up to 1.
    public func color(_ css: String) -> CGColor? {
        return bridge.parseColor(css).map {
            CGColor(srgbRed: $0[0] / 255, green: $0[1] / 255, blue: $0[2] / 255, alpha: $0[3])
        }
    }

    private func runMain(_ source: String, _ isStatic: Bool, _ overrides: [String: Any]) throws {
        // On the first line of the source, so that the line numbers of errors are those of the source.
        let function = try evaluate(
            "(function (myChart, app) { var option; " + source + "\n; return option; })", "example.js")
        let main = context.objectForKeyedSubscript("__run").jsValueRef!
        let ctx = bridge.ctx
        var arguments = [function, JSValueMakeBoolean(ctx, isStatic), bridge.js(overrides)]
        var exception: JSValueRef?
        bridge.clock.restart()
        bridge.scope {
            _ = JSObjectCallAsFunction(ctx, JSValueToObject(ctx, main, nil), nil, 3, &arguments, &exception)
        }
        if let exception { throw failure(exception) }
    }

    private func evaluate(_ source: String, _ name: String) throws -> JSValueRef? {
        let script = Array(source.utf16).withUnsafeBufferPointer {
            JSStringCreateWithCharacters($0.baseAddress, $0.count)
        }
        let url = JSStringCreateWithUTF8CString(name)
        defer { JSStringRelease(script); JSStringRelease(url) }
        var exception: JSValueRef?
        bridge.clock.restart()
        let result = JSEvaluateScript(bridge.ctx, script, nil, url, 1, &exception)
        if let exception { throw failure(exception) }
        return result
    }

    private static let timeout = "运行超过 \(Int(ScriptClock.limit)) 秒，已停止。是不是有死循环？"

    private func failure(_ exception: JSValueRef) -> Failure {
        if bridge.clock.isOver {
            return Failure(message: ExampleScript.timeout, line: nil)
        }
        let (message, line) = bridge.describe(exception)
        return Failure(message: message, line: line)
    }

    private func logOnce(_ level: LogLevel, _ message: String, _ line: Int?) {
        if reported.insert("\(line ?? 0) \(message)").inserted { onLog?(level, message, line) }
    }

    // MARK: The functions behind the prelude

    private func makeNative() -> JSObjectRef {
        // The context keeps these functions, and the bridge keeps the context.
        unowned let bridge = bridge
        /// A function of the running example. The arguments are padded, so that each may be left out.
        func method(_ body: @escaping @MainActor (ExampleScript, Run, [JSValueRef?]) throws -> Any?) -> JSObjectRef {
            return bridge.nativeFunction { [weak self] arguments in
                try MainActor.assumeIsolated {
                    guard let self, let run = self.run, !run.isEnded else { return nil }
                    return try body(self, run, arguments + [JSValueRef?](repeating: nil, count: 4))
                }
            }
        }
        /// A handler of the example for the events of the chart
        func handler(_ ref: JSValueRef?, _ run: Run) -> (([String: Any]) -> Void)? {
            return bridge.function(ref).map { function in
                { [weak run] event in
                    MainActor.assumeIsolated {
                        guard let run, !run.isEnded else { return }
                        _ = function.call([event])
                    }
                }
            }
        }

        var fields: [(String, Any?)] = [
            ("log", method { script, _, a in
                script.onLog?(LogLevel(rawValue: bridge.string(a[0])) ?? .log, bridge.string(a[1]), nil)
                return nil
            }),
            ("atob", bridge.nativeFunction { a in
                guard let data = Data(base64Encoded: bridge.string(a.first ?? nil), options: .ignoreUnknownCharacters)
                else { throw ScriptError("atob: 不是合法的 base64") }
                return String(decoding: data.map { UInt16($0) }, as: UTF16.self)
            }),
            ("measureText", bridge.nativeFunction { a in
                let font = a.count > 1 && !bridge.isNullish(a[1]) ? bridge.string(a[1]) : "12px sans-serif"
                return EChartsPlatform.measureText(bridge.string(a.first ?? nil), font: font)
            }),

            // Timers
            ("setTimer", method { script, run, a in
                guard let function = bridge.function(a[0]) else { return nil }
                return script.schedule(function, bridge.number(a[1]) / 1000, bridge.bool(a[2]), run)
            }),
            ("clearTimer", method { _, run, a in
                run.timers.removeValue(forKey: bridge.index(a[0]))?.invalidate()
                return nil
            }),
        ]

        // The chart
        fields += [
            ("isApplied", method { _, run, _ in run.isApplied }),
            ("getWidth", method { _, run, _ in run.chart.width }),
            ("getHeight", method { _, run, _ in run.chart.height }),
            ("getDevicePixelRatio", method { _, run, _ in run.chart.devicePixelRatio }),
            ("setOption", method { script, run, a in
                guard let option = bridge.dictionary(a[0]) else { throw ScriptError("setOption 的参数不是对象") }
                let opts = bridge.dictionary(a[1]) ?? [:]
                func flag(_ name: String) -> Bool { opts[name] as? Bool ?? false }
                let types = opts["replaceMerge"]
                let isFirst = !run.isApplied
                run.isApplied = true
                run.chart.setOption(
                    option, notMerge: flag("notMerge"), lazyUpdate: flag("lazyUpdate"), silent: flag("silent"),
                    replaceMerge: (types as? String).map { [$0] } ?? (types as? [Any])?.compactMap { $0 as? String } ?? [])
                if isFirst { script.onFirstOption?() }
                return nil
            }),
            ("getOption", method { _, run, _ in run.chart.option }),
            ("clear", method { _, run, _ in run.chart.clear(); return nil }),
            ("showLoading", method { _, run, a in
                run.chart.showLoading(bridge.string(a[0]), bridge.dictionary(a[1]))
                return nil
            }),
            ("hideLoading", method { _, run, _ in run.chart.hideLoading(); return nil }),
            ("dispatchAction", method { _, run, a in
                guard let payload = bridge.dictionary(a[0]), payload["type"] is String else {
                    throw ScriptError("dispatchAction 的参数没有 type")
                }
                run.chart.dispatchAction(payload)
                return nil
            }),
            ("on", method { _, run, a in
                guard let handler = handler(a[2], run) else { return nil }
                run.chart.on(bridge.string(a[0]), query: bridge.isNullish(a[1]) ? nil : bridge.swift(a[1]), handler)
                return nil
            }),
            ("off", method { _, run, a in
                run.chart.off(bridge.isNullish(a[0]) ? nil : bridge.string(a[0]))
                return nil
            }),
            ("convertToPixel", method { _, run, a in
                run.chart.convertToPixel(
                    finder: bridge.swift(a[0]) ?? NSNull(), value: bridge.swift(a[1]) ?? NSNull(), opt: bridge.swift(a[2]))
            }),
            ("convertToLayout", method { _, run, a in
                run.chart.convertToLayout(
                    finder: bridge.swift(a[0]) ?? NSNull(), value: bridge.swift(a[1]) ?? NSNull(), opt: bridge.swift(a[2]))
            }),
            ("convertFromPixel", method { _, run, a in
                run.chart.convertFromPixel(
                    finder: bridge.swift(a[0]) ?? NSNull(), value: bridge.swift(a[1]) ?? NSNull(), opt: bridge.swift(a[2]))
            }),
            ("containPixel", method { _, run, a in
                guard let point = bridge.swift(a[1]) as? [Any], point.count > 1 else { return false }
                return run.chart.containPixel(
                    finder: bridge.swift(a[0]) ?? NSNull(), x: point[0] as? Double ?? .nan, y: point[1] as? Double ?? .nan)
            }),
            ("appendData", method { _, run, a in
                guard let params = bridge.dictionary(a[0]), let data = params["data"],
                      let series = Int(exactly: params["seriesIndex"] as? Double ?? 0), series >= 0 else {
                    throw ScriptError("appendData 需要 { seriesIndex, data }")
                }
                if let numbers = data as? EChartsTypedArray {
                    run.chart.appendData(seriesIndex: series, numbers: numbers.numbers)
                }
                else { run.chart.appendData(seriesIndex: series, data: data) }
                return nil
            }),
        ]

        // zrender
        fields += [
            ("zrOn", method { _, run, a in
                if let handler = handler(a[1], run) { run.chart.zr.on(bridge.string(a[0]), handler) }
                return nil
            }),
            ("zrOff", method { _, run, a in
                run.chart.zr.off(bridge.isNullish(a[0]) ? nil : bridge.string(a[0]))
                return nil
            }),
        ]

        // echarts.*
        fields += [
            ("registerMap", bridge.nativeFunction { a in
                guard a.count > 1, let map = bridge.dictionary(a[1]) else { throw ScriptError("registerMap 缺少地图数据") }
                EChartsChart.registerMap(bridge.string(a[0]), map)
                return nil
            }),
            ("registerTheme", bridge.nativeFunction { a in
                if a.count > 1, let theme = bridge.dictionary(a[1]) {
                    EChartsChart.registerTheme(bridge.string(a[0]), theme)
                }
                return nil
            }),
            ("registerTransform", bridge.nativeFunction { a in
                guard a.count > 1, let transform = bridge.function(a[1]) else {
                    throw ScriptError("registerTransform 需要 { type, transform }")
                }
                EChartsChart.registerTransform(bridge.string(a[0])) { transform.callValue([$0]) }
                return nil
            }),
        ]
        return bridge.object(fields)
    }

    private func makeID() -> Int {
        nextID += 1
        return nextID
    }

    private func schedule(_ function: ScriptFunction, _ seconds: Double, _ repeats: Bool, _ run: Run) -> Int {
        let id = makeID()
        // A browser also limits how often a timer fires.
        let interval = Swift.max(seconds.isFinite ? seconds : 0, repeats ? 0.004 : 0)
        // Made, fired and released on the main thread.
        struct Job: @unchecked Sendable {
            weak var run: Run?
            let function: ScriptFunction
        }
        let job = Job(run: run, function: function)
        let timer = Timer(timeInterval: interval, repeats: repeats) { timer in
            let isRunning = MainActor.assumeIsolated {
                guard let run = job.run, !run.isEnded else { return false }
                if !repeats { run.timers[id] = nil }
                _ = job.function.call([])
                return true
            }
            if !isRunning { timer.invalidate() }
        }
        // Not only in the default mode: the timers of a page keep running while it is scrolled.
        RunLoop.main.add(timer, forMode: .common)
        run.timers[id] = timer
        return id
    }
}
