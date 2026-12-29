// ECharts — one chart of the Rust core. Hand-written, not a translation.
//
// The core lays out and paints; each painted frame arrives as a draw list, is replayed with
// `DrawListReader` on a `CGRenderer` bitmap, and leaves as a `CGImage`. `EChartsView` shows the images;
// a headless chart (tests, snapshots) just reads them. Everything runs on the thread that created the
// chart, normally the main thread.

import Foundation

#if canImport(QuartzCore)
import CECharts
import CoreGraphics
import EChartsApple
import RenderCore

/// A chart of the Rust core. Options are ordinary dictionaries; functions inside them are
/// `EChartsFunction` closures. See `EChartsView` for the view that shows one.
public final class EChartsChart {

    private(set) var chart: OpaquePointer?

    private let reader = makeReader()

    /// The picture of the chart after each painted frame.
    public var onImage: ((CGImage) -> Void)?

    /// The chart starts (`true`) or stops (`false`) animating: drive `frame()` once per display frame
    /// while it is on. `EChartsView` connects its display link here. A new chart may want frames already; then this is
    /// called at once.
    public var onWantsFrames: ((Bool) -> Void)? {
        didSet { if wantsFrames { onWantsFrames?(true) } }
    }

    /// Shows a CSS cursor name like `"pointer"`. Only mouse platforms need it.
    public var onCursor: ((String) -> Void)?

    /// Where the left upper corner of the chart is in its window, in points and y down. An image of connected charts has
    /// them at these places. `EChartsView` knows it.
    public var place: (() -> CGPoint)?

    /// The user wants a file from `saveAsImage` of the toolbox. `EChartsView` offers it with the share sheet of iOS or the
    /// save panel of macOS; set another function to do something else.
    public var onSaveAsImage: ((EChartsImageFile) -> Void)?

    /// The user wants to see the data from `dataView` of the toolbox. `EChartsView` shows a sheet. Set another function,
    /// and `onHideDataView` with it, to show something else.
    public var onShowDataView: ((EChartsDataView) -> Void)?

    /// The data view has to go: one of its functions was called, the user has asked for another one, or the chart ends.
    public var onHideDataView: ((EChartsDataView) -> Void)?

    private var dataView: EChartsDataView?

    /// `true` while the core asks for frames.
    public private(set) var wantsFrames = false

    private struct Listener {
        let event: String
        let ofZRender: Bool
        let handler: ([String: Any]) -> Void
    }

    private var listeners: [Double: Listener] = [:]
    private var lastListenerId: Double = 0

