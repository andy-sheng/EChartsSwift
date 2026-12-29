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

    private let reader = DrawListReader<CGRenderer> { CGRenderer(width: $0, height: $1, dpr: $2) }

    /// The picture of the chart after each painted frame.
    public var onImage: ((CGImage) -> Void)?

    /// The chart starts (`true`) or stops (`false`) animating: drive `frame()` once per display frame
    /// while it is on. `EChartsView` connects its display link here.
    public var onWantsFrames: ((Bool) -> Void)?

    /// Shows a CSS cursor name like `"pointer"`. Only mouse platforms need it.
    public var onCursor: ((String) -> Void)?

    /// `true` while the core asks for frames.
    public private(set) var wantsFrames = false

    private var listeners: [Double: ([String: Any]) -> Void] = [:]
    private var nextListenerId: Double = 1

    /// The functions that options registered, released on dispose.
    private var callbacks: [Double] = []

    /// `theme` is a registered name or a dictionary. `locale` as well: `"EN"`, `"ZH"`, a name of
    /// `registerLocale`, or a dictionary with the texts that differ from the English ones.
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
                let params = params.map { String(cString: $0) }
                this.listeners[id]?(params.flatMap(OptionJSON.decode) as? [String: Any] ?? [:])
            }
        )
        let themeText = theme.flatMap { $0 as? String ?? OptionJSON.encodeFragment($0) }
        let localeText = locale.flatMap { $0 as? String ?? OptionJSON.encodeFragment($0) }
        chart = withCStrings(themeText, localeText) { theme, locale in
            ech_chart_create(&host, width, height, scale, theme, locale)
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
        ech_chart_destroy(chart)
        CallbackRegistry.remove(callbacks)
        callbacks = []
    }

    public var isDisposed: Bool { chart == nil }

    // MARK: The option

    /// Sets the option. `replaceMerge` names main types whose unmatched components are removed.
    public func setOption(
        _ option: [String: Any], notMerge: Bool = false, lazyUpdate: Bool = false, silent: Bool = false,
        replaceMerge: [String] = []
    ) {
        guard let json = OptionJSON.encode(option, registered: &callbacks) else { return }
        setOption(json: json, notMerge: notMerge, lazyUpdate: lazyUpdate, silent: silent, replaceMerge: replaceMerge)
    }

    /// Sets the option from JSON. A function goes in as `{"$callback": id}` only via the dictionary form.
    public func setOption(
        json: String, notMerge: Bool = false, lazyUpdate: Bool = false, silent: Bool = false,
        replaceMerge: [String] = []
    ) {
        var flags: UInt32 = 0
        if notMerge { flags |= UInt32(ECH_NOT_MERGE) }
        if lazyUpdate { flags |= UInt32(ECH_LAZY_UPDATE) }
        if silent { flags |= UInt32(ECH_SILENT) }
        let merge = replaceMerge.isEmpty ? nil : replaceMerge.joined(separator: ",")
        withCStrings(json, merge) { json, merge in
            ech_chart_set_option(chart, json, flags, merge)
        }
    }

    /// More data for a series, while the chart shows or still paints the data before. Only the new data is painted,
    /// which ECharts supports for the series with progressive rendering; the extents of the axes stay as they are
    /// until the next update. `data` is a list of items, or a dictionary of columns for a dataset of columns.
    public func appendData(seriesIndex: Int, data: Any) {
        guard let json = OptionJSON.encode(data, registered: &callbacks) else { return }
        json.withCString { ech_chart_append_data(chart, UInt32(seriesIndex), $0) }
    }

    /// The same for a typed array, without JSON: the values of the first item, then the ones of the second and so on,
    /// or the flat coordinates of a `lines` series. The data of the series in the option has to be an
    /// `EChartsTypedArray` as well, which can be empty, with the `dimensions` of the items next to it.
    public func appendData(seriesIndex: Int, numbers: [Double]) {
        ech_chart_append_numbers(chart, UInt32(seriesIndex), numbers, numbers.count)
    }

    /// The present option. A function inside it comes back as `NSNull`.
    public var option: [String: Any]? {
        guard let text = ech_chart_get_option(chart) else { return nil }
        defer { ech_string_free(text) }
        return OptionJSON.decode(String(cString: text)) as? [String: Any]
    }

    /// The description of the chart for accessibility that the component `aria` of the option has made.
    public var ariaLabel: String? {
        guard let text = ech_chart_get_aria_label(chart) else { return nil }
        defer { ech_string_free(text) }
        return String(cString: text)
    }

    // MARK: Size and frames

    public func resize(width: Double, height: Double, scale: Double) {
        ech_chart_resize(chart, width, height, scale)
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
        } catch {
            EChartsPlatform.log("A frame could not be read: \(error)")
            return
        }
        let size = CGSize(width: reader.width, height: reader.height)
        let background = reader.background?.cgColor
        guard let canvas = CGRenderer(size: size, dpr: reader.dpr, prepare: { context, bounds in
            context.setFillColor(background ?? CGColor(gray: 0, alpha: 0))
            context.fill(bounds)
        }) else { return }
        do {
            try reader.draw(into: canvas)
        } catch {
            EChartsPlatform.log("A frame could not be drawn: \(error)")
            return
        }
        if let image = canvas.ctx.makeImage() {
            onImage?(image)
        }
    }

    // MARK: Events and actions

    public func dispatchAction(_ payload: [String: Any], silent: Bool = false, flush: Bool = false) {
        var none: [Double] = []
        guard let json = OptionJSON.encode(payload, registered: &none) else { return }
        json.withCString { ech_chart_dispatch_action(chart, $0, silent, flush) }
    }

    /// Subscribes an event like `"click"`. `query` narrows it as upstream does: a string like
    /// `"series.line"` or a dictionary like `["seriesIndex": 1]`. Returns the id for `off`.
    @discardableResult
    public func on(_ event: String, query: Any? = nil, _ handler: @escaping ([String: Any]) -> Void) -> Double {
        let id = nextListenerId
        nextListenerId += 1
        listeners[id] = handler
        let queryJSON = query.flatMap(OptionJSON.encodeFragment)
        withCStrings(event, queryJSON) { event, query in
            ech_chart_on(chart, event, query, id)
        }
        return id
    }

    /// Unsubscribes. Without an id, every handler of the event; without an event, every handler.
    public func off(_ event: String? = nil, id: Double? = nil) {
        withCStrings(event, nil) { event, _ in
            ech_chart_off(chart, event, id ?? -1)
        }
        for (key, _) in listeners where id == nil || key == id {
            if id != nil || event == nil {
                listeners[key] = nil
            }
        }
    }

    // MARK: Coordinates

    /// From the coordinates of `finder`, like `["seriesIndex": 0]`, to points in the chart.
    public func convertToPixel(finder: [String: Any], value: Any) -> Any? {
        return convert(finder: finder, value: value, ech_chart_convert_to_pixel)
    }

    /// From points back into the coordinates of `finder`.
    public func convertFromPixel(finder: [String: Any], value: Any) -> Any? {
        return convert(finder: finder, value: value, ech_chart_convert_from_pixel)
    }

    private func convert(
        finder: [String: Any], value: Any,
        _ function: (OpaquePointer?, UnsafePointer<CChar>?, UnsafePointer<CChar>?) -> UnsafeMutablePointer<CChar>?
    ) -> Any? {
        var none: [Double] = []
        guard let finderJSON = OptionJSON.encode(finder, registered: &none),
              let valueJSON = OptionJSON.encodeFragment(value) else { return nil }
        let result = withCStrings(finderJSON, valueJSON) { finder, value in
            function(chart, finder, value)
        }
        guard let result else { return nil }
        defer { ech_string_free(result) }
        return OptionJSON.decode(String(cString: result))
    }

    /// Whether the point lies inside what `finder` names, like `["gridIndex": 0]`.
    public func containPixel(finder: [String: Any], x: Double, y: Double) -> Bool {
        var none: [Double] = []
        guard let json = OptionJSON.encode(finder, registered: &none) else { return false }
        return json.withCString { ech_chart_contain_pixel(chart, $0, x, y) }
    }

    // MARK: Loading, theme, group

    public func showLoading(_ cfg: [String: Any]? = nil) {
        var none: [Double] = []
        let json = cfg.flatMap { OptionJSON.encode($0, registered: &none) }
        withCStrings(json, nil) { cfg, _ in
            ech_chart_show_loading(chart, cfg)
        }
    }

    public func hideLoading() {
        ech_chart_hide_loading(chart)
    }

    /// A registered name or a dictionary.
    public func setTheme(_ theme: Any) {
        guard let text = theme as? String ?? OptionJSON.encodeFragment(theme) else { return }
        text.withCString { ech_chart_set_theme(chart, $0) }
    }

    /// The group for `connect`.
    public var group: String? {
        didSet {
            withCStrings(group, nil) { group, _ in
                ech_chart_set_group(chart, group)
            }
        }
    }

    // MARK: Input
    // Coordinates are in the points of the chart, y down. `which`: 1 left, 2 middle, 3 right.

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

    public func pinch(x: Double, y: Double, scale: Double) {
        ech_chart_pinch(chart, x, y, scale)
    }

    public enum TouchPhase: UInt32 {
        case began = 0, moved = 1, ended = 2, cancelled = 3
    }

    /// `touches` are `(id, x, y)` of the changed touches; the id of a finger stays the same from began
    /// to ended. Returns whether the chart used the touch, so a scroll view can take the rest.
    @discardableResult
    public func touch(
        _ phase: TouchPhase, touches: [(id: Double, x: Double, y: Double)], clickCount: UInt32 = 1,
        which: UInt32 = 1, modifiers: Modifiers = []
    ) -> Bool {
        let triples = touches.flatMap { [$0.id, $0.x, $0.y] }
        return ech_chart_touch(chart, phase.rawValue, triples, touches.count, clickCount, which, modifiers.rawValue)
    }

    // MARK: The namespace `echarts`

    /// The charts whose group is `group` follow the actions of each other.
    public static func connect(_ group: String) {
        group.withCString { ech_connect($0) }
    }

    public static func disconnect(_ group: String) {
        group.withCString { ech_disconnect($0) }
    }

    /// Registers a theme to be named at creation or `setTheme`.
    public static func registerTheme(_ name: String, _ theme: [String: Any]) {
        var none: [Double] = []
        guard let json = OptionJSON.encode(theme, registered: &none) else { return }
        withCStrings(name, json) { name, theme in
            ech_register_theme(name, theme)
        }
    }

    /// Registers the texts of a language, to be named as `locale` at creation, where the name is not
    /// case-sensitive. `"EN"` and `"ZH"` are always there. The dictionary is the object of a file in `src/i18n`
    /// of ECharts, like `["time": ["month": […], …], "legend": …, "toolbox": …, "series": …, "aria": …]`; what
    /// it leaves out is English.
    public static func registerLocale(_ name: String, _ locale: [String: Any]) {
        var none: [Double] = []
        guard let json = OptionJSON.encode(locale, registered: &none) else { return }
        withCStrings(name, json) { name, locale in
            ech_register_locale(name, locale)
        }
    }

    /// Registers a transform for datasets, whose name has a namespace like `"ecStat:regression"`. It gets
    /// `["upstreamList": [source, …], "config": …]` and returns `["data": rows, "dimensions": […]]` or a
    /// list of them. A source is `["sourceFormat": "arrayRows", "startIndex": n, "data": rows,
    /// "dimensions": [["index": …, "name": …], …]]`, where the first `startIndex` rows are the header.
    public static func registerTransform(_ type: String, _ transform: @escaping ([String: Any]) -> Any?) {
        // It stays as long as the core knows the transform.
        let id = CallbackRegistry.register { transform($0.first as? [String: Any] ?? [:]) }
        type.withCString { ech_register_transform($0, id) }
    }

    /// Registers a map, to be named as `map` of a `geo` or of a map series before the option is set. It is a
    /// GeoJSON, or `["svg": "<svg …"]` for a map whose regions are the elements of an SVG with a `name`.
    public static func registerMap(_ name: String, _ map: [String: Any]) {
        var none: [Double] = []
        guard let json = OptionJSON.encode(map, registered: &none) else { return }
        withCStrings(name, json) { name, map in
            ech_register_map(name, map)
        }
    }
}

/// Two optional strings as C strings, alive during `body`.
@discardableResult
func withCStrings<T>(
    _ first: String?, _ second: String?, _ body: (UnsafePointer<CChar>?, UnsafePointer<CChar>?) -> T
) -> T {
    guard let first else { return withSecond(nil) }
    return first.withCString { firstPointer in withSecond(firstPointer) }

    func withSecond(_ firstPointer: UnsafePointer<CChar>?) -> T {
        guard let second else { return body(firstPointer, nil) }
        return second.withCString { body(firstPointer, $0) }
    }
}

#endif
