// ExampleScript.swift — runs the source of an example against the native engine. Hand-written, not a translation.
//
// The source is the JavaScript of the official editor. JavaScriptCore evaluates it; `myChart` in its scope is an
// `EChartsView`, so the option that it sets, the actions that it dispatches and the timers that it starts drive the
// native chart. This is what makes an example editable in the app: a Swift option is compiled, a script is not.

import Foundation
import JavaScriptCore
import EChartsKit
import ZRenderKit

@MainActor
public final class ExampleScript {

    public enum LogLevel: String { case log, warn, error }

    public struct Failure: Error {
        public let message: String
        /// The line in the source, from 1.
        public let line: Int?

        public init(message: String, line: Int?) {
            self.message = message
            self.line = line
        }
    }

    /// `console.log` and the errors of callbacks and timers, which happen after `run` has returned.
    public var onLog: ((LogLevel, _ message: String, _ line: Int?) -> Void)?

    private let context: JSContext
    let bridge: ScriptBridge
    private var run: Run?
    /// A callback such as a formatter fails for each of its items, the page shows that once.
    private var reported: Set<String> = []

    /// The chart that a source runs against, and what the source has started for it.
    private final class Run {
        let chart: EChartsView
        var isApplied = false
        var isEnded = false
        var timers: [Int: Timer] = [:]
        var elements: [Int: Element] = [:]
        var overrides: [String: Any]
        /// What `appendData` has got since the chart was last drawn, by the index of the series.
        private var appended: [(series: Int, data: ContiguousArray<Any>)] = []

        init(_ chart: EChartsView, _ overrides: [String: Any]) {
            self.chart = chart
            self.overrides = overrides
        }

        /// Each `appendData` of the engine draws the whole chart, but a script may add its data in many parts.
        func append(_ data: some Sequence, to series: Int) {
            if appended.last?.series != series { appended.append((series, [])) }
            for item in data { appended[appended.count - 1].data.append(item) }
        }

        /// Before the script asks the chart for anything else, and when it is done.
        func flushAppended() {
            let parts = appended
            appended = []
            for part in parts { chart.ec.appendData(seriesIndex: part.series, data: Array(part.data)) }
            if !parts.isEmpty { chart.syncAfterAction() }
        }

        func end() {
            isEnded = true
            timers.values.forEach { $0.invalidate() }
            timers.removeAll()
        }
    }
    private var nextID = 1

    /// nil if echarts.js, whose helpers the examples use, can not be read.
    public init?() {
        guard let echarts = try? String(contentsOf: Upstream.echartsDistJS, encoding: .utf8),
              let context = JSContext() else { return nil }
        self.context = context
        self.bridge = ScriptBridge(context)
        // Not exported, see `preprocess` in the prelude.
        let registration = "registerPreprocessor(globalBackwardCompat);"
        context.evaluateScript(
            echarts.replacingOccurrences(
                of: registration, with: registration + " exports.__backwardCompat = globalBackwardCompat;"),
            withSourceURL: URL(string: "echarts.js"))
        let prelude = context.evaluateScript(scriptPreludeJS, withSourceURL: URL(string: "prelude.js"))!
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
        bridge.onWarning = { [weak self] message in
            MainActor.assumeIsolated { self?.logOnce(.warn, message, nil) }
        }
    }

    deinit { bridge.close() }

