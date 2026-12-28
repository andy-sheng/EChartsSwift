// Ported from echarts/src/core/echarts.ts — the `ECharts` driver. Keep in sync with upstream.
//
// ============================================================================
// WHAT THIS FILE IS
// ============================================================================
// A faithful port of the upstream `ECharts` instance/driver. It runs the full `updateMethods.update`
// pipeline (see §UPDATE) — preprocessors → restoreData → data/processor stages → coord create/update
// → visual stages → render — across ALL ported chart types (cartesian bar/line/scatter/candlestick/
// boxplot/pictorialBar, pie/funnel/gauge/radar, graph/tree/treemap/sankey/sunburst, heatmap/lines/
// themeRiver/parallel/map/custom, ...), emitting a ZRenderKit `Group` a host painter draws.
//
// Reproduced faithfully: setOption model reuse + incremental merge; `prepare` (pipelines, stage tasks,
// `prepareView` view reuse with mark-and-sweep) enabling cross-setOption `data.diff` tween transitions;
// the main-process and disposed guards; the update matrix (`updateView`/`updateVisual`/`updateLayout`/
// `updateTransform`) + `dispatchAction` routing; media queries and disabled animation on `resize`;
// actions/events substrate; the emphasis/blur/select state engine + `clearStates`/`updateStates`/
// `updateZ`; coord systems, layout, visual (style/visualMap/aria/decal) and processor stages.
//
// Deliberate deviations from upstream (documented at each site):
//   - The visual, layout and render stages are invoked DIRECTLY, not as `Task`s of the `Scheduler`
//     (`performVisualTasks` / `renderTask.perform`). The data and processor stages do run through it.
//     Progressive/stream rendering (large-mode framing) is not reproduced: `render` is synchronous.
//   - `_onframe` only applies the changed states. Appended data is drawn at the end of the public call
//     instead of in the next animation frame. A chart that nobody supplies with frames applies the states
//     at the end of the public call as well, see `applyChangedStatesWithoutFrames`.
//   - The DOM/zrender `init` facade + painter. EChartsKit depends only on ZRenderKit (NOT
//     NativePainter), so this driver owns a `Storage` + a root `Group` and exposes them; a host
//     with a painter (NativePainter's `CALayerPainter`) draws `getRoot()`.
//
// TODO: not ported from the `ECharts` class: `setOption`'s `lazyUpdate` / `replaceMerge` / `transition`
//   (and the PENDING_UPDATE state behind `lazyUpdate`), `getId`, `isSSR`,
//   `convertToLayout`, `getDataURL` / `getConnectedDataURL` / `renderToCanvas` / `renderToSVGString` /
//   `getSvgDataURL`, `showLoading` / `hideLoading`, `makeActionFromEvent`, the hover
//   layer (`updateHoverLayerStatus`, `usingTHL`), `allocateZlevels` and `setDarkMode`.
// TODO: not ported from the module: `connect` / `disconnect` and `group`, `getInstanceById`, and the public
//   registrars `registerProcessor` / `registerLayout` / `registerVisual` / `registerPostInit` (with the
//   'afterinit' event) / `registerPostUpdate` / `getCoordinateSystemDimensions`.
//   A coordinate system is added with `CoordinateSystemManager.register`.
//
// ============================================================================
// REGISTRATION (replaces the per-chart `install(registers)` boilerplate)
// ============================================================================
// Upstream, each feature ships an `install(registers)` (e.g. `component/grid/installSimple.ts`,
// `chart/bar/install.ts`) that calls `registerComponentModel` / `registerComponentView` /
// `registerChartView` / `registerSeriesModel` / `registerCoordinateSystem` / `registerLayout` /
// `registerVisual` / `registerProcessor`. Most of these registrars do not exist here, so `installOnce()`
// below performs the equivalent registration explicitly:
//   - MODELS  → `ComponentModel.registerClass(...)`, `GlobalModel` instantiates the models from there.
//   - COORD   → `CoordinateSystemManager.register("cartesian2d", GridCoordinateSystemCreator())`.
//   - VIEWS   → explicit factory maps (`_componentViewFactories` / `_chartViewFactories`). Upstream
//               stores the view CLASS and does `new Clazz()`; Swift can not `new` a bare
//               `ClassManageable` metatype (the protocol has no `init` requirement), so the driver
//               holds `() -> View` factories instead (documented deviation).
//   - STAGES  → the visual (`visual/style.swift`) + layout (`layout/barGrid.swift`) + processor
//               (axis-statistics) handlers are captured/referenced directly (see the stage methods).
//
// NOTE on axis models: upstream `axisModelCreator` GENERATES a distinct `AxisModel` subclass per
// axis type at runtime and registers it. Swift can not synthesize classes at runtime, so this file
// registers two concrete stand-in subclasses (`EChartsXAxisModel` / `EChartsYAxisModel`) that add the
// `AxisModelExtendedInCreator` surface (`getOrdinalMeta` etc.) a category axis needs.

import Foundation
import ZRenderKit

// ============================================================================
// Coordinate-system creator for cartesian2d (wraps `Grid.create` / `Grid.dimensions`).
// Upstream registers the `Grid` CLASS itself as the creator; the ported registry wants a
// `CoordinateSystemCreator` value, so this thin struct forwards to the static `Grid.create`.
// ============================================================================
struct GridCoordinateSystemCreator: CoordinateSystemCreator {
    func create(_ ecModel: GlobalModel, _ api: ExtensionAPI) -> [CoordinateSystemMaster] {
        // Grid.create returns [Grid]; Grid conforms to CoordinateSystemMaster.
        return Grid.create(ecModel, api).map { $0 as CoordinateSystemMaster }
    }
    var dimensions: [DimensionName]? { Grid.dimensions }        // static dimensions = cartesian2DDimensions
    func getDimensionsInfo() -> [DimensionDefinitionLoose]? { nil } // Grid has no dimensionsInfo hook.
}

// ============================================================================
// Coordinate-system creator for radar (wraps `Radar.create` / `Radar.dimensions`).
// Upstream registers the `Radar` CLASS itself (`registerCoordinateSystem('radar', Radar)`); the ported
// registry wants a `CoordinateSystemCreator` value, so this thin struct forwards to the static
// `Radar.create`. Radar's static `dimensions` is `[]` (radar dimensions are data-derived per-indicator).
// ============================================================================
struct RadarCoordinateSystemCreator: CoordinateSystemCreator {
    func create(_ ecModel: GlobalModel, _ api: ExtensionAPI) -> [CoordinateSystemMaster] {
        // Radar.create returns [Radar]; Radar conforms to CoordinateSystemMaster.
        return Radar.create(ecModel, api).map { $0 as CoordinateSystemMaster }
    }
    var dimensions: [DimensionName]? { Radar.dimensions }        // static dimensions = [] (data-derived).
    func getDimensionsInfo() -> [DimensionDefinitionLoose]? { nil } // Radar has no dimensionsInfo hook.
}

// ============================================================================
// Coordinate-system creator for polar (wraps `polarCreator.create` / `polarCreator.dimensions`).
// Upstream registers the `Polar` CLASS itself (`registerCoordinateSystem('polar', Polar)`); the ported registry wants a
// `CoordinateSystemCreator` value, so this thin struct forwards to the caseless-namespace `polarCreator`.
// polarCreator.dimensions is the static `polarDimensions` (["radius", "angle"]).
// ============================================================================
struct PolarCoordinateSystemCreator: CoordinateSystemCreator {
    func create(_ ecModel: GlobalModel, _ api: ExtensionAPI) -> [CoordinateSystemMaster] {
        // polarCreator.create returns [Polar]; Polar conforms to CoordinateSystemMaster.
        return polarCreator.create(ecModel, api).map { $0 as CoordinateSystemMaster }
    }
    var dimensions: [DimensionName]? { polarCreator.dimensions }  // static dimensions = polarDimensions.
    func getDimensionsInfo() -> [DimensionDefinitionLoose]? { nil } // Polar has no dimensionsInfo hook.
}

// ============================================================================
// Coordinate-system creator for single. Upstream registers the caseless-namespace
// `singleCreator` (`registerCoordinateSystem('single', singleCreator)`); the ported registry wants a
// `CoordinateSystemCreator` value, so this thin struct forwards to it.
// singleCreator.dimensions is the static `singleDimensions` (["single"]).
// ============================================================================
struct SingleCoordinateSystemCreator: CoordinateSystemCreator {
    func create(_ ecModel: GlobalModel, _ api: ExtensionAPI) -> [CoordinateSystemMaster] {
        // singleCreator.create returns [Single]; Single conforms to CoordinateSystemMaster.
        return singleCreator.create(ecModel, api).map { $0 as CoordinateSystemMaster }
    }
    var dimensions: [DimensionName]? { singleCreator.dimensions }  // static dimensions = singleDimensions.
    func getDimensionsInfo() -> [DimensionDefinitionLoose]? { nil } // Single has no dimensionsInfo hook.
}

// ============================================================================
// Coordinate-system creator for parallel. Upstream registers the caseless
// `parallelCoordSysCreator` (`registerCoordinateSystem('parallel', parallelCoordSysCreator)`); the ported
// registry wants a `CoordinateSystemCreator` value, so this thin struct forwards to it.
// parallelCoordSysCreator has NO static `dimensions` (parallel has no fixed dims), so `dimensions` is nil.
// ============================================================================
struct ParallelCoordinateSystemCreator: CoordinateSystemCreator {
    func create(_ ecModel: GlobalModel, _ api: ExtensionAPI) -> [CoordinateSystemMaster] {
        // parallelCoordSysCreator.create already returns [CoordinateSystemMaster].
        return parallelCoordSysCreator.create(ecModel, api)
    }
    var dimensions: [DimensionName]? { nil }                       // parallel has no static dimensions.
    func getDimensionsInfo() -> [DimensionDefinitionLoose]? { nil } // Parallel has no dimensionsInfo hook.
}

// ============================================================================
// Coordinate-system creator for calendar. Upstream registers the `Calendar`
// class itself as the creator (`registerCoordinateSystem('calendar', Calendar)`); the ported registry
// wants a `CoordinateSystemCreator` value, so this thin struct forwards to `Calendar.create` /
// `Calendar.dimensions` (["time","value"]), mirroring GridCoordinateSystemCreator.
// ============================================================================
struct CalendarCoordinateSystemCreator: CoordinateSystemCreator {
    func create(_ ecModel: GlobalModel, _ api: ExtensionAPI) -> [CoordinateSystemMaster] {
        return EChartsKit.Calendar.create(ecModel, api).map { $0 as CoordinateSystemMaster }
    }
    var dimensions: [DimensionName]? { EChartsKit.Calendar.dimensions }        // static dimensions = ["time","value"].
    func getDimensionsInfo() -> [DimensionDefinitionLoose]? { EChartsKit.Calendar.getDimensionsInfo() }
}

// ============================================================================
// Coordinate-system creator for matrix. Upstream registers the `Matrix`
// class itself as the creator (`registerCoordinateSystem('matrix', Matrix)`); the ported registry
// wants a `CoordinateSystemCreator` value, so this thin struct forwards to `Matrix.create` /
// `Matrix.dimensions` (["x","y","value"]) / `Matrix.getDimensionsInfo`, mirroring
// CalendarCoordinateSystemCreator.
// ============================================================================
struct MatrixCoordinateSystemCreator: CoordinateSystemCreator {
    func create(_ ecModel: GlobalModel, _ api: ExtensionAPI) -> [CoordinateSystemMaster] {
        return Matrix.create(ecModel, api).map { $0 as CoordinateSystemMaster }
    }
    var dimensions: [DimensionName]? { Matrix.dimensions }                     // static dimensions = ["x","y","value"].
    func getDimensionsInfo() -> [DimensionDefinitionLoose]? { Matrix.getDimensionsInfo() }
}

// ============================================================================
// Stand-in axis models (see the axisModelCreator NOTE in the file header).
// These are the documented equivalent of the classes `axisModelCreator` would generate for
// `xAxis.<type>` / `yAxis.<type>`. They read `axis.data` for category ordinal metadata.
// ============================================================================

/// Resolve the axis sub-type, then merge the per-type `axisDefault` (show:true + axisLine/axisTick/
/// axisLabel/splitLine sub-defaults) UNDER the model's own option, so `axisModel.get("show")` / the
/// AxisBuilder's sub-option reads resolve. This stands in for the `mergeDefaultAndTheme` of the
/// `AxisModel` that upstream's `axisModelCreator` generates.
///
/// The `option.type = getAxisType(option)` WRITE-BACK is load-bearing, not bookkeeping: upstream an
/// axis carrying `data` but no explicit `type` IS a category axis, and that resolved type is what
/// `axisHelper.determineAxisType` (→ the scale) and `optionUpdated` (→ OrdinalMeta) read back off the
/// option. Without it every type-less axis degraded to `value`, so any option written the way the
/// official examples write them (`xAxis: { data: [...] }`) drew an empty value axis.
/// Overwrite=false → user option wins; nested dicts deep-merge (util.merge).
private func mergeAxisDefaults(_ model: CartesianAxisModel) {
    guard var opt = model.option as? [String: Any] else { return }
    let axisType = getAxisType(opt)   // option.type || (option.data ? 'category' : 'value')
    opt["type"] = axisType
    if let def = axisDefault.option[axisType] as? [String: Any] {
        _ = util.merge(&opt, def, false)
    }
    model.option = opt
}

/// `getCategories` of coord/axisModelCreator.swift. The axis `data` can be an array of any type, e.g. `[String]`;
/// it is converted once (`rawCategories`, cleared when the option is updated) and not on each call.
private func axisCategories(
    _ model: CartesianAxisModel, _ rawData: Bool?, _ ordinalMeta: OrdinalMeta?,
    _ rawCategories: inout [OrdinalRawValue]??
) -> [OrdinalRawValue]? {
    guard let option = model.option as? [String: Any], (option["type"] as? String) == "category" else { return nil }
    if rawData != true { return ordinalMeta?.categories }
    if let rawCategories = rawCategories { return rawCategories }
    let data = option["data"] as? [OrdinalRawValue]
    rawCategories = .some(data)
    return data
}

/// `xAxis` model. `static type = 'xAxis'` so `ComponentModel.registerClass` keys it correctly.
final class EChartsXAxisModel: CartesianAxisModel, AxisModelExtendedInCreator {
    override class var type: ComponentFullType { return "xAxis" }
    private var __ordinalMeta: OrdinalMeta?
    private var __rawCategories: [OrdinalRawValue]??   // Swift-only, see `axisCategories`
    override func mergeDefaultAndTheme(_ option: ModelOption?, _ ecModel: GlobalModel?) {
        mergeAxisTheme(option, ecModel)
        super.mergeDefaultAndTheme(option, ecModel)
    }
    override func optionUpdated(_ n: ModelOption?, _ isInit: Bool) {
        super.optionUpdated(n, isInit)
        mergeAxisDefaults(self)
        __rawCategories = nil
        if (self.option as? [String: Any])?["type"] as? String == "category" {
            __ordinalMeta = OrdinalMeta.createByAxisModel(self)
        }
    }
    override func getCategories(_ rawData: Bool?) -> [OrdinalRawValue]? {
        return axisCategories(self, rawData, __ordinalMeta, &__rawCategories)
    }
    // AxisModelExtendedInCreator: category axes always have their meta built in optionUpdated;
    //   value/time/log axes never call getOrdinalMeta (createScaleByModel only reads it for 'category').
    func getOrdinalMeta() -> OrdinalMeta { return __ordinalMeta ?? OrdinalMeta.createByAxisModel(self) }
    func updateAxisBreaks(_ payload: BaseAxisBreakPayload) -> AxisBreakUpdateResult {
        return AxisBreakUpdateResult(breaks: [])   // TODO: component/axis/axisBreakHelper.ts is not ported.
    }
}

/// `yAxis` model (value axis in a vertical bar chart; symmetric to `EChartsXAxisModel`).
final class EChartsYAxisModel: CartesianAxisModel, AxisModelExtendedInCreator {
    override class var type: ComponentFullType { return "yAxis" }
    private var __ordinalMeta: OrdinalMeta?
    private var __rawCategories: [OrdinalRawValue]??   // Swift-only, see `axisCategories`
    override func mergeDefaultAndTheme(_ option: ModelOption?, _ ecModel: GlobalModel?) {
        mergeAxisTheme(option, ecModel)
        super.mergeDefaultAndTheme(option, ecModel)
    }
    override func optionUpdated(_ n: ModelOption?, _ isInit: Bool) {
        super.optionUpdated(n, isInit)
        mergeAxisDefaults(self)
        __rawCategories = nil
        if (self.option as? [String: Any])?["type"] as? String == "category" {
            __ordinalMeta = OrdinalMeta.createByAxisModel(self)
        }
    }
    override func getCategories(_ rawData: Bool?) -> [OrdinalRawValue]? {
        return axisCategories(self, rawData, __ordinalMeta, &__rawCategories)
    }
    func getOrdinalMeta() -> OrdinalMeta { return __ordinalMeta ?? OrdinalMeta.createByAxisModel(self) }
    func updateAxisBreaks(_ payload: BaseAxisBreakPayload) -> AxisBreakUpdateResult {
        return AxisBreakUpdateResult(breaks: [])   // TODO: component/axis/axisBreakHelper.ts is not ported.
    }
}

// ============================================================================
// Capturing registrar for the axis-statistics PROCESSOR and for the processors of `echarts.use`.
// The bar cross-series layout (`layout/barGrid.swift`) reads <axis, series> statistics that are
// computed by a processor registered via `registerBarGridAxisHandlers(registers)`. The base
// `EChartsExtensionInstallRegisters.registerProcessor` is a no-op stub, so this subclass captures
// the registered `overallReset` closures; the driver runs them in the data-processor stage.
// (Calling `registerBarGridAxisHandlers` ALSO populates the module-global `clientsForLookup` in
// axisStatistics.swift — that side effect is what makes the statistics collect the bar client.)
// ============================================================================
final class EChartsInstallRegisters: EChartsExtensionInstallRegisters {
    var capturedProcessors: [(priority: Double, overallReset: (GlobalModel) -> Void)] = []
    override func registerProcessor(_ priority: Double, _ processor: AxisStatProcessorRegistration) {
        capturedProcessors.append((priority, processor.overallReset))
    }
}

// ============================================================================
// dispatchAction option. Upstream `dispatchAction(payload, opt?)` where
//   `opt?: boolean | { silent?: boolean, flush?: boolean | undefined }`.
//   Swift has no union type; the object form is modeled as this struct, and the bare-boolean
//   convenience (`dispatchAction(payload, DispatchActionOpt(true))`) mirrors upstream's
//   `if (!isObject(opt)) opt = {silent: !!opt}`.
// ============================================================================
public struct DispatchActionOpt {
    public var silent: Bool
    public var flush: Bool?
    public init(silent: Bool = false, flush: Bool? = nil) {
        self.silent = silent
        self.flush = flush
    }
    /// Convenience for the upstream bare-boolean form (`dispatchAction(payload, true)` == silent).
    public init(_ silent: Bool) {
        self.silent = silent
        self.flush = nil
    }
}

// ============================================================================
// The CHART EVENT BUS — ported from echarts.ts:328-353 + `class ECharts extends Eventful`.
//
// upstream:
//   type EventMethodName = 'on' | 'off';
//   function createRegisterEventWithLowercaseECharts(method) { ... }
//   function createRegisterEventWithLowercaseMessageCenter(method) { ... }
//   function toLowercaseNameAndCallEventful(host, method, args) {
//       // `args[0]` is event name. Event name is all lowercase.
//       args[0] = args[0] && args[0].toLowerCase();
//       return Eventful.prototype[method].apply(host, args);
//   }
//   class MessageCenter extends Eventful {}
//   messageCenterProto.on  = createRegisterEventWithLowercaseMessageCenter('on');
//   messageCenterProto.off = createRegisterEventWithLowercaseMessageCenter('off');
//
// The `on`/`off` prototype REWRITE is upstream's way of lowercasing the event name on the way in
// (registered event types are always lowercase — see `registerAction`'s `createEventType`). Here that
// is simply what `MessageCenter.on/off` and `ECharts.on/off` do inline.
//
// note (CONVENTIONS §2): ZRenderKit's `Eventful` is a `final class` (upstream applies it as a
//   MIXIN to Element via `applyMixin`), so `extends Eventful` becomes COMPOSITION + forwarding — the
//   same shape `Element`/`Handler`/`ZRender` already use.
// ============================================================================

// upstream: `class MessageCenter extends Eventful {}` — the INTERNAL bus. Actions publish their event
//   here (`doDispatchAction`: `messageCenter.trigger(eventObj.type, eventObj)`), and `_initEvents`
//   re-publishes every registered public event type onto the USER-facing `ECharts` bus. The indirection
//   is what `connect` (cross-chart event mirroring) hooks into — see `connectionEventRevertMap`.
final class MessageCenter {

    private let _eventful = Eventful()

    // `args[0]` is event name. Event name is all lowercase.
    private static func toLowercaseName(_ event: String) -> String { return event.lowercased() }

    @discardableResult
    func on(_ event: String, _ handler: @escaping EventCallback, _ context: AnyObject? = nil) -> MessageCenter {
        _eventful.on(MessageCenter.toLowercaseName(event), handler, context)
        return self
    }

    @discardableResult
    func off(_ eventType: String? = nil, _ handler: EventCallback? = nil) -> MessageCenter {
        _eventful.off(eventType.map(MessageCenter.toLowercaseName), handler)
        return self
    }

    @discardableResult
    func trigger(_ eventType: String, _ args: Any?...) -> MessageCenter {
        // Forward by arg count (Swift cannot splat a variadic into another variadic). The message
        //   center only ever carries ONE packed event object, so 0/1 covers every upstream path.
        if args.isEmpty {
            _eventful.trigger(eventType)
        }
        else {
            _eventful.trigger(eventType, args[0])
        }
        return self
    }
}

// upstream echarts.ts:2864 — const MOUSE_EVENT_NAMES: ZRElementEventName[] = [...]
let MOUSE_EVENT_NAMES: [String] = [
    "click", "dblclick", "mouseover", "mouseout", "mousemove",
    "mousedown", "mouseup", "globalout", "contextmenu"
]

// ============================================================================
// The ECharts driver.
// ============================================================================

/// The chart instance: option in, scene graph (`getRoot()`) out.
///
/// **Threading.** EChartsKit and ZRenderKit are not thread safe, like the single-threaded JavaScript they are
/// translated from. All charts of a process share registries, id counters and per-object stores, so using two
/// different charts on two threads at the same time is as wrong as using one. Call everything from one thread
/// at a time, and from the main thread as soon as a chart is shown: its animation, its delayed actions and its
/// events run there. The static functions (`registerTheme`, `registerMap`, `registerAction`, ...) follow the
/// same rule; call them before the first chart is created. A debug build logs an error when it sees two threads
/// inside the library at the same time.
public final class ECharts: EChartsType {

    // ---- owned state (mirrors the private fields on upstream `ECharts`) ----
    private var _model: GlobalModel?                             // upstream: this._model
    private var _coordSysMgr = CoordinateSystemManager()         // upstream: this._coordSysMgr
    private var _api: ExtensionAPI!                              // upstream: this._api
    private var _width: Double
    private var _height: Double
    /// The ARIA label string generated during `update()` (upstream `visual/aria.ts` writes it to the
    /// container DOM's `aria-label`; captured here since there is no DOM). Exposed via `getAriaLabel()`.
    private var _ariaLabel: String?

    // ---- theme / locale (mirrors upstream `ECharts._theme` resolution in `echarts.init`) ----
    /// The theme passed to `init` — a `String` (a name registered via `registerTheme`) or a
    /// `[String: Any]` theme object — or the one set later by `setTheme`. Resolved to a dict in
    /// `setOption` and handed to `GlobalModel.init`, which merges it into the option via `mergeTheme`.
    /// Upstream `echarts.init`.
    private var _userTheme: Any?
    /// The locale passed to `init` — a `String` lang name (registered via `registerLocale`) or a
    /// `[String: Any]` locale object. Defaults to `locale.SYSTEM_LANG` (EN). Upstream `echarts.init`.
    private let _userLocale: Any?

    /// The flattened, z-sorted display list (upstream: `zr.storage`). A host painter consumes this.
    public let storage = Storage()
    /// The ec root `Group` — all view groups are added here (upstream: elements added to `zr`).
    public let root = Group()

    // View registries. Upstream: `_componentsViews`/`_componentsMap`/`_chartsViews`/`_chartsMap`.
    // (`_componentsViews` internal — reachable from @testable tests to assert a rendered view's state.)
    var _componentsViews: [ComponentView] = []
    private var _chartsViews: [ChartView] = []
    // The groups of the chart views that this update has removed. `Element.parent` is weak, so without them the
    // old elements would have lost the transform of their containers when 'series:transition' reads it.
    private var _removedChartGroups: [Group] = []

    // upstream: getLabelManager(api).labelManager (label/installLabelLayout.ts)
    private let _labelManager = LabelManager()
    // viewId → view (upstream keyed by `'_ec_' + model.id + '_' + model.type`).
    private var _componentsMap: [String: ComponentView] = [:]
    private var _chartsMap: [String: ChartView] = [:]

    // The full-canvas background rect (upstream zr.setBackgroundColor). Each render makes a new one and
    // removes the old one: `root` keeps its children.
    private var _bgRect: Rect?

    // The Scheduler task/pipeline graph (upstream `this._scheduler`), created in `init`. `prepare`
    //   (re)builds the per-series pipelines and the stage tasks; `update` performs the data and the
    //   processor stages through it. The visual, layout and render stages do not use it, see
    //   `buildVisualHandlers`.
    private var _scheduler: Scheduler!

    // Test-only accessors (assert reuse identity across setOption; assert no view duplication).
    var testModel: GlobalModel? { _model }
    var testChartViews: [ChartView] { _chartsViews }
    var testComponentViews: [ComponentView] { _componentsViews }
    /// The driver's own ExtensionAPI (so tests drive hooks with the real instance, not a throwaway).
    var testApi: ExtensionAPI? { _api }
    // To assert the Scheduler pipelines (one per series).
    var testScheduler: Scheduler? { _scheduler }

    // ---- action-dispatch state (mirrors upstream `ECharts` action fields) ----
    /// Actions dispatched WHILE a render/update cycle is in progress are queued here and drained
    /// after it finishes (upstream: `private _pendingActions: Payload[] = []`).
    private var _pendingActions: [Payload] = []
    /// Upstream stores this under `EC_UPDATE_CYCLE_VERSION_KEY`. It says whether a rendering result is outdated.
    fileprivate private(set) var __mainProcessVersion = 1.0
    /// Re-entrancy guard: true while an update cycle runs (`setOption`, `setTheme`, `resize`,
    /// `appendData`, `doDispatchAction`). Upstream stores this under the symbol-ish key
    /// `IN_EC_CYCLE_KEY` (`'__flagInMainProcess'`).
    private var _inEcCycle = false {
        didSet {
            if !_inEcCycle && _disposeAfterCycle {
                dispose()
            }
        }
    }
    // `dispose` called from inside an update (for example from a formatter) waits until the update
    //   has finished. Upstream tears the chart down at once and the rest of the update throws; here that would
    //   end the process.
    private var _disposeAfterCycle = false
    /// Upstream `STATUS_NEEDS_UPDATE_KEY`: interaction helpers mutate only ECharts state flags;
    /// `applyChangedStates` applies them to the zrender elements in one storage traversal.
    private var _statusNeedsUpdate = false
    /// The zr whose frames call `_onframe`.
    private weak var _zrWithEvents: ZRenderType?
    /// Instance lifecycle flag (upstream: `private _disposed: boolean`). Set by `dispose()`; guards the
    /// public API entry points (upstream logs `disposedWarning` and early-returns when set).
    private var _disposed = false

    // ---- the chart event bus (upstream: `class ECharts extends Eventful<ECEventDefinition>`) ----
    /// upstream: `protected _$eventProcessor: never` — really an `ECEventProcessor`, whose `eventInfo`
    /// is written before each `trigger` so the query filter (`chart.on('click', {seriesIndex: 1}, …)`)
    /// can match the event against the source model/view.
    private let _$eventProcessor = ECEventProcessor()
    /// upstream: `super(new ECEventProcessor())` — the Eventful `ECharts` IS. Composed, not inherited
    /// (`Eventful` is final here; CONVENTIONS §2 — same shape as `Element`/`Handler`/`ZRender`).
    /// `lazy` only because it reads a sibling stored property (Swift forbids that in phase-1 init).
    private lazy var _eventful: Eventful = Eventful(self._$eventProcessor.asEventProcessor())
    /// upstream: `private _messageCenter: MessageCenter`.
    private let _messageCenter = MessageCenter()