    /// `theme` is a registered name or a dictionary. `locale` as well: `"EN"`, `"ZH"`, a name of
    /// `registerLocale`, or a dictionary with the texts that differ from the English ones.
    ///
    /// If the size is not known yet, it is 0 × 0: the chart lays its option out when `resize` gives it a size.
    public init?(width: Double, height: Double, scale: Double, theme: Any? = nil, locale: Any? = nil) {
        EChartsPlatform.install()
        var host = ech_chart_host(
            ctx: Unmanaged.passUnretained(self).toOpaque(),
            present: { ctx, words, count in
                guard let ctx, let words else { return }
                let this = Unmanaged<EChartsChart>.fromOpaque(ctx).takeUnretainedValue()
                this.present(ContiguousArray(UnsafeBufferPointer(start: words, count: count)))
            },
            wants_frames: { ctx, wanted in
                guard let ctx else { return }
                let this = Unmanaged<EChartsChart>.fromOpaque(ctx).takeUnretainedValue()
                this.wantsFrames = wanted
                this.onWantsFrames?(wanted)
            },
            set_cursor: { ctx, cursor in
                guard let ctx, let cursor else { return }
                let this = Unmanaged<EChartsChart>.fromOpaque(ctx).takeUnretainedValue()
                this.onCursor?(String(cString: cursor))
            },
            event: { ctx, id, _, params in
                guard let ctx else { return }
                let this = Unmanaged<EChartsChart>.fromOpaque(ctx).takeUnretainedValue()
                this.listeners[id]?.handler(ValueReader.read(params) as? [String: Any] ?? [:])
            },
            place: { ctx, at in
                guard let ctx, let at else { return }
                let place = Unmanaged<EChartsChart>.fromOpaque(ctx).takeUnretainedValue().place?() ?? .zero
                at[0] = Double(place.x)
                at[1] = Double(place.y)
            },
            save_as_image: { ctx, name, type, words, count in
                guard let ctx, let name, let type, let words else { return }
                let this = Unmanaged<EChartsChart>.fromOpaque(ctx).takeUnretainedValue()
                guard let save = this.onSaveAsImage,
                      let image = drawImage(UnsafeBufferPointer(start: words, count: count)) else { return }
                save(EChartsImageFile(
                    name: String(cString: name), type: .init(rawValue: String(cString: type)) ?? .png, image: image
                ))
            },
            show_data_view: { ctx, id, values in
                guard let ctx else { return }
                let this = Unmanaged<EChartsChart>.fromOpaque(ctx).takeUnretainedValue()
                let view = EChartsDataView(id: id, ValueReader.read(values) as? [String: Any] ?? [:])
                this.dataView = view
                this.onShowDataView?(view)
            },
            hide_data_view: { ctx, id in
                guard let ctx else { return }
                let this = Unmanaged<EChartsChart>.fromOpaque(ctx).takeUnretainedValue()
                guard let view = this.dataView, view.id == id else { return }
                this.dataView = nil
                this.onHideDataView?(view)
            }
        )
        chart = ValueWriter.with(theme) { theme in
            ValueWriter.with(locale) { ech_chart_create(&host, width, height, scale, theme, $0) }
        }
        if chart == nil { return nil }
    }

    deinit {
        dispose()
    }

    /// Destroys the chart. Idempotent; also called by `deinit`.
    public func dispose() {
        guard let chart else { return }
        self.chart = nil
        listeners = [:]
        // (The core releases the functions of its options.)
        ech_chart_destroy(chart)
    }

    public var isDisposed: Bool { chart == nil }

    // MARK: The option

    /// Sets the option. `replaceMerge` names main types whose unmatched components are removed.
    public func setOption(
        _ option: [String: Any], notMerge: Bool = false, lazyUpdate: Bool = false, silent: Bool = false,
        replaceMerge: [String] = []
    ) {
        ValueWriter.with(chart == nil ? nil : option) {
            set($0, notMerge: notMerge, lazyUpdate: lazyUpdate, silent: silent, replaceMerge: replaceMerge)
        }
    }

    /// Sets the option from JSON text.
    public func setOption(
        json: String, notMerge: Bool = false, lazyUpdate: Bool = false, silent: Bool = false,
        replaceMerge: [String] = []
    ) {
        withJSON(json) {
            set($0, notMerge: notMerge, lazyUpdate: lazyUpdate, silent: silent, replaceMerge: replaceMerge)
        }
    }

    private func set(
        _ option: ech_value, notMerge: Bool, lazyUpdate: Bool, silent: Bool, replaceMerge: [String]
    ) {
        var flags: UInt32 = 0
        if notMerge { flags |= UInt32(ECH_NOT_MERGE) }
        if lazyUpdate { flags |= UInt32(ECH_LAZY_UPDATE) }
        if silent { flags |= UInt32(ECH_SILENT) }
        ech_chart_set_option(chart, option, flags, replaceMerge.isEmpty ? nil : replaceMerge.joined(separator: ","))
    }

    /// More data for a series, while the chart shows or still paints the data before. Only the new data is painted,
    /// which ECharts supports for the series with progressive rendering; the extents of the axes stay as they are
    /// until the next update. `data` is a list of items, or a dictionary of columns for a dataset of columns.
    public func appendData(seriesIndex: Int, data: Any) {
        ValueWriter.with(chart == nil ? nil : data) { ech_chart_append_data(chart, UInt32(seriesIndex), $0) }
    }

