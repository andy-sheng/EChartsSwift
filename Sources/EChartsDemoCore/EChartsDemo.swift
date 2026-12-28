// EChartsDemo.swift — shared scaffolding for the ECharts demo galleries.
//
// The ECharts analog of Examples/PainterGallery/Sources/DemoGallery (which compares ZRenderKit against
// zrender's test/*.html). Here each demo is a REAL ECharts `option`, rendered two ways for a direct visual diff:
//   - NATIVE:  EChartsKit → ECharts driver → ZRenderKit scene graph →
//              NativePainter (`renderToImage`) → CGImage.
//   - HTML:    the SAME option fed to the REAL echarts (`upstream/echarts/dist/echarts.js`, 6.1.0)
//              running in a WKWebView.
//
// Structure mirrors DemoGallery 1:1: an `EChartsDemo` value type, a `Demos/<name>.swift` file per
// case, and a generated `Registry.swift` index. This module (EChartsDemoCore) is the shared demo
// registry consumed by all front-ends: the one-page galleries with editable sources, for iOS
// (Sources/EChartsDemoGalleryiOS — UIKit) and for macOS (Sources/EChartsDemoGalleryMac — AppKit), and the
// command-line tool (Examples/PainterGallery/Sources/EChartsDemoGallery).

import Foundation
import ZRenderKit
import EChartsKit

// MARK: - Live chart handle (the native pane's `myChart`)

/// The live chart a demo's `drive` hook talks to — the native counterpart of the `myChart` the
/// official example editor puts in scope.
///
/// Plenty of official examples are not a static option at all: their behaviour IS a timeline
/// (`map-bar-morph` flips a map series and a bar series every 2s; `dynamic-data` shifts a point in
/// every second). Rendering only their first frame turns them into a different, duller example.
/// A demo therefore ships an `option` (the initial frame) AND, when the example is dynamic, a
/// `drive` closure that reproduces the example's own `setInterval` / `setOption` timeline.
///
/// The gallery's live pane implements this; the headless still-frame render does not call `drive`
/// (a PNG has no timeline). Timers are owned by the host and die with it.
@MainActor
public protocol EChartsDemoChart: AnyObject {
    /// `notMerge: true` REPLACES the option (upstream's `setOption(option, true)`) — what an example
    /// swapping one chart type for another passes.
    func setOption(_ option: [String: Any], notMerge: Bool)
    /// The example's `myChart.appendData({seriesIndex, data})` streaming API.
    /// Flat numeric data is kept typed until it reaches EChartsKit; the host performs the `[Any]`
    /// bridge required by the ported public API.
    func appendData(seriesIndex: Int, data: [Double])
    /// The example's `setInterval(fn, ms)`.
    func every(_ seconds: Double, _ body: @escaping @MainActor () -> Void)
    /// The example's `setTimeout(fn, ms)`.
    func after(_ seconds: Double, _ body: @escaping @MainActor () -> Void)
    /// The example's `myChart.dispatchAction({ type: ..., ... })`.
    ///
    /// Not every dynamic example is a timer. Plenty drive the chart by DISPATCHING an action — a
    /// brush selection, a highlight, a drilldown.
    ///
    func dispatch(_ payload: [String: Any])

    /// Coordinate conversion used by interaction-heavy examples such as draggable line points.
    func convertToPixel(_ finder: ModelFinder, _ value: CoordinateSystemDataCoord) -> Any?
    func convertFromPixel(_ finder: ModelFinder, _ value: [Double]) -> Any?

    /// The example's `myChart.on('click', handler)` — chart-level event SUBSCRIPTION.
    ///
    /// The other half of the round trip: plenty of official examples are driven by LISTENING (a click
    /// that drills down, a `brushselected` that recomputes a bar chart, an `updateAxisPointer` that
    /// links two views).
    ///
    /// `params` is the packed event upstream hands the handler: `params.seriesIndex`,
    /// `params.dataIndex`, `params.name`, `params.value`, `params.componentType`, … plus
    /// `params["…"]` for the keys that only live in the flat JS object (an action event's payload
    /// fields: `batch`, `areas`, `selected`, `axesInfo`). A field this port cannot fill is `nil`.
    func on(_ event: String, _ handler: @escaping @MainActor (ECEventParams) -> Void)
}

public extension EChartsDemoChart {
    /// Backward-compatible default for lightweight test spies. Live gallery hosts override this and
    /// forward to EChartsKit; a spy that does not exercise streaming can remain intentionally inert.
    func appendData(seriesIndex: Int, data: [Double]) {}
    func convertToPixel(_ finder: ModelFinder, _ value: CoordinateSystemDataCoord) -> Any? { nil }
    func convertFromPixel(_ finder: ModelFinder, _ value: [Double]) -> Any? { nil }
}

// MARK: - Demo value type (mirrors DemoGallery.Demo, option-driven)

/// A value that is built on first use. Listing the registry must not build ~340 options (some hold tens of
/// thousands of points, or read an asset): a gallery that shows all demos on one page only needs their names.
private final class Lazy<Value> {
    private var make: (() -> Value)?
    private var made: Value?
    private let lock = NSRecursiveLock()

    init(_ make: @escaping () -> Value) { self.make = make }