    // upstream: echarts.init(dom, theme?, opts?) — `theme` is a registered name or a theme object,
    //   `opts.locale` a registered lang name or a locale object. Both are optional; nil theme merges
    //   nothing, nil locale resolves to `locale.SYSTEM_LANG` (EN).
    public init(width: Double, height: Double, theme: Any? = nil, locale: Any? = nil) {
        self._width = width
        self._height = height
        self._userTheme = theme
        self._userLocale = locale
        ECharts.beginEntry("init")
        defer { ECharts.endEntry() }
        ECharts.installOnce()
        // `_api` needs `self`; all stored properties are initialized above, so it is safe now.
        self._api = EChartsExtensionAPI(ec: self)

        // upstream sorts `visualFuncs` / `dataProcessorFuncs` by priority here. The two lists are
        //   assembled in the order the stages run in, see `buildDataProcessorHandlers`.
        self._scheduler = Scheduler(self, _api, ECharts.buildDataProcessorHandlers(), buildVisualHandlers())

        // Init mouse events. (upstream: `this._initEvents()` in the constructor — its zr half needs a
        //   live zrender, which this driver does not own; see `_initEvents` / `_initZrEvents`.)
        self._initEvents()
    }

    // ------------------------------------------------------------------------
    // Debug check of the threading rule in the class comment. It only reports calls that really overlap, so
    //   work that moves from one thread to another is fine. There is no lock: the check may miss an overlap.
    // ------------------------------------------------------------------------
    private static var _entryDepth = 0
    private static var _entryThread: pthread_t?
    private static var _entryOverlapReported = false

    private static func beginEntry(_ name: String) {
        guard __DEV__, !_entryOverlapReported else { return }
        if _entryDepth > 0, let thread = _entryThread, pthread_equal(thread, pthread_self()) == 0 {
            // The counters are not reliable from here on.
            _entryOverlapReported = true
            log.error("`\(name)` is called while another thread is inside EChartsKit. "
                + "The charts are not thread safe, use them from the main thread.")
            return
        }
        _entryThread = pthread_self()
        _entryDepth += 1
    }

    private static func endEntry() {
        guard __DEV__, !_entryOverlapReported else { return }
        _entryDepth -= 1
    }

    // ------------------------------------------------------------------------
    // Theme registry. Upstream echarts.ts keeps a module-level `themeStorage` map and
    //   `registerTheme(name, theme)` writes to it; `init(dom, theme)` looks a string theme up there.
    //   upstream (module bottom): registerTheme('default', {}); registerTheme('dark', darkTheme);
    //   Swift has no module side effects, so the built-in themes are the initial value: they are there
    //   before the first chart is created and a later `registerTheme` of the app always wins.
    // ------------------------------------------------------------------------
    private static var _themeStorage: [String: [String: Any]] = [
        "default": [:],
        "dark": darkTheme.theme,
        // Broadened built-in theme spread (ported from upstream/echarts/theme/*.js extension themes).
        "vintage": vintageTheme.theme,
        "macarons": macaronsTheme.theme
    ]

    // upstream: export function registerTheme(name: string, theme: ThemeOption)
    public static func registerTheme(_ name: String, _ theme: [String: Any]) {
        _themeStorage[name] = normalizeOption(theme)
    }

    // ------------------------------------------------------------------------
    // Loading-effect registry. Upstream echarts.ts keeps a module-level `loadingEffects` map
    //   (echarts.ts:2907) and `registerLoading(name, loadingFx)` (echarts.ts:3290) writes to it.
    //   TODO: nothing reads the map, `showLoading` / `hideLoading` (echarts.ts:1518-1560) and the built-in
    //   effect (`loading/default.ts`) are not ported. `LoadingEffect` (util/types.swift) has to extend
    //   `Element` first, upstream adds the effect to the zr.
    // ------------------------------------------------------------------------
    private static var loadingEffects: [String: LoadingEffectCreator] = [:]

    // upstream: export function registerLoading(name: string, loadingFx: LoadingEffectCreator): void
    public static func registerLoading(_ name: String, _ loadingFx: @escaping LoadingEffectCreator) {
        ECharts.loadingEffects[name] = loadingFx
    }

    // upstream (_updateTheme): theme = isString(theme) ? themeStorage[theme] : theme
    //   upstream resolves the theme and the locale once in the constructor. Here a name is looked
    //   up when a model is created, so an app may also register it between `init` and the first `setOption`.
    //   TODO: upstream also runs `backwardCompat(theme, true)` on the theme.
    private func resolveTheme() -> [String: Any] {
        if let name = _userTheme as? String {
            return ECharts._themeStorage[name] ?? [:]
        }
        return normalizeOption((_userTheme as? [String: Any]) ?? [:])
    }

    // upstream (echarts.init): createLocaleObject(opts.locale || SYSTEM_LANG)
    private func resolveLocale() -> [String: Any] {
        let arg: Any = _userLocale ?? EChartsKit.locale.SYSTEM_LANG
        return EChartsKit.locale.createLocaleObject(arg)
    }

    // ------------------------------------------------------------------------
    // Public map registration facade. Upstream echarts.ts re-exports
    //   `registerMap = mapDataStorage.registerMap` (the geo source manager). A GeoJSON must be
    //   registered under a name BEFORE any `geo: { map: <name> }` option is set. Forwards to
    //   `geoSourceManager.registerMap` (the reachable entry point).
    // ------------------------------------------------------------------------
    public static func registerMap(
        _ mapName: String,
        _ rawDef: Any?,
        _ rawSpecialAreas: GeoSpecialAreas? = nil
    ) {
        geoSourceManager.registerMap(mapName, rawDef, rawSpecialAreas)
    }

    // upstream: echarts.getMap = mapDataStorage.getMapForUser
    public static func getMap(_ mapName: String) -> GeoMapForUser? {
        return geoSourceManager.getMapForUser(mapName)
    }

    // ------------------------------------------------------------------------
    // Option preprocessors. `OptionManager` runs them on the base option and on every timeline and media
    //   option before these are merged.
    //   upstream: const optionPreprocessorFuncs: OptionPreprocessor[] = [];
    //   The built-in ones are listed in the order in which upstream's installs register them.
    // ------------------------------------------------------------------------
    private(set) static var optionPreprocessorFuncs: [OptionPreprocessor] = [
        // registerPreprocessor(backwardCompat);   (module bottom, so it comes first)
        // TODO: only the pie/gauge part of preprocessor/backwardCompat.ts is ported (deprecated
        //   edge-aligned label `margin` → `edgeDistance`). The rest (compatStyle, `series` array
        //   normalization, bar/graph/map/treemap/tree legacy names) is missing, and `_updateTheme`
        //   does not run it on the theme.
        { option, _ in pieBackwardCompat(&option) },
        // component/grid/installSimple.ts
        { option, _ in
            // Only create grid when need
            if isPresent(option["xAxis"]) && isPresent(option["yAxis"]) && !isPresent(option["grid"]) {
                option["grid"] = [String: Any]()
            }
        },
        // chart/radar/install.ts
        { option, _ in radarBackwardCompat(&option) },
        // coord/parallel/install.ts
        { option, _ in parallelPreprocessor(&option) },
        // chart/candlestick/install.ts
        { option, _ in candlestickPreprocessor(&option) },
        // component/axisPointer/install.ts
        { option, _ in
            // Always has a global axisPointerModel for default setting.
            if !isPresent(option["axisPointer"])
                || ((option["axisPointer"] as? [Any])?.isEmpty ?? false) {
                option["axisPointer"] = [String: Any]()
            }

            // Normalize to array to avoid object mergin. But if link
            // is not set, remain null/undefined, otherwise it will
            // override existent link setting.
            if var axisPointer = option["axisPointer"] as? [String: Any],
                isPresent(axisPointer["link"]), let link = axisPointer["link"], !util.isArray(link) {
                axisPointer["link"] = [link]
                option["axisPointer"] = axisPointer
            }
        },
        // component/graphic/install.ts
        { option, _ in graphicOptionPreprocessor(&option) },
        // component/brush/install.ts
        { option, isNew in brushPreprocessor(&option, isNew) },
        // component/timeline/install.ts. The merge of `options[currentIndex]` over the base option is
        //   not done here but by OptionManager.
        { option, _ in timelinePreprocessor(&option) },
        // component/marker/installMark{Point,Line,Area}.ts
        { option, _ in markPointPreprocessor(&option) },
        { option, _ in markLinePreprocessor(&option) },
        { option, _ in markAreaPreprocessor(&option) },
        // component/visualMap/installCommon.ts
        { option, _ in visualMapPreprocessor(&option) },
        // component/aria/install.ts. Runs before `GlobalModel.initBase` stamps the `aria.enabled`
        //   default, so that a legacy `aria: {show: false}` is honored.
        { option, _ in ariaPreprocessor(&option) }
    ]

    /// Register option preprocessor.
    // upstream: export function registerPreprocessor(preprocessorFunc: OptionPreprocessor): void
    //   upstream ignores a function that is already in the list. Swift closures have no
    //   identity, so registering one twice runs it twice.
    public static func registerPreprocessor(_ preprocessorFunc: @escaping OptionPreprocessor) {
        optionPreprocessorFuncs.append { option, isTheme in
            preprocessorFunc(&option, isTheme)
            // The option was converted before the preprocessors run. This converts what `preprocessorFunc` added.
            option = normalizeOption(option)
        }
    }

    // JS truthiness of a component option: absent and JSON `null` count as not declared.
    private static func isPresent(_ v: Any?) -> Bool {
        return v != nil && !(v is NSNull)
    }

    // ------------------------------------------------------------------------
    // Registration (idempotent). Replaces upstream's `install(registers)` functions.
    // ------------------------------------------------------------------------
    private static var _installed = false
    /// The one registrar of the built-in features and of `echarts.use`, as upstream's `extensionRegisters`.
    static let _registers = EChartsInstallRegisters()
    // The bar cross-series layout handler (created once; run each layout stage).
    private static let _barLayoutHandler: StageHandler = createCrossSeriesLayoutHandler(SERIES_TYPE_BAR)
    // The bar PER-ITEM layout handler (upstream `registerLayout(PROGRESSIVE_LAYOUT, ...)`). Despite the
    //   name, this is the layout that computes each bar's x/y/width/height and calls `data.setItemLayout`
    //   (barGrid.swift `createProgressiveLayout`'s progress executor) — it runs for EVERY bar series, not
    //   only large/progressive ones. `BarView.getLayoutCartesian2D` reads that item layout back, so
    //   without running this handler no bar has a shape and `BarView` emits zero Rects.
    private static let _barProgressiveLayoutHandler: StageHandler = createProgressiveLayout(SERIES_TYPE_BAR)
    // The pictorialBar cross-series + per-item layout handlers (upstream chart/bar/installPictorialBar.ts
    //   `registerLayout(VISUAL.LAYOUT, createCrossSeriesLayoutHandler(pictorialBar))` +
    //   `registerLayout(PROGRESSIVE_LAYOUT, createProgressiveLayout(pictorialBar))`). Same role as the two
    //   bar handlers above, but gated on the 'pictorialBar' series type — they set bandWidth/offset/size
    //   and then each item's rect x/y/width/height, which PictorialBarView reads via data.getItemLayout.
    private static let _pictorialBarLayoutHandler: StageHandler = createCrossSeriesLayoutHandler(SERIES_TYPE_PICTORIAL_BAR)
    private static let _pictorialBarProgressiveLayoutHandler: StageHandler = createProgressiveLayout(SERIES_TYPE_PICTORIAL_BAR)
    // The dataSample down-sampling processors (upstream bar `install.ts` + line `install.ts` each
    //   `registerProcessor(PRIORITY.PROCESSOR.STATISTIC, dataSample(seriesType))`). One per series type
    //   that supports sampling; created once and run per matching series in the data-processor stage.
    static let _dataSamplers: [StageHandler] = [
        dataSample(SERIES_TYPE_BAR),
        dataSample(SERIES_TYPE_LINE)
    ]
    // The negativeDataFilter processors (upstream pie `install.ts` `registerProcessor(negativeDataFilter('pie'))`).
    static let _negativeDataFilters: [StageHandler] = [
        negativeDataFilter(SERIES_TYPE_PIE)
    ]
    // The DATA-ITEM legend filter processors (upstream `registerProcessor(dataFilter(SERIES_TYPE))` in
    //   chart/{pie,funnel,radar,themeRiver,chord}/install.ts). Each drops the data items whose NAME is
    //   unselected in a legend — legend show/hide for charts whose legend entries are data-item names
    //   (pie slices / radar polygons / funnel items / streams), not the series name. Run per matching
    //   series in the data-processor stage (like negativeDataFilter), BEFORE the layout/visual/view stages.
    static let _dataFilters: [StageHandler] = [
        legendDataFilter(SERIES_TYPE_PIE),
        legendDataFilter(SERIES_TYPE_FUNNEL),
        legendDataFilter(SERIES_TYPE_RADAR),
        legendDataFilter(SERIES_TYPE_THEME_RIVER),
        legendDataFilter(SERIES_TYPE_CHORD)
    ]

    // ========================================================================
    // Wraps the data processors into `StageHandlerInternal`s the Scheduler can run.
    // upstream collects them with `registerProcessor(priority, processor)` and sorts by `__prio`
    //   (`prioritizeProcessors`). The list below is written down in that order, and `_performStageTasks` runs it
    //   as it stands. Only the captured processors of `_registers` are sorted in by priority.
    // ========================================================================
    private static let PRIORITY_PROCESSOR_SERIES_FILTER = 800.0
    // In the current impl, "data stack" will modifies the original "series data extent". Some data
    // processors rely on the stack result dimension to calculate extents. So data stack
    // should be in front of other data processors.
    private static let PRIORITY_PROCESSOR_DATASTACK = 900.0
    // AXIS_STATISTICS should be after SERIES_FILTER, as it may change the statistics result (like min gap).
    // AXIS_STATISTICS should be before filter (dataZoom), as dataZoom require the result in "containShape" calculation.
    static let PRIORITY_PROCESSOR_AXIS_STATISTICS = 920.0
    // `PRIORITY_PROCESSOR_FILTER` is typically used by `dataZoom` (see `AxisProxy`), which relies
    // on the initialized "axis extent".
    private static let PRIORITY_PROCESSOR_FILTER = 1000.0
    private static let PRIORITY_PROCESSOR_DEFAULT = 2000.0
    private static let PRIORITY_PROCESSOR_STATISTICS = 5000.0
    // NOTICE: Data processors above block the stream (especially time-consuming processors like data filters).

    private static func _mkOverallHandler(_ prio: Double,
                                          _ reset: @escaping StageHandlerOverallReset) -> StageHandlerInternal {
        var h = StageHandler()
        h.overallReset = reset
        return StageHandlerInternal(uid: component.getUID("stageHandler"), visualType: nil,
                                    __prio: prio, __raw: h, isVisual: nil, isLayout: nil, handler: h)
    }

    private static func _mkHandler(_ prio: Double, _ h: StageHandler) -> StageHandlerInternal {
        return StageHandlerInternal(uid: component.getUID("stageHandler"), visualType: nil,
                                    __prio: prio, __raw: h, isVisual: nil, isLayout: nil, handler: h)
    }

    /// The data-processor StageHandlers the Scheduler runs in `performDataProcessorTasks`.
    static func buildDataProcessorHandlers() -> [StageHandlerInternal] {
        var list: [StageHandlerInternal] = []

        // legendFilter — series show/hide. Before dataStack, which "Should be executed after series is
        //    filtered": it must not stack over a series the legend hides.
        list.append(_mkOverallHandler(PRIORITY_PROCESSOR_SERIES_FILTER, { ecModel, _, _ in legendFilter(ecModel) }))
        list.append(_mkOverallHandler(PRIORITY_PROCESSOR_DATASTACK, { ecModel, _, _ in dataStack(ecModel) }))
        // dataZoom. StageHandler with getTargetSeries (the AxisProxy-creation side-effect, which runs at
        //    prepareStageTasks time — safe: AxisProxy reads only models) + overallReset (window calc + filter).
        //
        //    MUST run AFTER legendFilter, and this is load-bearing rather than cosmetic. `AxisProxy.reset`
        //    is the FIRST caller of `scaleRawExtentInfoCreate(axis, …FROM_DATA_ZOOM)` for every
        //    dataZoom-controlled axis, and that function early-returns once `scale.rawExtentInfo` exists
        //    (coord/scaleRawExtentInfo.swift) — so whatever extent it computes is FROZEN for the update;
        //    the later `Grid.update()` pass cannot correct it. Running it before legendFilter therefore
        //    unions in the extent of a series the user has just hidden: `isBlank` stays false and the axis
        //    keeps painting ticks, labels, splitLines and dataZoom range labels for a grid with no series
        //    left.
        list.append(_mkHandler(PRIORITY_PROCESSOR_FILTER, dataZoomProcessor))
        // dataFilter — data-item legend show/hide (per-series); negativeDataFilter (per-series).
        for h in ECharts._dataFilters { list.append(_mkHandler(PRIORITY_PROCESSOR_DEFAULT, h)) }
        for h in ECharts._negativeDataFilters { list.append(_mkHandler(PRIORITY_PROCESSOR_DEFAULT, h)) }
        list.append(_mkHandler(PRIORITY_PROCESSOR_DEFAULT, graphCategoryFilterStageHandler))
        // Down sample after filter (per-series).
        for h in ECharts._dataSamplers { list.append(_mkHandler(PRIORITY_PROCESSOR_STATISTICS, h)) }
        list.append(_mkHandler(PRIORITY_PROCESSOR_STATISTICS, mapDataStatisticStageHandler))
        // axisPointer coordSysAxesInfo. Global overall; stashes the association tree.
        list.append(_mkOverallHandler(PRIORITY_PROCESSOR_STATISTICS, { ecModel, api, _ in
            if let apModel = ecModel.getComponent("axisPointer") as? AxisPointerModel {
                apModel.coordSysAxesInfo = collect(ecModel, api)
            }
        }))
        // The axis statistics and the processors of extensions. Only the overallReset was captured by
        //    EChartsInstallRegisters.registerProcessor, so wrap each as a global overall (no seriesType).
        for (priority, overallReset) in ECharts._registers.capturedProcessors {
            list.insert(
                _mkOverallHandler(priority, { ecModel, _, _ in overallReset(ecModel) }),
                at: list.firstIndex { $0.__prio > priority } ?? list.count
            )
        }
        return list
    }

    /// The visual StageHandlers the Scheduler would run in `performVisualTasks`. Empty: the driver calls the
    /// visual, layout and render stages directly, see `performVisualTasks(_:_:_:)` for the reason.
    // TODO: run them through the Scheduler. Progressive rendering needs it.
    func buildVisualHandlers() -> [StageHandlerInternal] {
        return []
    }