    /// The same for a typed array: the values of the first item, then the ones of the second and so on, or the flat
    /// coordinates of a `lines` series. The data of the series in the option has to be an `EChartsTypedArray` as well,
    /// which can be empty, with the `dimensions` of the items next to it.
    public func appendData(seriesIndex: Int, numbers: [Double]) {
        ech_chart_append_numbers(chart, UInt32(seriesIndex), numbers, numbers.count)
    }

    /// The present option, which can be set again. A function in it is the one of the app.
    public var option: [String: Any]? {
        return ValueReader.read(ech_chart_get_option(chart)) as? [String: Any]
    }

    /// Removes all components and series.
    public func clear() {
        ech_chart_clear(chart)
    }

    /// The description of the chart for accessibility that the component `aria` of the option has made.
    public var ariaLabel: String? {
        return ValueReader.read(ech_chart_get_aria_label(chart)) as? String
    }

    // MARK: Size and frames

    /// The width of the chart in points
    public var width: Double { ech_chart_get_width(chart) }

    /// The height of the chart in points
    public var height: Double { ech_chart_get_height(chart) }

    /// The pixels per point
    public var devicePixelRatio: Double { ech_chart_get_device_pixel_ratio(chart) }

    /// `animation` has a `duration` and an `easing` like the ones of an option. Without it, the chart changes at once.
    public func resize(
        width: Double, height: Double, scale: Double, animation: [String: Any]? = nil, silent: Bool? = nil
    ) {
        var options: [String: Any] = [:]
        options["animation"] = animation
        options["silent"] = silent
        ValueWriter.with(options.isEmpty ? nil : options) { ech_chart_resize(chart, width, height, scale, $0) }
    }

    /// One frame of the display: advances the animations and paints what changed.
    public func frame() {
        ech_chart_frame(chart)
    }

    /// While hidden, the display link rests and animations run out invisibly.
    public func setVisible(_ visible: Bool) {
        ech_chart_set_visible(chart, visible)
    }

    private func present(_ frame: ContiguousArray<UInt32>) {
        do {
            try reader.load(frame)
            if let image = try reader.picture() {
                onImage?(image)
            }
        } catch {
            EChartsPlatform.log("A frame could not be drawn: \(error)")
        }
    }

    // MARK: Events and actions

    public func dispatchAction(_ payload: [String: Any], silent: Bool = false, flush: Bool = false) {
        ValueWriter.with(chart == nil ? nil : payload) { ech_chart_dispatch_action(chart, $0, silent, flush) }
    }

    /// Subscribes an event like `"click"`. `query` narrows it as upstream does: a string like
    /// `"series.line"` or a dictionary like `["seriesIndex": 1]`. Returns the id for `off`.
    ///
    /// The params of a mouse event have an `event` like those of `zr`.
    @discardableResult
    public func on(_ event: String, query: Any? = nil, _ handler: @escaping ([String: Any]) -> Void) -> Double {
        let id = listen(event, ofZRender: false, handler)
        ValueWriter.with(chart == nil ? nil : query) { ech_chart_on(chart, event, $0, id) }
        return id
    }

    /// Unsubscribes. Without an id, every handler of the event; without an event, every handler.
    public func off(_ event: String? = nil, id: Double? = nil) {
        ech_chart_off(chart, event, id ?? -1)
        forget(event, id: id, ofZRender: false)
    }

    private func listen(_ event: String, ofZRender: Bool, _ handler: @escaping ([String: Any]) -> Void) -> Double {
        lastListenerId += 1
        listeners[lastListenerId] = Listener(event: event, ofZRender: ofZRender, handler: handler)
        return lastListenerId
    }

    private func forget(_ event: String?, id: Double?, ofZRender: Bool) {
        listeners = listeners.filter { key, listener in
            listener.ofZRender != ofZRender || (event != nil && listener.event != event) || (id != nil && key != id)
        }
    }