    /// Runs `source` against `chart`, which is new. What the last run has started is stopped if this one succeeds;
    /// if it fails, the last one keeps running.
    ///
    /// - Parameters:
    ///   - folds: what the source calls `$data1` and so on, see `ExampleSource`.
    ///   - maps: the maps that the page registers for the example, see `EChartsDemo.mapRegistrations`.
    ///   - overrides: put over every option the source sets, such as `aria`.
    ///   - isStatic: for a picture: no animation, and an example that moves by a timer shows its first state.
    public func run(
        _ source: String, folds: [ExampleSource.Fold] = [], chart: EChartsView, maps: [String: Any] = [:],
        overrides: [String: Any] = [:], isStatic: Bool = false
    ) throws {
        for (name, map) in maps { registerScriptMap(name, map, nil) }

        let previous = run
        let current = Run(chart, isStatic ? overrides.merging(["animation": false]) { $1 } : overrides)
        run = current
        reported.removeAll()
        do {
            // Each time, because an example may change its data.
            for fold in folds where source.contains(fold.name) {
                _ = try evaluate("this.\(fold.name) = \(fold.script)", "data.js")
            }
            try runMain(source, isStatic)
            previous?.end()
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

    private func runMain(_ source: String, _ isStatic: Bool) throws {
        // On the first line of the source, so that the line numbers of errors are those of the source.
        let function = try evaluate(
            "(function (myChart, app) { var option; " + source + "\n; return option; })", "example.js")
        let main = context.objectForKeyedSubscript("__run").jsValueRef!
        let ctx = bridge.ctx
        var arguments = [function, JSValueMakeBoolean(ctx, isStatic)]
        var exception: JSValueRef?
        bridge.clock.restart()
        bridge.scope {
            _ = JSObjectCallAsFunction(ctx, JSValueToObject(ctx, main, nil), nil, 2, &arguments, &exception)
        }
        if let exception { throw failure(exception) }
        run?.flushAppended()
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
        func method(
            readsChart: Bool = true, _ body: @escaping @MainActor (ExampleScript, Run, [JSValueRef?]) throws -> Any?
        ) -> JSObjectRef {
            return bridge.nativeFunction { [weak self] arguments in
                try MainActor.assumeIsolated {
                    guard let self, let run = self.run, !run.isEnded else { return nil }
                    if readsChart { run.flushAppended() }
                    return try body(self, run, arguments + [JSValueRef?](repeating: nil, count: 4))
                }
            }
        }

        var fields: [(String, Any?)] = [
            ("log", method(readsChart: false) { script, _, a in
                script.onLog?(LogLevel(rawValue: bridge.string(a[0])) ?? .log, bridge.string(a[1]), nil)
                return nil
            }),
            ("atob", bridge.nativeFunction { a in
                guard let data = Data(base64Encoded: bridge.string(a.first ?? nil), options: .ignoreUnknownCharacters)
                else { throw ScriptError("atob: 不是合法的 base64") }
                return String(decoding: data.map { UInt16($0) }, as: UTF16.self)
            }),
            ("measureText", bridge.nativeFunction { a in
                let font = a.count > 1 && !bridge.isNullish(a[1]) ? bridge.string(a[1]) : nil
                return platformApi.measureText(bridge.string(a.first ?? nil), font).width
            }),

            // Timers
            ("setTimer", method(readsChart: false) { script, run, a in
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
            ("getWidth", method { _, run, _ in run.chart.getWidth() }),
            ("getHeight", method { _, run, _ in run.chart.getHeight() }),
            ("setOption", method { _, run, a in
                guard let option = bridge.swift(a[0], at: ScriptPath("")) as? [String: Any] else {
                    throw ScriptError("setOption 的参数不是对象")
                }
                run.isApplied = true
                run.chart.setOption(applying(run.overrides, to: option), notMerge: bridge.bool(a[1]))
                return nil
            }),
            ("getOption", method { _, run, _ in run.chart.getOption() }),
            ("clear", method { _, run, _ in
                run.chart.ec.clear()
                run.chart.syncAfterAction()
                return nil
            }),
            ("dispatchAction", method { _, run, a in
                guard var fields = bridge.swift(a[0]) as? [String: Any],
                      let type = fields.removeValue(forKey: "type") as? String else {
                    throw ScriptError("dispatchAction 的参数没有 type")
                }
                var payload = Payload(type: type)
                payload.escapeConnect = fields.removeValue(forKey: "escapeConnect") as? Bool
                payload.batch = (fields.removeValue(forKey: "batch") as? [Any])?.map { item in
                    var payloadItem = PayloadItem()
                    payloadItem.other = item as? [String: Any] ?? [:]
                    return payloadItem
                }
                payload.other = fields
                run.chart.dispatchAction(payload)
                return nil
            }),
            ("on", method { script, run, a in
                guard let handler = bridge.function(a[2]) else { return nil }
                let query = bridge.isNullish(a[1]) ? nil : bridge.swift(a[1])
                run.chart.on(bridge.string(a[0]), query) { [weak run] params in
                    MainActor.assumeIsolated {
                        guard let run, !run.isEnded else { return }
                        bridge.scope { _ = handler.call([bridge.js(event: params)]) }
                        run.flushAppended()
                    }
                }
                return nil
            }),
            ("off", method { _, run, a in
                run.chart.off(bridge.isNullish(a[0]) ? nil : bridge.string(a[0]))
                return nil
            }),
            ("convertToPixel", method { _, run, a in
                run.chart.ec.convertToPixel(bridge.swift(a[0]) ?? [:] as [String: Any], bridge.swift(a[1]) ?? NSNull())
            }),
            ("convertFromPixel", method { _, run, a in
                run.chart.ec.convertFromPixel(
                    bridge.swift(a[0]) ?? [:] as [String: Any], bridge.swift(a[1]) as? [Double] ?? [])
            }),
            ("containPixel", method { _, run, a in
                run.chart.ec.containPixel(
                    bridge.swift(a[0]) ?? [:] as [String: Any], bridge.swift(a[1]) as? [Double] ?? [])
            }),
            ("appendData", method(readsChart: false) { _, run, a in
                let params = bridge.swift(a[0]) as? [String: Any]
                let series = Int(exactly: params?["seriesIndex"] as? Double ?? 0) ?? -1
                if let data = params?["data"] as? ContiguousArray<Double> { run.append(data, to: series) }
                else if let data = params?["data"] as? [Any] { run.append(data, to: series) }
                else { throw ScriptError("appendData 需要 { seriesIndex, data }") }
                return nil
            }),
        ]

        // zrender
        fields += [
            ("zrOn", method { _, run, a in
                guard let handler = bridge.function(a[1]) else { return nil }
                _ = run.chart.getZr().on(bridge.string(a[0]), { [weak run] _, arguments in
                    guard let run, !run.isEnded else { return nil }
                    bridge.scope {
                        let event = (arguments.first ?? nil) as? ElementEvent
                        _ = handler.call([event.map { bridge.js(elementEvent: $0) }])
                    }
                    run.flushAppended()
                    return nil
                })
                return nil
            }),
            ("zrOff", method { _, run, a in
                run.chart.getZr().off(bridge.isNullish(a[0]) ? nil : bridge.string(a[0]))
                return nil
            }),
            ("configLayer", method { _, run, a in
                run.chart.getZr().configLayer(bridge.number(a[0]), bridge.swift(a[1]))
                return nil
            }),
            ("addElement", method { script, run, a in
                let type = bridge.string(a[0])
                let element: Element
                switch type {
                case "text": element = ZRText()
                case "image": element = ZRImage()
                default:
                    guard let make = getShapeClass(type) else { throw ScriptError("不支持添加 \(type) 元素") }
                    element = make(nil)
                }
                let id = script.makeID()
                run.elements[id] = element
                run.chart.getZr().add(element)
                return id
            }),
            ("syncElement", method { _, run, a in
                if let element = run.elements[bridge.index(a[0])],
                   let state = bridge.swift(a[1]) as? [String: Any] { _ = element.attr(state) }
                return nil
            }),
            ("removeElement", method { _, run, a in
                if let element = run.elements.removeValue(forKey: bridge.index(a[0])) {
                    run.chart.getZr().remove(element)
                }
                return nil
            }),
        ]

        // echarts.*
        fields += [
            ("registerMap", bridge.nativeFunction { a in
                guard a.count > 1, let map = bridge.swift(a[1]) else { throw ScriptError("registerMap 缺少地图数据") }
                registerScriptMap(bridge.string(a[0]), map, a.count > 2 ? bridge.swift(a[2]) : nil)
                return nil
            }),
            ("registerTheme", bridge.nativeFunction { a in
                if a.count > 1, let theme = bridge.swift(a[1]) as? [String: Any] {
                    echarts.registerTheme(bridge.string(a[0]), theme)
                }
                return nil
            }),
            ("registerTransform", bridge.nativeFunction { a in try bridge.registerTransform(a.first ?? nil); return nil }),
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
                run.flushAppended()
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

/// `overrides` over the option, and over the parts of a timeline option.
private func applying(_ overrides: [String: Any], to option: [String: Any]) -> [String: Any] {
    if overrides.isEmpty { return option }
    var result = option.merging(overrides) { $1 }
    if let base = result["baseOption"] as? [String: Any] { result["baseOption"] = applying(overrides, to: base) }
    if overrides["animation"] as? Bool == false {
        // A series may have its own `animation`.
        if let series = result["series"] as? [Any] {
            result["series"] = series.map { item -> Any in
                guard var item = item as? [String: Any] else { return item }
                item["animation"] = false
                return item
            }
        }
        else if var series = result["series"] as? [String: Any] {
            series["animation"] = false
            result["series"] = series
        }
    }
    return result
}

/// `echarts.registerMap`. The engine takes the special areas as structs, a script has them as an object.
private func registerScriptMap(_ name: String, _ map: Any, _ specialAreas: Any?) {
    let bag = map as? [String: Any]
    let areas = (specialAreas ?? bag?["specialAreas"]) as? [String: Any]
    let converted = areas?.compactMapValues { value -> GeoSpecialArea? in
        guard let area = value as? [String: Any] else { return nil }
        func number(_ key: String) -> Double? { (area[key] as? NSNumber)?.doubleValue }
        return GeoSpecialArea(
            left: number("left") ?? 0, top: number("top") ?? 0, width: number("width"), height: number("height"))
    }
    ECharts.registerMap(name, bag?["geoJSON"] ?? bag?["geoJson"] ?? map, converted)
}

extension ScriptBridge {

    /// `echarts.registerTransform`: a transform of the script, for the datasets of the native engine.
    func registerTransform(_ ref: JSValueRef?) throws {
        guard let ref, let object = JSValueToObject(ctx, ref, nil), let type = stringProperty(object, "type"),
              let function = function(property(object, "transform")) else {
            throw ScriptError("registerTransform 需要 { type, transform }")
        }
        try registerExternalTransform(ExternalDataTransform(type: type) { params in
            try self.scope {
                let result = function.call([self.object([
                    ("upstream", self.js(source: params.upstream)),
                    ("upstreamList", self.list(params.upstreamList.map { self.js(source: $0) })),
                    ("config", params.config),
                ])])
                let items = self.swift(result)
                func item(_ value: Any) throws -> ExternalDataTransformResultItem {
                    guard let value = value as? [String: Any], let data = value["data"] else {
                        throw ScriptError("数据转换 \(type) 没有返回 data")
                    }
                    return ExternalDataTransformResultItem(data: data, dimensions: value["dimensions"] as? [Any])
                }
                if let items = items as? [Any] { return try items.map(item) }
                return try item(items ?? NSNull())
            }
        })
    }

    private func list(_ items: [JSObjectRef]) -> JSObjectRef {
        let array = JSObjectMakeArray(ctx, 0, nil, nil)!
        hold(array)
        for (index, item) in items.enumerated() { JSObjectSetPropertyAtIndex(ctx, array, UInt32(index), item, nil) }
        return array
    }

    private func js(source: ExternalSource) -> JSObjectRef {
        func js(_ info: ExternalDimensionDefinition) -> [String: Any] {
            var fields: [String: Any] = ["index": info.index]
            fields["name"] = info.name
            fields["displayName"] = info.displayName
            fields["type"] = info.type.map { "\($0)" }
            return fields
        }
        return object([
            ("sourceFormat", source.sourceFormat),
            ("cloneRawData", nativeFunction { _ in try source.cloneRawData() }),
            ("getDimensionInfo", nativeFunction { [unowned self] a in source.getDimensionInfo(self.swift(a.first ?? nil)).map(js) }),
            ("cloneAllDimensionInfo", nativeFunction { _ in source.cloneAllDimensionInfo().map(js) }),
            ("count", nativeFunction { _ in source.count() }),
            ("retrieveValue", nativeFunction { [unowned self] a in
                guard a.count > 1 else { return nil }
                return source.retrieveValue(self.number(a[0]), self.number(a[1]))
            }),
            ("retrieveValueFromItem", nativeFunction { [unowned self] a in
                guard a.count > 1 else { return nil }
                return source.retrieveValueFromItem(self.swift(a[0]), self.number(a[1]))
            }),
        ])
    }
}