    static func installOnce() {
        if _installed { return }
        _installed = true

        // The built-in locales and themes are the initial value of their registries (core/locale.swift and
        //   `_themeStorage`), so that nothing registered by the app is overwritten here.

        // -- features/index.ts `use(install)` for the AxisBreak feature -- registers the concrete
        //   scale-break helper (scale/breakImpl.ts `installScaleBreakHelper`). Idempotent; enables the
        //   `xxxAxis.breaks` option. Non-broken axes stay byte-identical (empty breaks => brk stays nil).
        installScaleBreakHelper()

        // The blocks below follow the order in which upstream's `echarts.all.ts` installs the features
        // (a feature that `use`s another one comes after it). `ComponentModel.getAllClassMainTypes()` and
        // `CoordinateSystemManager` hand the registration order on, so it decides the order in which
        // components are created, laid out and painted when their z / zlevel are equal.

        // -- chart/line/install.ts -- registerSeriesModel(LineSeries) + registerChartView(LineView) +
        //   registerLayout(layoutPoints('line', true)), which runs in `render`.
        //   registerProcessor(PROCESSOR.STATISTIC, dataSample(line)) — captured in `_dataSamplers`.
        ComponentModel.registerClass(LineSeriesModel.self)

        // -- chart/bar/install.ts --
        ComponentModel.registerClass(BarSeriesModel.self)                  // registerSeriesModel(BarSeries)
        // registerLayout(VISUAL.LAYOUT, createCrossSeriesLayoutHandler(bar)) → `_barLayoutHandler`.
        // registerLayout(PROGRESSIVE_LAYOUT, createProgressiveLayout(bar)) → `_barProgressiveLayoutHandler`.
        // registerProcessor(PROCESSOR.STATISTIC, dataSample(bar)) — captured in `_dataSamplers` and run
        //   in the data-processor stage (see the `_dataSamplers` loop in the update pipeline).
        registerBarGridAxisHandlers(_registers)   // populates axisStatistics `clientsForLookup` +
                                                  //   captures the axis-statistics processor (see registrar).
                                                  //   NOTE: registers BOTH 'bar' and 'pictorialBar' axis
                                                  //   handlers, so pictorialBar needs no separate call.
        installBarAction(_registers)               // realtimeSort: changeAxisOrder -> category sort mapping.
        // upstream chart/bar/install.ts also `registerBarPolarAxisHandlers(registers, 'bar')`. This
        //   registers the polar-bar axis-statistics client (key "bar|&polar") so `associateSeriesWithAxis`
        //   (called by polarCreator) records each polar bar's BASE axis under that key — which the polar
        //   bar layout (`barLayoutPolar`, run in the layout stage below) reads back via `eachAxisOnKey`
        //   to compute each sector's r0/r/startAngle/endAngle (+ bar width/offset sharing + stacking).
        //   Without it, polar bars have no item layout and BarView emits zero Sectors (empty polar plot).
        registerBarPolarAxisHandlers(_registers, SERIES_TYPE_BAR)

        // -- chart/pie/install.ts (minimal) -- registerSeriesModel(PieSeries) + registerChartView(PieView) +
        //   registerLayout(pieLayout). Pie has NO cartesian coord (coordinateSystemUsage:"box"); PieView reads
        //   its geometry from `data.getItemLayout` populated by the pie layout stage (run in `render`).
        ComponentModel.registerClass(PieSeriesModel.self)
        // Trigger the lazy Swift-global that runs `registerLayOutOnCoordSysUsage` for pie's box coord-sys-usage
        //   (registerLayOutOnCoordSysUsage asserts uniqueness — reference EXACTLY once, here in installOnce).
        _ = pieLayOutOnCoordSysUsageRegistered
        // createLegacyDataSelectAction(SERIES_TYPE_PIE, registers.registerAction);   (pie/install.ts:33)
        //   Registers the pre-v5 pieToggleSelect/pieSelect/pieUnSelect action names, each forwarding to the
        //   modern toggleSelect/select/unselect with the matched `seriesIndex` list.
        dataSelectAction.createLegacyDataSelectAction(SERIES_TYPE_PIE) { type, handler in
            registerAction(type, handler)
        }

        // -- component/grid/installSimple.ts + coord/cartesian --
        ComponentModel.registerClass(GridModel.self)                       // registerComponentModel(GridModel)
        ComponentModel.registerClass(EChartsXAxisModel.self)                  // axisModelCreator(..,'x',..)  (stand-in)
        ComponentModel.registerClass(EChartsYAxisModel.self)                  // axisModelCreator(..,'y',..)  (stand-in)
        CoordinateSystemManager.register("cartesian2d", GridCoordinateSystemCreator()) // registerCoordinateSystem('cartesian2d', Grid)

        // -- chart/scatter/install.ts -- registerSeriesModel(ScatterSeries) + registerChartView(ScatterView) +
        //   registerLayout(layoutPoints('scatter')), which runs in `render`.
        ComponentModel.registerClass(ScatterSeriesModel.self)

        // -- component/radar/install.ts + chart/radar/install.ts (radar coordinate system) --
        //   registerCoordinateSystem('radar', Radar) + registerComponentModel(RadarModel) +
        //   registerComponentView(RadarComponentView) + registerSeriesModel(RadarSeriesModel) +
        //   registerChartView(RadarView) + registerLayout(radarLayoutStageHandler) +
        //   registerPreprocessor(radarBackwardCompat) + registerVisual(legendIcon 'roundRect').
        //   The RadarModel is the coord-sys HOST component (like GridModel); its per-indicator AxisBaseModels
        //   feed the IndicatorAxes the coord builds. `_coordSysMgr.create`/`.update` (update() stages 3/5)
        //   build + update each Radar; the radarLayout stage (run in render()) stores each datum's closed
        //   point ring, which RadarView reads back. The backwardCompat preprocessor runs in setOption.
        //   registerVisual(legendIcon 'roundRect') is mirrored in `performChartVisualStage`, after the global
        //   symbol tasks and on active radar series only.
        CoordinateSystemManager.register("radar", RadarCoordinateSystemCreator()) // registerCoordinateSystem('radar', Radar)
        ComponentModel.registerClass(RadarModel.self)                             // registerComponentModel(RadarModel)
        ComponentModel.registerClass(RadarSeriesModel.self)                       // registerSeriesModel(RadarSeries)

        // -- component/geo/install.ts (geo coordinate system) --
        //   registerCoordinateSystem('geo', geoCreator) + registerComponentModel(GeoModel) +
        //   registerComponentView(GeoView) (factory above) + registerMap/getMap (geoSourceManager).
        //   The geo coord projects [lng, lat] to a pixel via the `View` transform (+ optional projection);
        //   GeoView draws the static GeoJSON region outlines + labels backdrop.
        //   `geoCreator` is the ported singleton `GeoCreator()` (conforms to CoordinateSystemCreator directly).
        //   The actions are registered below, by `installGeoActions`.
        CoordinateSystemManager.register("geo", geoCreator)                         // registerCoordinateSystem('geo', geoCreator)
        ComponentModel.registerClass(GeoModel.self)                                // registerComponentModel(GeoModel)

        // -- chart/map/install.ts (minimal) -- use(installGeo) [geo coord above] +
        //   registerSeriesModel(MapSeries) + registerChartView(MapView) + registerLayout(mapSymbolLayoutStageHandler)
        //   + registerProcessor(PRIORITY.PROCESSOR.STATISTIC, mapDataStatisticStageHandler). Map is a series on
        //   the GEO coordinate system (dependencies ["geo"]); geoCreator's map-series-group path builds an
        //   exclusive Geo for a `series.map` (with `map:<name>`) and injects it as `seriesModel.coordinateSystem`.
        //   The STATISTIC processor (mapDataStatistic) runs in the data-processor stage (stage 4) to merge
        //   multi-series region values + stamp each series' `originalData`/`seriesGroup`; the mapSymbolLayout
        //   stage (run in render) places the per-region legend symbols. MapView draws one CompoundPath per
        //   region, filled by the datum value (visualMap/itemStyle). mapInstall.swift is
        //   commented-only (diffable surface); actual wiring lives here per the geo/heatmap install convention.
        ComponentModel.registerClass(MapSeriesModel.self)                          // registerSeriesModel(MapSeries)
        // createLegacyDataSelectAction('map', registers.registerAction);          (map/install.ts:37)
        //   Registers the pre-v5 mapToggleSelect/mapSelect/mapUnSelect action names (legacy/dataSelectAction.swift).
        dataSelectAction.createLegacyDataSelectAction("map") { type, handler in
            registerAction(type, handler)
        }

        // -- chart/tree/install.ts (minimal) -- registerSeriesModel(TreeSeries) +
        //   registerChartView(TreeView) + registerLayout(treeLayout) + registerVisual(treeVisualStageHandler).
        //   Tree is hierarchical/box-usage (no cartesian coord); TreeView reads each node's x/y from the tree
        //   layout stage. Its dedicated visual stage sets per-node symbol colors (independent of layout).
        ComponentModel.registerClass(TreeSeriesModel.self)

        // -- chart/treemap/install.ts (minimal) -- registerSeriesModel(TreemapSeries) +
        //   registerChartView(TreemapView) + registerLayout(treemapLayout) + registerVisual(treemapVisual).
        //   Treemap is hierarchical/box-usage (no cartesian coord); TreemapView reads each node's rect from
        //   the treemap layout stage, and treemapVisual colors each node FROM that layout (isInView/invisible),
        //   so — like candlestick — the layout MUST run before the visual (both run in `render`).
        ComponentModel.registerClass(TreemapSeriesModel.self)

        // -- chart/graph/install.ts (minimal) -- registerSeriesModel(GraphSeries) +
        //   registerChartView(GraphView) + registerLayout(circular/simpleLayout stage handlers) +
        //   registerProcessor(categoryFilter) + registerVisual(categoryVisual/edgeVisual). Graph is a
        //   coordless network chart (box/view usage); GraphView reads each node's [x,y] and each edge's
        //   [[p1],[p2](,[cp])] from the layout stage (circular or simple, self-gated on the `layout`
        //   option). The category visual colors nodes; the edge visual MUST run AFTER it (edge
        //   source/target stroke reads node fill). categoryFilter (legend-gated processor) runs in the
        //   data-processor stage. All run in `render`/`update` below.
        ComponentModel.registerClass(GraphSeriesModel.self)

        // -- chart/chord/install.ts (minimal) -- registerSeriesModel(ChordSeriesModel) +
        //   registerChartView(ChordView) + registerLayout(PRIORITY.VISUAL.POST_CHART_LAYOUT,
        //   chordCircularLayoutStageHandler) + registerProcessor(dataFilter('chord')). Chord is a
        //   COORDLESS circular flow chart (box usage, no cartesian coord; reuses the ported Graph +
        //   createGraphFromNodeEdge exactly like Sankey/Graph). ChordView reads each node's arc
        //   {cx,cy,r0,r,startAngle,endAngle,clockwise} + each edge's ribbon (s1/s2/t1/t2/angles) from the
        //   circular layout stage (chordCircularLayout). getDataParams/formatTooltip read
        //   `node.getLayout().value` written by the layout, so the layout MUST run first; it runs in
        //   `render`/`update` below. The `dataFilter('chord')` processor (data-item legend show/hide) is
        //   wired via `legendDataFilter(SERIES_TYPE_CHORD)` in `_dataFilters`; see chart/chord/chordInstall.swift.
        ComponentModel.registerClass(ChordSeriesModel.self)

        // -- chart/gauge/install.ts (minimal) -- registerSeriesModel(GaugeSeries) + registerChartView(GaugeView).
        //   Gauge is COORDLESS (no coordinate system, no layout/visual stage): center/radius/startAngle/endAngle
        //   drive geometry directly, and GaugeView computes the axis arc bands, ticks, split lines, pointer,
        //   anchor and title/detail text in `render`. Mirrors how pie/funnel register their series model here
        //   (view keyed by subType in `_chartViewFactories` below); no coord-sys and no separate layout stage.
        ComponentModel.registerClass(GaugeSeriesModel.self)

        // -- chart/funnel/install.ts (minimal) -- registerSeriesModel(FunnelSeries) + registerChartView(FunnelView) +
        //   registerLayout(funnelLayoutStageHandler). Funnel has NO cartesian coord (coordinateSystemUsage:"box",
        //   like pie); FunnelView reads its per-piece polygon `points` from `data.getItemLayout` populated by the
        //   funnel layout stage (run in `render`). Funnel needs no `registerLayOutOnCoordSysUsage` (it reads no
        //   `center`/`getCoord2`; the layout resolves its view rect purely from `createBoxLayoutReference`).
        ComponentModel.registerClass(FunnelSeriesModel.self)

        // -- coord/parallel/install.ts + component/parallel/install.ts + chart/parallel/install.ts --
        //   registerCoordinateSystem('parallel', parallelCoordSysCreator) + registerComponentModel(ParallelModel)
        //   + registerComponentModel(ParallelAxisModel) + axisModelCreator(registers, 'parallel', ParallelAxisModel,
        //   defaultAxisOption) + registerPreprocessor(parallelPreprocessor) + registerComponentView(ParallelView)
        //   + registerComponentView(ParallelAxisView) + registerSeriesModel(ParallelSeriesModel) +
        //   registerChartView(ParallelView[chart]) + registerVisual(PRIORITY.VISUAL.BRUSH, parallelVisual).
        //   ParallelModel is the coord-sys HOST component (dependencies ["parallelAxis"], so parallelAxis
        //   models load first); ParallelAxisModel is registered DIRECTLY under mainType 'parallelAxis' (same
        //   direct-registration shortcut as SingleAxisModel/the polar axis models — no runtime axisModelCreator),
        //   so `getComponent('parallelAxis', …) as! ParallelAxisModel` in the coord + `axis.dim` /
        //   getAreaSelectStyle() in ParallelAxisView resolve end-to-end. `_coordSysMgr.create`/`.update`
        //   (update() stages 3/5) build + update each Parallel; ParallelAxisView draws each axis backdrop (N
        //   registered 'parallelAxis' component views), ParallelView[component] is interaction-only, and the
        //   chart-side ParallelView draws one Polyline per data item. The parallelPreprocessor (creates
        //   parallelAxis components from parallel.parallelAxisDefault) runs in setOption. The actions are
        //   registered below, by `installParallelActions`.
        CoordinateSystemManager.register("parallel", ParallelCoordinateSystemCreator()) // registerCoordinateSystem('parallel', parallelCoordSysCreator)
        ComponentModel.registerClass(ParallelModel.self)                            // registerComponentModel(ParallelModel)
        ComponentModel.registerClass(ParallelAxisModel.self)                        // registerComponentModel(ParallelAxisModel) + axisModelCreator(..,'parallel',..)
        ComponentModel.registerClass(ParallelSeriesModel.self)                      // registerSeriesModel(ParallelSeries)

        // -- chart/sankey/install.ts (minimal) -- registerSeriesModel(SankeySeries) +
        //   registerChartView(SankeyView) + registerLayout(sankeyLayoutStageHandler) +
        //   registerVisual(sankeyVisualStageHandler). Sankey is a COORDLESS flow chart (box usage, no
        //   cartesian coord; reuses the ported Graph + createGraphFromNodeEdge exactly like GraphSeries).
        //   SankeyView reads each node's rect {x,y,dx,dy} + each edge's ribbon {sy,ty,dy} from the box
        //   layout stage (sankeyLayout), and each node's fill from the visual stage (sankeyVisual). The
        //   visual reads `node.getLayout().value` written by the layout, so the layout MUST run first;
        //   both run in `render`/`update` below. The `dragNode` and `sankeyRoam` actions are registered below,
        //   by `installSankeyAction`.
        ComponentModel.registerClass(SankeySeriesModel.self)

        // -- chart/boxplot/install.ts (minimal) -- registerSeriesModel(BoxplotSeries) + registerChartView(BoxplotView)
        //   + registerLayout(boxplotLayoutStageHandler) + registerBoxplotAxisHandlers(registers). Boxplot is a
        //   cartesian2d series (like bar); its colors come from the generic visual stage (visualDrawType:'stroke'),
        //   so it needs NO dedicated visual handler — only the layout stage + axis statistics.
        ComponentModel.registerClass(BoxplotSeriesModel.self)
        registerBoxplotAxisHandlers(_registers)

        // -- chart/candlestick/install.ts (minimal) -- registerSeriesModel(CandlestickSeries) +
        //   registerChartView(CandlestickView) + registerLayout(candlestickLayout) + registerVisual(candlestickVisual)
        //   + registerCandlestickAxisHandlers(registers). Candlestick is a cartesian2d series (like bar): the axis
        //   handlers populate the axisStatistics `clientsForLookup` (bandWidth for candle width). The already-captured
        //   axis-statistics processor (registered once by the bar handlers) picks up the candlestick client too.
        ComponentModel.registerClass(CandlestickSeriesModel.self)
        registerCandlestickAxisHandlers(_registers)

        // -- chart/effectScatter/install.ts (minimal) -- registerChartView(EffectScatterView) +
        //   registerSeriesModel(EffectScatterSeries) + registerLayout(layoutPoints('effectScatter')).
        //   Like scatter, EffectScatterView computes point positions directly from `coord.dataToPoint`
        //   (inlines pointsLayout), so no cross-series layout registrar is needed for the render; the
        //   `pointsLayout("effectScatter")` stage IS run below — its item layout feeds the brush selector.
        //   The animated ripple is SymbolDraw(EffectSymbol) — chart/helper/EffectSymbolElement.swift.
        //   effectScatterInstall.swift is commented-only (diffable surface); actual wiring lives here per the
        //   boxplotInstall/parallelInstall convention.
        ComponentModel.registerClass(EffectScatterSeriesModel.self)

        // -- chart/lines/install.ts (minimal) -- registerChartView(LinesView) +
        //   registerSeriesModel(LinesSeries) + registerLayout(linesLayout) + registerVisual(linesVisual).
        //   `linesLayout` is a SERIES_STAGE_TASK (seriesType 'lines') whose reset→progress writes each line's
        //   per-item layout (`data.setItemLayout(i, pts)`), which LinesView draws. `linesVisual` is driven
        //   directly in `render()` (see the VISUAL comment beside `runSeriesStageHandler(linesVisual, …)`); it
        //   writes ONLY fromSymbol/toSymbol/fromSymbolSize/toSymbolSize and NO color, so the lineStyle→
        //   stroke color still comes from the shared visual/style stage. linesInstall.swift
        //   is commented-only (diffable surface); actual wiring lives here.
        ComponentModel.registerClass(LinesSeriesModel.self)

        // -- chart/heatmap/install.ts (minimal) -- registerSeriesModel(HeatmapSeriesModel) +
        //   registerChartView(HeatmapView) (view keyed by subType 'heatmap' below). Cell fill comes from the
        //   per-datum color the visualMap ENCODING wrote, so a `visualMap` component MUST be present for cells
        //   to be colored. heatmapInstall.swift is
        //   commented-only (diffable surface); actual wiring lives here per the effectScatterInstall convention.
        ComponentModel.registerClass(HeatmapSeriesModel.self)

        // -- chart/bar/installPictorialBar.ts -- registerSeriesModel(PictorialBarSeries) +
        //   registerChartView(PictorialBarView) (view keyed by subType 'pictorialBar' below) +
        //   registerLayout(VISUAL.LAYOUT, createCrossSeriesLayoutHandler(pictorialBar)) → `_pictorialBarLayoutHandler`
        //   + registerLayout(PROGRESSIVE_LAYOUT, createProgressiveLayout(pictorialBar)) →
        //   `_pictorialBarProgressiveLayoutHandler`. Both are run in the layout stage below. pictorialBar
        //   draws a repeated/stretched symbol per bar (symbolRepeat / symbolClip / symbolPosition) instead
        //   of a plain Rect, reusing the bar grid geometry.
        ComponentModel.registerClass(PictorialBarSeriesModel.self)

        // -- chart/themeRiver/install.ts (minimal) -- registerChartView(ThemeRiverView) +
        //   registerSeriesModel(ThemeRiverSeriesModel) + registerLayout(themeRiverLayout) +
        //   registerProcessor(dataFilter('themeRiver')). ThemeRiver is a streamgraph on the SINGLE
        //   coordinate system (dependencies ["singleAxis"]); its layout stage reads the Single coord rect +
        //   axis orient and writes each datum's {layerIndex,x,y0,y} band point, which ThemeRiverView reads
        //   back to draw one Polygon per layer. themeRiverLayout runs in render()/update() AFTER the coord
        //   create/update (it casts seriesModel.coordinateSystem to Single). The dataFilter processor
        //   (data-item legend show/hide) is wired via `legendDataFilter(SERIES_TYPE_THEME_RIVER)` in
        //   `_dataFilters`; see themeRiverInstall.swift.
        ComponentModel.registerClass(ThemeRiverSeriesModel.self)                   // registerSeriesModel(ThemeRiverSeries)

        // -- chart/sunburst/install.ts -- registerSeriesModel(SunburstSeries) +
        //   registerChartView(SunburstView) + registerLayout(sunburstLayoutStageHandler) +
        //   registerVisual(sunburstVisualStageHandler) + installSunburstAction(registers). Sunburst has NO
        //   cartesian coord (hierarchical, box-like usage like pie); SunburstView reads its per-node sector
        //   geometry from the tree layout populated by the sunburst layout stage (run in `render`). Its
        //   dedicated visual stage colors each node (run in performCoordlessSeriesVisualStage, before the
        //   visualMap encoding). `installSunburstAction` (sunburstRootToNode drill-down/roll-up + the
        //   deprecated sunburstHighlight/sunburstUnhighlight aliases) is invoked below in the action block —
        //   see sunburstInstall.swift for the full integration surface.
        ComponentModel.registerClass(SunburstSeriesModel.self)

        // -- chart/custom/install.ts (minimal) -- registerSeriesModel(CustomSeries) +
        //   registerChartView(CustomChartView) (view keyed by subType 'custom' below). The `renderItem`
        //   Swift closure is carried on the series option under key "renderItem" typed EXACTLY as
        //   CustomSeriesRenderItem (CustomSeriesModel.getRenderItem() casts it) OR registered globally via
        //   registerCustomSeries(subType, renderItem). CustomChartView resolves it as
        //   `series.getRenderItem() ?? getCustomSeries(subType)`. customInstall.swift is commented-only
        //   (diffable surface); actual wiring lives here per the boxplot/heatmap install convention.
        ComponentModel.registerClass(CustomSeriesModel.self)                        // registerSeriesModel(CustomSeries)

        // -- component/axisPointer/install.ts -- registerComponentModel(AxisPointerModel) +
        //   registerPreprocessor (ensure a global axisPointer option always exists — done in setOption) +
        //   registerProcessor(PRIORITY.PROCESSOR.STATISTIC, { overallReset: coordSysAxesInfo = collect(...) })
        //   + registerAction('updateAxisPointer', axisTrigger). The view is in `_componentViewFactories`. The
        //   `collect` run itself lives in `update()` (statistic stage), see below.
        ComponentModel.registerClass(AxisPointerModel.self)                 // registerComponentModel(AxisPointerModel)
        AxisView.registerAxisPointerClass("CartesianAxisPointer", { CartesianAxisPointer() })

        // registers.registerAction({ type:'updateAxisPointer', event:'updateAxisPointer',
        //   update:':updateAxisPointer' }, axisTrigger);
        //   Broadcast to all views.
        var updateAxisPointerAction = ActionInfo(type: "updateAxisPointer")
        updateAxisPointerAction.event = "updateAxisPointer"
        updateAxisPointerAction.update = ":updateAxisPointer"
        registerAction(updateAxisPointerAction) { payload, ecModel, api in
            // upstream default export `axisTrigger(payload, ecModel, api)` — returns the outputPayload
            //   (ModelFinderObject + axesInfo) that becomes the event content for `echarts.connect`.
            let out = axisTrigger(payload, ecModel, api)
            var ev: ECEventData = [:]
            if let si = out.seriesIndex { ev["seriesIndex"] = si }
            if let di = out.dataIndex { ev["dataIndex"] = di }
            if let dii = out.dataIndexInside { ev["dataIndexInside"] = dii }
            ev["axesInfo"] = out.axesInfo
            return ev
        }

        // -- component/polar/install.ts (polar coordinate system) --
        //   registerCoordinateSystem('polar', Polar) + registerComponentModel(PolarModel) +
        //   axisModelCreator(registers, 'angle'/'radius', AngleAxisModel/RadiusAxisModel, extra) +
        //   registerComponentView(AngleAxisView) + registerComponentView(RadiusAxisView) +
        //   registerComponentView(PolarView) + AxisView.registerAxisPointerClass('PolarAxisPointer', ...).
        //   The PolarModel is the coord-sys HOST component (like GridModel/RadarModel); its angleAxis +
        //   radiusAxis component models feed the AngleAxis/RadiusAxis the coord builds. Unlike the cartesian
        //   x/y stand-ins (EChartsXAxisModel), the polar axis models are the REAL AngleAxisModel/RadiusAxisModel
        //   (concrete PolarAxisModel subclasses), registered directly here — so `PolarModel.findAxisModel`'s
        //   `as? PolarAxisModel` + `getCoordSysModel()` resolve end-to-end. The polar axis models carry the
        //   angle/radius extra defaults (startAngle 90 / splitNumber) via `polarAxisExtraOption` (merged in
        //   mergeDefaultAndTheme). `_coordSysMgr.create`/`.update` (update() stages 3/5) build + update each
        //   Polar; the AngleAxisView/RadiusAxisView draw the angle rings + radius axis backdrop.
        CoordinateSystemManager.register("polar", PolarCoordinateSystemCreator()) // registerCoordinateSystem('polar', Polar)
        ComponentModel.registerClass(PolarModel.self)                             // registerComponentModel(PolarModel)
        ComponentModel.registerClass(AngleAxisModel.self)                         // axisModelCreator(..,'angle',..)
        ComponentModel.registerClass(RadiusAxisModel.self)                        // axisModelCreator(..,'radius',..)
        AxisView.registerAxisPointerClass("PolarAxisPointer", { PolarAxisPointer() })

        // -- coord/single/install.ts (single coordinate system) --
        //   registerComponentModel(SingleAxisModel) + axisModelCreator(registers, 'single', SingleAxisModel,
        //   SingleAxisModel.defaultOption) + registerCoordinateSystem('single', singleCreator) +
        //   registerComponentView(SingleAxisView) [in component/axis/install.ts].
        //   SingleAxisModel is the coord-sys HOST component AND the axis model at once (getCoordSysModel() returns self); like the
        //   polar axis models it is registered directly (this port has no runtime axisModelCreator — the
        //   per-type value/category/time/log subclasses it would generate are collapsed into the one model,
        //   same deviation as the polar axis models). `_coordSysMgr.create`/`.update` build + update each
        //   Single; SingleAxisView draws the axis backdrop + splitLine grid.
        CoordinateSystemManager.register("single", SingleCoordinateSystemCreator()) // registerCoordinateSystem('single', singleCreator)
        ComponentModel.registerClass(SingleAxisModel.self)                          // registerComponentModel(SingleAxisModel)
        AxisView.registerAxisPointerClass("SingleAxisPointer", { SingleAxisPointer() })

        // -- coord/calendar/install.ts (calendar coordinate system) --
        //   registerCoordinateSystem('calendar', Calendar) + registerComponentModel(CalendarModel) +
        //   registerComponentView(CalendarView). The calendar coord maps a DATE to a day-cell; CalendarView
        //   draws the grid/split-line backdrop + day/week/month/year labels.
        CoordinateSystemManager.register("calendar", CalendarCoordinateSystemCreator()) // registerCoordinateSystem('calendar', Calendar)
        ComponentModel.registerClass(CalendarModel.self)                            // registerComponentModel(CalendarModel)

        // -- component/matrix/install.ts (matrix coordinate system) --
        //   registerCoordinateSystem('matrix', Matrix) + registerComponentModel(MatrixModel) +
        //   registerComponentView(MatrixView). The matrix coord maps an (x,y) header/body cell to a rect;
        //   MatrixView draws the table backdrop (header + body cell rects + header text labels).
        CoordinateSystemManager.register("matrix", MatrixCoordinateSystemCreator()) // registerCoordinateSystem('matrix', Matrix)
        ComponentModel.registerClass(MatrixModel.self)                              // registerComponentModel(MatrixModel)

        // -- component/graphic/install.ts -- registerComponentModel(GraphicComponentModel) +
        //   registerComponentView(GraphicComponentView) + registerPreprocessor(graphicOptionPreprocessor).
        //   The preprocessor is invoked in `setOption` (see below).
        ComponentModel.registerClass(GraphicComponentModel.self)

        // -- component/toolbox/install.ts -- register the model, canvas icons, actions and native host
        //   seams for saveAsImage/dataView. DataZoom-select and brush use their native interaction paths.
        ComponentModel.registerClass(ToolboxModel.self)                     // registerComponentModel(ToolboxModel)
        registerToolboxFeatures()       // saveAsImage/magicType/dataZoom/restore/dataView
        installToolboxActions(ECharts._registers) // restore/changeMagicType/changeDataView

        // -- component/dataZoom/install.ts (installDataZoomInside + installDataZoomSlider + installCommon) --
        //   registerComponentModel(InsideZoomModel / SliderZoomModel) + registerComponentView(...) (see
        //   `_componentViewFactories`) + registerProcessor(PRIORITY.PROCESSOR.FILTER, dataZoomProcessor) + installDataZoomAction +
        //   registerSubTypeDefaulter('dataZoom', () => 'slider'). Like visualMap, the ABSTRACT base
        //   `DataZoomModel` is NOT registered; only the two concrete subtypes are. The subtype defaulter
        //   resolves a bare `dataZoom: [{start, end}]` (mainType 'dataZoom', no subtype) to 'slider'.
        //   The DATA core (window calc + axis reset + series-data filter) runs from `dataZoomProcessor` in
        //   `update()`.
        ComponentModel.registerClass(SelectZoomModel.self)                 // installDataZoomSelect.ts registerComponentModel(SelectZoomModel)
        ComponentModel.registerClass(InsideZoomModel.self)                 // registerComponentModel(InsideZoomModel)
        ComponentModel.registerClass(SliderZoomModel.self)                 // registerComponentModel(SliderZoomModel)
        ComponentModel.registerSubTypeDefaulter("dataZoom", { _ in "slider" })
        installDataZoomAction(ECharts._registers)                      // registerAction('dataZoom', ...)
        installDataZoomRoamProcessor(ECharts._registers)                // installDataZoomInside.ts
        // toolbox/feature/DataZoom.ts:330 module-scope `registerInternalOptionCreator('dataZoom', …)`:
        //   injects one invisible `select` dataZoom per referenced axis when `toolbox.feature.dataZoom`
        //   is set, so index-less dataZoom actions reach the y axis too (see SelectZoomModel.swift).
        installToolboxDataZoomInternalOptionCreator()

        // -- component/tooltip/install.ts -- registerComponentModel(TooltipModel) +
        //   registerComponentView(TooltipView). `dependencies = ['axisPointer']`; the tooltip's embedded
        //   `axisPointer` sub-option is kept as an untyped `[String: Any]` bag (see TooltipModel.swift note).
        ComponentModel.registerClass(TooltipModel.self)                    // registerComponentModel(TooltipModel)
        installTooltipActions(ECharts._registers)                      // registerAction('showTip'/'hideTip', noop)

        // -- component/brush/install.ts -- registerComponentModel(BrushModel) +
        //   registerVisual(PRIORITY.VISUAL.BRUSH, { seriesTypes: '', reset: ...brushVisual }) +
        //   installBrushAction (registerAction 'brush'/'brushSelect'/'brushEnd'). `brushVisual` (in→inBrush /
        //   out→outOfBrush → dim unselected via blur) runs at the end of `render()`.
        ComponentModel.registerClass(BrushModel.self)                       // registerComponentModel(BrushModel)
        installBrushAction(ECharts._registers)                          // registerAction('brush'/'brushSelect'/'brushEnd')

        // -- component/title/install.ts -- registerComponentModel(TitleModel) + registerComponentView(TitleView).
        ComponentModel.registerClass(TitleModel.self)

        // -- component/timeline/install.ts -- registerComponentModel(SliderTimelineModel) +
        //   registerComponentView(SliderTimelineView) + registerSubTypeDefaulter('timeline', ()=>'slider')
        //   + installTimelineAction + registerPreprocessor(timelinePreprocessor). Like visualMap/dataZoom,
        //   the ABSTRACT base `TimelineModel` (type 'timeline') is NOT registered; only the concrete
        //   'timeline.slider' subtype is, and a subtype defaulter resolves a bare `timeline: {...}` to it.
        //   The baseOption+options[currentIndex] MERGE is driven by OptionManager (getTimelineOption reads
        //   the model's currentIndex).
        ComponentModel.registerClass(SliderTimelineModel.self)
        ComponentModel.registerSubTypeDefaulter("timeline", { _ in "slider" })
        installTimelineAction(ECharts._registers)                      // registerAction('timelineChange'/'timelinePlayChange')

        // -- component/marker/installMark{Point,Line,Area}.ts --
        //   registerComponentModel(MarkPointModel/MarkLineModel/MarkAreaModel) + the auto-enable
        //   preprocessors (called in setOption).
        ComponentModel.registerClass(MarkPointModel.self)                  // registerComponentModel(MarkPointModel)
        ComponentModel.registerClass(MarkLineModel.self)                   // registerComponentModel(MarkLineModel)
        ComponentModel.registerClass(MarkAreaModel.self)                   // registerComponentModel(MarkAreaModel)

        // -- component/legend/installLegendPlain.ts -- registerComponentModel(LegendModel) +
        //   registerComponentView(LegendView) + registerSubTypeDefaulter('legend', () => 'plain').
        //   LegendModel.type == 'legend.plain', so a subtype defaulter is required for the bare
        //   `legend: {...}` option (mainType 'legend', no subtype) to resolve to 'legend.plain'.
        ComponentModel.registerClass(LegendModel.self)
        ComponentModel.registerSubTypeDefaulter("legend", { _ in "plain" })

        // component/legend/legendAction.ts `installLegendAction` — registerAction('legendToggleSelect'/
        //   'legendSelect'/'legendUnSelect'/'legendAllSelect'/'legendInverseSelect', update:'update'). A
        //   legend item click dispatches legendToggleSelect (wired in LegendView._createItem); the handler
        //   toggles LegendModel.selected, and the driver's full update() re-runs legendFilter to show/hide.
        installLegendAction(ECharts._registers)

        // -- component/legend/installLegendScroll.ts -- registerComponentModel(ScrollableLegendModel) +
        //   registerComponentView(ScrollableLegendView) + legendScrollActions (page-flip action). The
        //   subtype defaulter above resolves a bare `legend: {...}` (no `type`) to 'plain'; an explicit
        //   `legend: {type: 'scroll'}` resolves via `option.type` → 'legend.scroll' → this model/view.
        ComponentModel.registerClass(ScrollableLegendModel.self)
        installScrollableLegendAction(ECharts._registers)

        // -- component/visualMap/installCommon.ts + typeDefaulter.ts + preprocessor.ts + visualEncoding.ts --
        //   registerComponentModel(ContinuousModel/PiecewiseModel) + registerComponentView(ContinuousView/
        //   PiecewiseVisualMapView) + registerSubTypeDefaulter('visualMap', continuous|piecewise) +
        //   registerVisual(PRIORITY.VISUAL.COMPONENT, visualMapEncodingHandlers) + registerPreprocessor +
        //   registerAction('selectDataRange'). VisualMapModel is the ABSTRACT base and is NOT registered; the
        //   two concrete subtypes are. The subtype defaulter resolves a bare `visualMap: {...}` option
        //   (mainType 'visualMap', no subtype) to 'continuous' | 'piecewise' (ec2-compat splitNumber/pieces/
        //   calculable heuristic). The value->visual ENCODING runs in the visual stage (performVisualTasks →
        //   performVisualMapStage) AFTER the visuals of each series and BEFORE those of the data items.
        ComponentModel.registerClass(ContinuousModel.self)                 // registerComponentModel(ContinuousModel)
        ComponentModel.registerClass(PiecewiseModel.self)                  // registerComponentModel(PiecewiseModel)
        registerVisualMapSubTypeDefaulter()                                // registerSubTypeDefaulter('visualMap', ...)
        registerAction(visualMapActionInfo, visualMapActionHander)         // registerAction('selectDataRange', ...)

        // -- component/aria/install.ts -- registerPreprocessor(ariaPreprocessor) +
        //   registerVisual(PRIORITY.VISUAL.ARIA, ariaVisualStageHandler). Aria has NO ComponentModel
        //   (it reads `ecModel.getModel('aria')` off the raw option; the "aria enabled" default is stamped
        //   in `initBase`, matching upstream GlobalModel.ts). The preprocessor (`ariaPreprocessor`) runs in
        //   `setOption` (see below); the visual stage handler generates the accessibility LABEL and is
        //   invoked directly in `update()` (`aria.ariaLabel(...)` → stored on the ec instance,
        //   `getAriaLabel()`) because a `StageHandler` returns Void and there is no DOM to write to.
        //   `aria.decal.show`: util/decal.swift (decal palette),
        //   visual/decalVisual.swift. See Sources/EChartsKit/component/aria/ariaVisual.swift + ariaPreprocessor.swift.

        // -- component/transform/install.ts -- registers.registerTransform(filterTransform) +
        //   registers.registerTransform(sortTransform). `transformInstall` registers both built-in data
        //   transforms in the registry of data/helper/transform.swift so a
        //   `dataset: { transform: { type: "filter" | "sort", config: {...} } }` resolves WITHOUT the
        //   user pre-registering. The "echarts:" namespace makes them callable via the bare "filter"/"sort".
        transformInstall(ECharts._registers)

        // -- component/dataset/install.ts -- registerComponentModel(DatasetModel) +
        //   registerComponentView(DatasetView). Must be registered so a `dataset: [...]` option
        //   instantiates a `DatasetModelImpl` (its `init` builds a SourceManager); series then query
        //   it via `querySeriesUpstreamDatasetModel`. `datasetInstall` registers the model in the
        //   `ComponentModel` registry (the path GlobalModel reads) and the view in the `ComponentView`
        //   registry; the path resolves the (no-op) DatasetView via the `_componentViewFactories`
        //   entry below (upstream `DatasetView` renders nothing).
        datasetInstall(ECharts._registers)

        // -- src/animation/universalTransition.ts `installUniversalTransition(registers)` (upstream
        //   echarts.all.ts / features.ts `use(installUniversalTransition)`) -- registerUpdateLifecycle(
        //   'series:beforeupdate') + registerUpdateLifecycle('series:transition'). The two listeners are
        //   what turn a `universalTransition: true` series pair (same `id`/`seriesKey`) into a real
        //   cross-series MORPH: 'series:transition' diffs the previous update's saved SeriesData against
        //   the new one and hands each matched old/new element pair to zrender's morphPath/combineMorph/
        //   separateMorph. `renderSeries` emits both triggers (see its lifecycle.trigger calls).
        installUniversalTransition(ECharts._registers)

        // -- component/grid/installLegacyGridContainLabel.ts `use(LegacyGridContainLabel)` -- registers the
        //   pre-outerBounds `grid.containLabel` layout (registerLayOutGridByContainLabelImpl). Upstream
        //   gates it behind an explicit `use(...)`; this port installs it by default so a `containLabel:true`
        //   grid reserves its axis-label band natively, matching the reference echarts.js pane.
        installLegacyGridContainLabel(ECharts._registers)

        // -- core/echarts.ts `Default actions` (echarts.ts:3373-3411) -- highlight/downplay/select/
        //   unselect/toggleSelect. Upstream registers these at module load; the driver has no
        //   module-load side effects, so it happens here (see core/actionRegister.swift).
        registerBuiltinActions()

        // -- chart/sunburst/sunburstAction.ts `installSunburstAction` — registerAction('sunburstRootToNode',
        //   update:'updateView'). Clicking a sunburst sector dispatches sunburstRootToNode with the target
        //   node (wired per-piece in SunburstView._bindNodeClick); the handler re-roots the series' viewRoot
        //   (SunburstSeriesModel.resetViewRoot), and the driver's full update() re-runs the sunburst layout
        //   around the new root (drill-down / roll-up). The deprecated `sunburstHighlight` /
        //   `sunburstUnhighlight` aliases are registered too — they resolve the target node and fast-forward
        //   to the ported `highlight` / `downplay` actions.
        installSunburstAction(ECharts._registers)

        // -- chart/graph/install.ts `registerRoamActionSimply(registers, 'series', 'graph')` -- the
        //   `graphRoam` action (pan/zoom → the graph view coord sys).
        //   Idempotent: `registerAction` early-returns on a duplicate type.
        registerRoamActionSimply(ECharts._registers, COMPONENT_MAIN_TYPE_SERIES, SERIES_TYPE_GRAPH)

        // -- component/geo/install.ts -- the select actions of the regions and `geoRoam`, which serves the geo
        //   component and the map series. See component/geo/geoInstall.swift.
        installGeoActions(ECharts._registers)

        // -- chart/tree/install.ts `installTreeAction(registers)` — registerAction('treeExpandAndCollapse')
        //   (node click → toggle node.isExpand, update:'update' re-lays-out) + 'treeRoam'.
        //   See chart/tree/treeAction.swift.
        installTreeAction(ECharts._registers)
        // -- chart/treemap/treemapAction.ts `installTreemapAction(registers)` — registers the three noop
        //   actions ('treemapZoomToNode'/'treemapRender'/'treemapMove', update:'updateView') so they are
        //   dispatchable, plus the real 'treemapRootToNode' handler (retrieveTargetInfo → model.resetViewRoot,
        //   the drill-up/down root switch). See chart/treemap/treemapAction.swift.
        installTreemapAction(ECharts._registers)
        // -- chart/sankey/install.ts `installSankeyAction(registers)` — registerAction('dragNode',
        //   update:'update') (node drag → SankeySeriesModel.setNodePosition persists localX/localY, the
        //   full update() re-renders the moved node + re-routes its edge ribbons) + 'sankeyRoam'.
        //   See chart/sankey/sankeyAction.swift.
        installSankeyAction(ECharts._registers)

        // -- component/axis/parallelAxisAction.ts `installParallelActions(registers)` — registerAction(
        //   'axisAreaSelect', event 'axisAreaSelected') (sets each queried parallelAxis model's active
        //   intervals → Parallel.eachActiveState dims the out-of-interval lines via the visual stage on the
        //   full update) + registerAction('parallelAxisExpand') (the axis expand-window, dispatched by
        //   ParallelComponentView). See component/axis/parallelAxisAction.swift.
        //   TODO: a drag along an axis does not emit 'axisAreaSelect', ParallelAxisView has no BrushController.
        installParallelActions(ECharts._registers)

        // The views are not registered here, see `_componentViewFactories` / `_chartViewFactories` below.
    }