    /// The events of the whole canvas, also where there is no element of a chart, like `getZr()` of ECharts.
    public struct ZRenderEvents {
        fileprivate let chart: EChartsChart

        /// Subscribes `"click"`, `"dblclick"`, `"mousedown"`, `"mousemove"`, `"mouseup"`, `"mousewheel"`, `"globalout"`,
        /// `"contextmenu"`, `"rendered"` and so on. The event has `offsetX`, `offsetY`, `which`, `wheelDelta`, the
        /// function `stop`, `target` and `topTarget` if there is an element at the point, and `event` with `shiftKey`,
        /// `ctrlKey` and `altKey`. Returns the id for `off`.
        @discardableResult
        public func on(_ event: String, _ handler: @escaping ([String: Any]) -> Void) -> Double {
            let id = chart.listen(event, ofZRender: true, handler)
            ech_chart_zr_on(chart.chart, event, id)
            return id
        }

        /// Unsubscribes. Without an id, every handler of the event; without an event, every handler.
        public func off(_ event: String? = nil, id: Double? = nil) {
            ech_chart_zr_off(chart.chart, event, id ?? -1)
            chart.forget(event, id: id, ofZRender: true)
        }
    }

    public var zr: ZRenderEvents { ZRenderEvents(chart: self) }

    /// The action that has the same effect as an event of `on`, for example to do it in another chart
    public func makeActionFromEvent(_ event: [String: Any]) -> [String: Any] {
        return ValueWriter.with(event) {
            ValueReader.read(ech_chart_make_action_from_event(chart, $0)) as? [String: Any] ?? [:]
        }
    }

    // MARK: Coordinates

    /// From the coordinates of `finder`, like `["seriesIndex": 0]`, to points in the chart. `opt` is what the
    /// coordinate system takes.
    public func convertToPixel(finder: Any, value: Any, opt: Any? = nil) -> Any? {
        return convert([finder, value, opt], ech_chart_convert_to_pixel)
    }

    /// From the coordinates of `finder` to where a component or a series is laid out, like the `rect` and the
    /// `contentRect` of a cell of a calendar or a matrix.
    public func convertToLayout(finder: Any, value: Any, opt: Any? = nil) -> Any? {
        return convert([finder, value, opt], ech_chart_convert_to_layout)
    }

    /// From points back into the coordinates of `finder`.
    public func convertFromPixel(finder: Any, value: Any, opt: Any? = nil) -> Any? {
        return convert([finder, value, opt], ech_chart_convert_from_pixel)
    }

    private func convert(
        _ arguments: [Any?], _ function: (OpaquePointer?, ech_value, ech_value, ech_value) -> ech_value
    ) -> Any? {
        return ValueWriter.with(arguments[0]) { finder in
            ValueWriter.with(arguments[1]) { value in
                ValueWriter.with(arguments[2]) { ValueReader.read(function(chart, finder, value, $0)) }
            }
        }
    }

    /// Whether the point lies inside what `finder` names, like `["gridIndex": 0]`.
    public func containPixel(finder: Any, x: Double, y: Double) -> Bool {
        return ValueWriter.with(finder) { ech_chart_contain_pixel(chart, $0, x, y) }
    }

    /// The `"color"`, `"symbol"` or `"symbolSize"` of a series, or of an item if `finder` has a `dataIndex`.
    public func getVisual(finder: Any, visualType: String) -> Any? {
        return ValueWriter.with(finder) { ValueReader.read(ech_chart_get_visual(chart, $0, visualType)) }
    }

    // MARK: Loading, theme, group

    /// Shows the loading effect. `cfg` like `["text": "Wait"]`.
    public func showLoading(_ cfg: [String: Any]? = nil) {
        ValueWriter.with(cfg) { ech_chart_show_loading(chart, nil, $0) }
    }

    /// Shows the loading effect `name`. ECharts has one, `"default"`.
    public func showLoading(_ name: String, _ cfg: [String: Any]? = nil) {
        ValueWriter.with(cfg) { ech_chart_show_loading(chart, name, $0) }
    }