    var value: Value {
        lock.lock()
        defer { lock.unlock() }
        if let made { return made }
        let value = make!()
        made = value
        make = nil
        return value
    }
}

/// One gallery case: a named ECharts `option` plus the logical canvas size both panes render at.
/// `option`, `liveOption`, `mapRegistrations` and `webOptionJS` are built on first use.
public struct EChartsDemo {
    /// Stable id, also the PNG basename and the `--render` / `--compare` argument. Official-tab demos
    /// are named `official-<example-id>`: the two collections' ids overlap (both have a `gauge-simple`
    /// and a `tree-basic`), and `byName` must stay unambiguous. The galleries show `displayName`.
    public let name: String
    public let category: String    // sidebar grouping
    public let summary: String     // one-line description
    public let width: Double
    public let height: Double
    public var option: [String: Any] { lazyOption.value }
    private let lazyOption: Lazy<[String: Any]>
    /// Optional initial option for the live gallery. Static/headless rendering continues to use
    /// `option`; streaming examples can start live from an empty series without first constructing
    /// and briefly presenting their complete stable-frame dataset.
    public var liveOption: [String: Any]? { lazyLiveOption.value }
    private let lazyLiveOption: Lazy<[String: Any]?>
    /// Whether the native (EChartsKit) pane can render this demo. HTML always renders. A demo that the
    /// port can not draw sets this false so the gallery shows an honest "native N/A".
    public let nativeSupported: Bool
    /// Maps this demo registers (name → GeoJSON dict, or `["svg": <string>]` for SVG maps).
    /// The native pane registers these via `ECharts.registerMap` (usually in the option IIFE); the
    /// HTML pane needs the SAME `echarts.registerMap(name, data)` injected into the page BEFORE
    /// setOption — real echarts has no map registered otherwise, so a `map`/`geo` demo renders blank.
    /// Declare a demo's maps here so BOTH panes register them. Order is not significant.
    public var mapRegistrations: [String: Any] { lazyMapRegistrations.value }
    private let lazyMapRegistrations: Lazy<[String: Any]>

    /// Which demo set this belongs to: the port-driven gallery (`.port`, default) or the
    /// official-examples replica tab (`.official` — cases mirrored from
    /// echarts.apache.org/examples, one representative per chart-type category).
    public enum Collection { case port, official }
    public let collection: Collection

    /// Verbatim JS from the official example (must assign `option`; may define helper vars/
    /// functions above it). When set, the HTML pane RUNS THIS instead of serializing `option`
    /// to JSON — option closures (formatters, renderItem, ...) then execute as real JS, which
    /// JSON round-tripping cannot express. The native pane always uses `option`.
    public var webOptionJS: String? { lazyWebOptionJS.value }
    private var lazyWebOptionJS: Lazy<String?>

    /// Extra wall-clock setup time before the deterministic Web entrance oracle enumerates clips.
    /// This is not animation time: zrender remains stopped while an example finishes immediate
    /// asynchronous setup (for example an image decode or a throttled initial brush action).
    public let entranceSetupDelayMs: Int

    /// Reproduces the example's own timeline on the NATIVE pane, after the initial `option` is applied
    /// — the Swift counterpart of the `setInterval` / `myChart.setOption` the example runs in JS.
    /// Only set it for examples that ARE dynamic; the still-frame render ignores it. See
    /// `EChartsDemoChart`.
    public let drive: (@MainActor (EChartsDemoChart) -> Void)?

    /// What the galleries label this demo: the bare example id for the official tab (the tab already
    /// says these are the official examples), the plain name otherwise.
    public var displayName: String {
        let p = "official-"
        return name.hasPrefix(p) ? String(name.dropFirst(p.count)) : name
    }

    public init(name: String, category: String, summary: String,
                width: Double = 400, height: Double = 300,
                nativeSupported: Bool = true,
                mapRegistrations: @autoclosure @escaping () -> [String: Any] = [:],
                collection: Collection = .port,
                webOptionJS: @autoclosure @escaping () -> String? = nil,
                entranceSetupDelayMs: Int = 0,
                liveOption: @autoclosure @escaping () -> [String: Any]? = nil,
                drive: (@MainActor (EChartsDemoChart) -> Void)? = nil,
                option: @autoclosure @escaping () -> [String: Any]) {
        self.name = name; self.category = category; self.summary = summary
        self.width = width; self.height = height
        self.nativeSupported = nativeSupported
        self.lazyMapRegistrations = Lazy(mapRegistrations)
        self.collection = collection
        self.lazyWebOptionJS = Lazy(webOptionJS)
        self.entranceSetupDelayMs = entranceSetupDelayMs
        self.lazyLiveOption = Lazy(liveOption)
        self.drive = drive
        self.lazyOption = Lazy(option)
    }

    /// The same demo with another example script: what the web pane runs after the source was edited.
    public func withWebOptionJS(_ source: String) -> EChartsDemo {
        var demo = self
        demo.lazyWebOptionJS = Lazy { source }
        return demo
    }
}

// MARK: - registry namespace (mirrors DemoRegistry)

public enum EChartsDemoRegistry {
    /// Assembled in Registry.swift — one entry per Demos/<name>.swift.
    public static func byName(_ name: String) -> EChartsDemo? { everything.first { $0.name == name } }
}