    // Upstream stores the view CLASS; we store factories (see header). Keyed as upstream `getClass`
    // resolves: component views by mainType (grid/xAxis/yAxis), chart views by series subType (bar).
    private let _componentViewFactories: [String: () -> ComponentView] = [
        "grid": { GridView() },
        "xAxis": { CartesianXAxisView() },
        "yAxis": { CartesianYAxisView() },
        // dataset component view — a no-op backdrop (upstream `DatasetView` has no render/lifecycle
        //   overrides; it exists only so `getClass('dataset')` succeeds). Registered under mainType
        //   'dataset' (upstream component/dataset/install.ts `registerComponentView(DatasetView)`).
        "dataset": { DatasetView() },
        // Keyed by mainType; legend's subtype 'plain' is resolved by the registerSubTypeDefaulter above,
        //   but the VIEW is still looked up by mainType 'legend'.
        "title": { TitleView() },
        // Timeline slider widget — the bottom playhead: axis line + per-index tick symbols + the
        //   current-index checkpoint symbol + prev/next/play control buttons. Keyed by FULL type
        //   'timeline.slider' (subtype dispatch — the base 'timeline' is abstract).
        "timeline.slider": { SliderTimelineView() },
        "graphic": { GraphicComponentView() },
        "legend": { LegendView() },
        // Scrollable legend view — resolved by FULL type 'legend.scroll' (subtype dispatch) so
        //   `legend: {type: 'scroll'}` gets the paginating view while a plain `legend: {...}` (full
        //   type 'legend.plain') still falls through to the mainType 'legend' → LegendView above.
        "legend.scroll": { ScrollableLegendView() },
        // Radar coord-sys component view (draws the axis lines/ticks/names + split rings/areas backdrop);
        //   registered under mainType 'radar' (upstream install.ts `registerComponentView(RadarView)`).
        "radar": { RadarComponentView() },
        // Polar coord-sys component views: the angleAxis view draws the angle rings (axisLine circle/arc +
        //   split lines + split areas + tick labels around the ring); the radiusAxis view draws the radial
        //   axis line + ticks + split lines. Registered under mainType 'angleAxis'/'radiusAxis' (upstream
        //   install.ts `registerComponentView(AngleAxisView)` / `registerComponentView(RadiusAxisView)`).
        "angleAxis": { AngleAxisView() },
        "radiusAxis": { RadiusAxisView() },
        // Single coord-sys component view (draws the single axis line + ticks + labels + splitLine grid
        //   across the coord rect). Registered under mainType 'singleAxis' (upstream component/axis/install.ts
        //   `registerComponentView(SingleAxisView)`).
        "singleAxis": { SingleAxisView() },
        // Parallel coord-sys component views. `parallelAxis` -> ParallelAxisView draws each axis backdrop
        //   (one registered view per parallelAxis component, via AxisBuilder → the N-axis backdrop is the
        //   composition of them). `parallel` -> ParallelComponentView (upstream component ParallelView) is
        //   interaction-only (axis-expand) and draws nothing. Registered under mainType 'parallelAxis' /
        //   'parallel' (upstream component/parallel/install.ts registerComponentView(ParallelAxisView) /
        //   registerComponentView(ParallelView)).
        "parallelAxis": { ParallelAxisView() },
        "parallel": { ParallelComponentView() },
        // calendar coord backdrop (grid + split lines + day/week/month/year labels).
        "calendar": { CalendarView() },
        // matrix coord backdrop (header + body cell rects + header text labels). Registered under mainType
        //   'matrix' (upstream component/matrix/install.ts `registerComponentView(MatrixView)`).
        "matrix": { MatrixView() },
        // geo coord-sys component view (draws the static GeoJSON region outlines + labels backdrop).
        //   Registered under mainType 'geo' (upstream component/geo/install.ts `registerComponentView(GeoView)`).
        "geo": { GeoView() },
        // visualMap control widget. Keyed by FULL type (subtype dispatch) — the doPrepare lookup tries
        //   `model.type` before `model.mainType`, so continuous vs piecewise resolve to distinct views.
        //   ContinuousView draws the static gradient bar; PiecewiseVisualMapView draws the per-piece swatch
        //   list. The value->visual ENCODING is independent of these views (it is a visual STAGE); the
        //   widget is the secondary deliverable (upstream `registerComponentView(ContinuousView/PiecewiseView)`).
        "visualMap.continuous": { ContinuousView() },
        "visualMap.piecewise": { PiecewiseVisualMapView() },
        // dataZoom slider widget (the on-screen bar with two draggable handles + the selected band).
        //   Keyed by FULL type 'dataZoom.slider' (subtype dispatch).
        //   Registered under upstream `registerComponentView(SliderZoomView)`.
        "dataZoom.slider": { SliderZoomView() },
        // Draws nothing; it turns the gestures over the coordinate system into `dataZoom` actions.
        "dataZoom.inside": { InsideZoomView() },
        // The per-series marker component views (keyed by mainType). Each iterates the series,
        //   looks up its per-series marker submodel, and draws the points/lines/areas.
        "markPoint": { MarkPointView() },
        "markLine": { MarkLineView() },
        "markArea": { MarkAreaView() },
        // toolbox icon row (component/toolbox/install.ts `registerComponentView(ToolboxView)`). Renders
        //   the feature icon buttons (saveAsImage/restore/dataZoom/magicType) via makePath in a box row.
        "toolbox": { ToolboxView() },
        // brush component view (component/brush/install.ts `registerComponentView(BrushView)`). Owns the
        //   BrushController: it paints the COVER (the draggable selection rect / polygon / line band) into
        //   the zr, and turns a user drag into a `brush` / `brushEnd` action. Keyed by mainType 'brush'.
        "brush": { BrushView() },
        "axisPointer": { AxisPointerView() },
        "tooltip": { TooltipView() }
    ]
    private let _chartViewFactories: [String: () -> ChartView] = [
        "bar": { BarView() },
        // PictorialBar chart view (repeated/stretched symbol per bar). Registered under series subType
        //   'pictorialBar' (upstream chart/bar/installPictorialBar.ts `registerChartView(PictorialBarView)`).
        "pictorialBar": { PictorialBarView() },
        "line": { LineView() },
        "scatter": { ScatterView() },
        // EffectScatter chart view (SymbolDraw(EffectSymbol): base symbols + ripple). Registered under series subType
        //   'effectScatter' (upstream chart/effectScatter/install.ts `registerChartView(EffectScatterView)`).
        "effectScatter": { EffectScatterView() },
        // Heatmap chart view. Registered under series subType 'heatmap' (upstream chart/heatmap/install.ts
        //   `registerChartView(HeatmapView)`).
        "heatmap": { HeatmapView() },
        "pie": { PieView() },
        "funnel": { FunnelView() },
        "candlestick": { CandlestickView() },
        "boxplot": { BoxplotView() },
        "sunburst": { SunburstView() },
        "treemap": { TreemapView() },
        "tree": { TreeView() },
        "graph": { GraphView() },
        // Sankey chart view (coordless flow): node Rects + edge ribbon SankeyPaths + node/edge labels;
        //   geometry from the sankey box layout stage. Registered under series subType 'sankey'
        //   (upstream chart/sankey/install.ts `registerChartView(SankeyView)`).
        "sankey": { SankeyView() },
        // Chord chart view (coordless circular flow): node arc Sectors + edge ribbon ChordPaths + node
        //   labels; geometry from the chord circular layout stage. Registered under series subType 'chord'
        //   (upstream chart/chord/install.ts `registerChartView(ChordView)`).
        "chord": { ChordView() },
        // Lines chart view (one Line/BezierCurve per two-point line, or one Polyline per polyline line);
        //   geometry from the linesLayout stage. Registered under series subType 'lines'
        //   (upstream chart/lines/install.ts `registerChartView(LinesView)`).
        "lines": { LinesView() },
        // Gauge chart view (coordless): axis arc color bands, split lines + ticks, tick labels, pointer
        //   needle, anchor, and title/detail text — all computed in render. Registered under series subType
        //   'gauge' (upstream chart/gauge/install.ts `registerChartView(GaugeView)`).
        "gauge": { GaugeView() },
        // Radar chart view (per-item polyline outline + polygon area + vertex symbols); registered under
        //   series subType 'radar' (upstream install.ts `registerChartView(RadarView)`).
        "radar": { RadarView() },
        // ThemeRiver streamgraph view (one Polygon band per layer, on the single coord); geometry from the
        //   themeRiverLayout stage. Registered under series subType 'themeRiver'
        //   (upstream chart/themeRiver/install.ts `registerChartView(ThemeRiverView)`).
        "themeRiver": { ThemeRiverView() },
        // Parallel chart view (one Polyline per data item across the N axes); geometry from
        //   coord.dataToPoint per dimension. Registered under series subType 'parallel'
        //   (upstream chart/parallel/install.ts `registerChartView(ParallelView)`).
        "parallel": { ParallelView() },
        // Map chart view (one CompoundPath per GeoJSON region, filled by the datum value + per-region
        //   legend symbols/labels); geometry from the injected Geo coord + the mapSymbolLayout stage.
        //   Registered under series subType 'map' (upstream chart/map/install.ts `registerChartView(MapView)`).
        "map": { MapView() },
        // Custom chart view (renderItem-driven): builds the scene graph from the user's renderItem closure
        //   return specs (rect/circle/sector/polygon/polyline/line/text/group). Registered under series
        //   subType 'custom' (upstream chart/custom/install.ts `registerChartView(CustomChartView)`).
        "custom": { CustomChartView() }
    ]

    // ------------------------------------------------------------------------
    // setOption — ported from `ECharts.prototype.setOption` (echarts.ts:733-822).
    // ------------------------------------------------------------------------
    public func setOption(_ option: [String: Any]) {
        setOption(option, notMerge: false)
    }

    /// - Parameters:
    ///   - notMerge: replace the current option instead of merging into it.
    ///   - silent: do not trigger the `updated` event.
    // TODO: `SetOptionOpts` also has `lazyUpdate`, `replaceMerge` and `transition` (the option-driven form
    //   of `UpdateLifecycleParams.seriesTransition`; the id / `dataGroupId` driven form is ported).
    public func setOption(_ option: [String: Any], notMerge: Bool, silent: Bool = false) {
        if _inEcCycle {
            if __DEV__ {
                log.error("`setOption` should not be called during main process.")
            }
            return
        }

        if _disposed {
            disposedWarning()
            return
        }

        ECharts.beginEntry("setOption")
        defer { ECharts.endEntry() }

        // A render hook may dispatch an internal action (realtimeSort does this on its first frame). It is
        // queued until the first render has finished: re-entering render while BarView._data is still nil
        // would mount two copies of every bar and label.
        _inEcCycle = true
        updateECUpdateCycleVersion()

        // The merge into the existing model keeps every SeriesModel instance whose id is still there, so its
        // prior getData() survives for the `data.diff`-driven transitions.
        if _model == nil || notMerge {
            let optionManager = OptionManager(_api)
            let ecModel = GlobalModel()
            self._model = ecModel
            ecModel.`init`(nil, nil, nil, resolveTheme(), resolveLocale(), optionManager)
        }

        // the library reads plain Double/Bool/Array/Dictionary options; whatever numeric or
        //   Foundation types the app used are converted once, here, before the preprocessors run.
        _model!.setOption(normalizeOption(option), nil, ECharts.optionPreprocessorFuncs)

        // `optionChanged` is what lets the 'series:transition' handler of universalTransition run; an update
        // caused by an action leaves it unset.
        let updateParams = UpdateLifecycleParams(optionChanged: true)

        prepare()
        update(nil, updateParams)

        // (this._zr.flush() — note (platform): the host owns the zr and refreshes it.)

        _inEcCycle = false

        flushPendingActions(silent)
        applyChangedStatesWithoutFrames()
        triggerUpdatedEvent(silent)
    }

    /// Update theme with name or theme option and repaint the chart.
    /// Ported from `ECharts.prototype.setTheme` (echarts.ts:829-877).
    public func setTheme(_ theme: Any, silent: Bool = false) {
        if _inEcCycle {
            if __DEV__ {
                log.error("`setTheme` should not be called during main process.")
            }
            return
        }

        if _disposed {
            disposedWarning()
            return
        }

        guard let ecModel = _model else { return }

        ECharts.beginEntry("setTheme")
        defer { ECharts.endEntry() }

        _inEcCycle = true
        updateECUpdateCycleVersion()

        _updateTheme(theme)
        ecModel.setTheme(resolveTheme())

        prepare()
        update(Payload(type: "setTheme"))

        _inEcCycle = false

        flushPendingActions(silent)
        applyChangedStatesWithoutFrames()
        triggerUpdatedEvent(silent)
    }

    /// Ported from `ECharts.prototype._updateTheme`: an unknown theme name keeps the current theme.
    private func _updateTheme(_ theme: Any) {
        if let name = theme as? String, ECharts._themeStorage[name] == nil {
            return
        }
        _userTheme = theme
    }

    // ------------------------------------------------------------------------
    // prepare — ported from `prepare` (echarts.ts:1669-1682). Runs when the option changed (setOption,
    //   setTheme, a media query on resize, a `prepareAndUpdate` action), before the update: it rebuilds what
    //   depends on the set of component models.
    // ------------------------------------------------------------------------
    private func prepare() {
        guard let ecModel = _model else { return }

        resetCachePerECPrepare(ecModel)

        _scheduler.restorePipelines(nil, ecModel)
        _scheduler.prepareStageTasks()

        prepareView(isComponent: true)
        prepareView(isComponent: false)

        _scheduler.plan()
    }

    // ------------------------------------------------------------------------
    // §UPDATE — faithful stage ORDER of `updateMethods.update` (echarts.ts:1880).
    // ------------------------------------------------------------------------
    private func update(
        _ payload: Payload?,
        _ updateParams: UpdateLifecycleParams = UpdateLifecycleParams()
    ) {
        guard let ecModel = _model else { return }          // upstream: if (!ecModel) return;
        let api = _api!

        // (0) resetCachePerECFullUpdate — upstream `updateMethods.update` (echarts.ts:1892) clears the
        //     per-full-update cache at the start of EVERY update cycle. Required for idempotency: a
        //     `dispatchAction`-driven re-render runs update() a 2nd time on the same GlobalModel, and
        //     without this the axis-statistics <axis,series> association maps (+ the DEV duplicate-pair
        //     check in associateSeriesWithAxis) carry stale state and trip an assert.
        resetCachePerECFullUpdate(ecModel)
        // Also resets it to nil on a `setOption`: the views and `getAnimationConfig` read it, so the payload of
        // an earlier action must not stay in effect.
        ecModel.setUpdatePayload(payload)

        // (1) restoreData — re-derive component/series state (upstream echarts.ts:1896
        //   `scheduler.restoreData(ecModel, payload)`). Not the bare `ecModel.restoreData()`: the scheduler
        //   ALSO marks every OVERALL stage task dirty. A dispatchAction-driven 2nd update() does not re-run
        //   prepareStageTasks, so without re-dirtying, the overall tasks (dataZoom filter / legendFilter / map
        //   statistic / axisPointer collect) would be clean and skip. Only the series the
        //   payload targets are restored; without `seriesIndex`/`seriesId`/`seriesName` that is all of them.
        _scheduler.restoreData(ecModel, payload ?? Payload(type: ""))

        // (2) performSeriesTasks — perform each series' DATA task through the Scheduler (upstream
        //   echarts.ts:1897 `scheduler.performSeriesTasks(ecModel)` = `seriesModel.dataTask.perform()`).
        //   The dataTask is the HEAD of each series pipeline (restorePipelines pipes it), so `perform()`
        //   runs its reset (`dataTaskReset` — `setData(getRawData().cloneShallow())`) AND threads its
        //   output DOWN the pipeline to the per-series data-processor stage tasks (negativeDataFilter /
        //   data-item legendDataFilter / dataSample).
        _scheduler.performSeriesTasks(ecModel)

        // (3) coordSysMgr.create — build the Grid coordinate system(s), lay them out on the container
        //     rect, and inject `coordinateSystem` into each series (Grid.create → injectCoordSysByOption).
        clearCoordSys(ecModel)
        _coordSysMgr.create(ecModel, api)
        filterSeriesWithoutCoordSys(ecModel)
        // upstream echarts.ts:1907 — lifecycle.trigger('coordsys:aftercreate', ecModel, api);
        lifecycle.trigger("coordsys:aftercreate", ecModel, api)

        // (4) performDataProcessorTasks — run every data-processor stage task through the Scheduler
        //   (upstream echarts.ts:1909 `scheduler.performDataProcessorTasks(ecModel, payload)`), in the order of
        //   `buildDataProcessorHandlers()`. dataZoom's AxisProxy was already created by prepareStageTasks'
        //   getTargetSeries in `prepare`, so this only runs its overallReset.
        _scheduler.performDataProcessorTasks(ecModel, payload)

        // Current stream render is not supported in data process. So we can update
        // stream modes after data processing, where the filtered data is used to
        // determine whether to use progressive rendering.
        updateStreamModes(ecModel)

        // We update stream modes before coordinate system updated, then the modes info
        // can be fetched when coord sys updating (consider the barGrid extent fix). But
        // the drawback is the full coord info can not be fetched. Fortunately this full
        // coord is not required in stream mode updater currently.

        // (5) coordSysMgr.update — update axis pixel + data extents from the (now processed) series data,
        //     and build the axis tick/label geometry (Grid.update → resize → createAxisBiulders).
        _coordSysMgr.update(ecModel, api)

        clearColorPalette(ecModel)
        // (6) VISUAL — the part of the visual stages that does not need the layout.
        performVisualTasks(ecModel, api, payload)

        // Set background and dark mode before rendering, because they affect auto-color-determination
        // in zrender Text, and consequently affect the bounding rect if stroke is added.
        // note (platform): `render` draws the background as an element, see `_bgRect`, so the painter is not told.
        if let zr = getZr() {
            switch zrPaintFromStyleValue(ecModel.get("backgroundColor")) {
            case .string(let color)? where !color.isEmpty: zr.setTextBackgroundColor(color)
            case .linearGradient(let gradient)?: zr.setTextBackgroundColor(gradient)
            case .radialGradient(let gradient)?: zr.setTextBackgroundColor(gradient)
            default: zr.setTextBackgroundColor("transparent")
            }
            // Force set dark mode.
            if let darkMode = ecModel.get("darkMode") as? Bool {
                zr.setDarkMode(darkMode)
            }
        }

        // (7) LAYOUT + RENDER — `render(this, ecModel, api, payload, updateParams)`.
        render(ecModel, api, payload, updateParams)

        // upstream echarts.ts:1937 — lifecycle.trigger('afterupdate', ecModel, api);
        lifecycle.trigger("afterupdate", ecModel, api)
    }

    // not in upstream. There a series whose axis or coordinate system does not exist throws, and the
    //   page can catch that. Here it is logged, and the series is left out of the update like one the legend has
    //   switched off: the layouts and views may then rely on `coordinateSystem`.
    private func filterSeriesWithoutCoordSys(_ ecModel: GlobalModel) {
        ecModel.filterSeries { seriesModel, _ in
            let decided = decideCoordSysUsageKind(seriesModel)
            guard decided.kind == COORD_SYS_USAGE_KIND_DATA,
                  let coordSysType = decided.coordSysType,
                  seriesModel.coordinateSystem == nil,
                  // An internal one such as "view" is made by the layout of the series. The option says
                  // "singleAxis" for the one that is registered as "single".
                  CoordinateSystemManager.get(coordSysType == "singleAxis" ? "single" : coordSysType) != nil
            else { return true }
            log.error(
                "\(seriesModel.type) (index: \(Int(seriesModel.seriesIndex))) is not drawn:"
                    + " its coordinate system \"\(coordSysType)\" is not found.",
                true
            )
            return false
        }
    }

    /// Upstream throws when a merged option leaves a series without its coordinate system. Here the update
    /// goes on, so nothing may keep the coordinate system and the axes that the previous update created.
    private func clearCoordSys(_ ecModel: GlobalModel) {
        ecModel.eachComponent { (_: ComponentMainType, componentModel: ComponentModel, _: Double) in
            (componentModel as? SeriesModel)?.coordinateSystem = nil
            (componentModel as? CoordinateSystemHostModel)?.coordinateSystem = nil
            (componentModel as? AxisBaseModel)?.clearAxis()
        }
    }

    /// Ported from `updateMethods.prepareAndUpdate` (echarts.ts:1869-1878).
    private func prepareAndUpdate(_ payload: Payload) {
        prepare()
        // Needs to mark option changed if newOption is given.
        // It's from MagicType.
        // TODO If use a separate flag optionChanged in payload?
        update(payload, UpdateLifecycleParams(optionChanged: payload.other["newOption"] != nil))
    }

    /// Ported from `updateStreamModes` (echarts.ts:2346-2358).
    private func updateStreamModes(_ ecModel: GlobalModel) {
        ecModel.eachSeries { seriesModel, _ in
            if let chartView = self.viewOfSeriesModel(seriesModel) {
                self._scheduler.updateStreamModes(seriesModel, chartView)
            }
        }
    }

    /// Ported from `clearColorPalette` (echarts.ts:2360-2365).
    private func clearColorPalette(_ ecModel: GlobalModel) {
        ecModel.clearColorPalette()
        ecModel.eachSeries { seriesModel, _ in
            seriesModel.clearColorPalette()
        }
    }

    // ------------------------------------------------------------------------
    // §UPDATE MATRIX — the lighter update methods `dispatchAction` routes to, per an action's
    //   `update` field, instead of always re-running the full `update()`. Faithful to
    //   `updateMethods.{updateView,updateVisual,updateLayout,updateTransform}` (echarts.ts:2011-2110).
    //   All reuse the persistent views; none re-derive series data (no restoreData /
    //   performSeriesTasks), so the DataStore + coord systems from the last full update() are kept.
    // ------------------------------------------------------------------------

    /// upstream `updateMethods.updateView` (echarts.ts:2011): re-run the visual and layout stages and
    /// re-render from the current (already-processed) data, reusing views, without reprocessing data.
    /// The layout stages run inside `render()`.
    public func updateView(_ payload: Payload? = nil) {
        guard let ecModel = _model else { return }
        let api = _api!

        ecModel.setUpdatePayload(payload)

        clearColorPalette(ecModel)

        performVisualTasks(ecModel, api, payload)

        render(ecModel, api, payload)

        lifecycle.trigger("afterupdate", ecModel, api)
    }