    public func hideLoading() {
        ech_chart_hide_loading(chart)
    }

    /// A registered name or a dictionary.
    public func setTheme(_ theme: Any, silent: Bool? = nil) {
        ValueWriter.with(chart == nil ? nil : theme) { theme in
            ValueWriter.with(silent.map { ["silent": $0] }) { ech_chart_set_theme(chart, theme, $0) }
        }
    }

    /// The group for `connect`.
    public var group: String? {
        didSet {
            ech_chart_set_group(chart, group)
        }
    }

    // MARK: Input
    // Coordinates are in the points of the chart, y down. `which`: 1 left, 2 middle, 3 right.

    /// Whether the pointer takes the nearest element in a square of `pointerSize` where it hits nothing exactly, so that a
    /// finger can hit a small symbol. By default on iOS.
    public var useCoarsePointer: Bool = {
        #if canImport(UIKit)
        return true
        #else
        return false
        #endif
    }() {
        didSet { sizePointer() }
    }

    /// See `useCoarsePointer`. In points.
    public var pointerSize: Double = 44 {
        didSet { sizePointer() }
    }

    private func sizePointer() {
        ech_chart_set_pointer_size(chart, useCoarsePointer ? pointerSize : 0)
    }

    public struct Modifiers: OptionSet {
        public let rawValue: UInt32
        public init(rawValue: UInt32) { self.rawValue = rawValue }
        public static let shift = Modifiers(rawValue: 1)
        public static let ctrl = Modifiers(rawValue: 2)
        public static let alt = Modifiers(rawValue: 4)
    }

    public func mouseMoved(x: Double, y: Double, which: UInt32 = 0, modifiers: Modifiers = []) {
        ech_chart_mouse_move(chart, x, y, which, modifiers.rawValue)
    }

    /// Returns whether a listener prevented the context menu.
    @discardableResult
    public func mouseDown(x: Double, y: Double, which: UInt32 = 1, modifiers: Modifiers = []) -> Bool {
        return ech_chart_mouse_down(chart, x, y, which, modifiers.rawValue)
    }

    public func mouseUp(x: Double, y: Double, which: UInt32 = 1, modifiers: Modifiers = [], clickCount: UInt32 = 1) {
        ech_chart_mouse_up(chart, x, y, which, modifiers.rawValue, clickCount)
    }

    public func mouseExited(x: Double, y: Double, buttonHeld: Bool = false) {
        ech_chart_mouse_exit(chart, x, y, buttonHeld)
    }

    /// Returns whether the chart used the scroll; when it did not, let the enclosing view scroll.
    @discardableResult
    public func wheel(x: Double, y: Double, dx: Double, dy: Double, precise: Bool, modifiers: Modifiers = []) -> Bool {
        return ech_chart_wheel(chart, x, y, dx, dy, precise, modifiers.rawValue)
    }

    /// `scale` is the change since the previous call. Returns whether the chart used the pinch, like `touch`.
    @discardableResult
    public func pinch(x: Double, y: Double, scale: Double) -> Bool {
        return ech_chart_pinch(chart, x, y, scale)
    }

    public enum TouchPhase: UInt32 {
        case began = 0, moved = 1, ended = 2, cancelled = 3
    }

    /// `touches` are `(id, x, y)` of the changed touches; the id of a finger stays the same from began
    /// to ended. Returns whether the chart uses the gesture: it drags something, like a map, the window of a dataZoom
    /// or a brush. It stays true until the last finger is up. A scroll view must leave the gesture alone then, and may
    /// take it while this is false. Send all touches in either case: a tooltip follows the finger without using the
    /// gesture.
    @discardableResult
    public func touch(
        _ phase: TouchPhase, touches: [(id: Double, x: Double, y: Double)], clickCount: UInt32 = 1,
        which: UInt32 = 1, modifiers: Modifiers = []
    ) -> Bool {
        let triples = touches.flatMap { [$0.id, $0.x, $0.y] }
        return ech_chart_touch(chart, phase.rawValue, triples, touches.count, clickCount, which, modifiers.rawValue)
    }