    /// upstream `updateMethods.updateVisual` (echarts.ts:2033): re-run the visual stages (style /
    /// visualMap / aria / decal) then re-render, reusing views. No data reprocessing.
    // upstream then calls `updateVisual` of every view, which by default is `render`. No ported view
    //   overrides it, and some visual stages of this port (brush, treemap, ...) run inside `render()`.
    public func updateVisual(_ payload: Payload? = nil) {
        guard let ecModel = _model else { return }
        let api = _api!

        ecModel.setUpdatePayload(payload)

        // clear all visual
        // This is essential for pointer-driven brush updates: the first (degenerate) drag frame can mark
        // every datum outOfBrush, and the next frame must be able to restore inBrush items to their
        // palette/itemStyle colour. All series, because the visual stage below covers the filtered ones too.
        ecModel.eachRawSeries { seriesModel, _ in
            seriesModel.getData().clearAllVisual()
        }

        clearColorPalette(ecModel)

        performVisualTasks(ecModel, api, payload)

        render(ecModel, api, payload)

        lifecycle.trigger("afterupdate", ecModel, api)
    }

    /// upstream `updateMethods.updateLayout` (echarts.ts:2080): refresh coordinate layout, then re-run
    /// series layout and render. Most layout stages are folded into `render()` here, but cartesian axis
    /// builders are produced by `coordSysMgr.update`. Realtime-sort mutates the ordinal scale in place;
    /// without this refresh its bars move to the new rows while the axis keeps the previous labels.
    // upstream has deprecated this method, there it is the full `update(payload)`. This port keeps the
    //   light path for realtime sort (`changeAxisOrder`), which dispatches on every frame of a race.
    public func updateLayout(_ payload: Payload? = nil) {
        guard let ecModel = _model else { return }
        let api = _api!

        ecModel.setUpdatePayload(payload)

        // Rebuild cartesian axis builders from the already-updated scales. Calling the full
        // CoordinateSystemManager.update a second time in the same data cycle would repeat raw-extent
        // initialization (which is intentionally single-shot); Grid.resize is the upstream-equivalent
        // geometry/axis-builder part needed by this light update.
        for coordSys in _coordSysMgr.getCoordinateSystems() {
            if let grid = coordSys as? Grid {
                grid.resize(grid.gridModel, api)
            }
        }
        render(ecModel, api, payload)

        lifecycle.trigger("afterupdate", ecModel, api)
    }

    /// upstream `updateMethods.updateTransform` (echarts.ts:1943): a coordinate-transform-only refresh
    /// (roam / inside-dataZoom pan). Each component/chart view gets its `updateTransform` hook; a view
    /// that returns `false` handled it in place and needs nothing more, otherwise only that dirty series
    /// is laid out and rendered again. The base hook returns nil (NO hook — no transform-only path), so a view without a real
    /// implementation is marked dirty, matching upstream's "no hook -> dirty". Tri-state
    /// contract shared by `ComponentView`/`ChartView`: nil == no hook, false == implemented hook that
    /// returned upstream `void` (handled in place), true == upstream `{update: true}`.
    // upstream re-runs the visual tasks and the render of the dirty SERIES only and never re-renders a
    //   component. Here the layout stages of all series live in `render()`, and geo has no transform-only hook,
    //   so one dirty view renders everything.
    public func updateTransform(_ payload: Payload? = nil) {
        guard let ecModel = _model else { return }
        let api = _api!

        ecModel.setUpdatePayload(payload)

        let hookPayload = payload ?? Payload(type: "")
        // Upstream records componentDirtyList but intentionally does not render components in this path
        // (Geo is updated directly by its action). Evaluate the hooks for parity, but do not turn one
        // component without a hook into an unrelated full-chart render.
        for cv in _componentsViews {
            guard cv.__alive == true, let m = cv.__model else { continue }
            _ = cv.updateTransform(m, ecModel, api, hookPayload)
        }
        // A view whose series is filtered out is not alive.
        var dirtySeries = Set<ObjectIdentifier>()
        for sv in _chartsViews {
            guard sv.__alive, let m = sv.__model else { continue }
            if sv.updateTransform(m, ecModel, api, hookPayload) != false {
                dirtySeries.insert(ObjectIdentifier(m))
            }
        }

        // Palette should not be cleared, otherwise the variation of dirty series
        // can cause color change unexpectedly.
        // clearColorPalette(ecModel);

        if !dirtySeries.isEmpty {
            performLayoutTasks(ecModel, api, payload, dirtySeries)
            renderSeries(ecModel, api, payload, UpdateLifecycleParams(), dirtySeries)
        }
        else {
            // The 'series:layoutlabels' part of upstream's `renderSeries`. It is for all series, also for
            // those that moved their labels in place.
            _labelManager.clearLabels()
            _labelManager.runLabelLayoutStage(_chartsViews, api)
        }
        // Upstream ALWAYS continues past the loop into `performVisualTasks` + `renderSeries`, so the
        //   in-place `markRedraw()` work a hook did (e.g. `SymbolDraw.updateLayout()`) always reaches the
        //   screen. The flush must therefore NOT be conditional on `needRender`: when EVERY view handled
        //   its transform in place (returning `false`) nothing above repaints. nil zr == headless.
        getZr()?.refresh()

        lifecycle.trigger("afterupdate", ecModel, api)
    }

    /// The layout part of upstream's `scheduler.performVisualTasks(ecModel, payload, {setDirty: true, dirtyMap})`:
    /// an overall layout runs again if a series of its type is dirty. Only the layouts that read a coordinate
    /// system that can roam are here; the views of the other types compute their points themselves
    /// (heatmap, custom) or have a layout that does not depend on the transform.
    private func performLayoutTasks(
        _ ecModel: GlobalModel, _ api: ExtensionAPI, _ payload: Payload?, _ dirtySeries: Set<ObjectIdentifier>
    ) {
        var dirtyTypes = Set<ComponentSubType>()
        ecModel.eachSeries { seriesModel, _ in
            if dirtySeries.contains(ObjectIdentifier(seriesModel)) { dirtyTypes.insert(seriesModel.subType) }
        }
        if dirtyTypes.contains("pie") { pieLayout(ecModel, api) }
        if dirtyTypes.contains(SERIES_TYPE_GRAPH) { graphSimpleLayoutStageHandler.overallReset?(ecModel, api, nil) }
        if dirtyTypes.contains("lines") { runSeriesStageHandler(linesLayout, ecModel, api, payload) }
        if dirtyTypes.contains("map") { mapSymbolLayout(ecModel) }
        for type in ["scatter", "effectScatter"] where dirtyTypes.contains(type) {
            runSeriesStageHandler(pointsLayout(type), ecModel, api, payload)
        }
    }

    // ------------------------------------------------------------------------
    // performVisualTasks — the driver's stand-in for `scheduler.performVisualTasks(ecModel, payload)`. The
    //   visual stages that read the layout, and the layout stages themselves, run in `render()`.
    // ------------------------------------------------------------------------
    private func performVisualTasks(_ ecModel: GlobalModel, _ api: ExtensionAPI, _ payload: Payload?) {
        // VISUAL — resolve series/data styles (fill/stroke from palette + itemStyle).
        //   KEPT DIRECT (not routed through `_scheduler.performVisualTasks`): the visual encoders do their
        //   per-datum work in the task PROGRESS callback over `context.data`, which the pipeline threads
        //   from the immediate upstream task's outputData. For visual tasks that upstream is an overall-
        //   processor STUB (dataZoom/dataStack/legendFilter/… stubs are piped into every series pipeline
        //   ahead of the visual tasks), and the ported stub does not thread the series data through as its
        //   outputData under the current dirty/perform ordering, so a routed visual task pulled nil
        //   context.data and skipped encoding (visualMap slices lost their colors). The data-processor and
        //   series stages route fine because their work is in the RESET (reading getData() directly), not
        //   the progress callback.
        performGlobalVisualStage(ecModel, api, payload)
        performChartVisualStage(ecModel, api)

        // VISUAL (coordless series own color) — sunburst's layout and visual are both Scheduler stage
        //   tasks upstream: LAYOUT (1000) sorts the node tree, then CHART visual (3000) assigns palette
        //   colours in that sorted order, before visualMap COMPONENT encoding (4000). Keep that ordering
        //   here as well; assigning colours before layout makes names retain input-order palette slots
        //   while their sectors move to value-sorted positions. render() repeats the layout for the
        //   lighter updateLayout path, which intentionally skips this visual-stage helper.
        performCoordlessSeriesVisualStage(ecModel, api)

        // VISUAL (component) — visualMap value->visual encoding. Registered upstream at
        //   PRIORITY.VISUAL.COMPONENT (registerVisual(visualMapEncodingHandlers)), i.e. AFTER the style of
        //   each series above, so the per-datum encoded color overwrites the series color, and BEFORE the
        //   styles of the single data items below, so an item's own `itemStyle` wins over the encoding.
        //   Handler #1 walks each target series' data and `setItemVisual`s the mapped color/opacity/symbol;
        //   handler #2 emits the `visualMeta` gradient stops (consumed by heatmap/tooltip).
        performVisualMapStage(ecModel, api)

        performDataVisualStage(ecModel, api, payload)

        // VISUAL (aria) — accessibility label. Upstream registers `ariaVisualStageHandler` at
        //   PRIORITY.VISUAL.ARIA (component/aria/install.ts) and it sets the container DOM's `aria-label`.
        //   There is no DOM here, so the ported `aria.ariaLabel(...)` RETURNS the generated string and the
        //   driver stores it on the ec instance (exposed via `getAriaLabel()`). Self-gates to `nil` when
        //   aria is disabled (default) / has no series. Pure data + locale — no item layout needed, so it
        //   runs in the visual stage like upstream. See Sources/EChartsKit/component/aria/ariaVisual.swift.
        _ariaLabel = aria.ariaLabel(ecModel, api)

        // VISUAL (aria decal) — upstream `ariaVisual`'s `setDecal()` runs alongside `setLabel()` at
        //   PRIORITY.VISUAL.ARIA (6000). When `aria.decal.show` is enabled it assigns a palette decal to
        //   each series/datum's `decal` visual (getDecalFromPalette). Self-gates when aria/decal disabled.
        aria.setDecal(ecModel, api)

        // VISUAL (decal) — upstream registers `decalVisualStageHandler` at PRIORITY.VISUAL.DECAL (7000),
        //   AFTER the style tasks + aria. It converts each `decal` visual (from itemStyle.decal OR the aria
        //   palette above) into a tiling `Pattern` stored on the datum's `style` visual, which the chart
        //   view bridges onto the element's `pathStyle.decal` (→ Path._decalEl → renderer pattern fill).
        decalVisualStageHandler.overallReset?(ecModel, api, nil)

        // NOTE (brush): upstream runs the brush visual at PRIORITY.VISUAL.BRUSH (5000) — AFTER the LAYOUT
        //   stages (1000–4600). The brush rect selector reads each datum's `getItemLayout` (pixel geometry),
        //   which the driver only populates inside `render()`'s layout stages (bar/scatter/etc.). So the
        //   brush visual CANNOT run here (item layout is still nil at this point); it runs at the end of
        //   `render()`, right before `renderSeries` — see the `brushVisual(...)` call there.
    }

    // ------------------------------------------------------------------------
    // VISUAL stage — run the ported `visual/style.swift` and `visual/symbol.swift` handlers.
    // Upstream registers them with three priorities (core/echarts.ts, `PRIORITY_VISUAL_*`): GLOBAL (2000),
    // CHART (3000) and CHART_DATA_CUSTOM (4500). visualMap (COMPONENT, 4000) runs between the last two.
    // ------------------------------------------------------------------------
    private func performGlobalVisualStage(_ ecModel: GlobalModel, _ api: ExtensionAPI, _ payload: Payload?) {
        // Symbol visuals MUST be resolved here, before renderComponents: legends read
        //   `data.getVisual("legendIcon")`. And before visualMap, which overwrites what a callback returned.
        //
        //   Use every RAW series, matching upstream `createOnAllSeries + performRawSeries`, so a
        //   legend-filtered series still retains the visual needed to draw its inactive legend item.
        runSeriesStageHandler(seriesStyleTask, ecModel, api, payload)
        ecModel.eachRawSeries { seriesModel, _ in
            symbolVisual.seriesSymbolTask(seriesModel, ecModel)
        }
    }

    private func performChartVisualStage(_ ecModel: GlobalModel, _ api: ExtensionAPI) {
        // component/radar/install.ts registers a chart visual that overwrites the plotted symbol's
        // legend icon with `roundRect`. It runs after the global symbol tasks and only on currently
        // active radar series: this distinction is visible with selectedMode:'single', where radar
        // series filtered before their first visual pass keep `symbol:'none'` and show no inactive
        // swatch, exactly like upstream.
        ecModel.eachSeriesByType(SERIES_TYPE_RADAR) { seriesModel, _ in
            seriesModel.getData().setVisual("legendIcon", "roundRect")
        }

        // chart/line/install.ts: visual coding for legend
        ecModel.eachSeriesByType(SERIES_TYPE_LINE) { seriesModel, _ in
            let data = seriesModel.getData()
            var lineStyle = seriesModel.getModel("lineStyle").getLineStyle()
            if !number.jsTruthy(lineStyle["stroke"]) {
                // Fill in visual should be palette color if
                // has color callback
                lineStyle["stroke"] = (data.getVisual("style") as? [String: Any])?["fill"]
            }
            data.setVisual("legendLineStyle", lineStyle)
        }

        // VISUAL — graph node/edge colours. Upstream registers `categoryVisual` + `edgeVisual` as normal
        //   VISUAL stage handlers (chart/graph/install.ts), so they run in the visual phase BEFORE any
        //   component/chart view is drawn. They MUST run here — not in the per-series-type block inside
        //   `render()` — because the legend component (renderComponents) resolves each graph CATEGORY's
        //   swatch colour from `categoriesData`'s `style` visual, which `categoryVisual` writes. When these
        //   ran late (after renderComponents), every graph legend swatch fell back to the default black.
        //   Order matters: edgeVisual reads each node's fill, so category must precede edge.
        graphCategoryVisualStageHandler.overallReset?(ecModel, api, nil)
        graphEdgeVisualStageHandler.overallReset?(ecModel, api, nil)
    }

    private func performDataVisualStage(_ ecModel: GlobalModel, _ api: ExtensionAPI, _ payload: Payload?) {
        //   The palette task MUST run after the other style tasks: it reads the `colorFromPalette` item
        //   visual that seriesStyleTask sets (and that a data style or a visualMap clears), and assigns
        //   per-item palette colors for `colorBy:'data'` series (e.g. pie slices). Running it first left
        //   `colorFromPalette` unset → every pie slice collapsed to one color.
        runSeriesStageHandler(dataStyleTask, ecModel, api, payload)
        runOverallStageHandler(dataColorPaletteTask, ecModel, api)
        ecModel.eachRawSeries { seriesModel, _ in
            symbolVisual.dataSymbolTask(seriesModel, ecModel)
        }
    }

    /// Run an OVERALL_STAGE_TASK handler (has `overallReset`).
    private func runOverallStageHandler(_ handler: StageHandler, _ ecModel: GlobalModel, _ api: ExtensionAPI) {
        handler.overallReset?(ecModel, api, nil)
    }

    // ------------------------------------------------------------------------
    // VISUAL (coordless series own color) — sunburst's OVERALL layout precedes its CHART-priority visual
    // upstream, and the visual still precedes visualMap COMPONENT encoding. The layout order matters to
    // palette assignment because sunburstVisual walks the tree after the default value-descending sort.
    // ------------------------------------------------------------------------
    private func performCoordlessSeriesVisualStage(_ ecModel: GlobalModel, _ api: ExtensionAPI) {
        // sunburstVisualStageHandler (upstream registerVisual(sunburstVisualStageHandler) — CHART priority).
        //   Colors each tree node from the palette (or its own itemStyle). The matching sunburst LAYOUT stage
        //   must run first because it sorts node.children before the palette walk. render() repeats layout
        //   for updateLayout(), which does not invoke this helper. Gated on presence to avoid walking series
        //   data on charts with no sunburst.
        if !ecModel.getSeriesByType(SERIES_TYPE_SUNBURST).isEmpty {
            sunburstLayoutStageHandler.overallReset?(ecModel, api, nil)
            sunburstVisualStageHandler.overallReset?(ecModel, api, nil)
        }
    }

    // ------------------------------------------------------------------------
    // VISUAL (component) stage — run the `visualMapEncodingHandlers`. Each is a `createOnAllSeries` reset
    // task whose reset returns EITHER a single `StageHandlerProgressExecutor` OR an ARRAY of them
    // (handler #1 pushes one executor per matching visualMap component). Upstream the Scheduler pipes each
    // returned executor's `progress` over the data chunks; here it is a single synchronous full-range pass.
    // Handler #2's reset does its work inline (setVisual('visualMeta', ...)) and returns nil.
    // ------------------------------------------------------------------------
    private func performVisualMapStage(_ ecModel: GlobalModel, _ api: ExtensionAPI, _ seriesType: String? = nil) {
        for handler in visualMapEncodingHandlers {
            guard let reset = handler.reset else { continue }
            ecModel.eachSeries { seriesModel, _ in
                if let seriesType = seriesType, seriesModel.subType != seriesType { return }
                let result = reset(seriesModel, ecModel, api, nil)
                // Normalize the reset result to a list of executors.
                var executors: [StageHandlerProgressExecutor] = []
                if let one = result as? StageHandlerProgressExecutor {
                    executors = [one]
                }
                else if let many = result as? [StageHandlerProgressExecutor] {
                    executors = many
                }
                guard !executors.isEmpty else { return }

                let data = seriesModel.getData()
                let count = data.count()
                for executor in executors {
                    if let dataEach = executor.dataEach {
                        for i in 0..<count { dataEach(data, Double(i)) }
                    }
                    else if let progress = executor.progress {
                        var cursor = 0
                        let next: TaskDataIteratorNext = {
                            if cursor < count {
                                let v = Double(cursor); cursor += 1; return v
                            }
                            return nil
                        }
                        let params = StageHandlerProgressParams(
                            start: 0, end: Double(count), count: Double(count), next: next
                        )
                        progress(params, data)
                    }
                }
            }
        }
    }

    // upstream runs every layout before the first visual. Here most layouts run in `render()`, and
    //   so do the chart visuals of these series, which read the layout. They overwrite the colors that
    //   visualMap has encoded before, so visualMap and the stages behind it have to run again.
    private func repeatVisualMapAfterLateVisuals(_ ecModel: GlobalModel, _ api: ExtensionAPI, _ payload: Payload?) {
        guard ecModel.getComponent("visualMap") != nil else { return }
        for seriesType in [SERIES_TYPE_CANDLESTICK, "treemap", SERIES_TYPE_TREE, SERIES_TYPE_SANKEY]
        where !ecModel.getSeriesByType(seriesType).isEmpty {
            performVisualMapStage(ecModel, api, seriesType)
            var dataStyle = dataStyleTask
            dataStyle.seriesType = seriesType
            runSeriesStageHandler(dataStyle, ecModel, api, payload)
            ecModel.eachSeriesByType(seriesType) { seriesModel, _ in symbolVisual.dataSymbolTask(seriesModel, ecModel) }
        }
    }

    /// Run a SERIES_STAGE_TASK handler (`reset` per series, then drive its returned executor over the
    /// data range). Upstream the Scheduler drives `progress`/`dataEach` over data chunks; here it is a
    /// single synchronous pass over `[0, data.count())` (no progressive chunking — documented).
    /// `payload` mirrors upstream's Scheduler handing the in-flight action payload to each stage handler's
    /// `reset(seriesModel, ecModel, api, payload)`. Stage handlers that re-root on an action — notably
    /// `treemapLayout`, which reads `payload.type === 'treemapZoomToNode'` + `retrieveTargetInfo`
    /// (chart/treemap/treemapLayout.swift) — are inert without it.
    private func runSeriesStageHandler(_ handler: StageHandler, _ ecModel: GlobalModel, _ api: ExtensionAPI,
                                       _ payload: Payload?) {
        guard let reset = handler.reset else { return }
        let visitSeries: (@escaping (SeriesModel, Double) -> Void) -> Void = { visit in
            if handler.performRawSeries == true {
                ecModel.eachRawSeries(visit)
            }
            else {
                ecModel.eachSeries(visit)
            }
        }
        visitSeries { seriesModel, _ in
            // seriesType gate (handler.seriesType) — only run for matching series.
            if let st = handler.seriesType, seriesModel.subType != st {
                return
            }
            guard let executor = reset(seriesModel, ecModel, api, payload) as? StageHandlerProgressExecutor else {
                return
            }
            let data = seriesModel.getData()
            let count = data.count()
            if let dataEach = executor.dataEach {
                for i in 0..<count {
                    dataEach(data, Double(i))
                }
            }
            else if let progress = executor.progress {
                // Build a single full-range params (upstream `TaskProgressParams` has start/end/count/next).
                // Upstream the Scheduler supplies `params.next` (a data-index iterator); handlers such as
                // the bar per-item layout (`createProgressiveLayout`'s progress) loop `while (dataIndex =
                // params.next())`. Without a `next` iterator that loop never runs and the handler is a
                // silent no-op — so provide a full-range [0, count) iterator here.
                var cursor = 0
                let next: TaskDataIteratorNext = {
                    if cursor < count {
                        let v = Double(cursor)
                        cursor += 1
                        return v
                    }
                    return nil
                }
                let params = StageHandlerProgressParams(start: 0, end: Double(count), count: Double(count), next: next)
                progress(params, data)
            }
        }
    }

    // ------------------------------------------------------------------------
    // render — `render` (echarts.ts:2430): renderComponents → renderSeries.
    // LAYOUT runs just before series render (upstream layout tasks are part of the visual-task pipe;
    // here the bar cross-series layout is invoked explicitly right before `renderSeries`).
    // ------------------------------------------------------------------------
    private func render(_ ecModel: GlobalModel, _ api: ExtensionAPI, _ payload: Payload?,
                        _ updateParams: UpdateLifecycleParams = UpdateLifecycleParams()) {
        // TODO: allocateZlevels(ecModel) is not ported.

        // BACKGROUND — upstream `echarts._updateBackground` calls `zr.setBackgroundColor(backgroundColor)`
        //   (a painter-level clear color). The driver renders into a bare Group and has no painter clear
        //   hook (that is a host concern, e.g. CALayerPainter's white), so instead draw the resolved
        //   top-level `backgroundColor` as a full-canvas Rect BEHIND everything. Because series are
        //   allowed to use negative `z`/`zlevel`, lowering only `z2` is insufficient: a z:-12 series
        //   would sort before a z:0 background and be covered by it. Pin all three sort keys to the
        //   lowest finite value, matching the painter-level background's before-display-list semantics.
        //   `root` keeps its children across renders, so the prior bg rect must be removed.
        //   Transparent/absent → no rect (the host clear shows through, preserving the default white).
        if let old = _bgRect { _ = root.remove(old); _bgRect = nil }
        // upstream `backgroundColor` is a full `ZRColor`: a string, OR a gradient/pattern OBJECT
        //   (`{image, repeat}` / `{type:'linear'|'radial', …}`). The string arm is bridged to
        //   `.string`; the object arm goes through `zrPaintFromStyleValue` (the same option→ZRColor
        //   bridge the series fills use — now pattern-aware), so a textured page background (pie-pattern's
        //   repeated PNG tile) or a gradient background is honored instead of falling through to white.
        let bgRaw = ecModel.get("backgroundColor", true)
        var bgFill: ZRenderKit.ZRColor? = nil
        if let bg = bgRaw as? String {
            if !bg.isEmpty, bg != "transparent", bg != "rgba(0,0,0,0)" {
                bgFill = .string(bg)
            }
        } else if bgRaw != nil {
            bgFill = zrPaintFromStyleValue(bgRaw)
        }
        if let bgFill = bgFill {
            var shape = RectShape()
            shape.x = 0
            shape.y = 0
            shape.width = _width
            shape.height = _height
            // The style MUST be a typed `PathStyleProps`. `Path`'s prop init does
            // `(value as? PathStyleProps) ?? PathStyleProps()` — a `[String: Any]` casts to nil there,
            // silently yielding an EMPTY style, which then falls back to zrender's DEFAULT_PATH_STYLE
            // whose fill is `#000`.
            var bgStyle = PathStyleProps()
            bgStyle.fill = bgFill
            let bgRect = Rect([
                "shape": shape as PathShape,
                "style": bgStyle,
                "silent": true,
                "zlevel": -Double.greatestFiniteMagnitude,
                "z": -Double.greatestFiniteMagnitude,
                "z2": -Double.greatestFiniteMagnitude
            ])
            _ = root.add(bgRect)
            _bgRect = bgRect
        }

        // LAYOUT — bar cross-series layout (sets bandWidth/offset/size on each series' data layout).
        //   Depends on the axis statistics computed in stage (4).
        ECharts._barLayoutHandler.overallReset?(ecModel, api, nil)
        // LAYOUT (per item) — the bar PROGRESSIVE_LAYOUT handler computes each bar's x/y/width/height
        //   from bandWidth/offset/size + the cartesian `dataToPoint`, and stores it via
        //   `data.setItemLayout`. This is a SERIES_STAGE_TASK (has `reset`), so drive it through the same
        //   `runSeriesStageHandler` used for the visual stages. `BarView.getLayoutCartesian2D` consumes it.
        runSeriesStageHandler(ECharts._barProgressiveLayoutHandler, ecModel, api, payload)

        // Component views include markPoint. Render them only after bar layout has published the
        // per-series offset/size; grouped-bar marker anchors otherwise fall back to the category
        // centre and land on the middle bar instead of their host series.
        renderComponents(ecModel, api, payload)

        // LAYOUT — polar bar sector layout (upstream `registerLayout(barLayoutPolarStageHandler)`). An
        //   OVERALL stage: for each polar axis carrying bar series it computes bar width/offset sharing +
        //   stacking, then each datum's Sector geometry (cx/cy/r0/r/startAngle/endAngle/clockwise) via the
        //   polar `dataToCoord`, storing it with `data.setItemLayout`. `BarView.getLayoutPolar` reads it
        //   back. Runs unconditionally (a no-op when no polar bar series exist — `eachAxisOnKey` yields
        //   nothing). Mirrors the two-arg overall handlers above (pie/funnel).
        barLayoutPolar(ecModel)

        // LAYOUT — pictorialBar cross-series + per-item layout (upstream chart/bar/installPictorialBar.ts).
        //   Same two stages as bar (bandWidth/offset/size, then each item's rect x/y/width/height), gated on
        //   the 'pictorialBar' series type. PictorialBarView.render reads the per-item rect via
        //   data.getItemLayout to size each symbol to its bar.
        //   GUARD (canonical explanation; chart/bar/pictorialBarInstall.swift cites this note): the
        //   `!getSeriesByType(...).isEmpty` gate is a cheap early-out, NOT a correctness requirement and NOT
        //   a deviation from upstream. Axis-stat clients are keyed per `seriesModel.subType`, so the
        //   cross-series `overallReset` only walks `eachAxisOnKey(makeAxisStatKey2("pictorialBar",
        //   cartesian2d))` and only `setLayout`s the series registered under that same key
        //   (layout/barGrid.swift `createCrossSeriesLayoutHandler`). With no pictorialBar series that key
        //   holds zero axes, so the stage is already a no-op; plain bar bandWidth/offset/size are never
        //   touched either way, and `runSeriesStageHandler` likewise skips every series whose `subType`
        //   differs from `handler.seriesType`.
        //   note (ordering deviation): upstream registers the second stage at
        //   `PRIORITY.VISUAL.PROGRESSIVE_LAYOUT` so it runs after EVERY overall layout stage ("Do layout
        //   after other overall layout, which can prepare some information."). This driver has no priority
        //   buckets and runs both pictorialBar stages back-to-back here, so the overall layouts below
        //   (pieLayout, funnelLayout, candlestickLayout, boxplotLayout, sunburstLayoutStageHandler,
        //   treemapLayout) execute AFTER it instead of before. Benign today — pictorialBar only consumes
        //   bandWidth/offset/size from the cross-series handler immediately above — revisit if any later
        //   overall stage must prepare information for it.
        if !ecModel.getSeriesByType(SERIES_TYPE_PICTORIAL_BAR).isEmpty {
            ECharts._pictorialBarLayoutHandler.overallReset?(ecModel, api, nil)
            runSeriesStageHandler(ECharts._pictorialBarProgressiveLayoutHandler, ecModel, api, payload)
        }

        // LAYOUT — pie angle/radius layout (upstream `registerLayout(pieLayout)`). Pie has no cartesian
        //   coord, so `_coordSysMgr` never injects geometry; this OVERALL stage computes each datum's
        //   start/end angle + r0/r via `getCircleLayout` and stores it with `data.setItemLayout`, which
        //   `PieView.render` reads back. Bare 2-arg handler (like the bar layout handlers above).
        pieLayout(ecModel, api)

        // LAYOUT — funnel piece polygons (upstream `registerLayout(funnelLayoutStageHandler)`). Like pie,
        //   funnel is box-usage with no cartesian coord; this OVERALL stage computes each piece's 4-corner
        //   `points` (via createBoxLayoutReference + linearMap) and stores it with `data.setItemLayout`,
        //   which `FunnelView.render` reads back.
        funnelLayout(ecModel, api)

        // LAYOUT + VISUAL — candlestick. Upstream registers `candlestickLayout` (a SERIES_STAGE_TASK that
        //   computes each candle's 8-point `ends` + `sign` from the cartesian `dataToPoint`) and
        //   `candlestickVisual` (colors body/whiskers bull/bear FROM `itemLayout.sign`). candlestickVisual
        //   READS the sign written by candlestickLayout, so — unlike the generic visual stage, which runs
        //   before layout — the layout MUST run first. Upstream orders them by pipeline priority (layout
        //   before visual); the driver reproduces that by running BOTH here (layout, then visual),
        //   after the generic performVisualTasks (candlestickVisual only extends fill/stroke onto the
        //   existing item-visual style, so running it last is correct). Both are SERIES_STAGE_TASKs.
        runSeriesStageHandler(candlestickLayout, ecModel, api, payload)
        runSeriesStageHandler(candlestickVisual, ecModel, api, payload)

        // LAYOUT — boxplot box/whisker geometry (upstream `registerLayout(boxplotLayoutStageHandler)`).
        //   An OVERALL stage (cross-series offset/width from the axis bandWidth statistics); computes each
        //   datum's `ends` + `initBaseline` via `dataToPoint` and stores it with `data.setItemLayout`,
        //   which `BoxplotView.render` reads back. Colors come from the generic visual stage
        //   (visualDrawType:'stroke'), so no dedicated boxplot visual handler is needed. Bare 1-arg handler.
        boxplotLayout(ecModel)

        // LAYOUT + VISUAL — sunburst. Upstream registers `sunburstLayoutStageHandler` (an OVERALL stage
        //   that computes each tree node's sector angle/radius from `center`/`radius`) and
        //   `sunburstVisualStageHandler` (an OVERALL stage that colors each node). Sunburst is coordless
        //   (hierarchical, box-like usage like pie); SunburstView reads the per-node layout back. Both are
        //   OVERALL stage handlers — invoke their `overallReset` directly (like the pie layout stage).
        //   sunburstVisualStageHandler (the color stage) is NOT run here: it must precede the visualMap
        //   component encoding (or its palette fill would clobber the visualMap-mapped color), so layout +
        //   visual already run in performCoordlessSeriesVisualStage in upstream priority order. Layout is
        //   repeated here because updateLayout() enters render() without running the visual-stage helper.
        sunburstLayoutStageHandler.overallReset?(ecModel, api, nil)

        // LAYOUT + VISUAL — treemap. Upstream registers `treemapLayout` (a SERIES_STAGE_TASK whose `reset`
        //   computes each node's rect + area/isInView/invisible) and `treemapVisual` (a SERIES_STAGE_TASK
        //   whose `reset` colors each node FROM that layout). Like candlestick, treemapVisual READS the
        //   layout, so the layout MUST run first; both are SERIES_STAGE_TASKs (reset does the full work and
        //   returns nil), so drive them through `runSeriesStageHandler` (layout, then visual).
        //   `treemapLayout` MUST see the in-flight payload: the drill-down re-root (`treemapZoomToNode`)
        //   is performed by THAT stage (estimateRootSize + calculateRootPosition), not by the noop action
        //   handler.
        runSeriesStageHandler(treemapLayout, ecModel, api, payload)
        runSeriesStageHandler(treemapVisual, ecModel, api, payload)

        // LAYOUT + VISUAL — tree. Upstream registers `treeLayout` (a 2-arg OVERALL layout fn that computes
        //   each node's x/y via the non-layered tidy-tree walk) and `treeVisualStageHandler` (an OVERALL
        //   stage that sets per-node symbol colors). Tree is coordless (hierarchical, box-usage); TreeView
        //   reads the per-node layout back. `treeLayout` is a bare 2-arg fn (like pie/sunburst layout); the
        //   visual is an OVERALL stage handler.
        treeLayout(ecModel, api)
        treeVisualStageHandler.overallReset?(ecModel, api, nil)

        // LAYOUT + VISUAL — graph. Upstream registers two layout stage handlers
        //   (graphCircularLayoutStageHandler for `layout:'circular'`, graphSimpleLayoutStageHandler for
        //   `layout:'none'`/coord-sys), and two visual stage handlers (graphCategoryVisualStageHandler
        //   colors nodes, graphEdgeVisualStageHandler colors edges FROM the node fill). Each layout
        //   handler self-gates on the series `layout` option, so both run every render (only the matching
        //   one does work). GraphView reads each node's [x,y] + each edge's point list from the layout.
        //   The edge visual MUST run AFTER the category visual (edge source/target stroke reads node
        //   fill). All four are OVERALL stage handlers (like sunburst/tree visual).
        // COORD SYS — upstream registers the graph's roam `View` coordinate system via a coord-sys creator
        //   (`registerCoordinateSystem('view', View)` + `createViewCoordSys`) that runs before layout.
        //   MUST run before the layout handlers below (circularLayout force-derefs the coord sys).
        createViewCoordSys(ecModel, api)
        graphCircularLayoutStageHandler.overallReset?(ecModel, api, nil)
        graphSimpleLayoutStageHandler.overallReset?(ecModel, api, nil)
        // `layout:'force'` — iterative physics simulation (graphForceLayoutStageHandler). Self-gates on
        //   the series `layout` option. It makes the simulation and its first step; the further steps are run
        //   by GraphView. Runs alongside the other two.
        graphForceLayoutStageHandler.overallReset?(ecModel, api, nil)
        // graphCategoryVisualStageHandler / graphEdgeVisualStageHandler run in `performChartVisualStage`
        //   (the visual phase, before renderComponents) so the legend can read the category swatch colours.

        // LAYOUT + VISUAL — sankey. Upstream registers `sankeyLayoutStageHandler` (an OVERALL box-layout
        //   stage that computes each node's {x,y,dx,dy} column/height + each edge's {sy,ty,dy} ribbon
        //   offsets, and sets `seriesModel.layoutInfo`) and `sankeyVisualStageHandler` (an OVERALL stage
        //   that colors each node FROM `node.getLayout().value`, and each edge from its lineStyle). Sankey
        //   is coordless (box usage, no cartesian coord); SankeyView reads the per-node/per-edge layout
        //   back. The visual READS the value written by the layout, so — like candlestick/treemap — the
        //   layout MUST run first. `sankeyLayout` is a bare 2-arg fn (like graph/funnel layout); the
        //   visual is an OVERALL stage handler.
        sankeyLayout(ecModel, api)
        sankeyVisualStageHandler.overallReset?(ecModel, api, nil)

        repeatVisualMapAfterLateVisuals(ecModel, api, payload)

        // LAYOUT — chord circular arc layout (upstream `registerLayout(PRIORITY.VISUAL.POST_CHART_LAYOUT,
        //   chordCircularLayoutStageHandler)`). Chord is coordless (box usage, no cartesian coord; reuses
        //   the ported Graph + createGraphFromNodeEdge like Sankey/Graph). This OVERALL stage computes each
        //   node's arc {cx,cy,r0,r,startAngle,endAngle,clockwise,value,ratio,angle} + each edge's ribbon
        //   {s1,s2,t1,t2,sStartAngle,sEndAngle,tStartAngle,tEndAngle,cx,cy,r,clockwise,value} via
        //   getCircleLayout, storing them on node/edge getLayout(). ChordView reads the per-node/per-edge
        //   layout back; getDataParams reads `node.getLayout().value`. `chordCircularLayout` is a bare
        //   2-arg fn (like graph/sankey layout); the stage-handler wrapper exists for the upstream registrar
        //   but the driver invokes it directly (mirrors sankeyLayout).
        chordCircularLayout(ecModel, api)

        // LAYOUT — lines per-item point projection (upstream `registerLayout(linesLayout)`). A
        //   SERIES_STAGE_TASK (seriesType 'lines') whose `reset`→`progress` maps each line's data-space
        //   coords through the cartesian `dataToPoint` (plus the quadratic curveness control point) and
        //   stores it with `data.setItemLayout(i, pts)`. Same wiring as candlestickLayout.
        //   In large mode it makes the packed `linesPoints` buffer that chart/helper/LargeLineDraw draws.
        runSeriesStageHandler(linesLayout, ecModel, api, payload)

        // VISUAL — lines endpoint symbol visuals (upstream `registerVisual(linesVisual)`). A
        //   SERIES_STAGE_TASK (seriesType 'lines') whose `reset` normalizes `symbol`/`symbolSize` into
        //   pairs and stores `fromSymbol`/`toSymbol`/`fromSymbolSize`/`toSymbolSize` as DATA visuals, then
        //   returns a per-item `dataEach` (only when `data.hasItemOption`) writing the same four as ITEM
        //   visuals. It writes NO color (the stroke still comes from the shared visual/style stage), so it
        //   is order-independent w.r.t. performVisualTasks. `ECLine` reads the four visuals
        //   (`getItemVisual(idx, 'fromSymbol'|'toSymbol'|'fromSymbolSize'|'toSymbolSize')`).
        runSeriesStageHandler(linesVisual, ecModel, api, payload)

        // LAYOUT — radar point rings (upstream `registerLayout(radarLayoutStageHandler)`). Radar HAS a
        //   (non-cartesian) coordinate system, already built + updated by `_coordSysMgr.create`/`.update`
        //   (update() stages 3/5). This OVERALL stage maps each datum's per-indicator values through
        //   `coordSys.dataToPoint` into a CLOSED point ring (axes+1 points, last == copy of first) and
        //   stores it with `data.setItemLayout`, which `RadarView.render` reads back. Bare 1-arg handler
        //   (like boxplotLayout); the radarLayoutStageHandler wrapper exists for the upstream registrar,
        //   but the driver invokes `radarLayout(ecModel)` directly (mirrors pieLayout).
        radarLayout(ecModel)

        // LAYOUT — themeRiver stream bands (upstream `registerLayout(themeRiverLayoutStageHandler)`).
        //   ThemeRiver HAS a (non-cartesian) single coordinate system, already built + updated by
        //   `_coordSysMgr.create`/`.update` (update() stages 3/5). This OVERALL stage reads the Single coord
        //   rect + axis orient and writes each datum's {layerIndex,x,y0,y} band point (+ a "layoutInfo" rect/
        //   boundaryGap) via `data.setItemLayout`/`data.setLayout`, which `ThemeRiverView.render` reads back
        //   to draw one Polygon per layer. Run AFTER the coord update (it casts seriesModel.coordinateSystem
        //   to Single). `themeRiverLayoutStageHandler` wraps this for the upstream registrar, but the
        //   driver invokes `themeRiverLayout(ecModel, api)` directly (mirrors sankeyLayout / radarLayout).
        themeRiverLayout(ecModel, api)

        // LAYOUT — map region-center symbols (upstream `registerLayout(mapSymbolLayoutStageHandler)`). For
        //   each map-series group with its own geo, this OVERALL stage projects each region center through
        //   the injected Geo (`geo.dataToPoint(region.getCenter())`) and stores `{point, offset}` on the
        //   per-series `originalData` item layout (the legend symbol positions), then stamps `showLabel` on
        //   the main series' data so label-less regions still get a name label. Reads `originalData` (set by
        //   the mapDataStatistic processor in stage 4) + the Geo coord (set by geoCreator in stage 3), so it
        //   runs here after both. `mapSymbolLayoutStageHandler` wraps this for the upstream registrar, but the
        //   driver invokes `mapSymbolLayout(ecModel)` directly (mirrors sankeyLayout / radarLayout).
        mapSymbolLayout(ecModel)

        // VISUAL — parallel per-line opacity (upstream `registerVisual(PRIORITY.VISUAL.BRUSH, parallelVisual)`).
        //   Parallel HAS a coordinate system, already built + updated by `_coordSysMgr.create`/`.update`
        //   (update() stages 3/5). This SERIES_STAGE_TASK sets each line's item-visual `style.opacity` from
        //   its active state ('normal' / 'active' / 'inactive', see `Parallel.eachActiveState`).
        //   ParallelView.render reads that item-visual style back. Run
        //   AFTER the generic performVisualTasks (it only extends `opacity` onto the existing style bag).
        runSeriesStageHandler(parallelVisual, ecModel, api, payload)

        // LAYOUT — point-series pixel projection (upstream `registerLayout(layoutPoints('scatter'))` in
        //   chart/scatter/install.ts and `layoutPoints('effectScatter')` in chart/effectScatter/install.ts).
        //   A SERIES_STAGE_TASK whose `progress` runs each datum through `coordSys.dataToPoint` and stores
        //   the pixel point with `data.setItemLayout(i, point)`. ScatterView/EffectScatterView inline the
        //   same math for drawing, but `SeriesModel#brushSelector` reads `data.getItemLayout(dataIndex)` —
        //   so WITHOUT this stage a brush over a scatter selects nothing at all.
        //   Upstream also registers `layoutPoints('line', true)` (chart/line/install.ts), whose
        //   `forceStoreInTypedArray` branch writes the flat `data.setLayout('points')` buffer that LineView
        //   reads. The polar branch is handled by `pointsLayoutCoordSys` (see layout/points.swift).
        runSeriesStageHandler(pointsLayout("line", true), ecModel, api, payload)
        runSeriesStageHandler(pointsLayout("scatter"), ecModel, api, payload)
        runSeriesStageHandler(pointsLayout("effectScatter"), ecModel, api, payload)

        // VISUAL (brush) — upstream PRIORITY.VISUAL.BRUSH (5000), the same priority as parallelVisual above,
        //   i.e. AFTER every layout stage (so each datum's `getItemLayout` pixel geometry exists for the rect
        //   selector) and BEFORE `renderSeries` draws (so the in/out-of-brush item-visual color the encoder
        //   writes is picked up by the draw). `brushVisual` self-gates (eachComponent("brush") → no-op when
        //   absent), rebuilds each area's pixel range from its coordRange (layoutCovers), tests every series
        //   datum against the rect selector, and marks inBrush/outOfBrush — recoloring the unselected to the
        //   `outOfBrush` color (dim).
        //   The PAYLOAD is threaded through (upstream `visualEncoding.brushVisual(ecModel, api, payload)`):
        //   it is what arms the paint cursor (`takeGlobalCursor` -> `brushModel.setBrushOption`) and what
        //   gates the `brushSelect` dispatch (upstream never fires `brushselected` for a plain setOption).
        brushVisual(ecModel, api, payload)

        for chartView in _chartsViews {
            chartView.__alive = false
        }

        renderSeries(ecModel, api, payload, updateParams)

        // Remove groups of unrendered charts
        for chartView in _chartsViews where !chartView.__alive {
            chartView.remove(ecModel, api)
        }

        // Every changed element asks its zr for a repaint. This is for a render that only removed something.
        getZr()?.refresh()
    }

    // ------------------------------------------------------------------------
    // Prepare view instances of charts and components. Ported from `prepareView` (echarts.ts:1687-1770).
    // ------------------------------------------------------------------------
    private func prepareView(isComponent: Bool) {
        guard let ecModel = _model else { return }
        let api = _api!

        if isComponent { for view in _componentsViews { view.__alive = false } }
        else { for view in _chartsViews { view.__alive = false } }

        func doPrepare(_ model: ComponentModel) {
            // By default view will be reused if possible for the case that `setOption` with "notMerge"
            // mode and need to enable transition animation. (Usually, when they have the same id, or
            // especially no id but have the same type & name & index. See the `model.id` generation
            // rule in `makeIdAndName` and `viewId` generation rule here).
            // But in `replaceMerge` mode, this feature should be able to disabled when it is clear that
            // the new model has nothing to do with the old model.
            let requireNewView = model.__requireNewView ?? false
            // This command should not work twice.
            model.__requireNewView = false
            // Consider: id same and type changed.
            let viewId = "_ec_\(model.id)_\(model.type)"
            if isComponent {
                let existing = requireNewView ? nil : _componentsMap[viewId]
                let view = existing ?? {
                    // getClass(classType.main, classType.sub) → factory keyed by FULL type first (subtype
                    //   dispatch, e.g. 'visualMap.continuous'), then by mainType (e.g. 'legend' whose full
                    //   type is 'legend.plain'). Most components have full type == mainType, so the fallback
                    //   is what they resolve through.
                    guard let factory = _componentViewFactories[model.type] ?? _componentViewFactories[model.mainType] else {
                        // no component view registered for this mainType — skip (a general fallback guard).
                        return nil as ComponentView?
                    }
                    let v = factory()
                    v.`init`(ecModel, api)
                    _componentsMap[viewId] = v
                    _componentsViews.append(v)
                    _ = root.add(v.group)
                    storage.addRoot(v.group)
                    return v
                }()
                guard let componentView = view else { return }
                model.__viewId = viewId
                componentView.__id = viewId
                componentView.__alive = true
                componentView.__model = model
            }
            else {
                guard let seriesModel = model as? SeriesModel else { return }
                let existing = requireNewView ? nil : _chartsMap[viewId]
                let view = existing ?? {
                    // ChartView.getClass(classType.sub) → factory keyed by series subType.
                    guard let factory = _chartViewFactories[seriesModel.subType] else {
                        // no chart view registered for this subType — skip (a general fallback guard).
                        return nil as ChartView?
                    }
                    let v = factory()
                    v.init_(ecModel, api)
                    _chartsMap[viewId] = v
                    _chartsViews.append(v)
                    _ = root.add(v.group)
                    storage.addRoot(v.group)
                    return v
                }()
                guard let chartView = view else { return }
                model.__viewId = viewId
                chartView.__id = viewId
                chartView.__alive = true
                chartView.__model = seriesModel
                _scheduler.prepareView(chartView, seriesModel, ecModel, api)
                // the initial value makes the implicitly-unwrapped `pipelineContext` non-nil for
                //   every reader. `updateStreamModes` computes the real one in each `update`, before the layout
                //   stages and `renderSeries`. Do NOT re-derive a private `large` predicate at a call site —
                //   read `pipelineContext.large`.
                seriesModel.pipelineContext = PipelineContext(progressiveRender: false, large: false, modDataCount: nil)
            }
        }

        if isComponent {
            ecModel.eachComponent({ (componentType, model, _) in
                if componentType != "series" { doPrepare(model) }
            })
        }
        else {
            // upstream uses `eachSeries`. No series is filtered yet when the option has changed, but a
            //   custom action with `update: 'prepareAndUpdate'` gets here with a series hidden by the legend.
            //   Its view must survive, otherwise the series can not come back.
            ecModel.eachRawSeries { seriesModel, _ in doPrepare(seriesModel) }
        }

        if isComponent {
            var i = 0
            while i < _componentsViews.count {
                let view = _componentsViews[i]
                if view.__alive != true {
                    _ = root.remove(view.group)
                    storage.delRoot(view.group)
                    view.dispose(ecModel, api)
                    _componentsViews.remove(at: i)
                    if let viewId = view.__id, _componentsMap[viewId] === view {
                        _componentsMap.removeValue(forKey: viewId)
                    }
                    view.__id = nil
                }
                else {
                    i += 1
                }
            }
        }
        else {
            var i = 0
            while i < _chartsViews.count {
                let view = _chartsViews[i]
                if !view.__alive {
                    view.renderTask.dispose()
                    _ = root.remove(view.group)
                    _removedChartGroups.append(view.group)
                    storage.delRoot(view.group)
                    view.dispose(ecModel, api)
                    _chartsViews.remove(at: i)
                    if let viewId = view.__id, _chartsMap[viewId] === view {
                        _chartsMap.removeValue(forKey: viewId)
                    }
                    view.__id = nil
                }
                else {
                    i += 1
                }
            }
        }
    }

    // upstream `clearStates(model, view)` (echarts.ts:2667): before a (possibly reused) view re-renders,
    //   reset its rendered elements to the normal state so a lingering emphasis/select from before a
    //   merge-mode setOption does not survive into the new render. Runs BEFORE render (walks the OLD
    //   element tree). Skips elements fading out (a leave-scoped animator) so their fade is not
    //   interrupted — the port's `isElementRemoved` also keys off `__zr == nil`, but in the headless
    //   driver every element has a nil `__zr`, so only the leave-animator branch is meaningful here.
    private func clearRenderedStates(_ eachRendered: (@escaping (Element) -> Bool) -> Void) {
        eachRendered { el in
            if el.animators.contains(where: { $0.scope == "leave" }) { return false }
            if let tc = el.getTextContent() { tc.stateTransition = nil }
            if let tg = el.getTextGuideLine() { tg.stateTransition = nil }
            el.stateTransition = nil
            if el.hasState() {
                el.prevStates = el.currentStates
                el.clearStates()
            } else if el.prevStates != nil {
                el.prevStates = nil
            }
            return false
        }
    }

    // upstream `updateStates(model, view)` (echarts.ts:2697): AFTER render, save each emphasis-capable
    //   Path's NORMAL fill/stroke, restore its pre-render states without animation, install the model's
    //   state transition, then re-derive interaction states from the persistent selected/hover flags.
    //   The restore + re-apply legs are load-bearing when a full update happens under a stationary
    //   pointer: the state remains emphasis, but its style must be rebuilt from the newly rendered visual.
    private func updateRenderedStates(
        _ model: Model,
        _ eachRendered: (@escaping (Element) -> Bool) -> Void
    ) {
        // const stateAnimationModel = (model as SeriesModel).getModel('stateAnimation');
        let stateAnimationModel = model.getModel("stateAnimation")
        // const enableAnimation = model.isAnimationEnabled();
        let enableAnimation = model.isAnimationEnabled() == true
        // const duration = stateAnimationModel.get('duration');
        let duration = zNum(stateAnimationModel.get("duration")) ?? 0
        // const stateTransition = duration > 0 ? {...} : null;
        var stateTransition: ElementAnimateConfig?
        if duration > 0 {
            var transition = ElementAnimateConfig()
            transition.duration = duration
            transition.delay = zNum(stateAnimationModel.get("delay")) ?? 0
            if let easing = stateAnimationModel.get("easing") as? String {
                transition.easing = .named(easing)
            }
            else if let easing = stateAnimationModel.get("easing") as? AnimationEasing {
                transition.easing = easing
            }
            stateTransition = transition
        }
        eachRendered { el in
            guard el.states["emphasis"] != nil else { return false }
            // Not applied on removed elements, it may still in fading.
            if isElementRemoved(el) { return false }
            if let p = el as? Path { states.savePathStates(p) }

            // Only updated on changed element. In case element is incremental and don't want to rerender.
            // TODO, a more proper way?
            if el.__dirty != 0, let prevStates = el.prevStates {
                // Restore states without animation.
                el.useStates(prevStates)
            }

            // Update state transition and enable animation again.
            if enableAnimation {
                el.stateTransition = stateTransition
                let textContent = el.getTextContent()
                let textGuide = el.getTextGuideLine()
                // TODO Is it necessary to animate label?
                textContent?.stateTransition = stateTransition
                textGuide?.stateTransition = stateTransition
            }

            // Use highlighted and selected flag to toggle states.
            if el.__dirty != 0 {
                states.applyElementStates(el)
            }
            return false
        }
    }

    private func renderComponents(_ ecModel: GlobalModel, _ api: ExtensionAPI, _ payload: Payload?) {
        // upstream: `renderComponents(ecModel, api, payload)` — the action payload is handed to every
        //   component view's `render`. Views read it to skip work they themselves caused: BrushView
        //   compares `payload.$from` with its own model id so a cover being DRAGGED is not rebuilt underneath
        //   the drag.
        let payload = payload ?? Payload(type: "")
        for componentView in _componentsViews {
            guard let model = componentView.__model else { continue }
            // upstream throws in the view of an axis that belongs to no coordinate system.
            if let axisModel = model as? AxisBaseModel, !axisModel.hasAxis {
                log.error(
                    "\(model.mainType) (index: \(Int(model.componentIndex))) is not drawn:"
                        + " its coordinate system is not complete.",
                    true
                )
                continue
            }
            // upstream renderComponents wraps render with clearStates (before) — reset a reused view.
            clearRenderedStates(componentView.eachRendered)
            componentView.render(model, ecModel, api, payload)
            // upstream echarts.ts renderComponents runs `updateZ(model, view)` after each render — set
            //   every rendered element's z/zlevel from the model. Coordinate components default z:0.
            // Components such as `graphic` and marker models author element-level z values
            // themselves (for example the invisible draggable handles in line-draggable use
            // z:100), which `preventAutoZ` preserves.
            updateZ(model, componentView.eachRendered)
            // upstream renderComponents `updateStates(model, view)` (echarts.ts:2464) — save each
            //   emphasis-capable element's normal fill so hover lifts it (see updateRenderedStates).
            updateRenderedStates(model, componentView.eachRendered)
            // upstream (echarts.ts renderComponents): a rendered view is marked alive so the
            //   `updateDirectly` light-update path (callView's `view.__alive` guard) can dispatch
            //   highlight/downplay/updateView to it. Without this, all light-update dispatch no-ops.
            componentView.__alive = true
        }
    }

    private func zNum(_ v: Any?) -> Double? {
        if let d = v as? Double { return d }
        if let i = v as? Int { return Double(i) }
        if let n = v as? NSNumber { return n.doubleValue }
        return nil
    }

    /**
     * Update chart and blend.
     */
    private func updateBlend(_ seriesModel: SeriesModel, _ chartView: ChartView) {
        let option = seriesModel.get("blendMode")
        let blendMode = number.jsTruthy(option) ? option as? String : nil
        chartView.eachRendered { el in
            // NOTICE: Do not call any method that can set REDRAW_BIT,
            // otherwise progressive rendering is broken.

            // FIXME marker and other components
            // DON'T mark the element dirty. In case element is incremental and don't want to rerender.
            if let el = el as? Displayable, el.styleBlend != blendMode {
                el.styleBlend = blendMode
            }
            return false
        }
    }

    // upstream: function updateZ(model: ComponentModel, view: ComponentView | ChartView): void
    private func updateZ(_ model: ComponentModel, _ eachRendered: (_ cb: @escaping (_ el: Element) -> Bool) -> Void) {
        if model.preventAutoZ {
            return
        }
        let zInfo = retrieveZInfo(model)
        // Set z and zlevel
        eachRendered { el in
            traverseUpdateZ(el, zInfo.z, zInfo.zlevel)
            // Don't traverse the children because it has been traversed in _updateZ.
            return true
        }
    }