    // MARK: The namespace `echarts`
    // The functions of `echarts.format` and so on are in EChartsFunctions.swift.

    /// The version of ECharts
    public static var version: String {
        return ValueWriter.with([Any]()) { ValueReader.read(ech_call("version", $0)) as? String ?? "" }
    }

    /// The charts whose group is `group` follow the actions of each other.
    public static func connect(_ group: String) {
        ech_connect(group)
    }

    public static func disconnect(_ group: String) {
        ech_disconnect(group)
    }

    /// Registers a theme to be named at creation or `setTheme`.
    public static func registerTheme(_ name: String, _ theme: [String: Any]) {
        EChartsPlatform.install()
        ValueWriter.with(theme) { ech_register_theme(name, $0) }
    }

    /// Registers the texts of a language, to be named as `locale` at creation, where the name is not
    /// case-sensitive. `"EN"` and `"ZH"` are always there. The dictionary is the object of a file in `src/i18n`
    /// of ECharts, like `["time": ["month": […], …], "legend": …, "toolbox": …, "series": …, "aria": …]`; what
    /// it leaves out is English.
    public static func registerLocale(_ name: String, _ locale: [String: Any]) {
        EChartsPlatform.install()
        ValueWriter.with(locale) { ech_register_locale(name, $0) }
    }

    /// Registers a transform for datasets, whose name has a namespace like `"ecStat:regression"`. It gets
    /// `["upstream": source, "upstreamList": [source, …], "config": …]` and returns
    /// `["data": rows, "dimensions": […]]` or a list of them.
    ///
    /// A source has `sourceFormat`, `"arrayRows"` or `"objectRows"`, and functions: `source.call("cloneRawData")`,
    /// `source.call("count")`, `source.call("retrieveValue", index, dimensionIndex)`,
    /// `source.call("getDimensionInfo", name)`, `source.call("cloneAllDimensionInfo")` and so on.
    public static func registerTransform(_ type: String, _ transform: @escaping ([String: Any]) -> Any?) {
        EChartsPlatform.install()
        // It stays as long as the core knows the transform.
        let id = CallbackRegistry.register { transform($0.first as? [String: Any] ?? [:]) }
        ech_register_transform(type, id)
    }

    /// Registers a map, to be named as `map` of a `geo` or of a map series before the option is set. It is a
    /// GeoJSON, or `["svg": "<svg …"]` for a map whose regions are the elements of an SVG with a `name`.
    public static func registerMap(_ name: String, _ map: [String: Any]) {
        EChartsPlatform.install()
        ValueWriter.with(map) { ech_register_map(name, $0) }
    }

    /// The `geoJSON` and `specialAreas` of a map of `registerMap`, or `nil`. The one of an SVG is not there, as in ECharts.
    public static func getMap(_ name: String) -> [String: Any]? {
        return ValueWriter.with([name]) { ValueReader.read(ech_call("getMap", $0)) as? [String: Any] }
    }

    /// Registers a `renderItem` under a name, to be used as `["type": "custom", "renderItem": name]`.
    public static func registerCustomSeries(_ type: String, _ renderItem: @escaping EChartsFunction) {
        EChartsPlatform.install()
        ech_register_custom_series(type, CallbackRegistry.register(renderItem))
    }

    /// Registers a map from the text of a GeoJSON.
    public static func registerMap(_ name: String, json: String) {
        EChartsPlatform.install()
        withJSON(json) { ech_register_map(name, $0) }
    }
}

/// JSON text as a value of the core, during `body`
private func withJSON(_ json: String, _ body: (ech_value) -> Void) {
    var json = json
    json.withUTF8 { body(ech_value(bytes: $0.baseAddress, length: $0.count)) }
}

#endif