    // renderSeries (echarts.ts:2472) — minimal: bypass the Scheduler `renderTask.perform` and call
    // `chartView.render(...)` directly (documented deviation; no progressive/incremental rendering).
    // The four `lifecycle.trigger(...)`s and their `updateParams` ARE faithful (echarts.ts:2483-2538) —
    // they are what drives `universalTransition` (animation/universalTransition.swift), which listens on
    // 'series:beforeupdate' + 'series:transition'.
    private func renderSeries(
        _ ecModel: GlobalModel,
        _ api: ExtensionAPI,
        _ payload: Payload?,
        _ updateParams: UpdateLifecycleParams,
        _ dirtySeries: Set<ObjectIdentifier>? = nil
    ) {
        // upstream: `renderSeries(ecModel, api, payload, ...)` — the in-flight action payload reaches every
        //   series view's `render`. Views read it both to filter themselves out of a targeted dispatch
        //   (`findComponents({... query: payload})`, e.g. TreemapView) and to recover the action's target
        //   node (`retrieveTargetInfo`). Mirrors `renderComponents` above.
        let payload = payload ?? Payload(type: "")

        // updateParams = extend(updateParams || {}, { updatedSeries: ecModel.getSeries() });
        var updateParams = updateParams
        updateParams.updatedSeries = ecModel.getSeries().filter {
            dirtySeries?.contains(ObjectIdentifier($0)) ?? true
        }

        // TODO progressive?
        _labelManager.clearLabels()
        lifecycle.trigger("series:beforeupdate", ecModel, api, updateParams)

        ecModel.eachSeries { seriesModel, _ in
            if let dirtySeries = dirtySeries, !dirtySeries.contains(ObjectIdentifier(seriesModel)) { return }
            guard let chartView = self.viewOfSeriesModel(seriesModel) else { return }
            // upstream (echarts.ts renderSeries): mark the rendered view alive so the `updateDirectly`
            //   light-update path (callView's `view.__alive` guard) can dispatch highlight/downplay to it.
            chartView.__alive = true
            // upstream renderSeries clearStates (echarts.ts:2499) — reset a reused view's elements to
            //   normal before re-render so emphasis/select from before a merge-mode setOption is gone.
            self.clearRenderedStates(chartView.eachRendered)
            chartView.render(seriesModel, ecModel, api, payload)

            chartView.group.silent = number.jsTruthy(seriesModel.get("silent"))

            self.updateBlend(seriesModel, chartView)

            // upstream renderSeries `updateSeriesElementSelection(seriesModel)` (echarts.ts:2515) —
            //   re-apply the select state from the model's selectedMap after render, so a selected
            //   pie sector / bar stays selected across a merge-mode setOption re-render.
            states.updateSeriesElementSelection(seriesModel)
        }

        // LABEL LAYOUT — upstream registers `installLabelLayout` for 'series:layoutlabels', once every series
        //   view has attached its label textContents. It applies each series' user `labelLayout` option
        //   (x / y / rotate / align / moveOverlap / hideOverlap) and resolves cross-label overlap globally
        //   (rotated-rect OBB `hideOverlap`). A chart without such an option only gets its label animation.
        _labelManager.runLabelLayoutStage(_chartsViews.filter { $0.__alive }, api)
        lifecycle.trigger("series:layoutlabels", ecModel, api, updateParams)

        // transition after label is layouted.
        lifecycle.trigger("series:transition", ecModel, api, updateParams)
        _removedChartGroups.removeAll()

        ecModel.eachSeries { seriesModel, _ in
            if let dirtySeries = dirtySeries, !dirtySeries.contains(ObjectIdentifier(seriesModel)) { return }
            guard let chartView = self.viewOfSeriesModel(seriesModel) else { return }
            // Update Z after labels updated. Before applying states.
            self.updateZ(seriesModel, chartView.eachRendered)

            // NOTE: Update states after label is updated.
            // label should be in normal status when layouting.
            // upstream renderSeries `updateStates(seriesModel, view)` (echarts.ts:2532) — save each
            //   emphasis-capable element's normal fill so a hover LIFTS it (see updateRenderedStates).
            //   THIS is what makes hover-emphasis visible for a datum with no explicit emphasis.itemStyle.
            //   It runs AFTER 'series:transition' on purpose: applyMorphAnimation animates with
            //   `setToFinal: true`, so the morph target's style is already final and the saved
            //   normal fill is the correct one.
            self.updateRenderedStates(seriesModel, chartView.eachRendered)
        }

        // updateHoverLayerStatus(ecIns, ecModel) — TODO: hover layer not ported.

        lifecycle.trigger("series:afterupdate", ecModel, api, updateParams)
    }

    // ========================================================================
    // ACTION DISPATCH ROUND-TRIP — ported from echarts.ts `dispatchAction` (1574) +
    // `doDispatchAction` (2148) + `flushPendingActions`/`triggerUpdatedEvent` (2274).
    // ========================================================================

    /// Ported from `ECharts.dispatchAction` (echarts.ts:1574-1624).
    public func dispatchAction(_ payload: Payload, _ opt: DispatchActionOpt? = nil) {
        if _disposed {
            disposedWarning()
            return
        }

        // if (!isObject(opt)) { opt = {silent: !!opt}; }
        //   The `boolean | {silent,flush}` normalization is absorbed by `DispatchActionOpt` (nil → silent:false;
        //   the bare-boolean form is `DispatchActionOpt(true)`).
        let opt = opt ?? DispatchActionOpt(silent: false)

        // if (!actions[payload.type]) { return; }  — unregistered action type is a silent no-op.
        //   `lookupAction` is the accessor of the action registry (core/action.swift).
        guard lookupAction(payload.type) != nil else {
            return
        }

        // Avoid dispatch action before setOption. Especially in `connect`.
        // if (!this._model) { return; }
        guard _model != nil else {
            return
        }

        let payload = normalizePayload(payload)

        // May dispatchAction in rendering procedure → queue it and drain after the cycle.
        // if (this[IN_EC_CYCLE_KEY]) { this._pendingActions.push(payload); return; }
        if _inEcCycle {
            _pendingActions.append(payload)
            return
        }

        ECharts.beginEntry("dispatchAction")
        defer { ECharts.endEntry() }

        let silent = opt.silent
        doDispatchAction(payload, silent)

        let flush = opt.flush
        if flush == true {
            // upstream: this._zr.flush();
            // TODO: `flush: true` is ignored. The model and the elements are up to date here, but the painter
            //   draws them in the next frame of the zr.
        }
        else if flush != false {
            // upstream: `else if (flush !== false && env.browser.weChat) this._throttledZrFlush();`
            // note (platform): the WeChat throttled-flush workaround is N/A (no browser env).
        }

        flushPendingActions(silent)
        applyChangedStatesWithoutFrames()

        triggerUpdatedEvent(silent)
    }

    /// Ported from `doDispatchAction` (echarts.ts:2148-2272).
    private func doDispatchAction(_ payload: Payload, _ silent: Bool) {
        guard let ecModel = getModel() else { return }
        let api = _api!
        let payloadType = payload.type
        let escapeConnect = payload.escapeConnect
        guard let actionInfo = lookupAction(payloadType) else { return }

        // const cptTypeTmp = (actionInfo.update || 'update').split(':');
        // const updateMethod = cptTypeTmp.pop();
        // const cptType = cptTypeTmp[0] != null && parseClassType(cptTypeTmp[0]);
        var cptTypeTmp = (actionInfo.update ?? "update").components(separatedBy: ":")
        let updateMethod = cptTypeTmp.removeLast()     // pop() — the trailing update-method name.
        let cptType: ComponentTypeInfo? = cptTypeTmp.first != nil
            ? clazz.parseClassType(cptTypeTmp[0]) : nil   // only set when the update spec had a "cpt:method" prefix.

        _inEcCycle = true
        updateECUpdateCycleVersion()

        // Batch action → one payload per batch item (`defaults(extend({}, item), payload); item.batch = null`).
        var payloads: [Payload] = [payload]
        var batched = false
        if let batch = payload.batch {
            batched = true
            payloads = batch.map { item in
                // extend({}, item) then defaults(..., payload): item's fields win, payload fills the gaps.
                var p = Payload(type: payload.type)         // type comes from payload (PayloadItem has none).
                p.escapeConnect = payload.escapeConnect     // escapeConnect only on payload.
                p.animation = item.animation ?? payload.animation
                p.excludeSeriesId = item.excludeSeriesId ?? payload.excludeSeriesId
                var bag = payload.other                     // payload defaults …
                for (k, v) in item.other { bag[k] = v }     // … overlaid by the item (item wins).
                p.other = bag
                p.batch = nil                               // item.batch = null
                return p
            }
        }

        var eventObjBatch: [ECActionEvent] = []
        var eventObj: ECActionEvent?
        var actionResultBatch: [ECEventData] = []
        // actionInfo.nonRefinedEventType is computed by registerAction.
        let nonRefinedEventType = actionInfo.nonRefinedEventType

        let isSelectChange = states.isSelectChangePayload(payload)
        let isHighDown = states.isHighDownPayload(payload)

        // Only leave blur once if there are multiple batches.
        // if (isHighDown) { allLeaveBlur(this._api); }
        if isHighDown {
            states.allLeaveBlur(_api)
        }

        for batchItem in payloads {
            // The ONE thing an ActionHandler is designed to do: modify the models. Runs for every payload.
            let actionResult: ECEventData? = actionInfo.action?(batchItem, ecModel, api)
            if actionInfo.refineEvent != nil {
                actionResultBatch.append(actionResult ?? [:])
            }
            var e = ECActionEvent(type: nonRefinedEventType)
            // upstream: `eventObj = eventObj || extend({} as ECActionEvent, batchItem)` — when the action
            //   handler returns nothing, the event IS a copy of the payload (that is how a user's
            //   `legendselectchanged` handler reads `params.name` / `params.selected`). The payload's
            //   dynamic bag is `batchItem.other`; the action's returned bag wins when present.
            e.eventData = actionInfo.refineEvent == nil ? actionResult ?? batchItem.other : batchItem.other
            e.componentType = e.eventData["componentType"] as? String
            e.componentIndex = number.optionNumber(e.eventData["componentIndex"])
            e.seriesIndex = number.optionNumber(e.eventData["seriesIndex"])
            e.escapeConnect = batchItem.escapeConnect
            eventObj = e
            eventObjBatch.append(e)

            // light update does not perform data process, layout and visual.
            if isHighDown {
                // const { queryOptionMap, mainTypeSpecified } = modelUtil.preParseFinder(payload);
                // const componentMainType = mainTypeSpecified ? queryOptionMap.keys()[0] : 'series';
                //   Upstream inspects the OUTER `payload` (not the batch item). The finder keys
                //   (seriesIndex/xAxisIndex/…) live in `payload.other` in this port, so the dynamic bag IS
                //   the ModelFinderObject preParseFinder inspects.
                let pre = model.preParseFinder(payload.other as ModelFinder)
                let componentMainType = pre.mainTypeSpecified
                    ? (pre.queryOptionMap.keys().first ?? "series")
                    : "series"
                updateDirectly(updateMethod, batchItem, componentMainType)
                markStatusToUpdate()
            }
            else if isSelectChange {
                // At present `dispatchAction({ type: 'select', ... })` is not supported on components.
                // geo still uses 'geoselect'.
                updateDirectly(updateMethod, batchItem, "series")
                markStatusToUpdate()
            }
            else if cptType != nil {
                updateDirectly(updateMethod, batchItem, cptType!.main, cptType!.sub)
            }
        }

        if updateMethod != "none" && !isHighDown && !isSelectChange && cptType == nil {
            // upstream: if (this[PENDING_UPDATE]) { prepare(this); updateMethods.update…; } else
            //   updateMethods[updateMethod].call(this, payload);
            //   PENDING_UPDATE (a still-dirty setOption awaiting flush) is not tracked in the driver,
            //   so there is only the else-branch.
            // Route to the update method the action declares. The light methods (updateView/
            //   updateVisual/updateLayout/updateTransform) reuse the persistent views and skip data
            //   reprocessing; 'update'/'prepareAndUpdate' run the full pipeline. (Every layout stage
            //   lives inside render(), so updateView/updateLayout re-lay-out too.)
            switch updateMethod {
            case "updateView":      updateView(payload)
            case "updateVisual":    updateVisual(payload)
            case "updateLayout":    updateLayout(payload)
            case "updateTransform": updateTransform(payload)
            case "prepareAndUpdate": prepareAndUpdate(payload)
            default:                update(payload)
            }
        }

        // Follow the rule of action batch (build the outer event object; kept for structural fidelity).
        if batched {
            var e = ECActionEvent(type: nonRefinedEventType)
            e.escapeConnect = escapeConnect
            e.batch = eventObjBatch.map { $0.eventData }
            eventObj = e
        }
        // else: eventObj is the single per-item event built above (upstream: eventObjBatch[0]).

        _inEcCycle = false

        if !silent {
            var refinedEvent: ECActionEvent?
            if let refineEvent = actionInfo.refineEvent {
                let eventContent = refineEvent(actionResultBatch, payload, ecModel, api).eventContent
                var e = ECActionEvent(type: actionInfo.refinedEventType)
                e.eventData = eventContent
                e.eventData["fromAction"] = payload.type
                e.eventData["fromActionPayload"] = payload
                e.escapeConnect = true
                refinedEvent = e
            }

            let messageCenter = self._messageCenter
            // - If `refineEvent` created a `refinedEvent`, `eventObj` (replicated from the original payload)
            //  is still needed to be triggered for the feature `connect`. But it will not be triggered to
            //  users in this case.
            // - If no `refineEvent` used, `eventObj` will be triggered for both `connect` and users.
            if let eventObj = eventObj {
                messageCenter.trigger(eventObj.type, eventObj)
            }
            if let refinedEvent = refinedEvent {
                messageCenter.trigger(refinedEvent.type, refinedEvent)
            }
        }
    }

    /// Ported from `flushPendingActions` (echarts.ts:2274-2280). Drain + re-dispatch queued actions.
    private func flushPendingActions(_ silent: Bool) {
        while !_pendingActions.isEmpty {
            // An event handler of the previous action may have disposed the chart.
            if _disposed {
                _pendingActions = []
                return
            }
            let payload = _pendingActions.removeFirst()   // pendingActions.shift()
            doDispatchAction(payload, silent)
        }
    }

    /// Ported from `markStatusToUpdate` (echarts.ts:2541-2545).
    func markStatusToUpdate() {
        _statusNeedsUpdate = true
        // Wake up zrender if it's sleep. Let it update states in the next frame.
        getZr()?.wakeUp()
    }

    /// Ported from `ECharts.prototype._onframe` (echarts.ts:620-709), without the lazy update and the stream
    /// progress, which are not ported.
    private func _onframe() {
        if _disposed {
            return
        }
        applyChangedStates()
    }

    /// The end of a public call. Upstream applies the changed states in the next frame only, once for all the
    /// actions and pointer events since the last one: the default states of an element are derived from its
    /// present z2 and opacity, so applying them more often gives other values. There may never be a next frame: a
    /// driver without a zr, one whose elements were added to the zr of someone else, and a zr whose host has no
    /// clock, or not now. There the call itself has to do it.
    func applyChangedStatesWithoutFrames() {
        if let zr = getZr(), zr === _zrWithEvents, zr.animation.hasFrames {
            return
        }
        applyChangedStates()
    }

    /// Ported from `applyChangedStates` + `applyElementStates` (echarts.ts). Removed elements can stay
    /// in storage for their leave animation and must not receive a new interaction state.
    func applyChangedStates() {
        guard _statusNeedsUpdate, !_disposed else { return }
        storage.traverse { el in
            if !isElementRemoved(el) {
                states.applyElementStates(el)
            }
        }
        _statusNeedsUpdate = false
    }

    /// Ported from `triggerUpdatedEvent` (echarts.ts:2282-2284).
    private func triggerUpdatedEvent(_ silent: Bool) {
        // upstream: !silent && this.trigger('updated');
        // not after an event handler has disposed the chart, there is nothing left to read.
        if !silent && !_disposed {
            self.trigger("updated")
        }
    }

    // ------------------------------------------------------------------------
    // updateDirectly — ported from the module-local `updateDirectly` (echarts.ts:1772-1866).
    //   The LIGHT UPDATE: resolve the payload-targeted series/component models, apply the
    //   blur/emphasis/select state in pass 1, then call the view's `method` (highlight/downplay/
    //   updateView/…) in pass 2. Performs NO data-process / layout / visual pass.
    // Upstream is a closure over the `ECharts` instance; here it is a private method (has `_model`,
    //   `_api`, and the view maps in scope).
    // ------------------------------------------------------------------------
    private func updateDirectly(
        _ method: String,
        _ payload: Payload,
        _ mainType: ComponentMainType,
        _ subType: ComponentSubType? = nil
    ) {
        guard let ecModel = _model else { return }   // upstream: `ecModel && ecModel.eachComponent(...)`
        let api = _api!

        ecModel.setUpdatePayload(payload)

        // broadcast
        if mainType.isEmpty {
            // FIXME
            // Chart will not be update directly here, except set dirty.
            // But there is no such scenario now.
            for view in _componentsViews {
                if let m = view.__model { callComponentViewMethod(view, m, method, payload, ecModel, api) }
            }
            for view in _chartsViews {
                if let m = view.__model { callChartViewMethod(view, m, method, payload, ecModel, api) }
            }
            return
        }

        let condition = model.makeQueryConditionKindA(payload, mainType, subType)

        // const excludeSeriesId = payload.excludeSeriesId; → Set<String> of resolved ids.
        var excludeSeriesIdSet: Set<String>? = nil
        if let excludeSeriesId = payload.excludeSeriesId {
            var set = Set<String>()
            let ids: [Any] = model.normalizeToArray(excludeSeriesId)
            for id in ids {
                if let modelId = model.convertOptionIdName(id, nil) {
                    set.insert(modelId)
                }
            }
            excludeSeriesIdSet = set
        }
        func isExcluded(_ m: ComponentModel) -> Bool {
            return excludeSeriesIdSet?.contains(m.id) ?? false
        }

        // ---- pass 1: mutate models / apply blur + emphasis + select state ----
        ecModel.eachComponent(condition, { m, _ in
            if isExcluded(m) { return }

            if states.isHighDownPayload(payload) {
                if let seriesModel = m as? SeriesModel {
                    let notBlur = number.jsTruthy(payload.other["notBlur"])
                    let disabled = number.jsTruthy(seriesModel.get(["emphasis", "disabled"]))
                    if payload.type == states.HIGHLIGHT_ACTION_TYPE && !notBlur && !disabled {
                        states.blurSeriesFromHighlightPayload(seriesModel, payload, api)
                    }
                }
                else {
                    // Component (non-series) high-down dispatch (upstream echarts.ts:1820-1834).
                    let notBlur = number.jsTruthy(payload.other["notBlur"])
                    let found = states.findComponentHighDownDispatchers(
                        m.mainType, m.componentIndex, payload.other["name"] as? String, api
                    )
                    if payload.type == states.HIGHLIGHT_ACTION_TYPE && found.focusSelf && !notBlur {
                        states.blurComponent(m.mainType, m.componentIndex, api)
                    }
                    if let dispatchers = found.dispatchers {
                        util.each(dispatchers) { d, _ in
                            payload.type == states.HIGHLIGHT_ACTION_TYPE
                                ? states.enterEmphasis(d) : states.leaveEmphasis(d)
                        }
                    }
                }
            }
            else if states.isSelectChangePayload(payload) {
                // TODO geo
                if let seriesModel = m as? SeriesModel {
                    states.toggleSelectionFromPayload(seriesModel, payload, api)
                    states.updateSeriesElementSelection(seriesModel)
                    markStatusToUpdate()
                }
            }
        })

        // ---- pass 2: light update on each affected view (upstream `callView(ecIns[map][__viewId])`) ----
        ecModel.eachComponent(condition, { m, _ in
            if isExcluded(m) { return }
            self.callViewMethod(m, method, payload, ecModel, api)
        })
    }

    // Upstream `callView(view)` = `view && view.__alive && view[method] && view[method](model, ecModel,
    //   api, payload)`. Swift has no string-keyed method dispatch, so the `view[method]` lookup is a switch
    //   over the ported view methods; an unmapped `method` (e.g. 'select'/'unselect'/'toggleSelect', which
    //   no view implements) is a no-op — exactly matching the upstream `view[method] &&` short-circuit.
    private func callViewMethod(
        _ m: ComponentModel, _ method: String, _ payload: Payload, _ ecModel: GlobalModel, _ api: ExtensionAPI
    ) {
        if let seriesModel = m as? SeriesModel {
            guard let view = viewOfSeriesModel(seriesModel) else { return }
            callChartViewMethod(view, seriesModel, method, payload, ecModel, api)
        }
        else {
            guard let view = viewOfComponentModel(m) else { return }
            callComponentViewMethod(view, m, method, payload, ecModel, api)
        }
    }

    private func callChartViewMethod(
        _ view: ChartView, _ seriesModel: SeriesModel, _ method: String, _ payload: Payload,
        _ ecModel: GlobalModel, _ api: ExtensionAPI
    ) {
        guard view.__alive else { return }
        switch method {
        case "highlight":    view.highlight(seriesModel, ecModel, api, payload)
        case "downplay":     view.downplay(seriesModel, ecModel, api, payload)
        case "updateView":   view.updateView(seriesModel, ecModel, api, payload)
        case "updateVisual": view.updateVisual(seriesModel, ecModel, api, payload)
        case "render":       view.render(seriesModel, ecModel, api, payload)
        default: break
        }
    }

    private func callComponentViewMethod(
        _ view: ComponentView, _ m: ComponentModel, _ method: String, _ payload: Payload,
        _ ecModel: GlobalModel, _ api: ExtensionAPI
    ) {
        guard view.__alive ?? false else { return }
        switch method {
        case "updateView":   view.updateView(m, ecModel, api, payload)
        case "updateLayout": view.updateLayout(m, ecModel, api, payload)
        case "updateVisual": view.updateVisual(m, ecModel, api, payload)
        case "render":       view.render(m, ecModel, api, payload)
        case "updateSelectStatus":
            if let geoView = view as? GeoView, let geoModel = m as? GeoModel {
                geoView.updateSelectStatus(geoModel, ecModel, api)
            }
        case "updateAxisPointer":
            if let axisView = view as? AxisView, let axisModel = m as? AxisBaseModel, axisModel.hasAxis {
                axisView.updateAxisPointer(axisModel, ecModel, api, payload)
            }
        case "manuallyShowTip": (view as? TooltipView)?.manuallyShowTip(m, ecModel, api, payload)
        case "manuallyHideTip": (view as? TooltipView)?.manuallyHideTip(m, ecModel, api, payload)
        default: break
        }
    }

    // ========================================================================
    // THE PUBLIC CHART EVENT BUS — `chart.on('click', handler)`.
    //
    // upstream `class ECharts extends Eventful<ECEventDefinition>` + the prototype rewrite at
    //   echarts.ts:329-336:
    //     function createRegisterEventWithLowercaseECharts(method) {
    //         return function (this: ECharts, ...args: any): ECharts {
    //             if (this.isDisposed()) { disposedWarning(this.id); return; }
    //             return toLowercaseNameAndCallEventful<ECharts>(this, method, args);
    //         };
    //     }
    //   i.e. `on`/`off` lowercase the event name and forward to `Eventful`. `trigger` is Eventful's own.
    //
    // The handler param: upstream hands ONE object — an `ECElementEvent` for the mouse events, an
    //   `ECActionEvent` for the action events. Both conform to `ECEventParams` (util/types.swift).
    // ========================================================================

    /// upstream: `chart.on(eventName, handler)`.
    @discardableResult
    public func on(_ eventName: String, _ handler: @escaping (ECEventParams) -> Void) -> ECharts {
        return self.on(eventName, nil, handler)
    }

    /// upstream: `chart.on(eventName, query, handler)` — `query` is a component-type string
    /// ('series', 'xAxis.category') or a query object (`["seriesIndex": 1]`, `["dataIndex": 3]`).
    /// See `ECEventProcessor` for the full query grammar.
    @discardableResult
    public func on(
        _ eventName: String,
        _ query: EventQuery?,
        _ handler: @escaping (ECEventParams) -> Void
    ) -> ECharts {
        if self.isDisposed() {
            disposedWarning()
            return self
        }
        // `args[0]` is event name. Event name is all lowercase.
        let lowerName = eventName.lowercased()
        _eventful.on(lowerName, query, { _, args in
            // Eventful's callback is the raw `(thisCtx, [Any?])`; unwrap the single packed event.
            if let params = (args.first ?? nil) as? ECEventParams {
                handler(params)
            }
            else {
                // upstream triggers the LIFECYCLE events with NO param object
                //   (`this.trigger('updated')`, `trigger('finished')`), so the JS handler's `params` is
                //   `undefined`. The Swift handler takes a non-optional `ECEventParams`, so a param-less
                //   trigger is delivered as an otherwise-EMPTY packed event carrying only `type`. No field
                //   is invented — every other property is nil.
                handler(ECActionEvent(type: lowerName))
            }
            return nil   // `boolean | void` — we never cancel the bubble.
        })
        return self
    }

    /// upstream: `chart.off(eventName)`.
    ///
    /// note (closure identity): upstream also supports `off(eventName, handler)` — removing ONE
    ///   handler. Swift closures have no identity, so `Eventful.off(event, handler)` cannot filter a
    ///   specific handler out (documented in ZRenderKit/Core/Eventful.swift) and is not exposed here.
    ///   Consequence: you can unbind ALL handlers of an event, not a single one.
    @discardableResult
    public func off(_ eventName: String? = nil) -> ECharts {
        if self.isDisposed() {
            disposedWarning()
            return self
        }
        _eventful.off(eventName?.lowercased())
        return self
    }

    /// upstream: `Eventful.prototype.trigger` — used internally (`_initEvents` re-publishes the message
    /// center onto this bus) and available to a host that wants to inject an event.
    @discardableResult
    public func trigger(_ eventType: String, _ params: ECEventParams? = nil) -> ECharts {
        if let params = params {
            _eventful.trigger(eventType, params)
        }
        else {
            _eventful.trigger(eventType)
        }
        return self
    }

    /// upstream: `Eventful.prototype.isSilent` — whether any handler is bound.
    public func isSilent(_ eventName: String) -> Bool {
        return _eventful.isSilent(eventName.lowercased())
    }

    // ------------------------------------------------------------------------
    // _initEvents — ported from `ECharts.prototype._initEvents` (echarts.ts:1290).
    //
    // SPLIT (documented deviation): upstream, one `_initEvents()` does BOTH halves —
    //   (a) the `MOUSE_EVENT_NAMES` fan-out, which binds `this._zr.on(eveName, handler)`, and
    //   (b) the message-center fan-out, which re-publishes every registered public event type
    //       (`publicEventTypeMap`) from the internal bus onto the public `ECharts` bus.
    //   This driver is deliberately ZR-LESS (it owns a bare `Storage`, so it can be driven headlessly);
    //   the live zrender lives on the host-binding `EChartsView`. So (b) runs here, at construction —
    //   it needs no zr — and (a) is exposed as `_initZrEvents(zr)`, which `EChartsView.init` calls with
    //   its live zr. Same handlers, same order, just a seam where upstream has none.
    // ------------------------------------------------------------------------
    private func _initEvents() {
        // const messageCenter = this._messageCenter;
        // each(publicEventTypeMap, (_, eventType) => {
        //     messageCenter.on(eventType, event => { this.trigger(eventType, event); });
        // });
        //
        // `publicEventTypeMap` is populated by `registerAction` — `installOnce()` (run just above in
        //   `init`) has registered every built-in + component action by now, exactly as upstream's
        //   module-load registration has by the time an `ECharts` is constructed.
        let messageCenter = self._messageCenter
        for (eventType, _) in publicEventTypeMap {
            messageCenter.on(eventType, { [weak self] _, args in
                guard let self = self else { return nil }
                self.trigger(eventType, (args.first ?? nil) as? ECEventParams)
                return nil
            })
        }

        // handleLegacySelectEvents(messageCenter, this, this._api);
        //   Registers the deprecated 'pieselectchanged' / 'mapselectchanged' / 'selected' back-compat
        //   events that re-emit the modern 'selectchanged' under the pre-v5 names.
        dataSelectAction.handleLegacySelectEvents(messageCenter, self, self._api)
    }

    // ------------------------------------------------------------------------
    // _initZrEvents — the `MOUSE_EVENT_NAMES` half of upstream `_initEvents` (echarts.ts:1291-1377),
    //   line-for-line. Called by the host-binding (`EChartsView`) with its live zr (see the SPLIT note
    //   on `_initEvents`). Turns a zrender ELEMENT event into a CHART event with the upstream param
    //   shape and publishes it on the public bus.
    // ------------------------------------------------------------------------
    func _initZrEvents(_ zr: ZRender) {
        // each(MOUSE_EVENT_NAMES, (eveName) => {
        for eveName in MOUSE_EVENT_NAMES {
            // const handler = (e: ElementEvent) => { ... }
            let handler: EventCallback = { [weak self] _, args in
                guard let self = self else { return nil }
                guard let ecModel = self.getModel() else { return nil }
                let e = (args.first ?? nil) as? ElementEvent
                let el = e?.target
                var params: ECElementEvent?
                let isGlobalOut = (eveName == "globalout")
                // no e.target when 'globalout'.
                if isGlobalOut {
                    params = ECElementEvent(type: eveName)   // upstream: `params = {} as ECElementEvent`
                }
                else {
                    // el && findEventDispatcher(el, (parent) => { ... }, true)
                    //   The `det` closure has a SIDE EFFECT upstream (it assigns `params`) — ported as-is.
                    _ = findEventDispatcher(el, { parent in
                        let ecData = innerStore.getECData(parent)
                        if let dataIndex = ecData.dataIndex {
                            // const dataModel = ecData.dataModel || ecModel.getSeriesByIndex(ecData.seriesIndex);
                            // params = dataModel && dataModel.getDataParams(ecData.dataIndex, ecData.dataType, el) || {};
                            //
                            // `SeriesModel` does not conform to `DataModel`, so the two arms of the `||`
                            //   cannot share one `DataModel?` binding and are branched instead; the
                            //   evaluation order is upstream's.
                            // TODO: the 3rd argument (`el`) is only used by CustomSeries upstream, for
                            //   `params.info`. Its 3-arg `getDataParams` (chart/custom/CustomSeries.swift) is an
                            //   OVERLOAD that returns `CustomCallbackDataParams`, so the fallback arm below does
                            //   not reach it and the event of a custom series has no `info`.
                            if let dataModel = ecData.dataModel {
                                params = ECElementEvent(
                                    type: eveName,
                                    dataParams: dataModel.getDataParams(dataIndex, ecData.dataType, el)
                                )
                            }
                            else if let seriesIndex = ecData.seriesIndex,
                                    let dataModel = ecModel.getSeriesByIndex(seriesIndex) {
                                params = ECElementEvent(
                                    type: eveName,
                                    dataParams: dataModel.getDataParams(dataIndex, ecData.dataType)
                                )
                            }
                            else {
                                params = ECElementEvent(type: eveName)   // `|| {}`
                            }
                            return true
                        }
                        // If element has custom eventData of components
                        // else if (ecData.eventData) { params = extend({}, ecData.eventData); return true; }
                        else if let eventData = ecData.eventData {
                            params = ECElementEvent(type: eveName, eventData: eventData)
                            return true
                        }
                        return false
                    }, true)
                }

                // Contract: if params prepared in mouse event,
                // these properties must be specified:
                // {
                //    componentType: string (component main type)
                //    componentIndex: number
                // }
                // Otherwise event query can not work.

                if var params = params {
                    var componentType = params.componentType
                    var componentIndex = params.componentIndex
                    // Special handling for historic reason: when trigger by
                    // markLine/markPoint/markArea, the componentType is
                    // 'markLine'/'markPoint'/'markArea', but we should better
                    // enable them to be queried by seriesIndex, since their
                    // option is set in each series.
                    if componentType == "markLine"
                        || componentType == "markPoint"
                        || componentType == "markArea"
                    {
                        componentType = "series"
                        componentIndex = params.seriesIndex
                    }
                    let model: ComponentModel? = (componentType != nil && componentIndex != nil)
                        ? ecModel.getComponent(componentType!, componentIndex!) : nil
                    let view: AnyObject? = model.flatMap { m -> AnyObject? in
                        m.mainType == "series"
                            ? m.__viewId.flatMap { self._chartsMap[$0] }
                            : m.__viewId.flatMap { self._componentsMap[$0] }
                    }

                    // TODO: the __DEV__ warning 'model or view can not be found by params'.

                    params.event = e
                    params.type = eveName

                    self._$eventProcessor.eventInfo = ECEventProcessor.EventInfo(
                        targetEl: el,
                        packedEvent: params,
                        model: model,
                        view: view
                    )

                    self.trigger(eveName, params)
                }
                return nil
            }
            // Consider that some component (like tooltip, brush, ...)
            // register zr event handler, but user event handler might
            // do anything, such as call `setOption` or `dispatchAction`,
            // which probably update any of the content and probably
            // cause problem if it is called previous other inner handlers.
            // (handler as any).zrEventfulCallAtLast = true;   → the `callAtLast:` parameter (Eventful.on).
            // this._zr.on(eveName, handler, this);
            //   ctx is `nil`, NOT `self`: `Eventful` holds `ctx` STRONGLY and the zr→handler→eventful chain
            //   is owned by the host view, so passing `self` would leak the whole chart (same rule as every
            //   other binding in EChartsView; the closure already captures `[weak self]`).
            zr.on(eveName, handler, nil, callAtLast: true)
        }

        // zr.animation.on('frame', this._onframe, this);
        zr.animation.on("frame", { [weak self] _, _ in
            self?._onframe()
            return nil
        })
        _zrWithEvents = zr

        // upstream: `bindRenderedEvent(zr, this)` (echarts.ts:612 / 2298) — also a constructor-time zr
        //   binding, so it belongs to this half of the split.
        bindRenderedEvent(zr)
    }

    // ------------------------------------------------------------------------
    // bindRenderedEvent — ported from the module-local `bindRenderedEvent` (echarts.ts:2298-2324).
    //
    // Event `rendered` is triggered when zr rendered. It is useful for realtime snapshot (reflect animation).
    // Event `finished` is triggered when:
    // (1) zrender rendering finished.
    // (2) initial animation finished.
    // (3) progressive rendering finished.
    // (4) no pending action.
    // (5) no delayed setOption needs to be processed.
    // ------------------------------------------------------------------------
    private func bindRenderedEvent(_ zr: ZRender) {
        zr.on("rendered", { [weak self] _, args in
            guard let self = self else { return nil }

            // ecIns.trigger('rendered', params);
            //   upstream's param is zrender's `RenderedEvent` ({elapsedTime}). The chart bus
            //   carries `ECEventParams`, which that struct is not, so 'rendered' is published with an
            //   otherwise-empty packed event whose `elapsedTime` is put in the dynamic bag — the one place
            //   the packed event is assembled from a zr event rather than a model.
            var params = ECActionEvent(type: "rendered")
            if let re = (args.first ?? nil) as? RenderedEvent {
                params.eventData["elapsedTime"] = re.elapsedTime
            }
            self.trigger("rendered", params)

            // the listener may have disposed the chart; upstream throws in the next statement then.
            if zr.isDisposed { return nil }

            // The `finished` event should not be triggered repeatedly, so it should only be triggered
            // when rendering indeed happens in zrender.
            if zr.animation.isFinished()
                // !ecIns[PENDING_UPDATE] — note: the driver has no lazy/pending setOption
                //   (`setOption` renders synchronously), so there is no pending-update flag to check.
                && !(self._scheduler?.unfinished ?? false)
                && self._pendingActions.isEmpty
            {
                self.trigger("finished")
            }
            else {
                // Make sure this method can be entered again in next frames.
                zr.refresh()
            }
            return nil
        }, nil)
    }

    // ------------------------------------------------------------------------
    // containPixel — ported from `ECharts.prototype.containPixel` (echarts.ts:1190-1230).
    //   "Is the specified coordinate systems or components contain the given pixel point."
    // ------------------------------------------------------------------------
    public func containPixel(_ finder: ModelFinder, _ value: [Double]) -> Bool {
        if _disposed {
            disposedWarning()
            return false
        }
        guard let ecModel = self._model else { return false }
        var result: Bool = false

        let findResult = model.parseFinder(ecModel, finder)

        // each(findResult, function (models, key) {
        //     key.indexOf('Models') >= 0 && each(models, function (model) { ... });
        // });
        for (key, models) in findResult {
            guard key.contains("Models"), let models = models as? [ComponentModel] else { continue }
            for m in models {
                // const coordSys = (model as CoordinateSystemHostModel).coordinateSystem;
                // if (coordSys && coordSys.containPoint) { result = result || !!coordSys.containPoint(value); }
                //
                // `model.coordinateSystem` is not one property in this port — a coord-sys HOST
                //   model (GridModel/PolarModel/…) declares it through `CoordinateSystemHostModel`
                //   (a `CoordinateSystemMaster`), while a SeriesModel stores its own as `Any?` (a
                //   `CoordinateSystem`). Both are checked; both protocols declare `containPoint`.
                if let host = m as? CoordinateSystemHostModel, let coordSys = host.coordinateSystem {
                    result = result || coordSys.containPoint(value)
                }
                else if let series = m as? SeriesModel, let coordSys = series.coordinateSystem as? CoordinateSystem {
                    result = result || coordSys.containPoint(value)
                }
                else if key == "seriesModels" {
                    // const view = this._chartsMap[model.__viewId];
                    // if (view && view.containPoint) { result = result || view.containPoint(value, model); }
                    if let series = m as? SeriesModel,
                       let view = self.viewOfSeriesModel(series) {
                        result = result || view.containPoint(value, series)
                    }
                    // TODO: the __DEV__ warning 'The found component do not support containPoint.'
                }
                // TODO: the __DEV__ warning key + ': containPoint is not supported'.
            }
        }

        return result
    }

    // ------------------------------------------------------------------------
    // getOption — ported from `ECharts.prototype.getOption` (echarts.ts:894-896).
    //   Returns the current merged option tree (`this._model.getOption()`).
    // ------------------------------------------------------------------------
    public func getOption() -> ECUnitOption? {
        return _model?.getOption()
    }

    // ------------------------------------------------------------------------
    // convertToPixel / convertFromPixel — ported from `ECharts.prototype.{convertToPixel,
    //   convertFromPixel}` (echarts.ts:1139-1183) + the module-internal `doConvertPixelImpl`
    //   (echarts.ts:2085-2137) assigned to `doConvertPixel`. Walks the coordinate systems and returns
    //   the first non-nil result of `coordSys[methodName](ecModel, parsedFinder, value, opt)`. Both
    //   `convertToPixel`/`convertFromPixel` are optional on `CoordinateSystemMaster` (nil-default), so a
    //   coord system that does not support the direction just returns nil and the walk continues.
    // ------------------------------------------------------------------------
    public func convertToPixel(_ finder: ModelFinder, _ value: CoordinateSystemDataCoord) -> Any? {
        return doConvertPixel("convertToPixel", finder, value, nil)
    }

    public func convertFromPixel(_ finder: ModelFinder, _ value: [Double]) -> Any? {
        return doConvertPixel("convertFromPixel", finder, value, nil)
    }

    // upstream: `doConvertPixelImpl(ecIns, methodName, finder, value, opt)`.
    private func doConvertPixel(_ methodName: String, _ finder: ModelFinder,
                                _ value: CoordinateSystemDataCoord, _ opt: Any?) -> Any? {
        if _disposed {
            disposedWarning()
            return nil
        }
        guard let ecModel = _model else { return nil }
        let coordSysList = _coordSysMgr.getCoordinateSystems()
        let parsedFinder = model.parseFinder(ecModel, finder)

        // for (i) { if (coordSys[methodName] && (result = coordSys[methodName](...)) != null) return result; }
        for coordSys in coordSysList {
            let result: Any?
            switch methodName {
            case "convertToPixel":
                result = coordSys.convertToPixel(ecModel, parsedFinder, value, opt)
            case "convertFromPixel":
                result = coordSys.convertFromPixel(ecModel, parsedFinder, (value as? [Double]) ?? [], opt)
            default:
                result = nil
            }
            if let result = result { return result }
        }
        // TODO: the __DEV__ warning 'No coordinate system that supports ' + methodName + ' found …'.
        return nil
    }

    // ------------------------------------------------------------------------
    // getVisual — ported from `ECharts.prototype.getVisual` (echarts.ts:1247-1273). Resolves the series
    //   (default main type 'series') from the finder and returns either the item-level visual (when a
    //   dataIndex/dataIndexInside is given) or the series-level visual.
    // ------------------------------------------------------------------------
    public func getVisual(_ finder: ModelFinder, _ visualType: String) -> Any? {
        guard let ecModel = _model else { return nil }
        let parsedFinder = model.parseFinder(ecModel, finder, ParseFinderOpt(defaultMainType: "series"))
        // if (__DEV__) { if (!seriesModel) warn('There is no specified series model'); }
        guard let seriesModel = parsedFinder["seriesModel"] as? SeriesModel else { return nil }
        let data = seriesModel.getData()

        // const dataIndexInside = parsedFinder.hasOwnProperty('dataIndexInside') ? …
        //     : parsedFinder.hasOwnProperty('dataIndex') ? data.indexOfRawIndex(parsedFinder.dataIndex) : null;
        let dataIndexInside: Int?
        if let dii = parsedFinder["dataIndexInside"] {
            dataIndexInside = ECharts._finderInt(dii)
        }
        else if let di = parsedFinder["dataIndex"], let raw = ECharts._finderInt(di) {
            dataIndexInside = data.indexOfRawIndex(raw)
        }
        else {
            dataIndexInside = nil
        }

        return dataIndexInside != nil
            ? getItemVisualFromData(data, dataIndexInside!, visualType)
            : getVisualFromData(data, visualType)
    }

    // Coerce a finder's dataIndex value (may be boxed as Int or Double) to Int. See the Int-vs-Double
    //   option-read trap: defaultOptions box numbers as Int, but a finder built in code may pass Double.
    private static func _finderInt(_ v: Any?) -> Int? {
        return number.optionInt(v)
    }

    // ------------------------------------------------------------------------
    // Instance lifecycle — ported from `ECharts.prototype.{isDisposed,clear,dispose}`
    //   (echarts.ts:1389-1444). The driver owns no zr/painter (see file header), so `dispose` disposes
    //   the views + clears the display list + releases the model/registries, but skips `this._zr.dispose()`
    //   (the host owns the zr) and the DOM-attribute / module `instances` bookkeeping.
    // ------------------------------------------------------------------------
    public func isDisposed() -> Bool { return _disposed }

    /// Ported from the module-local `disposedWarning` (echarts.ts:2869).
    private func disposedWarning() {
        if __DEV__ {
            log.warn("The chart instance has been disposed")
        }
    }

    // upstream: `this.setOption({ series: [] }, true)`.
    public func clear() {
        if _disposed {
            disposedWarning()
            return
        }
        setOption(["series": [Any]()], notMerge: true)
    }

    public func dispose() {
        if _disposed { return }
        if _inEcCycle {
            _disposeAfterCycle = true
            return
        }
        _disposed = true

        // upstream hangs its per-chart throttle wrappers on the zr, so they die with it. This port keeps
        //   them in module-level, zr-keyed stores (see brush/brushVisual.swift), so they must be purged
        //   explicitly here — upstream's `throttle.clear(obj, fnAttr)` on dispose. Runs BEFORE the display
        //   list is torn down, while `getZr()` can still resolve through the root group's `__zr`.
        clearBrushDispatch(getZr())

        let api = _api!
        let ecModel = _model
        if let ecModel = ecModel {
            for component in _componentsViews { component.dispose(ecModel, api) }
            for chart in _chartsViews { chart.dispose(ecModel, api) }
        }
        // upstream: `chart._zr.dispose()` — the driver owns no zr (host-owned); clear its display list.
        // A running clip holds its animator, and the animator what it animates. The host's animation still holds
        //   the clips, and an element without a zr can not cancel them any more.
        releaseAnimatorsInTree(root)
        _ = root.removeAll()
        storage.delAllRoots()

        // Release references (upstream sets the fields to null to reduce retained memory).
        _model = nil
        _chartsMap = [:]
        _componentsMap = [:]
        _chartsViews = []
        _componentsViews = []
        _bgRect = nil
        _scheduler = nil
        _coordSysMgr = CoordinateSystemManager()
        _labelManager.clearLabels()
        _pendingActions = []
        // The app usually keeps the chart in the object its handlers capture.
        _eventful.off()
        _messageCenter.off()
        clearUniversalTransitionStore(api)
    }

    deinit {
        clearUniversalTransitionStore(_api)
    }

    // ------------------------------------------------------------------------
    // resize — ported from `ECharts.prototype.resize` (echarts.ts:1449-1511). The driver takes an
    //   explicit width/height (there is no DOM to auto-measure — the same adaptation `init` makes); the
    //   host resizes its own zr.
    // ------------------------------------------------------------------------
    /// - Parameters:
    ///   - silent: do not trigger the `updated` event.
    ///   - animation: animate the change of the layout. By default there is no animation (duration 0).
    public func resize(
        width: Double, height: Double, silent: Bool = false, animation: PayloadAnimationPart? = nil
    ) {
        if _inEcCycle {
            if __DEV__ {
                log.error("`resize` should not be called during main process.")
            }
            return
        }

        if _disposed {
            disposedWarning()
            return
        }

        ECharts.beginEntry("resize")
        defer { ECharts.endEntry() }

        _width = width
        _height = height

        // TODO: resize the loading effect, once `showLoading` is ported.

        guard let ecModel = _model else { return }

        let needPrepare = ecModel.resetOption("media")

        _inEcCycle = true
        updateECUpdateCycleVersion()

        if needPrepare {
            prepare()
        }
        var payload = Payload(type: "resize")
        payload.animation = animation ?? PayloadAnimationPart()
        if payload.animation?.duration == nil {
            // Disable animation
            payload.animation?.duration = 0
        }
        update(payload)

        _inEcCycle = false

        flushPendingActions(silent)
        applyChangedStatesWithoutFrames()

        triggerUpdatedEvent(silent)
    }

    public func updateLabelLayout() {
        guard let ecModel = _model, let api = _api else { return }
        // Not adding series labels.
        // TODO
        _labelManager.runLabelLayoutStage([], api)
        lifecycle.trigger("series:layoutlabels", ecModel, api, UpdateLifecycleParams())
    }

    // ------------------------------------------------------------------------
    // appendData — ported from `ECharts.prototype.appendData` (echarts.ts:1634-1663). The streaming/
    //   incremental data API: resolves the target series by index and forwards the new data to
    //   `SeriesModel.appendData`, then marks the scheduler unfinished + wakes the zr so the next frame
    //   renders the appended points. Does NOT rescale coord extents (see the upstream NOTICE — the
    //   initial extent must be specified via `xxxAxis.data` / `xxxAxis.min/max`).
    // ------------------------------------------------------------------------
    public func appendData(seriesIndex: Int, data: ArrayLike<Any>) {
        if _disposed {
            disposedWarning()
            return
        }
        // const ecModel = this.getModel(); const seriesModel = ecModel.getSeriesByIndex(seriesIndex);
        guard let ecModel = _model,
              let seriesModel = ecModel.getSeriesByIndex(Double(seriesIndex)) else { return }
        // if (__DEV__) { assert(params.data && seriesModel); } — no dev asserts.

        ECharts.beginEntry("appendData")
        defer { ECharts.endEntry() }

        seriesModel.appendData(SeriesAppendDataParams(data: normalizeOptionData(data)))

        // `appendData` does not support updating axis scale extent of coordinate systems (see the
        // upstream NOTICE). Upstream marks the scheduler unfinished and `_onframe` incrementally
        // performs the pipeline. The `_onframe` of this port only applies changed states, so
        // `wakeUp()` alone would repaint the OLD display list. Perform one
        // synchronous update per append as the native fallback. Streaming callers still append on
        // separate run-loop turns, preserving the visible progressive build-up without making this
        // API silently inert.
        _scheduler?.unfinished = true
        if !_inEcCycle {
            _inEcCycle = true
            update(nil)
            _inEcCycle = false
            _scheduler?.unfinished = false
            flushPendingActions(false)
            applyChangedStatesWithoutFrames()
            triggerUpdatedEvent(false)
        }
        getZr()?.wakeUp()
    }

    // ------------------------------------------------------------------------
    // Public accessors for the host / tests.
    // ------------------------------------------------------------------------
    public func getRoot() -> Group { return root }
    public func getStorage() -> Storage { return storage }
    public func getModel() -> GlobalModel? { return _model }
    /// The ARIA accessibility label generated for the current option (upstream `visual/aria.ts`
    /// sets it as the container's `aria-label` attribute; there is no DOM here, so it is stored on the
    /// ec instance and exposed via this accessor). `nil` when aria is disabled / has no series.
    public func getAriaLabel() -> String? { return _ariaLabel }
    /// The ExtensionAPI bound to this driver (upstream `this._api`). Exposed so the live-view host
    /// (`EChartsView`) can drive the ported axisPointer `axisTrigger(payload, ecModel, api)` on hover.
    public var api: ExtensionAPI { return _api }
    public func getWidth() -> Double { return _width }
    public func getHeight() -> Double { return _height }

    /// 1 without a zr.
    public func getDevicePixelRatio() -> Double { return getZr()?.painter?.dpr ?? 1 }

    // ------------------------------------------------------------------------
    // Toolbox SaveAsImage host seams (component/toolbox/feature/SaveAsImage.ts). Upstream the feature's
    //   onclick calls `api.getConnectedDataURL(...)` (a DOM canvas → data URL) then triggers a browser
    //   `<a download>`. Headless has neither, so the HOST injects the rasterizer + receives the bytes:
    //     - `getRenderedImage(opts)` renders the current `getRoot()` to encoded PNG/JPEG `Data` (a live
    //        host wires this to NativePainter's `renderToImage` — EChartsKit cannot import NativePainter).
    //     - `onSaveImage(data, filename)` receives the encoded bytes (the "download" — a live host saves
    //        them to disk / shares them). Both nil in pure headless (the export is then a silent no-op).
    //   `EChartsExtensionAPI.getConnectedDataURL` / `.saveAsImage` forward to these, so the ported feature
    //   onclick stays faithful (build the URL via the api, hand the bytes to the host).
    public var getRenderedImage: ((_ opts: [String: Any]) -> Data?)?
    public var onSaveImage: ((_ data: Data, _ filename: String) -> Void)?
    public var onPresentDataView: ((_ presentation: ToolboxDataViewPresentation) -> Void)?

    // ------------------------------------------------------------------------
    /// Whether the zoom tool of the toolbox is switched on, so that a drag selects the range of the axes.
    // ------------------------------------------------------------------------
    public var dataZoomSelectActive: Bool {
        return _componentsViews.contains { view in
            ((view as? ToolboxView)?._features["dataZoom"] as? ToolboxDataZoomFeature)?._isZoomActive == true
        }
    }

    // upstream: `getZr()` returns `this._zr`. This driver owns no ZRender (see ExtensionAPI.getZr's PORT
    //   SEAM note): the live host adds `getRoot()` to its zr, which stamps the `__zr` back-pointer on the
    //   group. Resolve it from there so `api.getZr()` works with zero host wiring. nil in pure headless.
    public func getZr() -> ZRenderType? {
        return root.__zr
    }

    private func updateECUpdateCycleVersion() {
        __mainProcessVersion = (__mainProcessVersion + 1).truncatingRemainder(dividingBy: 1e6)
    }

    // For `api.getViewOf*` forwarding.
    fileprivate func viewOfComponentModel(_ model: ComponentModel) -> ComponentView? {
        guard let viewId = model.__viewId else { return nil }
        return _componentsMap[viewId]
    }
    fileprivate func viewOfSeriesModel(_ model: SeriesModel) -> ChartView? {
        guard let viewId = model.__viewId else { return nil }
        return _chartsMap[viewId]
    }
    fileprivate func coordinateSystems() -> [CoordinateSystemMaster] {
        return _coordSysMgr.getCoordinateSystems()
    }
}

// ============================================================================
// Concrete ExtensionAPI backed by the driver (upstream: the `availableMethods` forwarding to
// the `ECharts` instance).
// ============================================================================
final class EChartsExtensionAPI: ExtensionAPI {
    // A deferred callback (a throttled dispatch, a zr listener) can hold the api longer than the chart lives.
    private weak var ec: ECharts?
    init(ec: ECharts) {
        self.ec = ec
        super.init(ecInstance: ec)
    }
    override func getWidth() -> Double { ec?.getWidth() ?? 0 }
    override func getHeight() -> Double { ec?.getHeight() ?? 0 }
    override func getDevicePixelRatio() -> Double { ec?.getDevicePixelRatio() ?? 1 }
    override func getECUpdateCycleVersion() -> Double { ec?.__mainProcessVersion ?? 1 }
    // The hover layer is not ported.
    override func usingTHL() -> Bool { false }
    // upstream `availableMethods` binds `getZr` to the ec instance. See ExtensionAPI.getZr's PORT SEAM.
    override func getZr() -> ZRenderType? { ec?.getZr() }
    // upstream `availableMethods` binds `isDisposed` to the ec instance. Guards deferred dispatches
    //   (brush's throttled `doDispatch`) from running against a torn-down driver.
    override func isDisposed() -> Bool { ec?.isDisposed() ?? true }
    override func getModel() -> GlobalModel {
        if let ecModel = ec?.getModel() { return ecModel }
        // upstream returns null after `dispose` and the caller throws. A pointer leaving a disposed
        //   chart gets here (`allLeaveBlur`), so hand out a model without components instead of trapping.
        let ecModel = GlobalModel()
        ecModel.`init`(nil, nil, nil, [:], [:], OptionManager(self))
        ecModel.setOption([:], nil, [])
        return ecModel
    }
    override func getCoordinateSystems() -> [CoordinateSystemMaster] { ec?.coordinateSystems() ?? [] }
    override func getViewOfComponentModel(_ componentModel: ComponentModel) -> ComponentView? {
        return ec?.viewOfComponentModel(componentModel)   // may be nil: viewless component (e.g. polar)
    }
    override func getViewOfSeriesModel(_ seriesModel: SeriesModel) -> ChartView? {
        return ec?.viewOfSeriesModel(seriesModel)   // nil for a legend-filtered / unrendered series
    }
    // upstream: `getComponentByElement(el)` — walk `el` up (via `__hostTarget ?? parent`) to the nearest
    //   element carrying ECData, and resolve the owning component/series model. Used by roam/brush
    //   `onIrrelevantElement`. Base is abstract (fatalError); provide a concrete resolver for the roam path.
    //   Returns a fresh EMPTY sentinel model (mainType "") when nothing resolves — `onIrrelevantElement`
    //   treats that conservatively (roam proceeds), matching upstream's null-ish default.
    override func getComponentByElement(_ el: Element) -> ComponentModel {
        var cur: Element? = el
        while let e = cur {
            let ecData = innerStore.getECData(e)
            if let si = ecData.seriesIndex, let sm = ec?.getModel()?.getSeriesByIndex(si) {
                return sm
            }
            if let mt = ecData.componentMainType,
               let cm = ec?.getModel()?.getComponent(mt, ecData.componentIndex) {
                return cm
            }
            cur = e.__hostTarget ?? (e.parent as? Element)
        }
        return ComponentModel(nil, nil, ec?.getModel())
    }
    // upstream: `dispatchAction` is bound onto the api from `ecInstance` (availableMethods). Forward to
    //   the driver's ported round-trip (an action/view handler calls `api.dispatchAction(...)`).
    override func dispatchAction(_ payload: Payload, _ opt: DispatchActionOpt? = nil) {
        ec?.dispatchAction(payload, opt)
    }
    override func updateLabelLayout() { ec?.updateLabelLayout() }

    // upstream: the api's emphasis seam (`availableMethods`) binds `enterEmphasis`/`leaveEmphasis`/
    //   `enterBlur`/`leaveBlur`/`enterSelect`/`leaveSelect` to the module-level `util/states` functions.
    //   These forward to the ported `states.*` element-state helpers. Views + the payload-driven
    //   `updateDirectly` reach element state through these methods (echarts.ts `availableMethods`).
    // upstream: `api.getConnectedDataURL(opts)` — a data-URL string of the rendered chart. The port
    //   returns the ENCODED PNG/JPEG bytes rendered by the host-injected `ECharts.getRenderedImage`
    //   (nil in pure headless). See the SaveAsImage host seam note on ECharts.
    override func getConnectedDataURL(_ opts: [String: Any]) -> Data? {
        return ec?.getRenderedImage?(opts)
    }
    // PORT SEAM: upstream downloads the data URL via a DOM `<a download>`; the port hands the encoded
    //   bytes to the host's `ECharts.onSaveImage` callback.
    override func saveAsImage(_ data: Data, _ filename: String) {
        ec?.onSaveImage?(data, filename)
    }
    override func presentDataView(_ presentation: ToolboxDataViewPresentation) {
        ec?.onPresentDataView?(presentation)
    }

    override func enterEmphasis(_ el: Element, _ highlightDigit: Double? = nil) {
        states.enterEmphasis(el, highlightDigit)
        ec?.markStatusToUpdate()
    }
    override func leaveEmphasis(_ el: Element, _ highlightDigit: Double? = nil) {
        states.leaveEmphasis(el, highlightDigit)
        ec?.markStatusToUpdate()
    }
    override func enterBlur(_ el: Element) {
        states.enterBlur(el)
        ec?.markStatusToUpdate()
    }
    override func leaveBlur(_ el: Element) {
        states.leaveBlur(el)
        ec?.markStatusToUpdate()
    }
    override func enterSelect(_ el: Element) {
        states.enterSelect(el)
        ec?.markStatusToUpdate()
    }
    override func leaveSelect(_ el: Element) {
        states.leaveSelect(el)
        ec?.markStatusToUpdate()
    }
}
